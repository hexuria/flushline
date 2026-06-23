//! Errors raised by the flushline domain.

use crate::AccountId;
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FlushlineError {
    #[error("account {0} already exists in that cardline")]
    AccountAlreadyExists(AccountId),
    #[error("account {0} not found")]
    AccountNotFound(AccountId),
    #[error("database error: {0}")]
    DatabaseError(String),
}
