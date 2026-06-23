#![cfg(feature = "db")]

use flushline::{
    Account, AccountId, CardlineType, Flushline, FlushlineRepository, PgFlushlineRepository,
};
use sqlx::{PgPool, Row};
use uuid::Uuid;

static DB_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

async fn setup_test_db() -> PgPool {
    let database_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgresql://localhost/rfn_dev".to_string());

    let pool = PgPool::connect(&database_url)
        .await
        .expect("Failed to connect to test database");

    // Recreate clean database state for the tests
    sqlx::query(
        "DROP TABLE IF EXISTS flushline_outbox, flushline_accounts, flushline_tiers CASCADE",
    )
    .execute(&pool)
    .await
    .expect("Failed to drop old tables");

    let migration_sql = include_str!("../migrations/20260623000000_create_flushline_tables.sql");
    for statement in migration_sql.split(';') {
        let trimmed = statement.trim();
        if !trimmed.is_empty() {
            sqlx::query(trimmed)
                .execute(&pool)
                .await
                .expect("Failed to run migration statement");
        }
    }

    pool
}

#[tokio::test]
async fn test_fresh_flushline_roundtrip() {
    let _lock = DB_LOCK.lock().await;
    let pool = setup_test_db().await;
    let repo = PgFlushlineRepository::new(pool);

    // Load empty flushline
    let mut flushline = repo.load().await.expect("Failed to load flushline");
    assert_eq!(flushline.total_accounts(), 0);

    // Add some accounts and cycle count
    let id_alice = Account::generate_id();
    let id_bob = Account::generate_id();

    flushline
        .insert_into(Account::new(id_alice, "Alice"), CardlineType::Ten)
        .unwrap();
    flushline
        .insert_into(Account::new(id_bob, "Bob"), CardlineType::Ten)
        .unwrap();

    // Save with no events
    repo.save(&flushline, &[])
        .await
        .expect("Failed to save flushline");

    // Load back and verify
    let loaded = repo.load().await.expect("Failed to load flushline");
    assert_eq!(loaded.total_accounts(), 2);

    // Check FIFO preservation
    let mut iter = loaded.cardline_accounts(CardlineType::Ten);
    assert_eq!(iter.next().unwrap().owner, "Alice");
    assert_eq!(iter.next().unwrap().owner, "Bob");
}

#[tokio::test]
async fn test_multiple_accounts_fifo_preservation() {
    let _lock = DB_LOCK.lock().await;
    let pool = setup_test_db().await;
    let repo = PgFlushlineRepository::new(pool);

    let mut flushline = Flushline::new();

    // Insert 5 accounts in a specific order into the Ten tier
    let mut ids = Vec::new();
    for i in 0..5 {
        let id = Account::generate_id();
        ids.push(id);
        flushline
            .insert_into(Account::new(id, format!("User{i}")), CardlineType::Ten)
            .unwrap();
    }

    // Save
    repo.save(&flushline, &[]).await.expect("Failed to save");

    // Load back and assert exact order is preserved
    let loaded = repo.load().await.expect("Failed to load");
    let loaded_ids: Vec<AccountId> = loaded
        .cardline_accounts(CardlineType::Ten)
        .map(|acc| acc.id)
        .collect();
    assert_eq!(ids, loaded_ids);
}

#[tokio::test]
async fn test_advancing_accounts_and_outbox() {
    let _lock = DB_LOCK.lock().await;
    let pool = setup_test_db().await;
    let repo = PgFlushlineRepository::new(pool.clone());

    let mut flushline = Flushline::new();
    let id = Account::generate_id();

    // Insert fresh account
    flushline
        .insert_into(Account::new(id, "Charlie"), CardlineType::Ten)
        .unwrap();
    repo.save(&flushline, &[]).await.expect("Failed to save");

    // Load back and force-cycle it to graduate
    let mut flushline = repo.load().await.expect("Failed to load");
    let events = flushline.force_cycle(&id, 15).unwrap(); // 15 points graduates Ten account
    assert!(flushline.is_graduated(&id));
    assert_eq!(events.len(), 1);

    // Save with the outbox events
    repo.save(&flushline, &events)
        .await
        .expect("Failed to save");

    // Check database state directly for graduation and the outbox event
    let graduated_row = sqlx::query("SELECT graduated, tier FROM flushline_accounts WHERE id = $1")
        .bind(id.into_inner())
        .fetch_one(&pool)
        .await
        .expect("Failed to query account");

    let graduated: bool = graduated_row.get("graduated");
    let tier: Option<String> = graduated_row.get("tier");

    assert!(graduated);
    assert!(tier.is_none());

    // Check outbox table
    let outbox_rows = sqlx::query("SELECT account_id FROM flushline_outbox")
        .fetch_all(&pool)
        .await
        .expect("Failed to query outbox");

    assert_eq!(outbox_rows.len(), 1);
    let outbox_account_id: Uuid = outbox_rows[0].get("account_id");
    assert_eq!(outbox_account_id, id.into_inner());

    // Load back and verify with the loaded aggregate
    let loaded = repo.load().await.expect("Failed to load");
    assert!(loaded.is_graduated(&id));
    assert_eq!(loaded.total_accounts(), 0); // Active accounts should be 0 since it is graduated
    assert_eq!(loaded.graduated_ids().len(), 1); // 1 graduated account
}
