//! # tack-and-tell
//!
//! **Record what you saw, and be able to prove you saw it.**
//!
//! A *tack* is a small observation pinned to a subject: "hull, reading, 12
//! knots". A *tell* is what a set of tacks adds up to: how many there were,
//! and when they spanned.
//!
//! The ledger that holds them is hash-linked. Each tack hashes its own
//! contents together with the hash of the tack before it, so the record is a
//! chain: change any tack and every hash after it stops checking out, and
//! `Ledger::verify` says where.
//!
//! Zero dependencies. No `unsafe` code.
//!
//! ## Quick start
//!
//! ```rust
//! use tack_and_tell::Ledger;
//!
//! let mut ledger = Ledger::new();
//!
//! ledger.append("hull", "reading", "12 knots");
//! ledger.append("hull", "change", "heading 042");
//! ledger.append("rudder", "reading", "hard to port");
//!
//! assert_eq!(ledger.verify(), Ok(()));
//!
//! let tell = ledger.tell_for("hull", "reading").unwrap();
//! assert_eq!(tell.count, 1);
//!
//! // Every tell, sorted by subject and kind.
//! assert_eq!(ledger.tells().len(), 3);
//! ```
//!
//! ## Checking a ledger you did not write
//!
//! ```rust
//! use tack_and_tell::Ledger;
//!
//! let mut ledger = Ledger::new();
//! ledger.append("hull", "reading", "12 knots");
//!
//! // The root is the hash of the last tack; every earlier tack links to it.
//! assert!(ledger.root().is_some());
//! assert_eq!(ledger.verify(), Ok(()));
//! ```

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod hash;
mod ledger;
mod tack;

pub use crate::ledger::{ChainError, Ledger, Tell};
pub use crate::tack::{ParseError, Tack, TackId, GENESIS};
