//! A work read part by part, by places: each part holds the entries at its places, and the parts read one after
//! another make up the work read whole.

use super::*;

/// The place of each entry of every list the part holds, and of each version of a block, each moment and each message
/// of the item's talk: what must lie at the part's places.
fn places_held(part: &Work) -> Vec<Seq> {
    let r = &part.records;
    let mut places: Vec<Seq> = Vec::new();
    places.extend(r.started.iter().map(|e| e.at));
    places.extend(r.rounds.iter().map(|e| e.at));
    places.extend(r.returned.iter().map(|e| e.at));
    places.extend(r.halted.iter().map(|e| e.at));
    places.extend(r.done.iter().map(|e| e.at));
    places.extend(r.finished.iter().map(|e| e.at));
    places.extend(r.written.iter().map(|e| e.at));
    places.extend(r.questions.iter().map(|e| e.at));
    places.extend(r.answers.iter().map(|e| e.at));
    places.extend(r.pauses.iter().map(|e| e.at));
    places.extend(r.cancels.iter().chain(&r.reopens).chain(&r.releases).copied());
    places.extend(part.contents.keys().map(|(_, at)| *at));
    places.extend(part.moments.iter().map(|m| m.from));
    places.extend(part.talked.iter().map(|t| t.at));
    places.extend(part.ran.iter().map(|e| e.at));
    places.extend(part.filled.iter().map(|e| e.at));
    places
}

/// Puts the part after what was made of the parts before it: each list's entries after those already there, and each
/// map's entries not already there, as a run whose rounds lie in several parts comes with each.
fn put(made: &mut Work, part: Work) {
    let Work {
        records,
        contents,
        given,
        filled,
        back,
        asked_at_finish,
        halts,
        results,
        made_again,
        brought,
        spent,
        moments,
        sessions,
        ran,
        observed,
        measured,
        left_behind,
        said_sessions,
        pinged,
        forked,
        fork_began,
        began_on,
        timed,
        short_of_time,
        pulls,
        merges,
        why_cancelled,
        why_reopened,
        flows,
        readings,
        kept_time,
        talked,
        remarks,
        acted,
    } = part;
    let decide::Records {
        started,
        rounds,
        returned,
        halted,
        done,
        held,
        finished,
        abandoned,
        put_in,
        hurried,
        written,
        questions,
        answers,
        let_go,
        pauses,
        cancels,
        reopens,
        outside_merges,
        releases,
        follows,
        clears,
        read_marks,
        merge_sent,
        merge_settled,
        index: _,
    } = records;
    let r = &mut made.records;
    r.started.extend(started);
    r.rounds.extend(rounds);
    r.returned.extend(returned);
    r.halted.extend(halted);
    r.done.extend(done);
    r.held.extend(held);
    r.finished.extend(finished);
    r.abandoned.extend(abandoned);
    r.put_in.extend(put_in);
    r.hurried.extend(hurried);
    r.written.extend(written);
    r.questions.extend(questions);
    r.answers.extend(answers);
    r.let_go.extend(let_go);
    r.pauses.extend(pauses);
    r.cancels.extend(cancels);
    r.reopens.extend(reopens);
    r.outside_merges.extend(outside_merges);
    r.releases.extend(releases);
    r.follows.extend(follows);
    r.clears.extend(clears);
    r.read_marks.extend(read_marks);
    r.merge_sent.extend(merge_sent);
    r.merge_settled.extend(merge_settled);
    made.contents.extend(contents);
    for (key, value) in given.in_order() {
        if !made.given.contains_key(key) {
            made.given.insert(*key, value.clone());
        }
    }
    made.filled.extend(filled);
    for (key, value) in back.in_order() {
        if !made.back.contains_key(key) {
            made.back.insert(*key, value.clone());
        }
    }
    made.asked_at_finish.extend(asked_at_finish);
    for (key, value) in halts.in_order() {
        made.halts.insert(*key, value.clone());
    }
    for (key, value) in results.in_order() {
        made.results.insert(*key, value.clone());
    }
    made.made_again.extend(made_again);
    made.brought.extend(brought);
    for (key, value) in spent.in_order() {
        if !made.spent.contains_key(key) {
            made.spent.insert(*key, value.clone());
        }
    }
    made.moments.extend(moments);
    made.sessions.extend(sessions);
    made.ran.extend(ran);
    made.observed.extend(observed);
    made.measured.extend(measured);
    made.left_behind.extend(left_behind);
    made.said_sessions.extend(said_sessions);
    made.pinged.extend(pinged);
    made.forked.extend(forked);
    made.fork_began.extend(fork_began);
    made.began_on.extend(began_on);
    made.timed.extend(timed);
    made.short_of_time.extend(short_of_time);
    made.pulls.extend(pulls);
    made.merges.extend(merges);
    made.why_cancelled.extend(why_cancelled);
    made.why_reopened.extend(why_reopened);
    made.flows.extend(flows);
    made.readings.extend(readings);
    made.kept_time.extend(kept_time);
    made.talked.extend(talked);
    made.remarks.extend(remarks);
    made.acted.extend(acted);
}

// A work with an entry of every kind, saved after each thing that happened to it, read in parts of a few places one
// after another, and in one part of every place: each part holds only what lies at its places, and the parts make up
// the work read whole. Fails where a table's rows are taken at places other than the part's, or are left out of every
// part.
#[test]
fn the_parts_of_a_work_read_by_places_make_up_the_work_read_whole() {
    let mut d = Driver::saved();
    reopened_after(&mut d);
    for (who, after, text) in [
        (store::Who::Owner, 0, "Why was it cancelled?"),
        (store::Who::Architect, 1, "It was joined into another."),
    ] {
        d.on(Event::Talked {
            who,
            after,
            text: text.to_string(),
        });
    }
    let saving = d.saving.as_ref().expect("the work is saved");
    let (store, work) = (&saving.store, saving.work);
    let whole = store.load(work).expect("the work loads");
    // One after the latest place of anything held, a moment or a message of the talk among them.
    let end = (places_held(&whole).into_iter().map(|at| at.0 + 1)).fold(whole.tick().0, u64::max);
    for width in [7, end] {
        let mut made = Work::default();
        let mut from = 0;
        while from < end {
            let to = (from + width).min(end);
            let part = store.part(work, Seq(from), Seq(to)).expect("the part is read");
            let outside: Vec<Seq> = (places_held(&part).into_iter())
                .filter(|at| at.0 < from || at.0 >= to)
                .collect();
            assert_eq!(outside, [], "the part from {from} to {to} holds what lies outside it");
            put(&mut made, part);
            from = to;
        }
        assert_eq!(made, whole, "the parts of {width} places make up the work");
    }
}
