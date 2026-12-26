//! End-to-end checks of the public API.

use std::time::{Duration, SystemTime};
use tack_and_tell::{ChainError, Ledger, Tack, GENESIS};

fn at(secs: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(secs)
}

#[test]
fn a_ledger_of_tacks_verifies() {
    let mut ledger = Ledger::new();
    ledger.append_at(at(1), "hull", "reading", "12 knots");
    ledger.append_at(at(2), "hull", "change", "heading 042");
    ledger.append_at(at(3), "rudder", "reading", "hard to port");

    assert_eq!(ledger.verify(), Ok(()));
    assert_eq!(ledger.len(), 3);
}

#[test]
fn the_first_tack_links_to_genesis() {
    let mut ledger = Ledger::new();
    ledger.append_at(at(1), "hull", "reading", "12 knots");
    assert_eq!(ledger.get(0.into()).unwrap().prev(), GENESIS);
}

#[test]
fn each_tack_links_to_the_one_before_it() {
    let mut ledger = Ledger::new();
    ledger.append_at(at(1), "a", "k", "one");
    ledger.append_at(at(2), "b", "k", "two");

    let first = ledger.get(0.into()).unwrap().hash().to_string();
    let second = ledger.get(1.into()).unwrap().hash().to_string();

    assert_eq!(ledger.get(1.into()).unwrap().prev(), first);
    assert_eq!(ledger.root(), Some(second.as_str()));
}

#[test]
fn tells_aggregate_by_subject_and_kind() {
    let mut ledger = Ledger::new();
    ledger.append_at(at(10), "hull", "reading", "a");
    ledger.append_at(at(20), "hull", "reading", "b");
    ledger.append_at(at(30), "hull", "change", "c");

    assert_eq!(ledger.tells().len(), 2);
    let reading = ledger.tell_for("hull", "reading").unwrap();
    assert_eq!(reading.count, 2);
    assert_eq!(reading.first_at, at(10));
    assert_eq!(reading.last_at, at(20));
}

#[test]
fn a_tampered_ledger_is_caught() {
    let mut ledger = Ledger::new();
    ledger.append_at(at(1), "hull", "reading", "12 knots");

    // The same tack with a different body, keeping the original hash.
    let original = ledger.get(0.into()).unwrap().clone();
    let forged = Tack::from_record(
        original.seq(),
        original.subject(),
        original.kind(),
        "99 knots",
        original.at(),
        original.prev(),
        original.hash(),
    );

    let forged_ledger = Ledger::from_tacks(vec![forged]);
    assert_eq!(forged_ledger.verify(), Err(ChainError::BadHash { seq: 0 }));
}

#[test]
fn records_survive_a_round_trip() {
    let mut ledger = Ledger::new();
    ledger.append_at(at(1), "hull", "reading", "12 knots");
    ledger.append_at(at(2), "hull", "change", "heading\t042");

    let records = ledger.to_records();
    let reloaded = Ledger::from_records(&records).unwrap();

    assert_eq!(reloaded, ledger);
    assert_eq!(reloaded.verify(), Ok(()));
    assert_eq!(reloaded.tells(), ledger.tells());
}

#[test]
fn text_export_is_one_line_per_tack() {
    let mut ledger = Ledger::new();
    ledger.append_at(at(1), "hull", "reading", "12 knots");
    ledger.append_at(at(2), "rudder", "reading", "hard to port");
    assert_eq!(ledger.to_text().lines().count(), 2);
}

#[test]
fn a_malformed_record_is_an_error_and_never_a_panic() {
    let mut ledger = Ledger::new();
    ledger.append_at(at(1), "hull", "reading", "12 knots");
    let good = ledger.to_records();
    let fields: Vec<&str> = good.trim_end().split('\t').collect();
    let bad = [
        (6, "a"),
        (6, ""),
        (6, "\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}"),
        (5, "x"),
        (1, "99999999999999999999999"),
        (1, "-99999999999999999999999"),
    ];
    for (place, value) in bad {
        let mut f = fields.clone();
        f[place] = value;
        let read = Ledger::from_records(&f.join("\t"));
        assert!(read.is_err(), "{place} {value}");
    }
    // Cut or changed anywhere, it never panics, and never verifies as something else.
    for i in 0..good.len() {
        let mut bytes = good.clone().into_bytes();
        bytes[i] ^= 1;
        for text in [good.get(..i), std::str::from_utf8(&bytes).ok()]
            .into_iter()
            .flatten()
        {
            if let Ok(l) = Ledger::from_records(text) {
                let _ = l.to_text();
                assert!(l.verify().is_err() || l == ledger || l.to_records().is_empty());
            }
        }
    }
}
