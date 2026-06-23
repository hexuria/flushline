//! Repository for persisting and loading Flushline aggregates to/from PostgreSQL.

use crate::{Account, AccountId, CardlineType, Flushline, FlushlineError, FlushlineGraduated};
use async_trait::async_trait;
use sqlx::{PgPool, Row};

/// Repository interface for Flushline aggregate persistence.
#[async_trait]
pub trait FlushlineRepository: Send + Sync {
    /// Load the complete Flushline state from the database.
    async fn load(&self) -> Result<Flushline, FlushlineError>;

    /// Persist Flushline changes and emit events transactionally.
    async fn save(
        &self,
        flushline: &Flushline,
        events: &[FlushlineGraduated],
    ) -> Result<(), FlushlineError>;
}

/// Postgres-backed implementation of [`FlushlineRepository`].
#[derive(Debug, Clone)]
pub struct PgFlushlineRepository {
    pool: PgPool,
}

impl PgFlushlineRepository {
    /// Create a new PostgreSQL repository instance.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Load the complete Flushline state from the database using an existing connection/transaction.
    pub async fn load_tx(
        &self,
        conn: &mut sqlx::PgConnection,
    ) -> Result<Flushline, FlushlineError> {
        // 1. Fetch tiers
        let tier_rows = sqlx::query("SELECT tier, cycle_count FROM flushline_tiers")
            .fetch_all(&mut *conn)
            .await
            .map_err(|e| FlushlineError::DatabaseError(e.to_string()))?;

        // 2. Fetch active accounts ordered to preserve strict FIFO queue ordering (Option 1 Index-Only Scan)
        let account_rows = sqlx::query(
            "SELECT id, owner, tier, current_pts, cycle_count, graduated, entered_tier_at \
             FROM flushline_accounts \
             WHERE graduated = FALSE \
             ORDER BY tier, entered_tier_at ASC, id ASC",
        )
        .fetch_all(&mut *conn)
        .await
        .map_err(|e| FlushlineError::DatabaseError(e.to_string()))?;

        // 3. Fetch graduated account IDs
        let graduated_rows =
            sqlx::query("SELECT id FROM flushline_accounts WHERE graduated = TRUE")
                .fetch_all(&mut *conn)
                .await
                .map_err(|e| FlushlineError::DatabaseError(e.to_string()))?;

        // 4. Reconstruct Flushline
        let mut flushline = Flushline::new();

        // Populate cycle counts for each cardline
        for row in tier_rows {
            let tier_str: String = row.get("tier");
            let cycle_count: i32 = row.get("cycle_count");
            let tier: CardlineType = tier_str.parse().map_err(FlushlineError::DatabaseError)?;
            if let Some(cardline) = flushline.cardlines.get_mut(&tier) {
                cardline.cycle_count = cycle_count as u32;
            }
        }

        // Populate cardline queues preserving loaded FIFO order
        for row in account_rows {
            let id: uuid::Uuid = row.get("id");
            let owner: String = row.get("owner");
            let tier_str: Option<String> = row.get("tier");
            let current_pts: i32 = row.get("current_pts");
            let cycle_count: i32 = row.get("cycle_count");
            let graduated: bool = row.get("graduated");

            let tier_str = tier_str.ok_or_else(|| {
                FlushlineError::DatabaseError("Active account lack of tier cardline".to_string())
            })?;
            let tier: CardlineType = tier_str.parse().map_err(FlushlineError::DatabaseError)?;

            let account_id = AccountId::from(id);
            let account = Account {
                id: account_id,
                owner,
                current_pts: current_pts as u32,
                cycle_count: cycle_count as u32,
                graduated,
            };

            if let Some(cardline) = flushline.cardlines.get_mut(&tier) {
                cardline.queue.insert(account_id, account);
            }
        }

        // Populate graduated accounts set
        for row in graduated_rows {
            let id: uuid::Uuid = row.get("id");
            flushline.graduated_accounts.insert(AccountId::from(id));
        }

        Ok(flushline)
    }

