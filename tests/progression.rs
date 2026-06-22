//! Tiers, thresholds, ordering — ported from rfn flushline domain tests.

use flushline::{Account, CardlineType, Flushline};

#[test]
fn tier_ordering_is_ten_jack_queen_king_ace() {
    use CardlineType::*;
    assert!(Ten < Jack);
    assert!(Jack < Queen);
    assert!(Queen < King);
    assert!(King < Ace);
}

#[test]
fn thresholds_ascending_one_through_five() {
    // Critical: thresholds ASCEND (Ten=1 ... Ace=5). Total to graduate = 15.
    assert_eq!(CardlineType::Ten.threshold_points(), 1);
    assert_eq!(CardlineType::Jack.threshold_points(), 2);
    assert_eq!(CardlineType::Queen.threshold_points(), 3);
    assert_eq!(CardlineType::King.threshold_points(), 4);
    assert_eq!(CardlineType::Ace.threshold_points(), 5);
}

#[test]
fn next_tier_walks_the_ladder_and_ace_is_terminal() {
    use CardlineType::*;
    assert_eq!(Ten.next_tier(), Some(Jack));
    assert_eq!(Jack.next_tier(), Some(Queen));
    assert_eq!(Queen.next_tier(), Some(King));
    assert_eq!(King.next_tier(), Some(Ace));
    assert_eq!(Ace.next_tier(), None);
}

#[test]
fn all_tiers_returns_five_in_order() {
    let tiers = CardlineType::all_tiers();
    assert_eq!(tiers.len(), 5);
    assert_eq!(tiers[0], CardlineType::Ten);
    assert_eq!(tiers[4], CardlineType::Ace);
}

#[test]
fn insert_does_not_distribute_or_cycle() {
    let mut fl = Flushline::new();
    let id = Account::generate_id();
    fl.insert_into(Account::new(id, "InsertUser"), CardlineType::Ten)
        .unwrap();

    // Still in Ten, zero pts, zero cycles, not promoted.
    assert_eq!(fl.cardline_len(CardlineType::Ten), 1);
    assert_eq!(fl.cardline_len(CardlineType::Jack), 0);
    let acc = fl.account(&id).unwrap();
    assert_eq!(acc.cycle_count, 0);
    assert_eq!(acc.current_pts, 0);
}

#[test]
fn fresh_flushline_is_empty_everywhere() {
    let fl = Flushline::new();
    for tier in CardlineType::all_tiers() {
        assert_eq!(fl.cardline_len(tier), 0);
    }
    assert_eq!(fl.total_accounts(), 0);
    assert_eq!(fl.graduated_ids().len(), 0);
}
