use super::{
    BlobSessionStatus, CleanupSummary, RelayCounters, RelayStore, RelayStoreError,
    RelayStoreResult, StoredBlobChunk, StoredBlobChunkDeclaration, StoredBlobSession,
    StoredMailboxMessage, StoredRelayIdentity,
};
use async_trait::async_trait;
use hognet_types::{BlobId, BlobSessionId, FileTransferId, MessageId, Timestamp, UserId};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::{Row, SqlitePool};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug)]
pub struct SqliteRelayStore {
    pool: SqlitePool,
}

impl SqliteRelayStore {
    pub async fn connect(database_path: impl AsRef<Path>) -> RelayStoreResult<Self> {
        let database_path = database_path.as_ref();
        if let Some(parent) = database_path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            std::fs::create_dir_all(parent).map_err(backend_error)?;
        }

        let options = SqliteConnectOptions::new()
            .filename(database_path)
            .create_if_missing(true)
            .pragma("foreign_keys", "ON");
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await
            .map_err(backend_error)?;

        run_migrations(&pool).await?;

        Ok(Self { pool })
    }

    pub async fn connect_in_memory() -> RelayStoreResult<Self> {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(
                SqliteConnectOptions::new()
                    .filename(":memory:")
                    .pragma("foreign_keys", "ON"),
            )
            .await
            .map_err(backend_error)?;

        run_migrations(&pool).await?;

        Ok(Self { pool })
    }

    async fn increment_counter(&self, column: &str, count: u64) -> RelayStoreResult<()> {
        let count = i64::try_from(count).map_err(backend_error)?;
        let sql = format!("UPDATE relay_counters SET {column} = {column} + ? WHERE id = 1");
        sqlx::query(&sql)
            .bind(count)
            .execute(&self.pool)
            .await
            .map_err(backend_error)?;
        Ok(())
    }
}