    /// Save Flushline changes and emit events using an existing connection/transaction.
    pub async fn save_tx(
        &self,
        conn: &mut sqlx::PgConnection,
        flushline: &Flushline,
        events: &[FlushlineGraduated],
    ) -> Result<(), FlushlineError> {
        // 1. Update cycle counts for tiers
        for (&tier, cardline) in &flushline.cardlines {
            sqlx::query(
                "INSERT INTO flushline_tiers (tier, cycle_count) \
                 VALUES ($1, $2) \
                 ON CONFLICT (tier) DO UPDATE SET cycle_count = EXCLUDED.cycle_count",
            )
            .bind(tier.to_string())
            .bind(cardline.cycle_count as i32)
            .execute(&mut *conn)
            .await
            .map_err(|e| FlushlineError::DatabaseError(e.to_string()))?;
        }

        // 2. Upsert active accounts, tracking queue order via index-based high-precision timestamps
        let now_us = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_micros() as i64;

        let mut idx = 0;
        for (&tier, cardline) in &flushline.cardlines {
            for account in cardline.queue.values() {
                // Ensure unique timestamp per account even if processed in the same microsecond
                let entered_at = now_us + idx;
                idx += 1;

                sqlx::query(
                    "INSERT INTO flushline_accounts (id, owner, tier, current_pts, cycle_count, graduated, entered_tier_at) \
                     VALUES ($1, $2, $3, $4, $5, $6, $7) \
                     ON CONFLICT (id) DO UPDATE SET \
                         owner = EXCLUDED.owner, \
                         tier = EXCLUDED.tier, \
                         current_pts = EXCLUDED.current_pts, \
                         cycle_count = EXCLUDED.cycle_count, \
                         graduated = EXCLUDED.graduated, \
                         entered_tier_at = CASE \
                             WHEN flushline_accounts.tier IS DISTINCT FROM EXCLUDED.tier THEN EXCLUDED.entered_tier_at \
                             ELSE flushline_accounts.entered_tier_at \
                         END"
                )
                .bind(account.id.into_inner())
                .bind(&account.owner)
                .bind(tier.to_string())
                .bind(account.current_pts as i32)
                .bind(account.cycle_count as i32)
                .bind(account.graduated)
                .bind(entered_at)
                .execute(&mut *conn)
                .await
                .map_err(|e| FlushlineError::DatabaseError(e.to_string()))?;
            }
        }

        // 3. Upsert graduated accounts
        for &account_id in &flushline.graduated_accounts {
            sqlx::query(
                "INSERT INTO flushline_accounts (id, owner, tier, current_pts, cycle_count, graduated, entered_tier_at) \
                 VALUES ($1, $2, NULL, 0, 0, TRUE, $3) \
                 ON CONFLICT (id) DO UPDATE SET \
                     graduated = TRUE, \
                     tier = NULL"
            )
            .bind(account_id.into_inner())
            .bind("Graduated")
            .bind(now_us)
            .execute(&mut *conn)
            .await
            .map_err(|e| FlushlineError::DatabaseError(e.to_string()))?;
        }

        // 4. Append outbox events
        for event in events {
            sqlx::query("INSERT INTO flushline_outbox (account_id) VALUES ($1)")
                .bind(event.account_id)
                .execute(&mut *conn)
                .await
                .map_err(|e| FlushlineError::DatabaseError(e.to_string()))?;
        }

        Ok(())
    }
}

#[async_trait]
impl FlushlineRepository for PgFlushlineRepository {
    async fn load(&self) -> Result<Flushline, FlushlineError> {
        let mut conn = self
            .pool
            .acquire()
            .await
            .map_err(|e| FlushlineError::DatabaseError(e.to_string()))?;
        self.load_tx(&mut conn).await
    }

    async fn save(
        &self,
        flushline: &Flushline,
        events: &[FlushlineGraduated],
    ) -> Result<(), FlushlineError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| FlushlineError::DatabaseError(e.to_string()))?;

        self.save_tx(&mut tx, flushline, events).await?;

        tx.commit()
            .await
            .map_err(|e| FlushlineError::DatabaseError(e.to_string()))?;

        Ok(())
    }
}
