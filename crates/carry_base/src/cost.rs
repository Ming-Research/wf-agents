//! What a call to the model cost, from its tokens: the program says what a round cost only in its result, which a
//! round that crashed or was stopped never prints, and a round tried again must still be counted against its work's
//! budget. The engine keeps no table of prices: a call the program reported no cost of is priced at what the program's
//! earlier reports of the work's calls on its model tell ([`at`], crate `driver`, module `prices`), and where they tell
//! nothing, its cost is not known, which is said and never taken as nothing (`Stream::unpriced`).

use program::PriceShape;

/// The tokens of one call to the model, as the engine counts them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tokens {
    /// Sent and not read from the cache: input, and what was written to the cache.
    pub input: u64,
    /// Read from the cache.
    pub read: u64,
    /// Written to the cache to be kept an hour, among `input`.
    pub written_1h: u64,
    /// Written to the cache to be kept five minutes, among `input`; all that was written, where the call does not
    /// split it.
    pub written_5m: u64,
    pub output: u64,
}

impl From<program::Tokens> for Tokens {
    /// The tokens of a call as its program's stream tells them.
    fn from(tokens: program::Tokens) -> Tokens {
        Tokens {
            input: tokens.input + tokens.written_short + tokens.written_long,
            read: tokens.read,
            written_1h: tokens.written_long,
            written_5m: tokens.written_short,
            output: tokens.output,
        }
    }
}

impl Tokens {
    /// The prompt the call was sent, read from the cache or not.
    pub fn prompt(&self) -> u64 {
        self.input + self.read
    }
}

/// The prices of a call whose prompt is this many tokens: those given, or, above the line of the shape's long context,
/// each at its long rate.
fn for_prompt(prices: &driver::prices::Prices, prompt: u64, shape: PriceShape) -> driver::prices::Prices {
    match shape.long.filter(|long| prompt > long.above) {
        Some(long) => driver::prices::Prices {
            input: prices.input * long.input_times,
            read: prices.read * long.input_times,
            output: prices.output.map(|output| output * long.output_times),
        },
        None => *prices,
    }
}

/// What a fork of a session that holds `held` tokens may cost ([`driver::prices::fork_estimate`]), the lowest and the
/// highest, at the prices of a prompt of that length.
pub fn fork_estimate(prices: &driver::prices::Prices, shape: PriceShape, held: u64, messages: usize) -> (u64, u64) {
    let prices = for_prompt(prices, held, shape);
    driver::prices::fork_estimate(prices, &crate::settings::shape(shape), held, messages)
}

/// What the call cost, in millionths of a dollar, at its model's prices: as the program's earlier reports of the work's
/// calls on it tell them ([`driver::prices::learned`]), or as the installation's settings give them for a program that
/// reports no cost. A token sent fresh and one read from the cache cost what the prices say, a write to the cache what
/// the service's prices for the program make of the first (`shape`), and a token that comes back what the prices say
/// where they say it, else what the shape makes of the first; none where neither says it. A call whose prompt is long
/// costs the shape's dearer rates, every token of it.
pub fn at(prices: &driver::prices::Prices, tokens: &Tokens, shape: PriceShape) -> Option<u64> {
    let prices = for_prompt(prices, tokens.prompt(), shape);
    let input = prices.input;
    let output = prices.output.or(shape.output.map(|times| input * times))?;
    let fresh = tokens.input - tokens.written_1h - tokens.written_5m;
    let usd = fresh as f64 * input
        + tokens.read as f64 * prices.read
        + tokens.written_5m as f64 * input * shape.written_short
        + tokens.written_1h as f64 * input * shape.written_long
        + tokens.output as f64 * output;
    // A million tokens at a dollar a million is a dollar, a million millionths.
    Some(usd.round() as u64)
}

#[cfg(test)]
mod tests {
    use program::Program;
    use serde_json::Value;

    use super::*;

    impl Tokens {
        /// The tokens a call's `usage` gives, as Claude's stream reads them.
        fn of(usage: &Value) -> Tokens {
            let line = serde_json::json!({ "type": "assistant", "parent_tool_use_id": null,
                "message": { "id": "m", "model": "m", "usage": usage } });
            let mut reader = claude::Claude.reader();
            reader.line(line.to_string().as_bytes());
            Tokens::from(reader.calls()[0].tokens)
        }
    }

