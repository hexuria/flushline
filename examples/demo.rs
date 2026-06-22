//! # Flushline Demo
//!
//! Mirrors rfn's `flushline/src/bin/demo.rs`: adds seven accounts via
//! `add_account` (each injecting 5 points into the system), then reports
//! per-account state and exercises serialization.
//!
//! Run with: `cargo run --example demo`

use flushline::{Account, Flushline};

fn main() {
    println!("=== Flushline Demo ===\n");

    let mut fl = Flushline::new();
    let owners = ["Me", "Bob", "Marry", "Peter", "Jonas", "Elon", "Greg"];
    let mut ids = Vec::new();

    for (i, owner) in owners.iter().enumerate() {
        let id = Account::generate_id();
        ids.push((id, *owner));
        let events = fl.add_account(Account::new(id, owner.to_string())).unwrap();
        println!(
            "{}. Added {:<6} -> {} graduation event(s)",
            i + 1,
            owner,
            events.len()
        );
    }

    println!("\n=== Final Summary ===");
    println!("Total accounts in system: {}", fl.total_accounts());
    println!("Graduated accounts:       {}", fl.graduated_ids().len());

    println!("\n=== Per-account state ===");
    for (id, name) in &ids {
        match fl.account(id) {
            Some(acc) => {
                println!(
                    "{name:<6} present  -> {pts} pts, {cyc} cycles",
                    pts = acc.current_pts,
                    cyc = acc.cycle_count
                );
            }
            None => {
                println!("{name:<6} absent   -> graduated");
            }
        }
    }

    println!("\n=== Serialization ===");
    let json = serde_json::to_string(&fl).expect("serialize");
    println!("Serialized state: {len} bytes", len = json.len());
    let restored: Flushline = serde_json::from_str(&json).expect("deserialize");
    println!(
        "Restored total accounts: {} (matches: {})",
        restored.total_accounts(),
        restored.total_accounts() == fl.total_accounts()
    );

    println!("\n=== Tier summary ===");
    let s = fl.summary();
    println!(
        "cycles  Ten={t} Jack={j} Queen={q} King={k} Ace={a}",
        t = s.ten_cycles,
        j = s.jack_cycles,
        q = s.queen_cycles,
        k = s.king_cycles,
        a = s.ace_cycles
    );
    println!("graduated total: {}", s.graduated_accounts);
}
