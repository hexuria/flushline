//! Account entity and its [`AccountId`] identifier.

use serde::{Deserialize, Serialize};
use std::fmt;
use uuid::Uuid;

/// Unique identifier for an account. Wraps a v7 (time-sortable) UUID.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct AccountId(Uuid);

impl AccountId {
    /// Generate a fresh time-sortable id.
    pub fn generate() -> Self {
        Self(Uuid::now_v7())
    }

    /// Generate a fresh time-sortable id (backwards compatible alias).
    pub fn generate_id() -> Self {
        Self::generate()
    }

    /// Access the underlying UUID as a reference.
    #[inline]
    pub fn as_uuid(&self) -> &Uuid {
        &self.0
    }

    /// Unwrap into the underlying UUID.
    #[inline]
    pub fn into_inner(self) -> Uuid {
        self.0
    }
}

impl Default for AccountId {
    fn default() -> Self {
        Self::generate_id()
    }
}

impl From<Uuid> for AccountId {
    fn from(uuid: Uuid) -> Self {
        Self(uuid)
    }
}

impl From<AccountId> for Uuid {
    fn from(id: AccountId) -> Self {
        id.0
    }
}

impl fmt::Display for AccountId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::str::FromStr for AccountId {
    type Err = uuid::Error;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Uuid::parse_str(s).map(Self)
    }
}

impl TryFrom<&str> for AccountId {
    type Error = uuid::Error;
    fn try_from(s: &str) -> Result<Self, Self::Error> {
        s.parse()
    }
}

/// A participant in the flushline system.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    pub id: AccountId,
    pub owner: String,
    /// Points accumulated toward the *current* tier's threshold.
    pub current_pts: u32,
    /// Total number of tier promotions this account has performed.
    pub cycle_count: u32,
    /// `true` once the account has passed Ace.
    pub graduated: bool,
}

impl Account {
    /// Create a new account with zero points, zero cycles, not graduated.
    pub fn new(id: AccountId, owner: impl Into<String>) -> Self {
        Self {
            id,
            owner: owner.into(),
            current_pts: 0,
            cycle_count: 0,
            graduated: false,
        }
    }

    /// Convenience: generate a fresh id.
    pub fn generate() -> AccountId {
        AccountId::generate()
    }

    /// Convenience: generate a fresh id (backwards compatible alias).
    pub fn generate_id() -> AccountId {
        AccountId::generate()
    }
}