    /// What the call cost at Claude's prices.
    fn at(learned: &driver::prices::Prices, tokens: &Tokens) -> u64 {
        super::at(learned, tokens, claude::Claude.price_shape()).expect("Claude's shape prices what comes back")
    }

    #[test]
    fn a_call_costs_its_tokens_at_its_models_prices() {
        let usage = serde_json::json!({ "input_tokens": 1000, "cache_creation_input_tokens": 3000,
            "cache_creation": { "ephemeral_1h_input_tokens": 2000, "ephemeral_5m_input_tokens": 1000 },
            "cache_read_input_tokens": 10_000, "output_tokens": 500 });
        let tokens = Tokens::of(&usage);
        assert_eq!(tokens.input, 4000);
        assert_eq!((tokens.written_1h, tokens.written_5m), (2000, 1000));
        // At a token sent fresh for four millionths of a dollar and one read for a fifth of one: 1000 × 4 + 10,000 ×
        // 0.2 + 1000 × 5 + 2000 × 8 + 500 × 20 millionths, whatever the model is named.
        let learned = driver::prices::Prices {
            input: 4.0,
            read: 0.2,
            output: None,
        };
        assert_eq!(at(&learned, &tokens), 4000 + 2000 + 5000 + 16_000 + 10_000);
    }

    // A call whose prompt, read and written tokens included, is more than 272,000 tokens costs gpt-6.2-sol's long rates
    // on every token; one of 272,000 the short ones. Prices and rates are OpenAI's price page's: $2.00 input, $0.10
    // cached and $10.00 output a million tokens short, $4.00, $0.20 and $15.00 long; a write is a quarter more than
    // input. The values are worked out by hand.
    #[test]
    fn a_call_with_a_prompt_over_272_000_costs_the_long_rates_on_every_token() {
        let shape = codex::Codex.price_shape();
        let sol = driver::prices::Prices {
            input: 2.0,
            read: 0.1,
            output: Some(10.0),
        };
        let call = |input: u64, read: u64, written: u64| Tokens {
            input,
            read,
            written_1h: 0,
            written_5m: written,
            output: 1_000,
        };
        // 2,000 × 2 + 270,000 × 0.1 + 1,000 × 10.
        assert_eq!(super::at(&sol, &call(2_000, 270_000, 0), shape), Some(41_000));
        // 2,000 × 4 + 270,001 × 0.2 + 1,000 × 15, rounded.
        assert_eq!(super::at(&sol, &call(2_000, 270_001, 0), shape), Some(77_000));
        // 100,000 of them sent, 40,000 written: 60,000 × 4 + 40,000 × 5 + 200,000 × 0.2 + 1,000 × 15.
        assert_eq!(super::at(&sol, &call(100_000, 200_000, 40_000), shape), Some(495_000));
        // A fork of a session at 300,000 tokens reads it at 0.2 or writes it at 5.
        assert_eq!(fork_estimate(&sol, shape, 300_000, 1), (60_000, 1_500_000));
        assert_eq!(fork_estimate(&sol, shape, 272_000, 1), (27_200, 680_000));
    }

    // A model whose prices give what a token that comes back costs is priced at that, not at the shape's share of a
    // token sent fresh; and where neither gives it, the call has no price rather than one that leaves it out. Here
    // prices as the settings give them for a program that reports no cost: output at six times input, in a shape that
    // says nothing of it.
    #[test]
    fn a_token_that_comes_back_costs_what_the_prices_say_where_they_say_it() {
        let shape = PriceShape {
            written_short: 1.25,
            written_long: 1.25,
            output: None,
            read_most: 0.1,
            long: None,
        };
        let tokens = Tokens {
            input: 10_000 + 2_000,
            read: 30_000,
            written_1h: 0,
            written_5m: 2_000,
            output: 700,
        };
        let given = driver::prices::Prices {
            input: 2.5,
            read: 0.25,
            output: Some(15.0),
        };
        // 10,000 × 2.5 + 30,000 × 0.25 + 2,000 × 2.5 × 1.25 + 700 × 15, by hand.
        assert_eq!(super::at(&given, &tokens, shape), Some(25_000 + 7_500 + 6_250 + 10_500));
        let learned = driver::prices::Prices { output: None, ..given };
        assert_eq!(super::at(&learned, &tokens, shape), None);
    }
}
