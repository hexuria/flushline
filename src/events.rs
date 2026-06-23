use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Emitted by `flushline` when an account accumulates enough points to pass the
/// Ace tier and graduate.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FlushlineGraduated {
    /// The account that graduated.
    pub account_id: Uuid,
}
