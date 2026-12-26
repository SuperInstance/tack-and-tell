# Changelog

## [0.2.0]

### Fixed

- A record with a malformed link was accepted, and printing it could panic. It is now
  `ParseError::BadHash`, which is new.
- A time too large to be written back is now `ParseError::BadNumber`.

## [0.1.2] - 2026-12-25

### Documentation

- README: the house shape - Why This Exists, Core Concepts, then Quick start.

## [0.1.1] - 2026-12-25

### Documentation

- README: install instructions, the latest version, and a version history.

## [0.1.0] - 2026-12-25

### Added

- `Ledger` — an append-only, hash-linked record of observations
- `Ledger::append` / `Ledger::append_at` — record a tack, with or without an
  explicit timestamp
- `Ledger::verify` — re-check every link and every hash
- `Ledger::tells` / `Ledger::tell_for` — what the tacks add up to, per
  subject and kind
- `Ledger::root` — the hash of the last tack, the root of the chain
- `Tack` / `TackId` — one observation, with its predecessor hash and its own
- `Tell` — the count and the span of a set of tacks
- `ChainError` — where a chain broke, or which tack was tampered with
- `Ledger::to_text` — one line per tack
- SHA-256 in-crate, so the crate has zero dependencies and no `unsafe` code
- 23 tests (14 unit + 7 integration + 2 doctests)
