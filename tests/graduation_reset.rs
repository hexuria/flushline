//! Graduation, the 5-point signup entrypoint, tier reset, and the
//! FlushlineService (add_account) contract. Ported from rfn service tests.

use flushline::{Account, CardlineType, Flushline, FlushlineError};

#[test]
fn add_account_inserts_into_ten_and_cascades_five_points() {
    // add_account = insert_into(Ten) + force_cycle(5). Same result as the
    // force_cycle_five_points test: Queen, 2pts, 2 cycles (ascending thresholds).
    let mut fl = Flushline::new();
    let id = Account::generate_id();
    fl.add_account(Account::new(id, "Alice")).unwrap();

    let acc = fl.account(&id).unwrap();
    assert_eq!(acc.cycle_count, 2);
    assert_eq!(acc.current_pts, 2);
    assert_eq!(fl.cardline_len(CardlineType::Queen), 1);
}

#[test]
fn register_graduated_then_reset_to_king_round_trip() {
    let mut fl = Flushline::new();
    let id = Account::generate_id();
    fl.insert_into(Account::new(id, "GraduatedUser"), CardlineType::Ten)
        .unwrap();

    // Simulate graduation externally.
    fl.register_graduated(id);
    assert!(fl.is_graduated(&id));

    // Reset to King: fresh account (0 pts, 0 cycles) in King, not graduated.
    fl.reset_to_king(id, "GraduatedUser").unwrap();
    assert!(!fl.is_graduated(&id));

    let acc = fl.account(&id).expect("present in King after reset");
    assert_eq!(acc.owner, "GraduatedUser");
    assert_eq!(acc.current_pts, 0);
    assert_eq!(acc.cycle_count, 0);
    assert!(!acc.graduated);
    assert_eq!(fl.cardline_len(CardlineType::King), 1);
}

#[test]
fn reset_to_king_errors_when_not_graduated() {
    let mut fl = Flushline::new();
    let id = Account::generate_id();
    fl.insert_into(Account::new(id, "NeverGraduated"), CardlineType::Ten)
        .unwrap();
    let result = fl.reset_to_king(id, "NeverGraduated");
    assert!(matches!(result, Err(FlushlineError::AccountNotFound(_))));
}

#[test]
fn graduated_account_disappears_from_cardlines() {
    let mut fl = Flushline::new();
    let id = Account::generate_id();
    fl.insert_into(Account::new(id, "Grad"), CardlineType::Ten)
        .unwrap();
    fl.force_cycle(&id, 15).unwrap();
    for tier in CardlineType::all_tiers() {
        assert_eq!(fl.cardline_len(tier), 0, "no cardline should hold a grad");
    }
    assert!(fl.is_graduated(&id));
    assert_eq!(fl.graduated_ids(), vec![id]);
}

#[test]
fn insert_duplicate_into_same_cardline_errors() {
    let mut fl = Flushline::new();
    let id = Account::generate_id();
    fl.insert_into(Account::new(id, "Dup"), CardlineType::Ten)
        .unwrap();
    let result = fl.insert_into(Account::new(id, "Dup"), CardlineType::Ten);
    assert!(matches!(
        result,
        Err(FlushlineError::AccountAlreadyExists(_))
    ));
}
