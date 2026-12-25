//! The ledger: an append-only, hash-linked record of tacks.

use crate::tack::{chain_hash, nanos, ParseError, Tack, TackId, GENESIS};
use std::fmt;
use std::time::SystemTime;

/// Whole seconds since the Unix epoch, negative before it.
fn epoch_secs(at: SystemTime) -> i64 {
    match at.duration_since(std::time::UNIX_EPOCH) {
        Ok(delta) => delta.as_secs() as i64,
        Err(err) => -(err.duration().as_secs() as i64),
    }
}

/// What a set of tacks adds up to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tell {
    /// What the tacks were about.
    pub subject: String,
    /// The kind of observation.
    pub kind: String,
    /// How many tacks of this kind sit against this subject.
    pub count: usize,
    /// When the first of them was made.
    pub first_at: SystemTime,
    /// When the last of them was made.
    pub last_at: SystemTime,
}

impl fmt::Display for Tell {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} / {}: {} tacks, {} .. {}",
            self.subject,
            self.kind,
            self.count,
            epoch_secs(self.first_at),
            epoch_secs(self.last_at)
        )
    }
}

/// Why a ledger failed its own check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChainError {
    /// A tack points at a predecessor that is not the tack before it.
    BrokenLink {
        /// The sequence number of the tack where the chain broke.
        seq: u64,
    },
    /// A tack's contents do not hash to the hash it carries.
    BadHash {
        /// The sequence number of the tampered tack.
        seq: u64,
    },
}

impl fmt::Display for ChainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ChainError::BrokenLink { seq } => write!(f, "chain broken at tack #{seq}"),
            ChainError::BadHash { seq } => write!(f, "tack #{seq} does not match its hash"),
        }
    }
}

impl std::error::Error for ChainError {}

/// An append-only record of tacks.
///
/// Each tack hashes its own contents together with the hash of the tack
/// before it, so the ledger is a chain: change any tack and every hash after
/// it no longer checks out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ledger {
    tacks: Vec<Tack>,
}

impl Ledger {
    /// An empty ledger.
    pub fn new() -> Self {
        Self { tacks: Vec::new() }
    }

    /// A ledger built from tacks that came from somewhere else.
    ///
    /// The hashes are taken as they are given, so `verify` can catch a record
    /// that does not match the hash beside it.
    pub fn from_tacks(tacks: Vec<Tack>) -> Self {
        Self { tacks }
    }

    /// Read a ledger back from records.
    ///
    /// Blank lines are skipped; every other line must be a record.
    pub fn from_records(text: &str) -> Result<Self, ParseError> {
        let mut tacks = Vec::new();
        for line in text.lines() {
            if line.trim().is_empty() {
                continue;
            }
            tacks.push(Tack::parse_record(line)?);
        }
        Ok(Self { tacks })
    }

    /// Record an observation, stamped with the current time.
    pub fn append(&mut self, subject: &str, kind: &str, body: &str) -> TackId {
        self.append_at(SystemTime::now(), subject, kind, body)
    }

    /// Record an observation with an explicit time.
    pub fn append_at(&mut self, at: SystemTime, subject: &str, kind: &str, body: &str) -> TackId {
        let seq = self.tacks.len() as u64;
        let prev = self
            .tacks
            .last()
            .map(|tack| tack.hash().to_string())
            .unwrap_or_else(|| GENESIS.to_string());
        let id = TackId::new(seq);
        let tack = Tack::new(
            id,
            seq,
            subject.to_string(),
            kind.to_string(),
            body.to_string(),
            at,
            prev,
        );
        self.tacks.push(tack);
        id
    }

    /// How many tacks the ledger holds.
    pub fn len(&self) -> usize {
        self.tacks.len()
    }

    /// Whether the ledger holds no tacks.
    pub fn is_empty(&self) -> bool {
        self.tacks.is_empty()
    }

    /// The tack at a given position.
    pub fn get(&self, id: TackId) -> Option<&Tack> {
        self.tacks.get(id.value() as usize)
    }

    /// Every tack, in order.
    pub fn tacks(&self) -> &[Tack] {
        &self.tacks
    }

    /// The distinct subjects mentioned, in the order first seen.
    pub fn subjects(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for tack in &self.tacks {
            if !out.iter().any(|s| *s == tack.subject()) {
                out.push(tack.subject());
            }
        }
        out
    }

    /// The distinct kinds recorded, in the order first seen.
    pub fn kinds(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for tack in &self.tacks {
            if !out.iter().any(|k| *k == tack.kind()) {
                out.push(tack.kind());
            }
        }
        out
    }

    /// What the tacks add up to, one tell per subject and kind.
    ///
    /// The tells come back sorted by subject, then kind, so the same ledger
    /// always reads the same way.
    pub fn tells(&self) -> Vec<Tell> {
        let mut tells: Vec<Tell> = Vec::new();
        for tack in &self.tacks {
            match tells
                .iter_mut()
                .find(|tell| tell.subject == tack.subject() && tell.kind == tack.kind())
            {
                Some(tell) => {
                    tell.count += 1;
                    if tack.at() < tell.first_at {
                        tell.first_at = tack.at();
                    }
                    if tack.at() > tell.last_at {
                        tell.last_at = tack.at();
                    }
                }
                None => tells.push(Tell {
                    subject: tack.subject().to_string(),
                    kind: tack.kind().to_string(),
                    count: 1,
                    first_at: tack.at(),
                    last_at: tack.at(),
                }),
            }
        }
        tells.sort_by(|a, b| a.subject.cmp(&b.subject).then(a.kind.cmp(&b.kind)));
        tells
    }

