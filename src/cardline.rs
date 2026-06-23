//! The 5-tier card ladder.

use serde::{Deserialize, Serialize};

/// The five tiers, in ascending order: Ten → Jack → Queen → King → Ace.
///
/// Deriving `Ord` makes ordering explicit and prevents the "which tier is
/// higher?" lookups that scattered the old codebase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CardlineType {
    Ten,
    Jack,
    Queen,
    King,
    Ace,
}

impl CardlineType {
    /// Points required to cycle *out of* this tier into the next.
    ///
    /// Thresholds ascend with the tier: Ten=1, Jack=2, Queen=3, King=4, Ace=5.
    #[inline]
    pub fn threshold_points(self) -> u32 {
        match self {
            CardlineType::Ten => 1,
            CardlineType::Jack => 2,
            CardlineType::Queen => 3,
            CardlineType::King => 4,
            CardlineType::Ace => 5,
        }
    }

    /// Next tier up the ladder, or `None` for Ace (terminal).
    #[inline]
    pub fn next_tier(self) -> Option<CardlineType> {
        match self {
            CardlineType::Ten => Some(CardlineType::Jack),
            CardlineType::Jack => Some(CardlineType::Queen),
            CardlineType::Queen => Some(CardlineType::King),
            CardlineType::King => Some(CardlineType::Ace),
            CardlineType::Ace => None,
        }
    }

    /// All tiers, lowest first.
    pub fn all_tiers() -> [CardlineType; 5] {
        [
            CardlineType::Ten,
            CardlineType::Jack,
            CardlineType::Queen,
            CardlineType::King,
            CardlineType::Ace,
        ]
    }
}

impl std::fmt::Display for CardlineType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            CardlineType::Ten => "Ten",
            CardlineType::Jack => "Jack",
            CardlineType::Queen => "Queen",
            CardlineType::King => "King",
            CardlineType::Ace => "Ace",
        };
        write!(f, "{s}")
    }
}

impl std::str::FromStr for CardlineType {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "Ten" | "ten" | "TEN" => Ok(CardlineType::Ten),
            "Jack" | "jack" | "JACK" => Ok(CardlineType::Jack),
            "Queen" | "queen" | "QUEEN" => Ok(CardlineType::Queen),
            "King" | "king" | "KING" => Ok(CardlineType::King),
            "Ace" | "ace" | "ACE" => Ok(CardlineType::Ace),
            _ => Err(format!("Unknown CardlineType: {s}")),
        }
    }
}
