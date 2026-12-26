//! Tacks: the individual observations.

use crate::hash::{sha256, to_hex};
use std::fmt;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The hash a ledger starts from: 64 zeros.
pub const GENESIS: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// The position of a tack in a ledger.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TackId(u64);

impl TackId {
    pub(crate) fn new(seq: u64) -> Self {
        Self(seq)
    }

    /// The zero-based position of the tack.
    pub fn value(&self) -> u64 {
        self.0
    }
}

impl From<u64> for TackId {
    fn from(seq: u64) -> Self {
        Self(seq)
    }
}

impl fmt::Display for TackId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{}", self.0)
    }
}

/// Why a record could not be read back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    /// The record did not have seven fields.
    FieldCount(usize),
    /// A numeric field was not a number.
    BadNumber,
    /// An escape sequence was not one this crate writes.
    BadEscape,
    /// A link was not 64 lowercase hex digits.
    BadHash,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::FieldCount(n) => write!(f, "record has {n} fields, expected 7"),
            ParseError::BadNumber => write!(f, "record has a malformed number"),
            ParseError::BadEscape => write!(f, "record has a malformed escape"),
            ParseError::BadHash => write!(f, "record has a malformed hash"),
        }
    }
}

impl std::error::Error for ParseError {}

/// A single observation, pinned to a subject and linked to the one before it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tack {
    id: TackId,
    seq: u64,
    subject: String,
    kind: String,
    body: String,
    at: SystemTime,
    at_nanos: i128,
    prev: String,
    hash: String,
}

impl Tack {
    pub(crate) fn new(
        id: TackId,
        seq: u64,
        subject: String,
        kind: String,
        body: String,
        at: SystemTime,
        prev: String,
    ) -> Self {
        let at_nanos = nanos(at);
        let hash = chain_hash(&prev, seq, &subject, &kind, &body, at_nanos);
        Self {
            id,
            seq,
            subject,
            kind,
            body,
            at,
            at_nanos,
            prev,
            hash,
        }
    }

    /// Rebuild a tack from a record, keeping the hash exactly as it was
    /// written down.
    ///
    /// This is how a ledger from somewhere else is checked: the hash is
    /// believed, not recomputed, so `Ledger::verify` can catch a record whose
    /// contents no longer match the hash beside it.
    pub fn from_record(
        seq: u64,
        subject: &str,
        kind: &str,
        body: &str,
        at: SystemTime,
        prev: &str,
        hash: &str,
    ) -> Self {
        Self {
            id: TackId::new(seq),
            seq,
            subject: subject.to_string(),
            kind: kind.to_string(),
            body: body.to_string(),
            at,
            at_nanos: nanos(at),
            prev: prev.to_string(),
            hash: hash.to_string(),
        }
    }

    /// The position of this tack in its ledger.
    pub fn id(&self) -> TackId {
        self.id
    }

    /// The zero-based sequence number of this tack.
    pub fn seq(&self) -> u64 {
        self.seq
    }

    /// What the observation is about.
    pub fn subject(&self) -> &str {
        &self.subject
    }

    /// The kind of observation, such as `"change"` or `"reading"`.
    pub fn kind(&self) -> &str {
        &self.kind
    }

    /// The observation itself.
    pub fn body(&self) -> &str {
        &self.body
    }

    /// When the observation was made.
    pub fn at(&self) -> SystemTime {
        self.at
    }

    /// When the observation was made, in nanoseconds since the Unix epoch.
    ///
    /// Times before the epoch are negative.
    pub fn at_nanos(&self) -> i128 {
        self.at_nanos
    }

    /// The hash of the tack before this one.
    pub fn prev(&self) -> &str {
        &self.prev
    }

    /// This tack's own hash.
    pub fn hash(&self) -> &str {
        &self.hash
    }

    /// The tack as one line of text.
    pub fn to_line(&self) -> String {
        format!(
            "{} {} | {} | {} | {}",
            self.id,
            self.subject,
            self.kind,
            self.body,
            &self.hash[..8]
        )
    }

    /// The tack as a record line: seven tab-separated fields, with the text
    /// fields escaped so a tab or newline in them cannot split the line.
    pub fn to_record(&self) -> String {
        format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}",
            self.seq,
            self.at_nanos,
            escape(&self.subject),
            escape(&self.kind),
            escape(&self.body),
            self.prev,
            self.hash
        )
    }

    /// Read a tack back from a record line.
    pub fn parse_record(line: &str) -> Result<Self, ParseError> {
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 7 {
            return Err(ParseError::FieldCount(fields.len()));
        }
        let seq: u64 = fields[0].parse().map_err(|_| ParseError::BadNumber)?;
        let at_nanos: i128 = fields[1].parse().map_err(|_| ParseError::BadNumber)?;
        // Beyond this, a time cannot be written back as it was.
        if at_nanos.unsigned_abs() > u128::from(u64::MAX) {
            return Err(ParseError::BadNumber);
        }
        let subject = unescape(fields[2])?;
        let kind = unescape(fields[3])?;
        let body = unescape(fields[4])?;
        if !fields[5..].iter().all(|h| is_hash(h)) {
            return Err(ParseError::BadHash);
        }
        Ok(Self {
            id: TackId::new(seq),
            seq,
            subject,
            kind,
            body,
            at: from_nanos(at_nanos),
            at_nanos,
            prev: fields[5].to_string(),
            hash: fields[6].to_string(),
        })
    }
}

fn is_hash(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Nanoseconds since the Unix epoch, negative before it.
pub(crate) fn nanos(at: SystemTime) -> i128 {
    match at.duration_since(UNIX_EPOCH) {
        Ok(delta) => delta.as_nanos() as i128,
        Err(err) => -(err.duration().as_nanos() as i128),
    }
}

/// The inverse of `nanos`.
pub(crate) fn from_nanos(value: i128) -> SystemTime {
    if value >= 0 {
        UNIX_EPOCH + Duration::from_nanos(value as u64)
    } else {
        UNIX_EPOCH - Duration::from_nanos(value.unsigned_abs() as u64)
    }
}

/// The hash of a tack, covering everything about it and the one before it.
pub(crate) fn chain_hash(
    prev: &str,
    seq: u64,
    subject: &str,
    kind: &str,
    body: &str,
    at_nanos: i128,
) -> String {
    let mut buf = Vec::new();
    buf.extend_from_slice(&decode_hex(prev));
    buf.extend_from_slice(&seq.to_be_bytes());
    buf.extend_from_slice(&(subject.len() as u64).to_be_bytes());
    buf.extend_from_slice(subject.as_bytes());
    buf.extend_from_slice(&(kind.len() as u64).to_be_bytes());
    buf.extend_from_slice(kind.as_bytes());
    buf.extend_from_slice(&(body.len() as u64).to_be_bytes());
    buf.extend_from_slice(body.as_bytes());
    buf.extend_from_slice(&at_nanos.to_be_bytes());
    to_hex(&sha256(&buf))
}

/// Decode a hex string into bytes, tolerating a malformed value.
fn decode_hex(text: &str) -> Vec<u8> {
    crate::hash::from_hex(text).unwrap_or_else(|| vec![0u8; 32])
}

/// Escape a text field so it cannot break a record line.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(ch),
        }
    }
    out
}

/// Undo `escape`.
fn unescape(text: &str) -> Result<String, ParseError> {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('\\') => out.push('\\'),
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            _ => return Err(ParseError::BadEscape),
        }
    }
    Ok(out)
}
