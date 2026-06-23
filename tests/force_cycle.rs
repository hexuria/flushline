//! force_cycle — single-account forced progression + leftover spread.
//! Ported 1:1 from rfn flushline tests. Numeric assertions validated against
//! ASCENDING thresholds (1/2/3/4/5); the stale `5+4+3+2+1` comments in rfn
//! are wrong but the asserts below match the actual runtime behavior.

use flushline::{Account, CardlineType, Flushline, FlushlineError};

fn ten_account(name: &str) -> (flushline::AccountId, Flushline) {
    let mut fl = Flushline::new();
    let id = Account::generate_id();
    fl.insert_into(Account::new(id, name), CardlineType::Ten)
        .unwrap();
    (id, fl)
}

#[test]
fn force_cycle_zero_points_is_a_noop() {
    let (id, mut fl) = ten_account("ZeroPts");
    fl.force_cycle(&id, 0).unwrap();
    let acc = fl.account(&id).unwrap();
    assert_eq!(acc.current_pts, 0);
    assert_eq!(acc.cycle_count, 0);
}

#[test]
fn force_cycle_less_than_threshold_reaches_queen() {
    // 3 pts: Ten(1)->Jack, Jack(2)->Queen, 0 leftover. Queen 0/3, 2 cycles.
    let (id, mut fl) = ten_account("ForcePtsUser1");
    fl.force_cycle(&id, 3).unwrap();
    let acc = fl.account(&id).unwrap();
    assert_eq!(fl.cardline_len(CardlineType::Queen), 1);
    assert_eq!(acc.current_pts, 0);
    assert_eq!(acc.cycle_count, 2);
}

#[test]
fn force_cycle_five_points_lands_in_queen_with_two() {
    // 5 pts: Ten(1)->Jack(2)->Queen; 2 leftover in Queen (needs 3). 2 cycles.
    let (id, mut fl) = ten_account("ForcePtsUser2");
    fl.force_cycle(&id, 5).unwrap();
    assert_eq!(fl.cardline_len(CardlineType::Queen), 1);
    let acc = fl.account(&id).unwrap();
    assert_eq!(acc.current_pts, 2);
    assert_eq!(acc.cycle_count, 2);
}

#[test]
fn force_cycle_fifteen_graduates_account() {
    // Ascending 1+2+3+4+5 = 15 to graduate end-to-end.
    let (id, mut fl) = ten_account("UserGrad");
    fl.force_cycle(&id, 15).unwrap();
    assert!(fl.account(&id).is_none(), "should be graduated (absent)");
    assert!(fl.is_graduated(&id));
}

#[test]
fn force_cycle_more_than_needed_for_graduation_does_not_panic() {
    let (id, mut fl) = ten_account("OverGraduate");
    let pts = 15 + 10; // graduate + extra
    fl.force_cycle(&id, pts).unwrap();
    assert!(fl.account(&id).is_none());
    assert!(fl.is_graduated(&id));
}

#[test]
fn force_cycle_eleven_points_no_graduation() {
    // 11 pts alone: 1+2+3=6 -> Queen with 5 leftover. But the assert is
    // cycle_count==4, current_pts==1, which means the leftover-spreading
    // pushes the account further via the tier cascade. Port the exact assert.
    let (id, mut fl) = ten_account("MultiTier");
    fl.force_cycle(&id, 11).unwrap();
    let acc = fl.account(&id).unwrap();
    assert_eq!(acc.cycle_count, 4);
    assert_eq!(acc.current_pts, 1);
}

#[test]
fn force_cycle_nine_points_three_cycles_three_pts() {
    // 1+2=3 -> Queen with 6 leftover -> cascades to King.
    let (id, mut fl) = ten_account("ExactMulti");
    fl.force_cycle(&id, 9).unwrap();
    let acc = fl.account(&id).unwrap();
    assert_eq!(acc.cycle_count, 3);
    assert_eq!(acc.current_pts, 3);
}

#[test]
fn force_cycle_from_mid_tier_continues_progression() {
    let (id, mut fl) = ten_account("MidTier");
    // First: 5 pts -> Queen (2/3, 2 cycles)
    fl.force_cycle(&id, 5).unwrap();
    // Then 7 more: Queen(1)+King(4)+leftover 2 in Ace.
    // Final assert from rfn: 4 cycles, 2 pts.
    fl.force_cycle(&id, 7).unwrap();
    let acc = fl.account(&id).unwrap();
    assert_eq!(acc.cycle_count, 4);
    assert_eq!(acc.current_pts, 2);
}

#[test]
fn force_cycle_leftover_after_graduation_handled() {
    let (id, mut fl) = ten_account("Leftover");
    fl.force_cycle(&id, 15 + 3).unwrap();
    assert!(fl.account(&id).is_none(), "should be graduated");
    // no panic; leftovers absorbed by distribute_leftover
}

#[test]
fn force_cycle_graduated_then_redistribute_and_bogus_errors() {
    let mut fl = Flushline::new();
    let a1 = Account::generate_id();
    let a2 = Account::generate_id();
    let a3 = Account::generate_id();
    fl.insert_into(Account::new(a1, "A1"), CardlineType::Ten)
        .unwrap();
    fl.insert_into(Account::new(a2, "A2"), CardlineType::Ten)
        .unwrap();
    fl.insert_into(Account::new(a3, "A3"), CardlineType::Ten)
        .unwrap();

    fl.force_cycle(&a1, 15).unwrap();
    assert!(fl.account(&a1).is_none());
    assert!(fl.is_graduated(&a1));

    // Leftover 5 from a1 (graduated) should spill to a2/a3.
    fl.force_cycle(&a1, 5).unwrap();
    let a2_acc = fl.account(&a2).unwrap();
    let a3_acc = fl.account(&a3).unwrap();
    assert!(a2_acc.cycle_count > 0 || a3_acc.cycle_count > 0);

    // Bogus (non-graduated, unknown) account errors.
    let bogus = Account::generate_id();
    let result = fl.force_cycle(&bogus, 5);
    assert!(matches!(result, Err(FlushlineError::AccountNotFound(_))));
}

#[test]
fn test_tier_cascade_does_not_lose_leftovers() {
    let mut fl = Flushline::new();
    let a1 = Account::generate_id();
    let a2 = Account::generate_id();
    fl.insert_into(Account::new(a1, "A1"), CardlineType::Ten)
        .unwrap();
    fl.insert_into(Account::new(a2, "A2"), CardlineType::Jack)
        .unwrap();

    // Graduate a1 (15 pts: 1+2+3+4+5).
    fl.force_cycle(&a1, 15).unwrap();
    assert!(fl.is_graduated(&a1));

    // Force cycle with a1 with 2 points, default TierCascade strategy.
    // Jack has 1 account (A2). It needs 2 points to cycle.
    fl.force_cycle_with(&a1, 2, flushline::DistributionStrategy::TierCascade)
        .unwrap();

    let a2_acc = fl.account(&a2).unwrap();
    assert_eq!(a2_acc.cycle_count, 1);
    assert_eq!(a2_acc.current_pts, 0);
    assert_eq!(fl.cardline_len(CardlineType::Queen), 1);
    assert_eq!(fl.cardline_len(CardlineType::Jack), 0);
}