#[async_trait]
impl RelayStore for SqliteRelayStore {
    async fn load_relay_identity(&self) -> RelayStoreResult<Option<StoredRelayIdentity>> {
        let row = sqlx::query(
            "SELECT secret_key, public_key, created_at_millis FROM relay_identity WHERE id = 1",
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(backend_error)?;

        row.map(|row| {
            Ok(StoredRelayIdentity {
                secret_key: row.try_get("secret_key").map_err(backend_error)?,
                public_key: row.try_get("public_key").map_err(backend_error)?,
                created_at: Timestamp(row.try_get("created_at_millis").map_err(backend_error)?),
            })
        })
        .transpose()
    }

    async fn save_relay_identity(&self, identity: StoredRelayIdentity) -> RelayStoreResult<()> {
        sqlx::query(
            r#"
            INSERT INTO relay_identity (id, secret_key, public_key, created_at_millis)
            VALUES (1, ?, ?, ?)
            ON CONFLICT(id) DO UPDATE SET
                secret_key = excluded.secret_key,
                public_key = excluded.public_key,
                created_at_millis = excluded.created_at_millis
            "#,
        )
        .bind(identity.secret_key)
        .bind(identity.public_key)
        .bind(identity.created_at.0)
        .execute(&self.pool)
        .await
        .map_err(backend_error)?;
        Ok(())
    }

    async fn load_setting(&self, key: &str) -> RelayStoreResult<Option<String>> {
        sqlx::query("SELECT value FROM relay_settings WHERE key = ?")
            .bind(key)
            .fetch_optional(&self.pool)
            .await
            .map_err(backend_error)?
            .map(|row| row.try_get("value").map_err(backend_error))
            .transpose()
    }

    async fn save_setting(&self, key: &str, value: &str) -> RelayStoreResult<()> {
        sqlx::query(
            r#"
            INSERT INTO relay_settings (key, value)
            VALUES (?, ?)
            ON CONFLICT(key) DO UPDATE SET value = excluded.value
            "#,
        )
        .bind(key)
        .bind(value)
        .execute(&self.pool)
        .await
        .map_err(backend_error)?;
        Ok(())
    }

    async fn enqueue_message(&self, message: StoredMailboxMessage) -> RelayStoreResult<()> {
        let message_json = serde_json::to_string(&message.message).map_err(serialization_error)?;

        sqlx::query(
            r#"
            INSERT INTO mailbox_messages (
                message_id,
                sender,
                recipient,
                message_json,
                created_at_millis,
                received_at_millis,
                expires_at_millis
            )
            VALUES (?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(&message.message.payload.message_id.0)
        .bind(&message.message.payload.sender.0)
        .bind(&message.message.payload.recipient.0)
        .bind(message_json)
        .bind(message.message.payload.created_at.0)
        .bind(message.received_at.0)
        .bind(message.expires_at.0)
        .execute(&self.pool)
        .await
        .map_err(backend_error)?;
        Ok(())
    }

    async fn try_enqueue_message_below_limit(
        &self,
        message: StoredMailboxMessage,
        now: Timestamp,
        max_recipient_messages: u64,
    ) -> RelayStoreResult<bool> {
        let max_recipient_messages =
            i64::try_from(max_recipient_messages).map_err(backend_error)?;
        let message_json = serde_json::to_string(&message.message).map_err(serialization_error)?;
        let mut transaction = self.pool.begin().await.map_err(backend_error)?;

        let count: i64 = sqlx::query_scalar(
            r#"
            SELECT COUNT(*)
            FROM mailbox_messages
            WHERE recipient = ? AND expires_at_millis > ?
            "#,
        )
        .bind(&message.message.payload.recipient.0)
        .bind(now.0)
        .fetch_one(&mut *transaction)
        .await
        .map_err(backend_error)?;

        if count >= max_recipient_messages {
            transaction.commit().await.map_err(backend_error)?;
            return Ok(false);
        }

        sqlx::query(
            r#"
            INSERT INTO mailbox_messages (
                message_id,
                sender,
                recipient,
                message_json,
                created_at_millis,
                received_at_millis,
                expires_at_millis
            )
            VALUES (?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(&message.message.payload.message_id.0)
        .bind(&message.message.payload.sender.0)
        .bind(&message.message.payload.recipient.0)
        .bind(message_json)
        .bind(message.message.payload.created_at.0)
        .bind(message.received_at.0)
        .bind(message.expires_at.0)
        .execute(&mut *transaction)
        .await
        .map_err(backend_error)?;

        transaction.commit().await.map_err(backend_error)?;

        Ok(true)
    }

    async fn list_messages(
        &self,
        recipient: &UserId,
        now: Timestamp,
        limit: u32,
    ) -> RelayStoreResult<Vec<StoredMailboxMessage>> {
        let rows = sqlx::query(
            r#"
            SELECT message_json, received_at_millis, expires_at_millis
            FROM mailbox_messages
            WHERE recipient = ? AND expires_at_millis > ?
            ORDER BY received_at_millis, message_id
            LIMIT ?
            "#,
        )
        .bind(&recipient.0)
        .bind(now.0)
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await
        .map_err(backend_error)?;

        rows.into_iter()
            .map(|row| {
                let message_json: String = row.try_get("message_json").map_err(backend_error)?;
                let message = serde_json::from_str(&message_json).map_err(serialization_error)?;

                Ok(StoredMailboxMessage {
                    message,
                    received_at: Timestamp(
                        row.try_get("received_at_millis").map_err(backend_error)?,
                    ),
                    expires_at: Timestamp(row.try_get("expires_at_millis").map_err(backend_error)?),
                })
            })
            .collect()
    }

    async fn count_recipient_messages(
        &self,
        recipient: &UserId,
        now: Timestamp,
    ) -> RelayStoreResult<u64> {
        let count: i64 = sqlx::query_scalar(
            r#"
            SELECT COUNT(*)
            FROM mailbox_messages
            WHERE recipient = ? AND expires_at_millis > ?
            "#,
        )
        .bind(&recipient.0)
        .bind(now.0)
        .fetch_one(&self.pool)
        .await
        .map_err(backend_error)?;

        u64::try_from(count).map_err(backend_error)
    }

    async fn acknowledge_messages(
        &self,
        recipient: &UserId,
        message_ids: &[MessageId],
    ) -> RelayStoreResult<u64> {
        if message_ids.is_empty() {
            return Ok(0);
        }

        let mut transaction = self.pool.begin().await.map_err(backend_error)?;
        let mut deleted = 0;

        for message_id in message_ids {
            let result =
                sqlx::query("DELETE FROM mailbox_messages WHERE recipient = ? AND message_id = ?")
                    .bind(&recipient.0)
                    .bind(&message_id.0)
                    .execute(&mut *transaction)
                    .await
                    .map_err(backend_error)?;
            deleted += result.rows_affected();
        }

        transaction.commit().await.map_err(backend_error)?;

        Ok(deleted)
    }

    async fn reserve_nonce(
        &self,
        user_id: &UserId,
        nonce: &str,
        expires_at: Timestamp,
    ) -> RelayStoreResult<bool> {
        let mut transaction = self.pool.begin().await.map_err(backend_error)?;

        sqlx::query(
            r#"
            DELETE FROM auth_nonces
            WHERE user_id = ? AND nonce = ? AND expires_at_millis <= ?
            "#,
        )
        .bind(&user_id.0)
        .bind(nonce)
        .bind(current_time_millis()?)
        .execute(&mut *transaction)
        .await
        .map_err(backend_error)?;

        let result = sqlx::query(
            r#"
            INSERT OR IGNORE INTO auth_nonces (user_id, nonce, expires_at_millis)
            VALUES (?, ?, ?)
            "#,
        )
        .bind(&user_id.0)
        .bind(nonce)
        .bind(expires_at.0)
        .execute(&mut *transaction)
        .await
        .map_err(backend_error)?;
        transaction.commit().await.map_err(backend_error)?;

        Ok(result.rows_affected() == 1)
    }

    async fn create_blob_session(
        &self,
        session: StoredBlobSession,
        chunks: Vec<StoredBlobChunkDeclaration>,
    ) -> RelayStoreResult<bool> {
        for chunk in &chunks {
            if chunk.transfer_id != session.transfer_id {
                return Err(RelayStoreError::Backend(format!(
                    "blob chunk declaration transfer id {} does not match session transfer id {}",
                    chunk.transfer_id.0, session.transfer_id.0
                )));
            }
        }

        let mut transaction = self.pool.begin().await.map_err(backend_error)?;
        let total_encrypted_bytes =
            i64::try_from(session.total_encrypted_bytes).map_err(backend_error)?;
        let received_bytes = i64::try_from(session.received_bytes).map_err(backend_error)?;

        let result = sqlx::query(
            r#"
            INSERT OR IGNORE INTO blob_sessions (
                transfer_id,
                session_id,
                sender,
                recipient,
                status,
                expected_chunks,
                received_chunks,
                total_encrypted_bytes,
                received_bytes,
                created_at_millis,
                upload_expires_at_millis,
                blob_expires_at_millis,
                cleanup_after_millis
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(&session.transfer_id.0)
        .bind(&session.session_id.0)
        .bind(&session.sender.0)
        .bind(&session.recipient.0)
        .bind(session.status.as_str())
        .bind(i64::from(session.expected_chunks))
        .bind(i64::from(session.received_chunks))
        .bind(total_encrypted_bytes)
        .bind(received_bytes)
        .bind(session.created_at.0)
        .bind(session.upload_expires_at.0)
        .bind(session.blob_expires_at.0)
        .bind(session.cleanup_after.map(|timestamp| timestamp.0))
        .execute(&mut *transaction)
        .await
        .map_err(backend_error)?;

        if result.rows_affected() == 0 {
            transaction.commit().await.map_err(backend_error)?;
            return Ok(false);
        }

        for chunk in chunks {
            sqlx::query(
                r#"
                INSERT INTO blob_chunk_declarations (transfer_id, blob_id, size)
                VALUES (?, ?, ?)
                "#,
            )
            .bind(&chunk.transfer_id.0)
            .bind(&chunk.blob_id.0)
            .bind(i64::from(chunk.size))
            .execute(&mut *transaction)
            .await
            .map_err(backend_error)?;
        }

        transaction.commit().await.map_err(backend_error)?;

        Ok(true)
    }

    async fn get_blob_session(
        &self,
        transfer_id: &FileTransferId,
    ) -> RelayStoreResult<Option<StoredBlobSession>> {
        let row = sqlx::query(
            r#"
            SELECT
                transfer_id,
                session_id,
                sender,
                recipient,
                status,
                expected_chunks,
                received_chunks,
                total_encrypted_bytes,
                received_bytes,
                created_at_millis,
                upload_expires_at_millis,
                blob_expires_at_millis,
                cleanup_after_millis
            FROM blob_sessions
            WHERE transfer_id = ?
            "#,
        )
        .bind(&transfer_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(backend_error)?;

        row.map(|row| blob_session_from_row(&row)).transpose()
    }

    async fn get_blob_chunk_declaration(
        &self,
        transfer_id: &FileTransferId,
        blob_id: &BlobId,
    ) -> RelayStoreResult<Option<StoredBlobChunkDeclaration>> {
        let row = sqlx::query(
            r#"
            SELECT transfer_id, blob_id, size
            FROM blob_chunk_declarations
            WHERE transfer_id = ? AND blob_id = ?
            "#,
        )
        .bind(&transfer_id.0)
        .bind(&blob_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(backend_error)?;

        row.map(|row| blob_chunk_declaration_from_row(&row))
            .transpose()
    }

    async fn put_blob_chunk(&self, chunk: StoredBlobChunk) -> RelayStoreResult<()> {
        let mut transaction = self.pool.begin().await.map_err(backend_error)?;

        sqlx::query(
            r#"
            INSERT INTO blob_chunks (transfer_id, blob_id, bytes, received_at_millis)
            VALUES (?, ?, ?, ?)
            ON CONFLICT(transfer_id, blob_id) DO UPDATE SET
                bytes = excluded.bytes,
                received_at_millis = excluded.received_at_millis
            "#,
        )
        .bind(&chunk.transfer_id.0)
        .bind(&chunk.blob_id.0)
        .bind(chunk.bytes)
        .bind(chunk.received_at.0)
        .execute(&mut *transaction)
        .await
        .map_err(backend_error)?;

        sqlx::query(
            r#"
            UPDATE blob_sessions
            SET
                received_chunks = (
                    SELECT COUNT(*) FROM blob_chunks WHERE transfer_id = ?
                ),
                received_bytes = (
                    SELECT COALESCE(SUM(LENGTH(bytes)), 0)
                    FROM blob_chunks
                    WHERE transfer_id = ?
                )
            WHERE transfer_id = ?
            "#,
        )
        .bind(&chunk.transfer_id.0)
        .bind(&chunk.transfer_id.0)
        .bind(&chunk.transfer_id.0)
        .execute(&mut *transaction)
        .await
        .map_err(backend_error)?;

        transaction.commit().await.map_err(backend_error)?;

        Ok(())
    }

    async fn get_blob_chunk(
        &self,
        transfer_id: &FileTransferId,
        blob_id: &BlobId,
    ) -> RelayStoreResult<Option<StoredBlobChunk>> {
        let row = sqlx::query(
            r#"
            SELECT transfer_id, blob_id, bytes, received_at_millis
            FROM blob_chunks
            WHERE transfer_id = ? AND blob_id = ?
            "#,
        )
        .bind(&transfer_id.0)
        .bind(&blob_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(backend_error)?;

        row.map(|row| blob_chunk_from_row(&row)).transpose()
    }

    async fn mark_blob_session_ready(
        &self,
        transfer_id: &FileTransferId,
    ) -> RelayStoreResult<bool> {
        let result = sqlx::query(
            r#"
            UPDATE blob_sessions
            SET status = ?
            WHERE transfer_id = ?
                AND status = ?
                AND received_chunks = expected_chunks
                AND received_bytes = total_encrypted_bytes
            "#,
        )
        .bind(BlobSessionStatus::Ready.as_str())
        .bind(&transfer_id.0)
        .bind(BlobSessionStatus::Uploading.as_str())
        .execute(&self.pool)
        .await
        .map_err(backend_error)?;

        Ok(result.rows_affected() == 1)
    }

    async fn mark_blob_session_accepted(
        &self,
        transfer_id: &FileTransferId,
        cleanup_after: Timestamp,
    ) -> RelayStoreResult<bool> {
        let result = sqlx::query(
            r#"
            UPDATE blob_sessions
            SET status = ?, cleanup_after_millis = ?
            WHERE transfer_id = ? AND status = ?
            "#,
        )
        .bind(BlobSessionStatus::Accepted.as_str())
        .bind(cleanup_after.0)
        .bind(&transfer_id.0)
        .bind(BlobSessionStatus::Ready.as_str())
        .execute(&self.pool)
        .await
        .map_err(backend_error)?;

        Ok(result.rows_affected() == 1)
    }

    async fn cancel_blob_session(
        &self,
        transfer_id: &FileTransferId,
        cleanup_after: Timestamp,
    ) -> RelayStoreResult<bool> {
        let result = sqlx::query(
            r#"
            UPDATE blob_sessions
            SET status = ?, cleanup_after_millis = ?
            WHERE transfer_id = ? AND status = ?
            "#,
        )
        .bind(BlobSessionStatus::Cancelled.as_str())
        .bind(cleanup_after.0)
        .bind(&transfer_id.0)
        .bind(BlobSessionStatus::Uploading.as_str())
        .execute(&self.pool)
        .await
        .map_err(backend_error)?;

        Ok(result.rows_affected() == 1)
    }

    async fn active_blob_session_count(&self, now: Timestamp) -> RelayStoreResult<u64> {
        let count: i64 = sqlx::query_scalar(
            r#"
            SELECT COUNT(*)
            FROM blob_sessions
            WHERE
                (status = ? AND upload_expires_at_millis > ?)
                OR (status = ? AND blob_expires_at_millis > ?)
            "#,
        )
        .bind(BlobSessionStatus::Uploading.as_str())
        .bind(now.0)
        .bind(BlobSessionStatus::Ready.as_str())
        .bind(now.0)
        .fetch_one(&self.pool)
        .await
        .map_err(backend_error)?;

        u64::try_from(count).map_err(backend_error)
    }

    async fn active_blob_bytes(&self, now: Timestamp) -> RelayStoreResult<u64> {
        let bytes: i64 = sqlx::query_scalar(
            r#"
            SELECT COALESCE(SUM(received_bytes), 0)
            FROM blob_sessions
            WHERE
                (status = ? AND upload_expires_at_millis > ?)
                OR (status = ? AND blob_expires_at_millis > ?)
            "#,
        )
        .bind(BlobSessionStatus::Uploading.as_str())
        .bind(now.0)
        .bind(BlobSessionStatus::Ready.as_str())
        .bind(now.0)
        .fetch_one(&self.pool)
        .await
        .map_err(backend_error)?;

        u64::try_from(bytes).map_err(backend_error)
    }

    async fn cleanup_expired(&self, now: Timestamp) -> RelayStoreResult<CleanupSummary> {
        let mut transaction = self.pool.begin().await.map_err(backend_error)?;

        let expired_messages =
            sqlx::query("DELETE FROM mailbox_messages WHERE expires_at_millis <= ?")
                .bind(now.0)
                .execute(&mut *transaction)
                .await
                .map_err(backend_error)?
                .rows_affected();
        let expired_nonces = sqlx::query("DELETE FROM auth_nonces WHERE expires_at_millis <= ?")
            .bind(now.0)
            .execute(&mut *transaction)
            .await
            .map_err(backend_error)?
            .rows_affected();
        let expired_blob_sessions = count_expired_blob_sessions(&mut transaction, now).await?;

        delete_expired_blob_chunks(&mut transaction, now).await?;
        delete_expired_blob_chunk_declarations(&mut transaction, now).await?;
        delete_expired_blob_sessions(&mut transaction, now).await?;

        if expired_messages > 0 {
            let expired_messages_i64 = i64::try_from(expired_messages).map_err(backend_error)?;
            sqlx::query(
                r#"
                UPDATE relay_counters
                SET expired_messages = expired_messages + ?
                WHERE id = 1
                "#,
            )
            .bind(expired_messages_i64)
            .execute(&mut *transaction)
            .await
            .map_err(backend_error)?;
        }

        transaction.commit().await.map_err(backend_error)?;

        Ok(CleanupSummary {
            expired_messages,
            expired_nonces,
            expired_blob_sessions,
        })
    }

    async fn increment_accepted_messages(&self, count: u64) -> RelayStoreResult<()> {
        self.increment_counter("accepted_messages", count).await
    }

    async fn increment_rejected_messages(&self, count: u64) -> RelayStoreResult<()> {
        self.increment_counter("rejected_messages", count).await
    }

    async fn increment_acknowledged_messages(&self, count: u64) -> RelayStoreResult<()> {
        self.increment_counter("acknowledged_messages", count).await
    }

    async fn increment_accepted_auth(&self, count: u64) -> RelayStoreResult<()> {
        self.increment_counter("accepted_auth", count).await
    }

    async fn increment_rejected_auth(&self, count: u64) -> RelayStoreResult<()> {
        self.increment_counter("rejected_auth", count).await
    }

    async fn counters(&self) -> RelayStoreResult<RelayCounters> {
        let row = sqlx::query(
            r#"
            SELECT
                accepted_messages,
                rejected_messages,
                acknowledged_messages,
                expired_messages,
                accepted_auth,
                rejected_auth
            FROM relay_counters
            WHERE id = 1
            "#,
        )
        .fetch_one(&self.pool)
        .await
        .map_err(backend_error)?;

        Ok(RelayCounters {
            accepted_messages: row_i64_to_u64(&row, "accepted_messages")?,
            rejected_messages: row_i64_to_u64(&row, "rejected_messages")?,
            acknowledged_messages: row_i64_to_u64(&row, "acknowledged_messages")?,
            expired_messages: row_i64_to_u64(&row, "expired_messages")?,
            accepted_auth: row_i64_to_u64(&row, "accepted_auth")?,
            rejected_auth: row_i64_to_u64(&row, "rejected_auth")?,
        })
    }

    async fn queued_message_count(&self, now: Timestamp) -> RelayStoreResult<u64> {
        let count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM mailbox_messages WHERE expires_at_millis > ?")
                .bind(now.0)
                .fetch_one(&self.pool)
                .await
                .map_err(backend_error)?;

        u64::try_from(count).map_err(backend_error)
    }

    async fn mailbox_count(&self, now: Timestamp) -> RelayStoreResult<u64> {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(DISTINCT recipient) FROM mailbox_messages WHERE expires_at_millis > ?",
        )
        .bind(now.0)
        .fetch_one(&self.pool)
        .await
        .map_err(backend_error)?;

        u64::try_from(count).map_err(backend_error)
    }
}

async fn run_migrations(pool: &SqlitePool) -> RelayStoreResult<()> {
    let statements = [
        r#"
        CREATE TABLE IF NOT EXISTS relay_identity (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            secret_key BLOB NOT NULL,
            public_key BLOB NOT NULL,
            created_at_millis INTEGER NOT NULL
        )
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS relay_settings (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        )
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS mailbox_messages (
            message_id TEXT PRIMARY KEY,
            sender TEXT NOT NULL,
            recipient TEXT NOT NULL,
            message_json TEXT NOT NULL,
            created_at_millis INTEGER NOT NULL,
            received_at_millis INTEGER NOT NULL,
            expires_at_millis INTEGER NOT NULL
        )
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS auth_nonces (
            user_id TEXT NOT NULL,
            nonce TEXT NOT NULL,
            expires_at_millis INTEGER NOT NULL,
            PRIMARY KEY(user_id, nonce)
        )
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS relay_counters (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            accepted_messages INTEGER NOT NULL DEFAULT 0,
            rejected_messages INTEGER NOT NULL DEFAULT 0,
            acknowledged_messages INTEGER NOT NULL DEFAULT 0,
            expired_messages INTEGER NOT NULL DEFAULT 0,
            accepted_auth INTEGER NOT NULL DEFAULT 0,
            rejected_auth INTEGER NOT NULL DEFAULT 0
        )
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS blob_sessions (
            transfer_id TEXT PRIMARY KEY,
            session_id TEXT NOT NULL,
            sender TEXT NOT NULL,
            recipient TEXT NOT NULL,
            status TEXT NOT NULL,
            expected_chunks INTEGER NOT NULL,
            received_chunks INTEGER NOT NULL,
            total_encrypted_bytes INTEGER NOT NULL,
            received_bytes INTEGER NOT NULL,
            created_at_millis INTEGER NOT NULL,
            upload_expires_at_millis INTEGER NOT NULL,
            blob_expires_at_millis INTEGER NOT NULL,
            cleanup_after_millis INTEGER
        )
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS blob_chunk_declarations (
            transfer_id TEXT NOT NULL,
            blob_id TEXT NOT NULL,
            size INTEGER NOT NULL,
            PRIMARY KEY(transfer_id, blob_id),
            FOREIGN KEY(transfer_id) REFERENCES blob_sessions(transfer_id)
        )
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS blob_chunks (
            transfer_id TEXT NOT NULL,
            blob_id TEXT NOT NULL,
            bytes BLOB NOT NULL,
            received_at_millis INTEGER NOT NULL,
            PRIMARY KEY(transfer_id, blob_id),
            FOREIGN KEY(transfer_id, blob_id)
                REFERENCES blob_chunk_declarations(transfer_id, blob_id)
        )
        "#,
        r#"
        CREATE INDEX IF NOT EXISTS mailbox_messages_recipient_expires_idx
        ON mailbox_messages (recipient, expires_at_millis, received_at_millis)
        "#,
        r#"
        CREATE INDEX IF NOT EXISTS mailbox_messages_expires_idx
        ON mailbox_messages (expires_at_millis)
        "#,
        r#"
        CREATE INDEX IF NOT EXISTS auth_nonces_expires_idx
        ON auth_nonces (expires_at_millis)
        "#,
        r#"
        CREATE INDEX IF NOT EXISTS blob_sessions_cleanup_idx
        ON blob_sessions (cleanup_after_millis)
        "#,
        r#"
        CREATE INDEX IF NOT EXISTS blob_sessions_expiry_idx
        ON blob_sessions (status, upload_expires_at_millis, blob_expires_at_millis)
        "#,
        r#"
        INSERT OR IGNORE INTO relay_counters (id) VALUES (1)
        "#,
    ];

    for statement in statements {
        sqlx::query(statement)
            .execute(pool)
            .await
            .map_err(backend_error)?;
    }

    Ok(())
}

fn row_i64_to_u64(row: &sqlx::sqlite::SqliteRow, column: &str) -> RelayStoreResult<u64> {
    let value: i64 = row.try_get(column).map_err(backend_error)?;
    u64::try_from(value).map_err(backend_error)
}

fn row_i64_to_u32(row: &sqlx::sqlite::SqliteRow, column: &str) -> RelayStoreResult<u32> {
    let value: i64 = row.try_get(column).map_err(backend_error)?;
    u32::try_from(value).map_err(backend_error)
}

fn blob_session_from_row(row: &sqlx::sqlite::SqliteRow) -> RelayStoreResult<StoredBlobSession> {
    let status: String = row.try_get("status").map_err(backend_error)?;
    let cleanup_after_millis: Option<i64> =
        row.try_get("cleanup_after_millis").map_err(backend_error)?;

    Ok(StoredBlobSession {
        transfer_id: FileTransferId(row.try_get("transfer_id").map_err(backend_error)?),
        session_id: BlobSessionId(row.try_get("session_id").map_err(backend_error)?),
        sender: UserId(row.try_get("sender").map_err(backend_error)?),
        recipient: UserId(row.try_get("recipient").map_err(backend_error)?),
        status: BlobSessionStatus::from_str(&status)?,
        expected_chunks: row_i64_to_u32(row, "expected_chunks")?,
        received_chunks: row_i64_to_u32(row, "received_chunks")?,
        total_encrypted_bytes: row_i64_to_u64(row, "total_encrypted_bytes")?,
        received_bytes: row_i64_to_u64(row, "received_bytes")?,
        created_at: Timestamp(row.try_get("created_at_millis").map_err(backend_error)?),
        upload_expires_at: Timestamp(
            row.try_get("upload_expires_at_millis")
                .map_err(backend_error)?,
        ),
        blob_expires_at: Timestamp(
            row.try_get("blob_expires_at_millis")
                .map_err(backend_error)?,
        ),
        cleanup_after: cleanup_after_millis.map(Timestamp),
    })
}

fn blob_chunk_declaration_from_row(
    row: &sqlx::sqlite::SqliteRow,
) -> RelayStoreResult<StoredBlobChunkDeclaration> {
    Ok(StoredBlobChunkDeclaration {
        transfer_id: FileTransferId(row.try_get("transfer_id").map_err(backend_error)?),
        blob_id: BlobId(row.try_get("blob_id").map_err(backend_error)?),
        size: row_i64_to_u32(row, "size")?,
    })
}

fn blob_chunk_from_row(row: &sqlx::sqlite::SqliteRow) -> RelayStoreResult<StoredBlobChunk> {
    Ok(StoredBlobChunk {
        transfer_id: FileTransferId(row.try_get("transfer_id").map_err(backend_error)?),
        blob_id: BlobId(row.try_get("blob_id").map_err(backend_error)?),
        bytes: row.try_get("bytes").map_err(backend_error)?,
        received_at: Timestamp(row.try_get("received_at_millis").map_err(backend_error)?),
    })
}

async fn count_expired_blob_sessions(
    transaction: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    now: Timestamp,
) -> RelayStoreResult<u64> {
    let count: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*)
        FROM blob_sessions
        WHERE
            (cleanup_after_millis IS NOT NULL AND cleanup_after_millis <= ?)
            OR (status = ? AND upload_expires_at_millis <= ?)
            OR (status = ? AND blob_expires_at_millis <= ?)
        "#,
    )
    .bind(now.0)
    .bind(BlobSessionStatus::Uploading.as_str())
    .bind(now.0)
    .bind(BlobSessionStatus::Ready.as_str())
    .bind(now.0)
    .fetch_one(&mut **transaction)
    .await
    .map_err(backend_error)?;

    u64::try_from(count).map_err(backend_error)
}

async fn delete_expired_blob_chunks(
    transaction: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    now: Timestamp,
) -> RelayStoreResult<()> {
    sqlx::query(
        r#"
        DELETE FROM blob_chunks
        WHERE transfer_id IN (
            SELECT transfer_id
            FROM blob_sessions
            WHERE
                (cleanup_after_millis IS NOT NULL AND cleanup_after_millis <= ?)
                OR (status = ? AND upload_expires_at_millis <= ?)
                OR (status = ? AND blob_expires_at_millis <= ?)
        )
        "#,
    )
    .bind(now.0)
    .bind(BlobSessionStatus::Uploading.as_str())
    .bind(now.0)
    .bind(BlobSessionStatus::Ready.as_str())
    .bind(now.0)
    .execute(&mut **transaction)
    .await
    .map_err(backend_error)?;

    Ok(())
}

async fn delete_expired_blob_chunk_declarations(
    transaction: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    now: Timestamp,
) -> RelayStoreResult<()> {
    sqlx::query(
        r#"
        DELETE FROM blob_chunk_declarations
        WHERE transfer_id IN (
            SELECT transfer_id
            FROM blob_sessions
            WHERE
                (cleanup_after_millis IS NOT NULL AND cleanup_after_millis <= ?)
                OR (status = ? AND upload_expires_at_millis <= ?)
                OR (status = ? AND blob_expires_at_millis <= ?)
        )
        "#,
    )
    .bind(now.0)
    .bind(BlobSessionStatus::Uploading.as_str())
    .bind(now.0)
    .bind(BlobSessionStatus::Ready.as_str())
    .bind(now.0)
    .execute(&mut **transaction)
    .await
    .map_err(backend_error)?;

    Ok(())
}

async fn delete_expired_blob_sessions(
    transaction: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    now: Timestamp,
) -> RelayStoreResult<()> {
    sqlx::query(
        r#"
        DELETE FROM blob_sessions
        WHERE
            (cleanup_after_millis IS NOT NULL AND cleanup_after_millis <= ?)
            OR (status = ? AND upload_expires_at_millis <= ?)
            OR (status = ? AND blob_expires_at_millis <= ?)
        "#,
    )
    .bind(now.0)
    .bind(BlobSessionStatus::Uploading.as_str())
    .bind(now.0)
    .bind(BlobSessionStatus::Ready.as_str())
    .bind(now.0)
    .execute(&mut **transaction)
    .await
    .map_err(backend_error)?;

    Ok(())
}

fn backend_error(error: impl std::fmt::Display) -> RelayStoreError {
    RelayStoreError::Backend(error.to_string())
}

fn serialization_error(error: impl std::fmt::Display) -> RelayStoreError {
    RelayStoreError::Serialization(error.to_string())
}

fn current_time_millis() -> RelayStoreResult<i64> {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(backend_error)?
        .as_millis();

    i64::try_from(millis).map_err(backend_error)
}