    /// The tell for one subject and kind.
    pub fn tell_for(&self, subject: &str, kind: &str) -> Option<Tell> {
        self.tells()
            .into_iter()
            .find(|tell| tell.subject == subject && tell.kind == kind)
    }

    /// The hash of the last tack — the root of the chain.
    pub fn root(&self) -> Option<&str> {
        self.tacks.last().map(|tack| tack.hash())
    }

    /// Check the chain: every link points where it should, every hash matches
    /// its contents.
    pub fn verify(&self) -> Result<(), ChainError> {
        let mut expected_prev = GENESIS.to_string();
        for tack in &self.tacks {
            if tack.prev() != expected_prev {
                return Err(ChainError::BrokenLink { seq: tack.seq() });
            }
            let recomputed = chain_hash(
                tack.prev(),
                tack.seq(),
                tack.subject(),
                tack.kind(),
                tack.body(),
                nanos(tack.at()),
            );
            if recomputed != tack.hash() {
                return Err(ChainError::BadHash { seq: tack.seq() });
            }
            expected_prev = tack.hash().to_string();
        }
        Ok(())
    }

    /// The ledger as text, one line per tack.
    pub fn to_text(&self) -> String {
        self.tacks
            .iter()
            .map(|tack| tack.to_line())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The ledger as records: one line per tack, in a form that
    /// `from_records` can read back.
    pub fn to_records(&self) -> String {
        self.tacks
            .iter()
            .map(|tack| tack.to_record())
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn at(secs: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(secs)
    }

    #[test]
    fn empty_ledger_verifies() {
        let ledger = Ledger::new();
        assert!(ledger.is_empty());
        assert!(ledger.verify().is_ok());
        assert!(ledger.root().is_none());
        assert!(ledger.tells().is_empty());
    }

    #[test]
    fn appending_returns_positions() {
        let mut ledger = Ledger::new();
        assert_eq!(
            ledger
                .append_at(at(1), "hull", "reading", "12 knots")
                .value(),
            0
        );
        assert_eq!(
            ledger
                .append_at(at(2), "hull", "reading", "13 knots")
                .value(),
            1
        );
        assert_eq!(ledger.len(), 2);
    }

    #[test]
    fn chain_verifies() {
        let mut ledger = Ledger::new();
        ledger.append_at(at(1), "hull", "reading", "12 knots");
        ledger.append_at(at(2), "hull", "change", "heading 042");
        ledger.append_at(at(3), "rudder", "reading", "hard to port");
        assert_eq!(ledger.verify(), Ok(()));
    }

    #[test]
    fn tells_count_and_span() {
        let mut ledger = Ledger::new();
        ledger.append_at(at(10), "hull", "reading", "a");
        ledger.append_at(at(20), "hull", "reading", "b");
        ledger.append_at(at(30), "hull", "change", "c");
        ledger.append_at(at(40), "rudder", "reading", "d");

        let tells = ledger.tells();
        assert_eq!(tells.len(), 3);
        let hull = ledger.tell_for("hull", "reading").unwrap();
        assert_eq!(hull.count, 2);
        assert_eq!(hull.first_at, at(10));
        assert_eq!(hull.last_at, at(20));
    }

    #[test]
    fn subjects_and_kinds_are_ordered_by_first_appearance() {
        let mut ledger = Ledger::new();
        ledger.append_at(at(1), "b", "reading", "1");
        ledger.append_at(at(2), "a", "change", "2");
        ledger.append_at(at(3), "b", "reading", "3");
        assert_eq!(ledger.subjects(), vec!["b", "a"]);
        assert_eq!(ledger.kinds(), vec!["reading", "change"]);
    }

    #[test]
    fn records_round_trip() {
        let mut ledger = Ledger::new();
        ledger.append_at(at(1), "hull", "reading", "12 knots");
        ledger.append_at(at(2), "hull", "change", "heading\t042");

        let text = ledger.to_records();
        let parsed = Ledger::from_records(&text).unwrap();
        assert_eq!(parsed, ledger);
        assert_eq!(parsed.verify(), Ok(()));
    }

    #[test]
    fn tampering_is_detected() {
        let mut ledger = Ledger::new();
        ledger.append_at(at(1), "hull", "reading", "12 knots");

        // Same hash, different body: the record no longer matches its hash.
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
    fn a_broken_link_is_detected() {
        let mut ledger = Ledger::new();
        ledger.append_at(at(1), "hull", "reading", "12 knots");
        ledger.append_at(at(2), "hull", "change", "heading 042");

        // Repoint the second tack at the wrong predecessor.
        let second = ledger.get(1.into()).unwrap().clone();
        let broken = Tack::from_record(
            second.seq(),
            second.subject(),
            second.kind(),
            second.body(),
            second.at(),
            GENESIS,
            second.hash(),
        );
        let broken_ledger = Ledger::from_tacks(vec![ledger.get(0.into()).unwrap().clone(), broken]);
        assert_eq!(
            broken_ledger.verify(),
            Err(ChainError::BrokenLink { seq: 1 })
        );
    }

    #[test]
    fn text_export_has_one_line_per_tack() {
        let mut ledger = Ledger::new();
        ledger.append_at(at(1), "hull", "reading", "12 knots");
        ledger.append_at(at(2), "rudder", "reading", "hard to port");
        assert_eq!(ledger.to_text().lines().count(), 2);
    }
}
