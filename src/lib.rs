//! # flushline
//!
//! 5-tier card progression engine for the Royal Flush Network.
//!
//! Accounts enter at the lowest tier (**Ten**) and earn points through a
//! distribution system. When an account accumulates enough points to fill its
//! tier's quota, it *cycles* up to the next tier. An account that cycles past
//! **Ace** *graduates*.
//!
//! ## Tiers & thresholds
//!
//! | Tier   | Points to cycle out |
//! |--------|---------------------|
//! | Ten    | 1                   |
//! | Jack   | 2                   |
//! | Queen  | 3                   |
//! | King   | 4                   |
//! | Ace    | 5                   |
//!
//! Thresholds **ascend** with the tier. Total points to graduate a fresh
//! account from Ten: `1 + 2 + 3 + 4 + 5 = 15`.
//!
//! ## Core operations
//!
//! - [`Flushline::add_account`] — the signup entry point. Inserts at Ten, then
//!   force-cycles the account with 5 points. With ascending thresholds that
//!   drives it to **Queen** with 2 pts and 2 cycles (1 pt → Ten, 2 pts → Jack,
//!   2 pts leftover in Queen which needs 3).
//! - [`Flushline::distribute_points`] — system-wide distribution. Always feeds
//!   the lowest non-empty tier's front account, cascading it up before
//!   spilling to the next account.
//! - [`Flushline::force_cycle`] — drive a single account up the ladder as far
//!   as `pts` allow, then spread leftover points to *other* accounts using a
//!   [`DistributionStrategy`].
//! - [`Flushline::reset_to_king`] — recreate a graduated account at King
//!   (used during the weekly pot-bonus distribution).
//!
//! ## Events (outbox pattern)
//!
//! Graduation is surfaced via the **outbox pattern**: mutating operations that
//! can graduate an account return a `Vec<`[`events::FlushlineGraduated`]`>`.
//! The caller decides what to do with them — there is **no async runtime
//! coupling**.
//!
//! # Quick start
//!
//! ```
//! use flushline::{Account, CardlineType, Flushline};
//!
//! let mut fl = Flushline::new();
//! let alice = Account::generate_id();
//!
//! // A new signup injects 5 points and drives the account up the ladder.
//! let events = fl.add_account(Account::new(alice, "alice")).unwrap();
//! assert!(events.is_empty()); // 5 pts only reaches Queen, no graduation
//!
//! // Drive alice the rest of the way: 3 + 4 + 5 = 12 more points graduate her.
//! let needed = CardlineType::Queen.threshold_points()
//!     - fl.account(&alice).unwrap().current_pts; // finish Queen
//! let _ = fl.force_cycle(&alice, needed
//!     + CardlineType::King.threshold_points()
//!     + CardlineType::Ace.threshold_points()).unwrap();
//! assert!(fl.is_graduated(&alice));
//! ```

mod account;
mod cardline;
mod engine;
mod error;
pub mod events;
#[cfg(feature = "db")]
mod repository;
mod strategy;

pub use account::{Account, AccountId};
pub use cardline::CardlineType;
pub use engine::{Flushline, FlushlineSummary};
pub use error::FlushlineError;
pub use events::FlushlineGraduated;
#[cfg(feature = "db")]
pub use repository::{FlushlineRepository, PgFlushlineRepository};
pub use strategy::DistributionStrategy;
