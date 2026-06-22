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
//! | Tier   | Points to cycle |
//! |--------|-----------------|
//! | Ten    | 1               |
//! | Jack   | 2               |
//! | Queen  | 3               |
//! | King   | 4               |
//! | Ace    | 5               |
//!
//! Total to graduate a fresh account from Ten: `1+2+3+4+5 = 15`.
//!
//! ## Events
//!
//! Graduation is surfaced via the **outbox pattern**: mutating operations that
//! can graduate an account return a `Vec<`[`flushevents::FlushlineGraduated`]`>`.
//! The caller decides what to do with them — there is no async runtime
//! coupling.

mod account;
mod cardline;
mod engine;
mod error;
mod strategy;

pub use account::{Account, AccountId};
pub use cardline::CardlineType;
pub use engine::{Flushline, FlushlineSummary};
pub use error::FlushlineError;
pub use strategy::DistributionStrategy;

pub use flushevents;
