//! Leftover-point distribution strategies used by [`crate::Flushline::force_cycle`].
//!
//! When a single account is force-cycled but cannot absorb all the points
//! itself (either it graduates with leftover, or it reaches its current tier's
//! threshold and stops), the remainder is spread across other accounts. The
//! strategy chooses *which* tiers receive those leftover points.

use crate::CardlineType;
use serde::{Deserialize, Serialize};

/// How leftover points are spread across tiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum DistributionStrategy {
    /// Round-robin across *all* active (non-empty) tiers.
    AllCardlines,
    /// Round-robin across Jack and Queen only (if non-empty).
    JackAndQueenOnly,
    /// Fill tiers bottom-up: as many Ten accounts as possible, then Jack, etc.
    /// This is the default, matching rfn's `TierCascade`.
    #[default]
    TierCascade,
}

impl DistributionStrategy {
    /// Build the ordered list of tiers that the leftover loop should hand a
    /// single point to. Length is capped at `pts`; entries are repeated for
    /// round-robin strategies.
    pub(crate) fn sequence(
        self,
        active_cardlines: &[CardlineType],
        jack_len: usize,
        queen_len: usize,
        tier_lens: &[usize; 5],
        pts: u32,
    ) -> Vec<CardlineType> {
        match self {
            DistributionStrategy::AllCardlines => {
                if active_cardlines.is_empty() {
                    Vec::new()
                } else {
                    (0..pts)
                        .map(|i| active_cardlines[(i as usize) % active_cardlines.len()])
                        .collect()
                }
            }
            DistributionStrategy::JackAndQueenOnly => {
                let mut eligible = Vec::new();
                if jack_len > 0 {
                    eligible.push(CardlineType::Jack);
                }
                if queen_len > 0 {
                    eligible.push(CardlineType::Queen);
                }
                if eligible.is_empty() {
                    return Vec::new();
                }
                (0..pts)
                    .map(|i| eligible[(i as usize) % eligible.len()])
                    .collect()
            }
            DistributionStrategy::TierCascade => {
                let tiers = CardlineType::all_tiers();
                let mut out = Vec::with_capacity(pts as usize);
                let mut left = pts;
                for (i, &tier) in tiers.iter().enumerate() {
                    if left == 0 {
                        break;
                    }
                    let count = tier_lens[i];
                    if count == 0 {
                        continue;
                    }
                    let give = left.min(count as u32);
                    for _ in 0..give {
                        out.push(tier);
                    }
                    left -= give;
                }
                out
            }
        }
    }
}
