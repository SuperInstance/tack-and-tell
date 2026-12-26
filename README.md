# tack-and-tell

**Record what you saw, and be able to prove you saw it.**

## Install

```sh
cargo add tack-and-tell
```

or in Cargo.toml:

```toml
[dependencies]
tack-and-tell = "0.2"
```

Latest release: **0.2.0** — [docs.rs](https://docs.rs/tack-and-tell) · [source](https://github.com/SuperInstance/tack-and-tell) · [CHANGELOG](CHANGELOG.md)

## Version history

| Version | Released | What changed |
|---|---|---|
| 0.2.0 | see crates.io | Malformed records are errors. |
| 0.1.1 | 2026-12-25 | README only. |
| 0.1.0 | 2026-12-25 | `Ledger` — an append-only, hash-linked record of observations `Ledger::append` / `Ledger::append_at` — record a tack, with or without an |


A *tack* is a small observation pinned to a subject: "hull, reading, 12 knots".
A *tell* is what a set of tacks adds up to: how many there were, and when they
spanned.

The ledger that holds them is hash-linked. Each tack hashes its own contents
together with the hash of the tack before it, so the record is a chain: change
any tack and every hash after it stops checking out, and `Ledger::verify` says
where.

Zero dependencies. No `unsafe` code.

## Why This Exists

An observation that nobody can check is a claim. `tack-and-tell` keeps a
record that proves itself: each tack hashes its own contents together with the
hash of the tack before it, so the ledger is a chain, and `Ledger::verify`
names the tack where the chain broke. The tells are what the tacks add up to —
how many, and when they spanned.

## Core Concepts

- **`Ledger`** — the append-only record, and `verify()` to check it
- **`Tack`** — one observation: subject, kind, body, time, and its hash
- **`Tell`** — the count and the span of the tacks sharing a subject and kind
- **`ChainError`** — where the chain broke, or which tack was tampered with
- **`to_records` / `from_records`** — export a ledger and read it back
- **`root`** — the hash of the last tack, the root of the chain

## Quick start

```rust
use tack_and_tell::Ledger;

let mut ledger = Ledger::new();

ledger.append("hull", "reading", "12 knots");
ledger.append("hull", "change", "heading 042");
ledger.append("rudder", "reading", "hard to port");

assert_eq!(ledger.verify(), Ok(()));

let tell = ledger.tell_for("hull", "reading").unwrap();
assert_eq!(tell.count, 1);

// Every tell, sorted by subject and kind.
assert_eq!(ledger.tells().len(), 3);
```

## Checking a ledger you did not write

```rust
use tack_and_tell::Ledger;

let mut ledger = Ledger::new();
ledger.append("hull", "reading", "12 knots");

// The root is the hash of the last tack; every earlier tack links to it.
assert!(ledger.root().is_some());
assert_eq!(ledger.verify(), Ok(()));
```

## How it works

| Step | Detail |
|---|---|
| Tack | A subject, a kind, a body, and a time |
| Hash | SHA-256 over the previous hash, the sequence number, the contents, and the time |
| Chain | Each tack's `prev` is the tack before it; the first points at `GENESIS` |
| Tell | The count and the span of the tacks sharing a subject and kind |
| Verify | Recompute every hash and every link, and report where it broke |

## Provenance

Reconstructed in December 2026 from the crate name: no earlier source
survived. The API above is the reconstruction, not a recovery.

## Licence

MIT. See [LICENSE](LICENSE).
