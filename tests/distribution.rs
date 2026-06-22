//! System-wide distribution via distribute_points — ported from rfn flushline tests.
//!
//! `distribute_points` always feeds the lowest non-empty tier's front account,
//! cascading a single account up through tiers before spilling to the next.

use flushline::{Account, CardlineType, Flushline};

#[test]
fn distribute_five_points_to_single_ten_account_lands_in_queen() {
    // Ascending thresholds: 1pt cycles Ten->Jack, 2pts cycle Jack->Queen,
    // remaining 2 pts sit in Queen (needs 3). Result: Queen, 2pts, 2 cycles.
    let mut fl = Flushline::new();
    let alice = Account::generate_id();
    fl.insert_into(Account::new(alice, "Alice"), CardlineType::Ten)
        .unwrap();
    fl.distribute_points(5).unwrap();

    assert_eq!(fl.cardline_len(CardlineType::Ten), 0);
    assert_eq!(fl.cardline_len(CardlineType::Jack), 0);
    assert_eq!(fl.cardline_len(CardlineType::Queen), 1);

    let acc = fl.account(&alice).unwrap();
    assert_eq!(acc.cycle_count, 2);
    assert_eq!(acc.current_pts, 2);
}

#[test]
fn distribute_points_across_three_accounts_keeps_total_leq_three() {
    let mut fl = Flushline::new();
    fl.insert_into(
        Account::new(Account::generate_id(), "Alice"),
        CardlineType::Ten,
    )
    .unwrap();
    fl.insert_into(
        Account::new(Account::generate_id(), "Bob"),
        CardlineType::Ten,
    )
    .unwrap();
    fl.insert_into(
        Account::new(Account::generate_id(), "Charlie"),
        CardlineType::Ten,
    )
    .unwrap();
    fl.distribute_points(5).unwrap();
    fl.distribute_points(5).unwrap();
    fl.distribute_points(5).unwrap();

    assert!(fl.total_accounts() <= 3); // some may have graduated
}

#[test]
fn distribute_points_preserves_three_invariants_under_load() {
    let mut fl = Flushline::new();
    for i in 0..10 {
        fl.insert_into(
            Account::new(Account::generate_id(), format!("User{i}")),
            CardlineType::Ten,
        )
        .unwrap();
    }
    let total_points: u32 = 100;
    fl.distribute_points(total_points).unwrap();

    // Invariant 1: no account exceeds its tier threshold
    for tier in CardlineType::all_tiers() {
        for acc in fl.cardline_accounts(tier) {
            assert!(
                acc.current_pts <= tier.threshold_points(),
                "Account {:?} in {:?} has {} pts > threshold {}",
                acc.id,
                tier,
                acc.current_pts,
                tier.threshold_points()
            );
        }
    }
    // Invariant 2: graduated accounts are absent from all cardlines
    for id in fl.graduated_ids() {
        for tier in CardlineType::all_tiers() {
            assert!(
                !fl.cardline_accounts(tier).any(|a| a.id == id),
                "Graduated account {id:?} still in a cardline"
            );
        }
    }
    // Invariant 3: sum of all pts <= total distributed
    let sum: u32 = CardlineType::all_tiers()
        .into_iter()
        .flat_map(|t| fl.cardline_accounts(t))
        .map(|a| a.current_pts)
        .sum();
    assert!(sum <= total_points, "sum {sum} > total {total_points}");
}
