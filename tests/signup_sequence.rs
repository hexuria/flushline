//! End-to-end signup sequence mirroring the rfn `demo.rs` binary.
//! Regression check: same owner sequence, same per-account observations.

use flushline::{Account, CardlineType, Flushline};

#[test]
fn seven_signups_complete_without_panic_and_track_graduations() {
    let mut fl = Flushline::new();
    let owners = ["Me", "Bob", "Marry", "Peter", "Jonas", "Elon", "Greg"];
    let mut ids = Vec::new();
    for owner in owners {
        let id = Account::generate_id();
        ids.push((id, owner));
        fl.add_account(Account::new(id, owner)).unwrap();
    }

    // Each add_account injects 5 pts into the system; with 7 accounts the
    // system should have cycled/graduated some. The demo's only hard assertion
    // is total_accounts() and that graduated accounts are reported as "not found".
    let total = fl.total_accounts();
    assert!(total <= 7, "total {total} cannot exceed signups");

    for (id, _owner) in &ids {
        // Either present in a cardline or graduated — never absent without grad.
        let present = fl.account(id).is_some();
        let graduated = fl.is_graduated(id);
        assert!(
            present || graduated,
            "account {id:?} vanished without graduating"
        );
    }
}

#[test]
fn force_cycle_leftover_uses_jack_and_queen_only_strategy() {
    // force_cycle drives the TARGET account up the ladder first; only points
    // it can't absorb are spread to OTHER accounts via the strategy. So to
    // exercise the leftover path we graduate the target, then force-cycle it
    // again — every point must spill.
    use flushline::DistributionStrategy;
    let mut fl = Flushline::new();
    let a = Account::generate_id();
    let b = Account::generate_id();
    fl.insert_into(Account::new(a, "A"), CardlineType::Ten)
        .unwrap();
    fl.insert_into(Account::new(b, "B"), CardlineType::Queen)
        .unwrap();

    // Graduate a (15 pts: 1+2+3+4+5). It leaves the cardlines entirely.
    fl.force_cycle(&a, 15).unwrap();
    assert!(fl.is_graduated(&a));

    // 2 more pts on the graduated a -> all leftover, JackAndQueenOnly round-
    // robins. Queen is the only eligible tier (Jack empty), so b gets both.
    fl.force_cycle_with(&a, 2, DistributionStrategy::JackAndQueenOnly)
        .unwrap();
    assert_eq!(fl.account(&b).unwrap().current_pts, 2);
}
