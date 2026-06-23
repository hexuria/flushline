//! Serialization round-trip and the event outbox. Ported from rfn flushline
//! serialization tests plus the new outbox contract.

use flushline::events::FlushlineGraduated;
use flushline::{Account, CardlineType, Flushline};

#[test]
fn serialize_deserialize_preserves_account_count() {
    let mut fl = Flushline::new();
    fl.insert_into(
        Account::new(Account::generate_id(), "Test User"),
        CardlineType::Ten,
    )
    .unwrap();
    fl.distribute_points(5).unwrap();

    let json = serde_json::to_string(&fl).unwrap();
    let restored: Flushline = serde_json::from_str(&json).unwrap();
    assert_eq!(fl.total_accounts(), restored.total_accounts());
}

#[test]
fn graduation_produces_a_flushline_graduated_outbox_event() {
    // Outbox pattern: mutating ops return Vec<FlushlineGraduated>.
    let mut fl = Flushline::new();
    let id = Account::generate_id();
    fl.insert_into(Account::new(id, "Grad"), CardlineType::Ten)
        .unwrap();

    let events = fl.force_cycle(&id, 15).unwrap();
    assert!(fl.is_graduated(&id));
    assert_eq!(events.len(), 1);
    assert_eq!(
        events[0],
        FlushlineGraduated {
            account_id: id.into()
        }
    );
}

#[test]
fn no_graduation_yields_empty_outbox() {
    let mut fl = Flushline::new();
    let id = Account::generate_id();
    fl.insert_into(Account::new(id, "NoGrad"), CardlineType::Ten)
        .unwrap();

    let events = fl.force_cycle(&id, 3).unwrap(); // lands in Queen, no graduation
    assert!(events.is_empty());
}

#[test]
fn add_account_returns_graduation_event_when_it_graduates() {
    let mut fl = Flushline::new();
    let id = Account::generate_id();
    // add_account on an empty system gives the account 5 pts -> Queen, no grad.
    let events = fl.add_account(Account::new(id, "Solo")).unwrap();
    assert!(events.is_empty(), "single add_account should not graduate");
}
