// Compile-verified copy of the CONTRACT.md example.
fn main() {
    use tack_and_tell::Ledger;
    let mut ledger = Ledger::new();
    ledger.append("hull", "reading", "12 knots");
    ledger.append("hull", "change", "heading 042");
    assert_eq!(ledger.verify(), Ok(()));
    assert_eq!(ledger.tells().len(), 2);
}
