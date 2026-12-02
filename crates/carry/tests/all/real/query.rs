//! The tool `query` as the real carriers are made with it: always open, with no setting.

use super::*;

#[test]
fn the_store_is_always_open_to_agents_and_the_engine_starts_with_it_whatever_the_settings() {
    let real = Real::trial(Fake::default());
    // With the real schema, which marks what agents may not read, the tool lists the store's tables with their columns.
    let listed = carry::store(&beside());
    assert!(listed.contains("`items`: number, title, added"), "{listed}");
    let flows = [real.flow.clone()];
    assert!(
        carry::carriers(
            real.settings.clone(),
            crate::real::programs(),
            &real.data,
            beside(),
            &flows
        )
        .is_ok(),
        "the engine starts"
    );
}
