use async_trait::async_trait;
use hognet_protocol::{MessageSend, Versioned};
use hognet_types::{BlobId, FileTransferId, MessageId, Timestamp, UserId};

pub mod blob;
pub mod sqlite;

pub use blob::{BlobSessionStatus, StoredBlobChunk, StoredBlobChunkDeclaration, StoredBlobSession};

pub type RelayStoreResult<T> = Result<T, RelayStoreError>;

#[derive(Debug, thiserror::Error)]
pub enum RelayStoreError {
    #[error("relay store backend error: {0}")]
    Backend(String),
    #[error("relay store serialization error: {0}")]
    Serialization(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredRelayIdentity {
    pub secret_key: Vec<u8>,
    pub public_key: Vec<u8>,
    pub created_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredMailboxMessage {
    pub message: Versioned<MessageSend>,
    pub received_at: Timestamp,
    pub expires_at: Timestamp,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CleanupSummary {
    pub expired_messages: u64,
    pub expired_nonces: u64,
    pub expired_blob_sessions: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RelayCounters {
    pub accepted_messages: u64,
    pub rejected_messages: u64,
    pub acknowledged_messages: u64,
    pub expired_messages: u64,
    pub accepted_auth: u64,
    pub rejected_auth: u64,
}

#[async_trait]
pub trait RelayStore: Clone + Send + Sync + 'static {
    async fn load_relay_identity(&self) -> RelayStoreResult<Option<StoredRelayIdentity>>;
    async fn save_relay_identity(&self, identity: StoredRelayIdentity) -> RelayStoreResult<()>;
    async fn load_setting(&self, key: &str) -> RelayStoreResult<Option<String>>;
    async fn save_setting(&self, key: &str, value: &str) -> RelayStoreResult<()>;
    async fn enqueue_message(&self, message: StoredMailboxMessage) -> RelayStoreResult<()>;
    async fn try_enqueue_message_below_limit(
        &self,
        message: StoredMailboxMessage,
        now: Timestamp,
        max_recipient_messages: u64,
    ) -> RelayStoreResult<bool>;
    async fn list_messages(
        &self,
        recipient: &UserId,
        now: Timestamp,
        limit: u32,
    ) -> RelayStoreResult<Vec<StoredMailboxMessage>>;
    async fn count_recipient_messages(
        &self,
        recipient: &UserId,
        now: Timestamp,
    ) -> RelayStoreResult<u64>;
    async fn acknowledge_messages(
        &self,
        recipient: &UserId,
        message_ids: &[MessageId],
    ) -> RelayStoreResult<u64>;
    async fn reserve_nonce(
        &self,
        user_id: &UserId,
        nonce: &str,
        expires_at: Timestamp,
    ) -> RelayStoreResult<bool>;
    async fn create_blob_session(
        &self,
        session: StoredBlobSession,
        chunks: Vec<StoredBlobChunkDeclaration>,
    ) -> RelayStoreResult<bool>;
    async fn get_blob_session(
        &self,
        transfer_id: &FileTransferId,
    ) -> RelayStoreResult<Option<StoredBlobSession>>;
    async fn get_blob_chunk_declaration(
        &self,
        transfer_id: &FileTransferId,
        blob_id: &BlobId,
    ) -> RelayStoreResult<Option<StoredBlobChunkDeclaration>>;
    async fn put_blob_chunk(&self, chunk: StoredBlobChunk) -> RelayStoreResult<()>;
    async fn get_blob_chunk(
        &self,
        transfer_id: &FileTransferId,
        blob_id: &BlobId,
    ) -> RelayStoreResult<Option<StoredBlobChunk>>;
    async fn mark_blob_session_ready(&self, transfer_id: &FileTransferId)
    -> RelayStoreResult<bool>;
    async fn mark_blob_session_accepted(
        &self,
        transfer_id: &FileTransferId,
        cleanup_after: Timestamp,
    ) -> RelayStoreResult<bool>;
    async fn cancel_blob_session(
        &self,
        transfer_id: &FileTransferId,
        cleanup_after: Timestamp,
    ) -> RelayStoreResult<bool>;
    async fn active_blob_session_count(&self, now: Timestamp) -> RelayStoreResult<u64>;
    async fn active_blob_bytes(&self, now: Timestamp) -> RelayStoreResult<u64>;
    async fn cleanup_expired(&self, now: Timestamp) -> RelayStoreResult<CleanupSummary>;
    async fn increment_accepted_messages(&self, count: u64) -> RelayStoreResult<()>;
    async fn increment_rejected_messages(&self, count: u64) -> RelayStoreResult<()>;
    async fn increment_acknowledged_messages(&self, count: u64) -> RelayStoreResult<()>;
    async fn increment_accepted_auth(&self, count: u64) -> RelayStoreResult<()>;
    async fn increment_rejected_auth(&self, count: u64) -> RelayStoreResult<()>;
    async fn counters(&self) -> RelayStoreResult<RelayCounters>;
    async fn queued_message_count(&self, now: Timestamp) -> RelayStoreResult<u64>;
    async fn mailbox_count(&self, now: Timestamp) -> RelayStoreResult<u64>;
}
