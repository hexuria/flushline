# flushline

5-tier card progression engine for the **Royal Flush Network (RFN)**.

Accounts enter at the lowest tier (**Ten**) and earn points through a
distribution system. When an account accumulates enough points to fill its
tier's quota, it *cycles* up to the next tier. An account that cycles past
**Ace** *graduates*.

## Tiers & thresholds

| Tier   | Points to cycle out |
|--------|---------------------|
| Ten    | 1                   |
| Jack   | 2                   |
| Queen  | 3                   |
| King   | 4                   |
| Ace    | 5                   |

Total points to graduate a fresh account from Ten: `1+2+3+4+5 = 15`.

## Core operations

- **`add_account`** — the signup entry point. Inserts the account at Ten and
  force-cycles it with 5 points (driving it up to Queen, 2 pts, 2 cycles).
- **`distribute_points`** — system-wide distribution. Always feeds the lowest
  non-empty tier's front account, cascading it up before spilling to the next.
- **`force_cycle`** — drive a single account up the ladder as far as `pts`
  allow, then spread leftover points to *other* accounts using a
  [`DistributionStrategy`].
- **`reset_to_king`** — recreate a graduated account at King (used by the
  pot-bonus weekly distribution).

## Events (outbox pattern)

Graduation is surfaced via the **outbox pattern** — mutating operations that
can graduate an account return a `Vec<`[`flushevents::FlushlineGraduated`]`>`:

```rust
use flushline::{Account, Flushline};

let mut fl = Flushline::new();
let id = Account::generate_id();
fl.insert_into(Account::new(id, "alice"), flushline::CardlineType::Ten)?;

let events = fl.force_cycle(&id, 15)?;   // graduates
assert_eq!(events, vec![flushevents::FlushlineGraduated { account_id: id.into() }]);
```

There is **no async runtime dependency** — the caller decides what to do with
the returned events (push to a channel, persist, log, ignore).

## Distribution strategies

For leftover points after a `force_cycle`:

| Strategy            | Behavior                                              |
|---------------------|-------------------------------------------------------|
| `TierCascade`       | Fill tiers bottom-up (Ten first). **Default.**        |
| `AllCardlines`      | Round-robin across all non-empty tiers.               |
| `JackAndQueenOnly`  | Round-robin across Jack and Queen only.               |

## Usage

```toml
[dependencies]
flushline = "0.1"
```

## Testing & verification

```bash
cargo fmt --all --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
cargo run --example demo
```

## Related crates

- [`flushevents`](../flushevents) — shared event payloads.
- [`flushmatrix`](../flushmatrix) — 2×3 forced-matrix referral tree.
- [`royalflush`](../royalflush) — weekly 75-25 pot bonus distribution.
