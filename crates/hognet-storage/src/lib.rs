use hognet_identity::LocalIdentity;
use hognet_protocol::{NodeDescriptor, RelayDescriptor};
use hognet_relay_discovery::RelayPool;
use hognet_types::{
    BlobId, DeviceId, FileId, FileTransferId, MessageId, RelayId, Timestamp, UserId,
};
use serde::{Deserialize, Serialize};
use sqlx::{
    Connection, QueryBuilder, Row, Sqlite, SqlitePool,
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
};
use std::collections::BTreeMap;
use std::path::Path;
use std::str::FromStr;
use thiserror::Error;

mod calls;
mod file_transfer;
mod routing;

pub use calls::{
    StoredCallDirection, StoredCallEndReason, StoredCallMediaKind, StoredCallSession,
    StoredCallSignalEvent, StoredCallStatus,
};
pub use file_transfer::{
    FileChunkStatus, FileItemStatus, FileTransferDirection, FileTransferStatus, StoredFileChunk,
    StoredFileItem, StoredFileTransfer, StoredVideoNoteMessageMetadata, StoredVoiceMessageMetadata,
};
pub use routing::{
    StoredLocalRoutePolicy, StoredNodeDescriptorSource, StoredNodeEndpointScore,
    StoredNodeGossipSeen, StoredNodeScore, StoredUserRouteAdvertisement,
};

pub type StorageResult<T> = Result<T, StorageError>;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum StorageError {
    #[error("record not found")]
    NotFound,
    #[error("backup restore target is not empty")]
    BackupRestoreTargetNotEmpty,
    #[error("storage backend error: {0}")]
    Backend(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contact {
    pub user_id: UserId,
    pub display_name: String,
    pub public_key: Vec<u8>,
    pub encryption_public_key: Vec<u8>,
    pub trusted_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredMessage {
    pub message_id: MessageId,
    pub sender: UserId,
    pub recipient: UserId,
    pub ciphertext: Vec<u8>,
    pub created_at: Timestamp,
    pub delivery_status: MessageDeliveryStatus,
    pub reply: Option<StoredMessageReply>,
    pub forwarded: Option<StoredMessageForward>,
    pub is_deleted: bool,
    pub pending_delete: bool,
    pub deleted_at: Option<Timestamp>,
    pub delete_event_message_id: Option<MessageId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredMessageReply {
    pub reply_to_message_id: MessageId,
    pub reply_author_user_id: UserId,
    pub reply_preview_text: String,
    pub reply_file_name: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredMessageForward {
    pub source_message_id: MessageId,
    pub source_author_user_id: UserId,
    pub source_author_name: String,
    pub original_sent_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredReactionEvent {
    pub event_message_id: MessageId,
    pub target_message_id: MessageId,
    pub reactor_user_id: UserId,
    pub reaction_key: Option<String>,
    pub reacted_at: Timestamp,
    pub sender: UserId,
    pub recipient: UserId,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StoredMessageEditKind {
    Text,
    FileCaption,
}

impl StoredMessageEditKind {
    fn as_str(&self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::FileCaption => "file_caption",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredMessageEditEvent {
    pub event_message_id: MessageId,
    pub target_message_id: MessageId,
    pub editor_user_id: UserId,
    pub edit_kind: StoredMessageEditKind,
    pub edited_text: Option<String>,
    pub edited_caption: Option<String>,
    pub edited_at: Timestamp,
    pub sender: UserId,
    pub recipient: UserId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredMessageEdit {
    pub target_message_id: MessageId,
    pub editor_user_id: UserId,
    pub edit_kind: StoredMessageEditKind,
    pub edited_text: Option<String>,
    pub edited_caption: Option<String>,
    pub edited_at: Timestamp,
    pub event_message_id: MessageId,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredMessageDeleteEvent {
    pub event_message_id: MessageId,
    pub target_message_id: MessageId,
    pub deleter_user_id: UserId,
    pub deleted_at: Timestamp,
    pub sender: UserId,
    pub recipient: UserId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StoredMessageReceiptKind {
    Delivered,
    Read,
}

impl StoredMessageReceiptKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Delivered => "delivered",
            Self::Read => "read",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredMessageReceiptEvent {
    pub event_message_id: MessageId,
    pub receipt_kind: StoredMessageReceiptKind,
    pub target_message_ids: Vec<MessageId>,
    pub read_up_to_message_id: Option<MessageId>,
    pub read_up_to_created_at: Option<Timestamp>,
    pub receipt_at: Timestamp,
    pub sender: UserId,
    pub recipient: UserId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredMessageReceiptStatus {
    pub target_message_id: MessageId,
    pub delivered_at: Option<Timestamp>,
    pub delivered_event_message_id: Option<MessageId>,
    pub read_at: Option<Timestamp>,
    pub read_event_message_id: Option<MessageId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredLocalHiddenMessage {
    pub message_id: MessageId,
    pub hidden_at: Timestamp,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredConversationReadState {
    pub contact_user_id: UserId,
    pub last_read_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredLocalProfile {
    pub local_user_id: UserId,
    pub profile_version: u64,
    pub display_name: String,
    pub avatar_hash: Option<Vec<u8>>,
    pub avatar_mime_type: Option<String>,
    pub avatar_bytes: Option<Vec<u8>>,
    pub avatar_width: Option<u16>,
    pub avatar_height: Option<u16>,
    pub updated_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredContactProfile {
    pub contact_user_id: UserId,
    pub profile_version: u64,
    pub display_name: String,
    pub avatar_hash: Option<Vec<u8>>,
    pub avatar_mime_type: Option<String>,
    pub avatar_width: Option<u16>,
    pub avatar_height: Option<u16>,
    pub avatar_ref_json: Option<String>,
    pub avatar_cache_bytes: Option<Vec<u8>>,
    pub avatar_cached_at: Option<Timestamp>,
    pub updated_at: Timestamp,
    pub source_event_message_id: MessageId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackupRestoreSnapshot {
    pub identity_vault_json: String,
    pub local_profile: Option<StoredLocalProfile>,
    pub contacts: Vec<Contact>,
    pub contact_profiles: Vec<StoredContactProfile>,
    pub relay_descriptors: Vec<RelayDescriptor>,
    pub node_descriptors: Vec<NodeDescriptor>,
    pub node_descriptor_sources: Vec<StoredNodeDescriptorSource>,
    pub local_route_policies: Vec<StoredLocalRoutePolicy>,
    pub user_route_advertisements: Vec<StoredUserRouteAdvertisement>,
    pub local_presence_settings: Vec<StoredLocalPresenceSettings>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BackupRestoreMessagesSnapshot {
    pub messages: Vec<StoredMessage>,
    pub reaction_events: Vec<StoredReactionEvent>,
    pub edit_events: Vec<StoredMessageEditEvent>,
    pub delete_events: Vec<StoredMessageDeleteEvent>,
    pub receipt_events: Vec<StoredMessageReceiptEvent>,
    pub local_hidden_messages: Vec<StoredLocalHiddenMessage>,
    pub conversation_read_states: Vec<StoredConversationReadState>,
    pub file_transfers: Vec<StoredFileTransfer>,
    pub file_items: Vec<StoredFileItem>,
    pub voice_message_metadata: Vec<StoredVoiceMessageMetadata>,
    pub video_note_message_metadata: Vec<StoredVideoNoteMessageMetadata>,
    pub file_chunks: Vec<StoredFileChunk>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoredProfileDeliveryState {
    Pending,
    Sent,
    Acked,
}

impl StoredProfileDeliveryState {
    fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Sent => "sent",
            Self::Acked => "acked",
        }
    }

    fn from_str(value: &str) -> StorageResult<Self> {
        match value {
            "pending" => Ok(Self::Pending),
            "sent" => Ok(Self::Sent),
            "acked" => Ok(Self::Acked),
            _ => Err(StorageError::Backend(format!(
                "unknown profile delivery state: {value}"
            ))),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredProfileUpdateDelivery {
    pub contact_user_id: UserId,
    pub profile_version: u64,
    pub avatar_hash: Option<Vec<u8>>,
    pub avatar_ref_json: Option<String>,
    pub state: StoredProfileDeliveryState,
    pub attempt_count: u32,
    pub last_sent_at: Option<Timestamp>,
    pub next_retry_at: Option<Timestamp>,
    pub acked_at: Option<Timestamp>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StoredPresencePolicy {
    Exact,
    Coarse5Min,
    Coarse1H,
    Disabled,
}

impl StoredPresencePolicy {
    fn as_str(self) -> &'static str {
        match self {
            Self::Exact => "exact",
            Self::Coarse5Min => "coarse_5min",
            Self::Coarse1H => "coarse_1h",
            Self::Disabled => "disabled",
        }
    }

    fn from_str(value: &str) -> StorageResult<Self> {
        match value {
            "exact" => Ok(Self::Exact),
            "coarse_5min" => Ok(Self::Coarse5Min),
            "coarse_1h" => Ok(Self::Coarse1H),
            "disabled" => Ok(Self::Disabled),
            _ => Err(StorageError::Backend(format!(
                "unknown presence policy: {value}"
            ))),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StoredOnlinePolicy {
    ActiveChatOnly,
    RecentContacts,
    Disabled,
}

impl StoredOnlinePolicy {
    fn as_str(self) -> &'static str {
        match self {
            Self::ActiveChatOnly => "active_chat_only",
            Self::RecentContacts => "recent_contacts",
            Self::Disabled => "disabled",
        }
    }

    fn from_str(value: &str) -> StorageResult<Self> {
        match value {
            "active_chat_only" => Ok(Self::ActiveChatOnly),
            "recent_contacts" => Ok(Self::RecentContacts),
            "disabled" => Ok(Self::Disabled),
            _ => Err(StorageError::Backend(format!(
                "unknown online policy: {value}"
            ))),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredLocalPresenceSettings {
    pub local_user_id: UserId,
    pub presence_policy: StoredPresencePolicy,
    pub online_policy: StoredOnlinePolicy,
    pub updated_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredContactPresenceDevice {
    pub contact_user_id: UserId,
    pub device_id: DeviceId,
    pub presence_seq: u64,
    pub last_seen_at: Option<Timestamp>,
    pub online_until: Option<Timestamp>,
    pub updated_at: Timestamp,
    pub source_event_message_id: MessageId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredContactPresenceSummary {
    pub contact_user_id: UserId,
    pub last_seen_at: Option<Timestamp>,
    pub online_until: Option<Timestamp>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageDisplayDeliveryStatus {
    Sent,
    Delivered,
    Read,
    Failed,
}

impl MessageDisplayDeliveryStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sent => "sent",
            Self::Delivered => "delivered",
            Self::Read => "read",
            Self::Failed => "failed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredReactionSummary {
    pub target_message_id: MessageId,
    pub reaction_key: String,
    pub count: usize,
    pub reacted_by_local_user: bool,
    pub user_ids: Vec<UserId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MessageCursor {
    pub created_at: Timestamp,
    pub message_id: MessageId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MessageSearchCursor {
    pub created_at: Timestamp,
    pub contact_user_id: UserId,
    pub message_id: MessageId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MessageSearchResult {
    pub message_id: MessageId,
    pub contact_user_id: UserId,
    pub sender_user_id: UserId,
    pub recipient_user_id: UserId,
    pub created_at: Timestamp,
    pub preview_text: String,
    pub matched_file_name: Option<String>,
    pub file_transfer_id: Option<FileTransferId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageDeliveryStatus {
    Sent,
    Failed,
}

impl MessageDeliveryStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sent => "sent",
            Self::Failed => "failed",
        }
    }

    fn from_str(value: &str) -> StorageResult<Self> {
        match value {
            "sent" => Ok(Self::Sent),
            "failed" => Ok(Self::Failed),
            _ => Err(StorageError::Backend(format!(
                "unknown message delivery status: {value}"
            ))),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContactConversationSummary {
    pub contact: Contact,
    pub avatar_hash: Option<Vec<u8>>,
    pub avatar_mime_type: Option<String>,
    pub avatar_bytes: Option<Vec<u8>>,
    pub last_seen_at: Option<Timestamp>,
    pub online_until: Option<Timestamp>,
    pub unread_count: usize,
    pub last_message_text: Option<String>,
    pub last_message_at: Option<Timestamp>,
    pub last_message_id: Option<MessageId>,
    pub last_message_is_outgoing: bool,
}

pub trait IdentityStore {
    fn save_identity(&mut self, identity: LocalIdentity) -> StorageResult<()>;

    fn load_identity(&self) -> StorageResult<Option<LocalIdentity>>;
}

pub trait ContactStore {
    fn save_contact(&mut self, contact: Contact) -> StorageResult<()>;

    fn list_contacts(&self) -> StorageResult<Vec<Contact>>;
}

pub trait RelayPoolStore {
    fn save_relay_pool(&mut self, relay_pool: RelayPool) -> StorageResult<()>;

    fn load_relay_pool(&self) -> StorageResult<RelayPool>;
}

pub trait MessageStore {
    fn save_message(&mut self, message: StoredMessage) -> StorageResult<()>;

    fn get_message(&self, message_id: &MessageId) -> StorageResult<Option<StoredMessage>>;

    fn list_messages(&self) -> StorageResult<Vec<StoredMessage>>;
}

#[derive(Clone, Debug)]
pub struct SqliteStorage {
    pool: SqlitePool,
}

const BACKUP_RESTORE_STATE_TABLES: &[&str] = &[
    "identity_vaults",
    "contacts",
    "relay_descriptors",
    "local_profile_state",
    "contact_profiles",
    "profile_update_deliveries",
    "local_presence_settings",
    "contact_presence_devices",
    "messages",
    "message_reaction_events",
    "message_reactions",
    "message_edit_events",
    "message_edits",
    "message_delete_events",
    "message_deletes",
    "local_hidden_messages",
    "message_receipt_events",
    "message_receipt_event_targets",
    "message_receipts",
    "conversation_states",
    "file_transfers",
    "file_items",
    "voice_message_metadata",
    "video_note_message_metadata",
    "file_chunks",
    "call_sessions",
    "call_signal_events",
    "local_route_policy",
    "user_route_advertisements",
    "node_descriptors",
    "node_descriptor_sources",
    "node_gossip_seen",
    "node_scores",
    "node_endpoint_scores",
    "route_query_seen",
    "route_query_reverse_routes",
];

impl SqliteStorage {
    pub async fn connect(database_path: impl AsRef<Path>) -> StorageResult<Self> {
        if let Some(parent) = database_path.as_ref().parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| StorageError::Backend(error.to_string()))?;
        }

        let options = SqliteConnectOptions::new()
            .filename(database_path)
            .create_if_missing(true);
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await
            .map_err(sqlx_error)?;
        let storage = Self { pool };

        storage.migrate().await?;

        Ok(storage)
    }

    pub async fn connect_in_memory() -> StorageResult<Self> {
        let options = SqliteConnectOptions::from_str("sqlite::memory:")
            .map_err(|error| StorageError::Backend(error.to_string()))?
            .create_if_missing(true);
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await
            .map_err(sqlx_error)?;
        let storage = Self { pool };

        storage.migrate().await?;

        Ok(storage)
    }

    pub async fn save_identity_vault(
        &self,
        vault_json: String,
        updated_at_millis: i64,
    ) -> StorageResult<()> {
        sqlx::query(
            r#"
            INSERT INTO identity_vaults (id, vault_json, updated_at_millis)
            VALUES (1, ?, ?)
            ON CONFLICT(id) DO UPDATE SET
                vault_json = excluded.vault_json,
                updated_at_millis = excluded.updated_at_millis
            "#,
        )
        .bind(vault_json)
        .bind(updated_at_millis)
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn load_identity_vault(&self) -> StorageResult<Option<String>> {
        sqlx::query_scalar("SELECT vault_json FROM identity_vaults WHERE id = 1")
            .fetch_optional(&self.pool)
            .await
            .map_err(sqlx_error)
    }

    pub async fn delete_identity_vault(&self) -> StorageResult<()> {
        sqlx::query("DELETE FROM identity_vaults WHERE id = 1")
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn backup_restore_target_is_empty(&self) -> StorageResult<bool> {
        for table in BACKUP_RESTORE_STATE_TABLES {
            if table_has_rows(&self.pool, table).await? {
                return Ok(false);
            }
        }

        Ok(true)
    }

    pub async fn restore_backup_snapshot(
        &self,
        snapshot: BackupRestoreSnapshot,
        imported_at_millis: i64,
    ) -> StorageResult<()> {
        self.restore_full_backup_snapshot(snapshot, None, imported_at_millis)
            .await
    }

    pub async fn restore_full_backup_snapshot(
        &self,
        snapshot: BackupRestoreSnapshot,
        messages: Option<BackupRestoreMessagesSnapshot>,
        imported_at_millis: i64,
    ) -> StorageResult<()> {
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(sqlx_error)?;

        let result = async {
            restore_backup_snapshot_tx(&mut tx, snapshot, imported_at_millis).await?;
            if let Some(messages) = messages {
                restore_backup_messages_tx(&mut tx, messages).await?;
            }
            Ok(())
        }
        .await;
        if let Err(error) = result {
            tx.rollback().await.map_err(sqlx_error)?;
            return Err(error);
        }

        tx.commit().await.map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn save_contact(&self, contact: Contact) -> StorageResult<()> {
        sqlx::query(
            r#"
            INSERT INTO contacts (
                user_id,
                display_name,
                public_key,
                encryption_public_key,
                trusted_at_millis
            )
            VALUES (?, ?, ?, ?, ?)
            ON CONFLICT(user_id) DO UPDATE SET
                display_name = excluded.display_name,
                public_key = excluded.public_key,
                encryption_public_key = excluded.encryption_public_key,
                trusted_at_millis = excluded.trusted_at_millis
            "#,
        )
        .bind(contact.user_id.0)
        .bind(contact.display_name)
        .bind(contact.public_key)
        .bind(contact.encryption_public_key)
        .bind(contact.trusted_at.0)
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn list_contacts(&self) -> StorageResult<Vec<Contact>> {
        let rows = sqlx::query(
            r#"
            SELECT user_id, display_name, public_key, encryption_public_key, trusted_at_millis
            FROM contacts
            ORDER BY user_id
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(sqlx_error)?;

        rows.into_iter()
            .map(|row| {
                Ok(Contact {
                    user_id: UserId(row.try_get("user_id").map_err(sqlx_error)?),
                    display_name: row.try_get("display_name").map_err(sqlx_error)?,
                    public_key: row.try_get("public_key").map_err(sqlx_error)?,
                    encryption_public_key: row
                        .try_get("encryption_public_key")
                        .map_err(sqlx_error)?,
                    trusted_at: Timestamp(row.try_get("trusted_at_millis").map_err(sqlx_error)?),
                })
            })
            .collect()
    }

    pub async fn save_relay_descriptor(
        &self,
        descriptor: RelayDescriptor,
        updated_at_millis: i64,
    ) -> StorageResult<()> {
        let descriptor_json = serde_json::to_string(&descriptor)
            .map_err(|error| StorageError::Backend(error.to_string()))?;

        sqlx::query(
            r#"
            INSERT INTO relay_descriptors (relay_id, descriptor_json, updated_at_millis)
            VALUES (?, ?, ?)
            ON CONFLICT(relay_id) DO UPDATE SET
                descriptor_json = excluded.descriptor_json,
                updated_at_millis = excluded.updated_at_millis
            "#,
        )
        .bind(descriptor.relay_id.0)
        .bind(descriptor_json)
        .bind(updated_at_millis)
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn delete_relay_descriptor(&self, relay_id: &RelayId) -> StorageResult<()> {
        sqlx::query("DELETE FROM relay_descriptors WHERE relay_id = ?")
            .bind(&relay_id.0)
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn list_relay_descriptors(&self) -> StorageResult<Vec<RelayDescriptor>> {
        let rows = sqlx::query(
            r#"
            SELECT descriptor_json
            FROM relay_descriptors
            ORDER BY relay_id
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(sqlx_error)?;

        rows.into_iter()
            .map(|row| {
                let descriptor_json: String = row.try_get("descriptor_json").map_err(sqlx_error)?;
                serde_json::from_str(&descriptor_json)
                    .map_err(|error| StorageError::Backend(error.to_string()))
            })
            .collect()
    }

    pub async fn save_local_profile(&self, profile: StoredLocalProfile) -> StorageResult<()> {
        let profile_version = i64::try_from(profile.profile_version).map_err(int_error)?;

        sqlx::query(
            r#"
            INSERT INTO local_profile_state (
                local_user_id,
                profile_version,
                display_name,
                avatar_hash,
                avatar_mime_type,
                avatar_bytes,
                avatar_width,
                avatar_height,
                updated_at_millis
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(local_user_id) DO UPDATE SET
                profile_version = excluded.profile_version,
                display_name = excluded.display_name,
                avatar_hash = excluded.avatar_hash,
                avatar_mime_type = excluded.avatar_mime_type,
                avatar_bytes = excluded.avatar_bytes,
                avatar_width = excluded.avatar_width,
                avatar_height = excluded.avatar_height,
                updated_at_millis = excluded.updated_at_millis
            "#,
        )
        .bind(profile.local_user_id.0)
        .bind(profile_version)
        .bind(profile.display_name)
        .bind(profile.avatar_hash)
        .bind(profile.avatar_mime_type)
        .bind(profile.avatar_bytes)
        .bind(profile.avatar_width.map(i64::from))
        .bind(profile.avatar_height.map(i64::from))
        .bind(profile.updated_at.0)
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn get_local_profile(
        &self,
        local_user_id: &UserId,
    ) -> StorageResult<Option<StoredLocalProfile>> {
        let row = sqlx::query(
            r#"
            SELECT local_user_id,
                   profile_version,
                   display_name,
                   avatar_hash,
                   avatar_mime_type,
                   avatar_bytes,
                   avatar_width,
                   avatar_height,
                   updated_at_millis
            FROM local_profile_state
            WHERE local_user_id = ?
            "#,
        )
        .bind(&local_user_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(sqlx_error)?;

        row.map(local_profile_from_row).transpose()
    }

    pub async fn list_local_profiles(&self) -> StorageResult<Vec<StoredLocalProfile>> {
        let rows = sqlx::query(
            r#"
            SELECT local_user_id,
                   profile_version,
                   display_name,
                   avatar_hash,
                   avatar_mime_type,
                   avatar_bytes,
                   avatar_width,
                   avatar_height,
                   updated_at_millis
            FROM local_profile_state
            ORDER BY local_user_id
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(sqlx_error)?;

        rows.into_iter().map(local_profile_from_row).collect()
    }

    pub async fn save_contact_profile(&self, profile: StoredContactProfile) -> StorageResult<()> {
        let profile_version = i64::try_from(profile.profile_version).map_err(int_error)?;

        sqlx::query(
            r#"
            INSERT INTO contact_profiles (
                contact_user_id,
                profile_version,
                display_name,
                avatar_hash,
                avatar_mime_type,
                avatar_width,
                avatar_height,
                avatar_ref_json,
                avatar_cache_bytes,
                avatar_cached_at_millis,
                updated_at_millis,
                source_event_message_id
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(contact_user_id) DO UPDATE SET
                profile_version = excluded.profile_version,
                display_name = excluded.display_name,
                avatar_hash = excluded.avatar_hash,
                avatar_mime_type = excluded.avatar_mime_type,
                avatar_width = excluded.avatar_width,
                avatar_height = excluded.avatar_height,
                avatar_ref_json = excluded.avatar_ref_json,
                avatar_cache_bytes = excluded.avatar_cache_bytes,
                avatar_cached_at_millis = excluded.avatar_cached_at_millis,
                updated_at_millis = excluded.updated_at_millis,
                source_event_message_id = excluded.source_event_message_id
            WHERE excluded.profile_version > contact_profiles.profile_version
            "#,
        )
        .bind(profile.contact_user_id.0)
        .bind(profile_version)
        .bind(profile.display_name)
        .bind(profile.avatar_hash)
        .bind(profile.avatar_mime_type)
        .bind(profile.avatar_width.map(i64::from))
        .bind(profile.avatar_height.map(i64::from))
        .bind(profile.avatar_ref_json)
        .bind(profile.avatar_cache_bytes)
        .bind(profile.avatar_cached_at.map(|timestamp| timestamp.0))
        .bind(profile.updated_at.0)
        .bind(profile.source_event_message_id.0)
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn get_contact_profile(
        &self,
        contact_user_id: &UserId,
    ) -> StorageResult<Option<StoredContactProfile>> {
        let row = sqlx::query(
            r#"
            SELECT contact_user_id,
                   profile_version,
                   display_name,
                   avatar_hash,
                   avatar_mime_type,
                   avatar_width,
                   avatar_height,
                   avatar_ref_json,
                   avatar_cache_bytes,
                   avatar_cached_at_millis,
                   updated_at_millis,
                   source_event_message_id
            FROM contact_profiles
            WHERE contact_user_id = ?
            "#,
        )
        .bind(&contact_user_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(sqlx_error)?;

        row.map(contact_profile_from_row).transpose()
    }

    pub async fn list_contact_profiles(&self) -> StorageResult<Vec<StoredContactProfile>> {
        let rows = sqlx::query(
            r#"
            SELECT contact_user_id,
                   profile_version,
                   display_name,
                   avatar_hash,
                   avatar_mime_type,
                   avatar_width,
                   avatar_height,
                   avatar_ref_json,
                   avatar_cache_bytes,
                   avatar_cached_at_millis,
                   updated_at_millis,
                   source_event_message_id
            FROM contact_profiles
            ORDER BY contact_user_id
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(sqlx_error)?;

        rows.into_iter().map(contact_profile_from_row).collect()
    }

    pub async fn save_contact_profile_avatar_cache(
        &self,
        contact_user_id: &UserId,
        profile_version: u64,
        avatar_cache_bytes: Vec<u8>,
        avatar_cached_at: Timestamp,
        source_event_message_id: &MessageId,
    ) -> StorageResult<()> {
        let profile_version = i64::try_from(profile_version).map_err(int_error)?;

        sqlx::query(
            r#"
            UPDATE contact_profiles
            SET avatar_cache_bytes = ?,
                avatar_cached_at_millis = ?,
                source_event_message_id = ?
            WHERE contact_user_id = ?
              AND profile_version = ?
            "#,
        )
        .bind(avatar_cache_bytes)
        .bind(avatar_cached_at.0)
        .bind(&source_event_message_id.0)
        .bind(&contact_user_id.0)
        .bind(profile_version)
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn save_local_profile_and_enqueue_deliveries(
        &self,
        mut profile: StoredLocalProfile,
    ) -> StorageResult<StoredLocalProfile> {
        let mut conn = self.pool.acquire().await.map_err(sqlx_error)?;
        let mut tx = conn
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(sqlx_error)?;
        let existing_profile_version: Option<i64> = sqlx::query_scalar(
            "SELECT profile_version FROM local_profile_state WHERE local_user_id = ?",
        )
        .bind(&profile.local_user_id.0)
        .fetch_optional(&mut *tx)
        .await
        .map_err(sqlx_error)?;
        let next_version = match existing_profile_version {
            Some(profile_version) => u64::try_from(profile_version)
                .map_err(int_error)?
                .checked_add(1)
                .ok_or_else(|| {
                    StorageError::Backend("local profile version overflow".to_owned())
                })?,
            None => 1,
        };
        let profile_version = i64::try_from(next_version).map_err(int_error)?;

        profile.profile_version = next_version;

        sqlx::query(
            r#"
            INSERT INTO local_profile_state (
                local_user_id,
                profile_version,
                display_name,
                avatar_hash,
                avatar_mime_type,
                avatar_bytes,
                avatar_width,
                avatar_height,
                updated_at_millis
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(local_user_id) DO UPDATE SET
                profile_version = excluded.profile_version,
                display_name = excluded.display_name,
                avatar_hash = excluded.avatar_hash,
                avatar_mime_type = excluded.avatar_mime_type,
                avatar_bytes = excluded.avatar_bytes,
                avatar_width = excluded.avatar_width,
                avatar_height = excluded.avatar_height,
                updated_at_millis = excluded.updated_at_millis
            "#,
        )
        .bind(&profile.local_user_id.0)
        .bind(profile_version)
        .bind(&profile.display_name)
        .bind(profile.avatar_hash.clone())
        .bind(profile.avatar_mime_type.clone())
        .bind(profile.avatar_bytes.clone())
        .bind(profile.avatar_width.map(i64::from))
        .bind(profile.avatar_height.map(i64::from))
        .bind(profile.updated_at.0)
        .execute(&mut *tx)
        .await
        .map_err(sqlx_error)?;

        let contacts = sqlx::query(
            r#"
            SELECT user_id
            FROM contacts
            ORDER BY user_id
            "#,
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(sqlx_error)?;

        for contact in contacts {
            let contact_user_id: String = contact.try_get("user_id").map_err(sqlx_error)?;

            sqlx::query(
                r#"
                INSERT INTO profile_update_deliveries (
                    contact_user_id,
                    profile_version,
                    avatar_hash,
                    avatar_ref_json,
                    state,
                    attempt_count,
                    last_sent_at_millis,
                    next_retry_at_millis,
                    acked_at_millis
                )
                VALUES (?, ?, ?, NULL, ?, 0, NULL, ?, NULL)
                ON CONFLICT(contact_user_id) DO UPDATE SET
                    profile_version = excluded.profile_version,
                    avatar_hash = excluded.avatar_hash,
                    avatar_ref_json = excluded.avatar_ref_json,
                    state = excluded.state,
                    attempt_count = excluded.attempt_count,
                    last_sent_at_millis = excluded.last_sent_at_millis,
                    next_retry_at_millis = excluded.next_retry_at_millis,
                    acked_at_millis = excluded.acked_at_millis
                "#,
            )
            .bind(contact_user_id)
            .bind(profile_version)
            .bind(profile.avatar_hash.clone())
            .bind(StoredProfileDeliveryState::Pending.as_str())
            .bind(profile.updated_at.0)
            .execute(&mut *tx)
            .await
            .map_err(sqlx_error)?;
        }

        tx.commit().await.map_err(sqlx_error)?;

        Ok(profile)
    }

    pub async fn upsert_profile_update_delivery(
        &self,
        delivery: StoredProfileUpdateDelivery,
    ) -> StorageResult<()> {
        let profile_version = i64::try_from(delivery.profile_version).map_err(int_error)?;

        sqlx::query(
            r#"
            INSERT INTO profile_update_deliveries (
                contact_user_id,
                profile_version,
                avatar_hash,
                avatar_ref_json,
                state,
                attempt_count,
                last_sent_at_millis,
                next_retry_at_millis,
                acked_at_millis
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(contact_user_id) DO UPDATE SET
                profile_version = excluded.profile_version,
                avatar_hash = excluded.avatar_hash,
                avatar_ref_json = excluded.avatar_ref_json,
                state = excluded.state,
                attempt_count = excluded.attempt_count,
                last_sent_at_millis = excluded.last_sent_at_millis,
                next_retry_at_millis = excluded.next_retry_at_millis,
                acked_at_millis = excluded.acked_at_millis
            "#,
        )
        .bind(delivery.contact_user_id.0)
        .bind(profile_version)
        .bind(delivery.avatar_hash)
        .bind(delivery.avatar_ref_json)
        .bind(delivery.state.as_str())
        .bind(i64::from(delivery.attempt_count))
        .bind(delivery.last_sent_at.map(|timestamp| timestamp.0))
        .bind(delivery.next_retry_at.map(|timestamp| timestamp.0))
        .bind(delivery.acked_at.map(|timestamp| timestamp.0))
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn get_profile_update_delivery(
        &self,
        contact_user_id: &UserId,
    ) -> StorageResult<Option<StoredProfileUpdateDelivery>> {
        sqlx::query(
            r#"
            SELECT contact_user_id,
                   profile_version,
                   avatar_hash,
                   avatar_ref_json,
                   state,
                   attempt_count,
                   last_sent_at_millis,
                   next_retry_at_millis,
                   acked_at_millis
            FROM profile_update_deliveries
            WHERE contact_user_id = ?
            "#,
        )
        .bind(&contact_user_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(sqlx_error)?
        .map(profile_delivery_from_row)
        .transpose()
    }

    pub async fn list_due_profile_update_deliveries(
        &self,
        now: Timestamp,
        limit: usize,
    ) -> StorageResult<Vec<StoredProfileUpdateDelivery>> {
        let limit = i64::try_from(limit).map_err(int_error)?;
        let rows = sqlx::query(
            r#"
            SELECT contact_user_id,
                   profile_version,
                   avatar_hash,
                   avatar_ref_json,
                   state,
                   attempt_count,
                   last_sent_at_millis,
                   next_retry_at_millis,
                   acked_at_millis
            FROM profile_update_deliveries
            WHERE state != ?
              AND (next_retry_at_millis IS NULL OR next_retry_at_millis <= ?)
            ORDER BY COALESCE(next_retry_at_millis, 0), contact_user_id
            LIMIT ?
            "#,
        )
        .bind(StoredProfileDeliveryState::Acked.as_str())
        .bind(now.0)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(sqlx_error)?;

        rows.into_iter().map(profile_delivery_from_row).collect()
    }

    pub async fn mark_profile_update_delivery_acked(
        &self,
        contact_user_id: &UserId,
        profile_version: u64,
        avatar_hash: Option<&Vec<u8>>,
        acked_at: Timestamp,
    ) -> StorageResult<()> {
        let profile_version = i64::try_from(profile_version).map_err(int_error)?;
        let avatar_hash = avatar_hash.map(Vec::as_slice);

        sqlx::query(
            r#"
            UPDATE profile_update_deliveries
            SET state = ?,
                acked_at_millis = ?,
                next_retry_at_millis = NULL
            WHERE contact_user_id = ?
              AND profile_version = ?
              AND (
                  (? IS NULL AND avatar_hash IS NULL)
                  OR (? IS NOT NULL AND avatar_hash = ?)
              )
            "#,
        )
        .bind(StoredProfileDeliveryState::Acked.as_str())
        .bind(acked_at.0)
        .bind(&contact_user_id.0)
        .bind(profile_version)
        .bind(avatar_hash)
        .bind(avatar_hash)
        .bind(avatar_hash)
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn save_local_presence_settings(
        &self,
        settings: StoredLocalPresenceSettings,
    ) -> StorageResult<()> {
        sqlx::query(
            r#"
            INSERT INTO local_presence_settings (
                local_user_id,
                presence_policy,
                online_policy,
                updated_at_millis
            )
            VALUES (?, ?, ?, ?)
            ON CONFLICT(local_user_id) DO UPDATE SET
                presence_policy = excluded.presence_policy,
                online_policy = excluded.online_policy,
                updated_at_millis = excluded.updated_at_millis
            "#,
        )
        .bind(settings.local_user_id.0)
        .bind(settings.presence_policy.as_str())
        .bind(settings.online_policy.as_str())
        .bind(settings.updated_at.0)
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn get_local_presence_settings(
        &self,
        local_user_id: &UserId,
    ) -> StorageResult<Option<StoredLocalPresenceSettings>> {
        sqlx::query(
            r#"
            SELECT local_user_id,
                   presence_policy,
                   online_policy,
                   updated_at_millis
            FROM local_presence_settings
            WHERE local_user_id = ?
            "#,
        )
        .bind(&local_user_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(sqlx_error)?
        .map(local_presence_settings_from_row)
        .transpose()
    }

    pub async fn list_local_presence_settings(
        &self,
    ) -> StorageResult<Vec<StoredLocalPresenceSettings>> {
        let rows = sqlx::query(
            r#"
            SELECT local_user_id,
                   presence_policy,
                   online_policy,
                   updated_at_millis
            FROM local_presence_settings
            ORDER BY local_user_id
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(sqlx_error)?;

        rows.into_iter()
            .map(local_presence_settings_from_row)
            .collect()
    }

    pub async fn save_contact_presence_device(
        &self,
        presence: StoredContactPresenceDevice,
    ) -> StorageResult<()> {
        let presence_seq = i64::try_from(presence.presence_seq).map_err(int_error)?;

        sqlx::query(
            r#"
            INSERT INTO contact_presence_devices (
                contact_user_id,
                device_id,
                presence_seq,
                last_seen_at_millis,
                online_until_millis,
                updated_at_millis,
                source_event_message_id
            )
            VALUES (?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(contact_user_id, device_id) DO UPDATE SET
                presence_seq = excluded.presence_seq,
                last_seen_at_millis = COALESCE(
                    excluded.last_seen_at_millis,
                    contact_presence_devices.last_seen_at_millis
                ),
                online_until_millis = COALESCE(
                    excluded.online_until_millis,
                    contact_presence_devices.online_until_millis
                ),
                updated_at_millis = excluded.updated_at_millis,
                source_event_message_id = excluded.source_event_message_id
            WHERE excluded.presence_seq > contact_presence_devices.presence_seq
            "#,
        )
        .bind(presence.contact_user_id.0)
        .bind(presence.device_id.0)
        .bind(presence_seq)
        .bind(presence.last_seen_at.map(|timestamp| timestamp.0))
        .bind(presence.online_until.map(|timestamp| timestamp.0))
        .bind(presence.updated_at.0)
        .bind(presence.source_event_message_id.0)
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn contact_presence_summary(
        &self,
        contact_user_id: &UserId,
        now: Timestamp,
    ) -> StorageResult<Option<StoredContactPresenceSummary>> {
        let row = sqlx::query(
            r#"
            SELECT MAX(last_seen_at_millis) AS last_seen_at_millis,
                   MAX(CASE
                           WHEN online_until_millis > ? THEN online_until_millis
                           ELSE NULL
                       END) AS online_until_millis
            FROM contact_presence_devices
            WHERE contact_user_id = ?
            "#,
        )
        .bind(now.0)
        .bind(&contact_user_id.0)
        .fetch_one(&self.pool)
        .await
        .map_err(sqlx_error)?;

        let last_seen_at = row
            .try_get::<Option<i64>, _>("last_seen_at_millis")
            .map_err(sqlx_error)?
            .map(Timestamp);
        let online_until = row
            .try_get::<Option<i64>, _>("online_until_millis")
            .map_err(sqlx_error)?
            .map(Timestamp);

        if last_seen_at.is_none() && online_until.is_none() {
            return Ok(None);
        }

        Ok(Some(StoredContactPresenceSummary {
            contact_user_id: contact_user_id.clone(),
            last_seen_at,
            online_until,
        }))
    }

    pub async fn save_message(&self, message: StoredMessage) -> StorageResult<()> {
        let message_id = message.message_id.clone();
        let mut tx = self.pool.begin().await.map_err(sqlx_error)?;
        let latest_delete =
            latest_delete_event_for_target_author(&mut tx, &message_id, &message.sender).await?;
        let existing_delete = sqlx::query(
            r#"
            SELECT deleter_user_id, deleted_at_millis, event_message_id
            FROM message_deletes
            WHERE target_message_id = ?
            "#,
        )
        .bind(&message.message_id.0)
        .fetch_optional(&mut *tx)
        .await
        .map_err(sqlx_error)?
        .map(|row| {
            Ok::<_, StorageError>(MaterializedDelete {
                deleter_user_id: UserId(
                    row.try_get::<String, _>("deleter_user_id")
                        .map_err(sqlx_error)?,
                ),
                deleted_at_millis: row.try_get("deleted_at_millis").map_err(sqlx_error)?,
                event_message_id: MessageId(row.try_get("event_message_id").map_err(sqlx_error)?),
            })
        })
        .transpose()?
        .filter(|delete| delete.deleter_user_id == message.sender);
        let applied_delete = latest_delete.as_ref().or(existing_delete.as_ref());
        let deleted_at_millis = applied_delete
            .map(|delete| delete.deleted_at_millis)
            .or(message.deleted_at.map(|timestamp| timestamp.0));
        let delete_event_message_id = applied_delete
            .map(|delete| delete.event_message_id.clone())
            .or(message.delete_event_message_id);
        let is_deleted = applied_delete.is_some() || message.is_deleted;
        let pending_delete = message.pending_delete && !is_deleted;
        let ciphertext = if is_deleted {
            Vec::new()
        } else {
            message.ciphertext
        };
        let reply = if is_deleted { None } else { message.reply };
        let forwarded = if is_deleted { None } else { message.forwarded };

        let query = sqlx::query(
            r#"
            INSERT INTO messages (
                message_id,
                sender,
                recipient,
                ciphertext,
                created_at_millis,
                delivery_status,
                reply_to_message_id,
                reply_author_user_id,
                reply_preview_text,
                reply_file_name,
                forwarded_source_message_id,
                forwarded_source_author_user_id,
                forwarded_source_author_name,
                forwarded_original_sent_at_millis,
                is_deleted,
                pending_delete,
                deleted_at_millis,
                delete_event_message_id
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(message_id) DO UPDATE SET
                sender = excluded.sender,
                recipient = excluded.recipient,
                ciphertext = excluded.ciphertext,
                created_at_millis = excluded.created_at_millis,
                delivery_status = excluded.delivery_status,
                reply_to_message_id = excluded.reply_to_message_id,
                reply_author_user_id = excluded.reply_author_user_id,
                reply_preview_text = excluded.reply_preview_text,
                reply_file_name = excluded.reply_file_name,
                forwarded_source_message_id = excluded.forwarded_source_message_id,
                forwarded_source_author_user_id = excluded.forwarded_source_author_user_id,
                forwarded_source_author_name = excluded.forwarded_source_author_name,
                forwarded_original_sent_at_millis = excluded.forwarded_original_sent_at_millis,
                is_deleted = excluded.is_deleted,
                pending_delete = excluded.pending_delete,
                deleted_at_millis = excluded.deleted_at_millis,
                delete_event_message_id = excluded.delete_event_message_id
            "#,
        )
        .bind(&message_id.0)
        .bind(message.sender.0)
        .bind(message.recipient.0)
        .bind(ciphertext)
        .bind(message.created_at.0)
        .bind(message.delivery_status.as_str())
        .bind(
            reply
                .as_ref()
                .map(|reply| reply.reply_to_message_id.0.clone()),
        )
        .bind(
            reply
                .as_ref()
                .map(|reply| reply.reply_author_user_id.0.clone()),
        )
        .bind(reply.as_ref().map(|reply| reply.reply_preview_text.clone()))
        .bind(
            reply
                .as_ref()
                .and_then(|reply| reply.reply_file_name.clone()),
        )
        .bind(
            forwarded
                .as_ref()
                .map(|forwarded| forwarded.source_message_id.0.clone()),
        )
        .bind(
            forwarded
                .as_ref()
                .map(|forwarded| forwarded.source_author_user_id.0.clone()),
        )
        .bind(
            forwarded
                .as_ref()
                .map(|forwarded| forwarded.source_author_name.clone()),
        )
        .bind(
            forwarded
                .as_ref()
                .map(|forwarded| forwarded.original_sent_at.0),
        )
        .bind(if is_deleted { 1_i64 } else { 0_i64 })
        .bind(if pending_delete { 1_i64 } else { 0_i64 })
        .bind(deleted_at_millis)
        .bind(
            delete_event_message_id
                .as_ref()
                .map(|message_id| message_id.0.clone()),
        );

        query.execute(&mut *tx).await.map_err(sqlx_error)?;

        if let Some(delete) = latest_delete.as_ref() {
            materialize_delete_for_target(&mut tx, &message_id, delete).await?;
        }

        if is_deleted
            && let (Some(deleted_at_millis), Some(delete_event_message_id)) =
                (deleted_at_millis, delete_event_message_id.as_ref())
        {
            redact_message_for_delete(
                &mut tx,
                &message_id,
                deleted_at_millis,
                delete_event_message_id,
            )
            .await?;
        }
        tx.commit().await.map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn get_message(
        &self,
        message_id: &MessageId,
    ) -> StorageResult<Option<StoredMessage>> {
        sqlx::query(
            r#"
            SELECT message_id, sender, recipient, ciphertext, created_at_millis, delivery_status,
                   reply_to_message_id, reply_author_user_id, reply_preview_text, reply_file_name,
                   forwarded_source_message_id, forwarded_source_author_user_id,
                   forwarded_source_author_name, forwarded_original_sent_at_millis,
                   is_deleted, pending_delete, deleted_at_millis, delete_event_message_id
            FROM messages
            WHERE message_id = ?
            "#,
        )
        .bind(&message_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(sqlx_error)?
        .map(stored_message_from_row)
        .transpose()
    }

    pub async fn list_all_messages(&self) -> StorageResult<Vec<StoredMessage>> {
        let rows = sqlx::query(
            r#"
            SELECT message_id, sender, recipient, ciphertext, created_at_millis, delivery_status,
                   reply_to_message_id, reply_author_user_id, reply_preview_text, reply_file_name,
                   forwarded_source_message_id, forwarded_source_author_user_id,
                   forwarded_source_author_name, forwarded_original_sent_at_millis,
                   is_deleted, pending_delete, deleted_at_millis, delete_event_message_id
            FROM messages
            ORDER BY created_at_millis, message_id
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(sqlx_error)?;

        rows.into_iter().map(stored_message_from_row).collect()
    }

    pub async fn update_message_delivery_status(
        &self,
        message_id: &MessageId,
        delivery_status: MessageDeliveryStatus,
    ) -> StorageResult<()> {
        sqlx::query(
            r#"
            UPDATE messages
            SET delivery_status = ?
            WHERE message_id = ?
            "#,
        )
        .bind(delivery_status.as_str())
        .bind(&message_id.0)
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn save_message_edit_event(
        &self,
        event: StoredMessageEditEvent,
    ) -> StorageResult<bool> {
        let mut tx = self.pool.begin().await.map_err(sqlx_error)?;

        let result = sqlx::query(
            r#"
            INSERT OR IGNORE INTO message_edit_events (
                event_message_id,
                target_message_id,
                editor_user_id,
                edit_kind,
                edited_text,
                edited_caption,
                edited_at_millis,
                sender,
                recipient
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(&event.event_message_id.0)
        .bind(&event.target_message_id.0)
        .bind(&event.editor_user_id.0)
        .bind(event.edit_kind.as_str())
        .bind(event.edited_text.as_deref())
        .bind(event.edited_caption.as_deref())
        .bind(event.edited_at.0)
        .bind(&event.sender.0)
        .bind(&event.recipient.0)
        .execute(&mut *tx)
        .await
        .map_err(sqlx_error)?;
        let inserted = result.rows_affected() > 0;

        let latest = sqlx::query(
            r#"
            SELECT event_message_id, editor_user_id, edit_kind, edited_text, edited_caption,
                   edited_at_millis
            FROM message_edit_events
            WHERE target_message_id = ?
            ORDER BY edited_at_millis DESC, event_message_id DESC
            LIMIT 1
            "#,
        )
        .bind(&event.target_message_id.0)
        .fetch_optional(&mut *tx)
        .await
        .map_err(sqlx_error)?;

        if let Some(latest) = latest {
            let latest_event_message_id: String =
                latest.try_get("event_message_id").map_err(sqlx_error)?;

            if latest_event_message_id == event.event_message_id.0 {
                let latest_edited_at_millis: i64 =
                    latest.try_get("edited_at_millis").map_err(sqlx_error)?;
                let delete = sqlx::query(
                    r#"
                    SELECT deleted_at_millis, event_message_id
                    FROM message_deletes
                    WHERE target_message_id = ?
                    "#,
                )
                .bind(&event.target_message_id.0)
                .fetch_optional(&mut *tx)
                .await
                .map_err(sqlx_error)?;

                if delete.is_some() {
                    sqlx::query("DELETE FROM message_edits WHERE target_message_id = ?")
                        .bind(&event.target_message_id.0)
                        .execute(&mut *tx)
                        .await
                        .map_err(sqlx_error)?;
                } else {
                    let latest_editor_user_id: String =
                        latest.try_get("editor_user_id").map_err(sqlx_error)?;
                    let latest_edit_kind: String =
                        latest.try_get("edit_kind").map_err(sqlx_error)?;
                    let latest_edited_text: Option<String> =
                        latest.try_get("edited_text").map_err(sqlx_error)?;
                    let latest_edited_caption: Option<String> =
                        latest.try_get("edited_caption").map_err(sqlx_error)?;

                    sqlx::query(
                        r#"
                        INSERT INTO message_edits (
                            target_message_id,
                            editor_user_id,
                            edit_kind,
                            edited_text,
                            edited_caption,
                            edited_at_millis,
                            event_message_id
                        )
                        VALUES (?, ?, ?, ?, ?, ?, ?)
                        ON CONFLICT(target_message_id) DO UPDATE SET
                            editor_user_id = excluded.editor_user_id,
                            edit_kind = excluded.edit_kind,
                            edited_text = excluded.edited_text,
                            edited_caption = excluded.edited_caption,
                            edited_at_millis = excluded.edited_at_millis,
                            event_message_id = excluded.event_message_id
                        "#,
                    )
                    .bind(&event.target_message_id.0)
                    .bind(latest_editor_user_id)
                    .bind(latest_edit_kind)
                    .bind(latest_edited_text)
                    .bind(latest_edited_caption)
                    .bind(latest_edited_at_millis)
                    .bind(latest_event_message_id)
                    .execute(&mut *tx)
                    .await
                    .map_err(sqlx_error)?;
                }
            }
        }

        tx.commit().await.map_err(sqlx_error)?;

        Ok(inserted)
    }

    pub async fn list_all_message_edit_events(&self) -> StorageResult<Vec<StoredMessageEditEvent>> {
        let rows = sqlx::query(
            r#"
            SELECT event_message_id, target_message_id, editor_user_id, edit_kind, edited_text,
                   edited_caption, edited_at_millis, sender, recipient
            FROM message_edit_events
            ORDER BY edited_at_millis, event_message_id
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(sqlx_error)?;

        rows.into_iter()
            .map(stored_message_edit_event_from_row)
            .collect()
    }

    pub async fn save_message_delete_event(
        &self,
        event: StoredMessageDeleteEvent,
    ) -> StorageResult<bool> {
        let mut tx = self.pool.begin().await.map_err(sqlx_error)?;

        let result = sqlx::query(
            r#"
            INSERT OR IGNORE INTO message_delete_events (
                event_message_id,
                target_message_id,
                deleter_user_id,
                deleted_at_millis,
                sender,
                recipient
            )
            VALUES (?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(&event.event_message_id.0)
        .bind(&event.target_message_id.0)
        .bind(&event.deleter_user_id.0)
        .bind(event.deleted_at.0)
        .bind(&event.sender.0)
        .bind(&event.recipient.0)
        .execute(&mut *tx)
        .await
        .map_err(sqlx_error)?;
        let inserted = result.rows_affected() > 0;

        if let Some(target_sender) =
            target_sender_for_message(&mut tx, &event.target_message_id).await?
            && let Some(latest_delete) = latest_delete_event_for_target_author(
                &mut tx,
                &event.target_message_id,
                &target_sender,
            )
            .await?
        {
            materialize_delete_for_target(&mut tx, &event.target_message_id, &latest_delete)
                .await?;
        }

        tx.commit().await.map_err(sqlx_error)?;

        Ok(inserted)
    }

    pub async fn list_all_message_delete_events(
        &self,
    ) -> StorageResult<Vec<StoredMessageDeleteEvent>> {
        let rows = sqlx::query(
            r#"
            SELECT event_message_id, target_message_id, deleter_user_id, deleted_at_millis,
                   sender, recipient
            FROM message_delete_events
            ORDER BY deleted_at_millis, event_message_id
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(sqlx_error)?;

        rows.into_iter()
            .map(stored_message_delete_event_from_row)
            .collect()
    }

    pub async fn get_message_edit(
        &self,
        target_message_id: &MessageId,
    ) -> StorageResult<Option<StoredMessageEdit>> {
        let Some(row) = sqlx::query(
            r#"
            SELECT target_message_id, editor_user_id, edit_kind, edited_text, edited_caption,
                   edited_at_millis, event_message_id
            FROM message_edits
            WHERE target_message_id = ?
            "#,
        )
        .bind(&target_message_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(sqlx_error)?
        else {
            return Ok(None);
        };

        let edit_kind: String = row.try_get("edit_kind").map_err(sqlx_error)?;
        let edit_kind = match edit_kind.as_str() {
            "text" => StoredMessageEditKind::Text,
            "file_caption" => StoredMessageEditKind::FileCaption,
            _ => {
                return Err(StorageError::Backend(format!(
                    "unknown message edit kind: {edit_kind}"
                )));
            }
        };

        Ok(Some(StoredMessageEdit {
            target_message_id: MessageId(row.try_get("target_message_id").map_err(sqlx_error)?),
            editor_user_id: UserId(row.try_get("editor_user_id").map_err(sqlx_error)?),
            edit_kind,
            edited_text: row.try_get("edited_text").map_err(sqlx_error)?,
            edited_caption: row.try_get("edited_caption").map_err(sqlx_error)?,
            edited_at: Timestamp(row.try_get("edited_at_millis").map_err(sqlx_error)?),
            event_message_id: MessageId(row.try_get("event_message_id").map_err(sqlx_error)?),
        }))
    }

    pub async fn save_message_receipt_event(
        &self,
        event: StoredMessageReceiptEvent,
    ) -> StorageResult<bool> {
        let mut tx = self.pool.begin().await.map_err(sqlx_error)?;

        let result = sqlx::query(
            r#"
            INSERT OR IGNORE INTO message_receipt_events (
                event_message_id,
                receipt_kind,
                receipt_at_millis,
                read_up_to_message_id,
                read_up_to_created_at_millis,
                sender,
                recipient
            )
            VALUES (?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(&event.event_message_id.0)
        .bind(event.receipt_kind.as_str())
        .bind(event.receipt_at.0)
        .bind(event.read_up_to_message_id.as_ref().map(|id| id.0.as_str()))
        .bind(event.read_up_to_created_at.map(|timestamp| timestamp.0))
        .bind(&event.sender.0)
        .bind(&event.recipient.0)
        .execute(&mut *tx)
        .await
        .map_err(sqlx_error)?;
        let inserted = result.rows_affected() > 0;

        for target_message_id in &event.target_message_ids {
            sqlx::query(
                r#"
                INSERT OR IGNORE INTO message_receipt_event_targets (
                    event_message_id,
                    target_message_id
                )
                VALUES (?, ?)
                "#,
            )
            .bind(&event.event_message_id.0)
            .bind(&target_message_id.0)
            .execute(&mut *tx)
            .await
            .map_err(sqlx_error)?;
        }

        match event.receipt_kind {
            StoredMessageReceiptKind::Delivered => {
                for target_message_id in &event.target_message_ids {
                    materialize_delivered_receipt(
                        &mut tx,
                        target_message_id,
                        event.receipt_at,
                        &event.event_message_id,
                    )
                    .await?;
                }
            }
            StoredMessageReceiptKind::Read => {
                if let Some(read_up_to_created_at) = event.read_up_to_created_at {
                    materialize_read_receipt_for_conversation(
                        &mut tx,
                        &event.sender,
                        &event.recipient,
                        read_up_to_created_at,
                        event.receipt_at,
                        &event.event_message_id,
                    )
                    .await?;
                }
            }
        }

        tx.commit().await.map_err(sqlx_error)?;

        Ok(inserted)
    }

    pub async fn list_all_message_receipt_events(
        &self,
    ) -> StorageResult<Vec<StoredMessageReceiptEvent>> {
        let rows = sqlx::query(
            r#"
            SELECT event.event_message_id,
                   event.receipt_kind,
                   event.receipt_at_millis,
                   event.read_up_to_message_id,
                   event.read_up_to_created_at_millis,
                   event.sender,
                   event.recipient,
                   GROUP_CONCAT(target.target_message_id, char(31)) AS target_message_ids
            FROM message_receipt_events event
            LEFT JOIN message_receipt_event_targets target
              ON target.event_message_id = event.event_message_id
            GROUP BY event.event_message_id,
                     event.receipt_kind,
                     event.receipt_at_millis,
                     event.read_up_to_message_id,
                     event.read_up_to_created_at_millis,
                     event.sender,
                     event.recipient
            ORDER BY event.receipt_at_millis, event.event_message_id
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(sqlx_error)?;

        rows.into_iter()
            .map(stored_message_receipt_event_from_row)
            .collect()
    }

    pub async fn get_message_receipt_status(
        &self,
        target_message_id: &MessageId,
    ) -> StorageResult<Option<StoredMessageReceiptStatus>> {
        sqlx::query(
            r#"
            SELECT target_message_id, delivered_at_millis, delivered_event_message_id,
                   read_at_millis, read_event_message_id
            FROM message_receipts
            WHERE target_message_id = ?
            "#,
        )
        .bind(&target_message_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(sqlx_error)?
        .map(message_receipt_status_from_row)
        .transpose()
    }

    pub async fn display_delivery_status_for_message(
        &self,
        message: &StoredMessage,
    ) -> StorageResult<MessageDisplayDeliveryStatus> {
        if message.delivery_status == MessageDeliveryStatus::Failed {
            return Ok(MessageDisplayDeliveryStatus::Failed);
        }

        let Some(receipt) = self.get_message_receipt_status(&message.message_id).await? else {
            return Ok(MessageDisplayDeliveryStatus::Sent);
        };

        if receipt.read_at.is_some() {
            Ok(MessageDisplayDeliveryStatus::Read)
        } else if receipt.delivered_at.is_some() {
            Ok(MessageDisplayDeliveryStatus::Delivered)
        } else {
            Ok(MessageDisplayDeliveryStatus::Sent)
        }
    }

    pub async fn hide_message_locally(
        &self,
        message_id: &MessageId,
        hidden_at: Timestamp,
        reason: &str,
    ) -> StorageResult<()> {
        sqlx::query(
            r#"
            INSERT INTO local_hidden_messages (message_id, hidden_at_millis, reason)
            VALUES (?, ?, ?)
            ON CONFLICT(message_id) DO UPDATE SET
                hidden_at_millis = excluded.hidden_at_millis,
                reason = excluded.reason
            "#,
        )
        .bind(&message_id.0)
        .bind(hidden_at.0)
        .bind(reason)
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn list_all_local_hidden_messages(
        &self,
    ) -> StorageResult<Vec<StoredLocalHiddenMessage>> {
        let rows = sqlx::query(
            r#"
            SELECT message_id, hidden_at_millis, reason
            FROM local_hidden_messages
            ORDER BY hidden_at_millis, message_id
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(sqlx_error)?;

        rows.into_iter()
            .map(|row| {
                Ok(StoredLocalHiddenMessage {
                    message_id: MessageId(row.try_get("message_id").map_err(sqlx_error)?),
                    hidden_at: Timestamp(row.try_get("hidden_at_millis").map_err(sqlx_error)?),
                    reason: row.try_get("reason").map_err(sqlx_error)?,
                })
            })
            .collect()
    }

    pub async fn is_message_locally_hidden(&self, message_id: &MessageId) -> StorageResult<bool> {
        let hidden: Option<i64> = sqlx::query_scalar(
            r#"
            SELECT 1
            FROM local_hidden_messages
            WHERE message_id = ?
            "#,
        )
        .bind(&message_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(hidden.is_some())
    }

    pub async fn mark_message_pending_delete(&self, message_id: &MessageId) -> StorageResult<()> {
        sqlx::query(
            r#"
            UPDATE messages
            SET pending_delete = 1
            WHERE message_id = ?
            "#,
        )
        .bind(&message_id.0)
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn clear_message_pending_delete(&self, message_id: &MessageId) -> StorageResult<()> {
        sqlx::query(
            r#"
            UPDATE messages
            SET pending_delete = 0
            WHERE message_id = ?
            "#,
        )
        .bind(&message_id.0)
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn save_message_reaction_event(
        &self,
        event: StoredReactionEvent,
    ) -> StorageResult<()> {
        let mut tx = self.pool.begin().await.map_err(sqlx_error)?;

        sqlx::query(
            r#"
            INSERT OR IGNORE INTO message_reaction_events (
                event_message_id,
                target_message_id,
                reactor_user_id,
                reaction_key,
                reacted_at_millis,
                sender,
                recipient
            )
            VALUES (?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(&event.event_message_id.0)
        .bind(&event.target_message_id.0)
        .bind(&event.reactor_user_id.0)
        .bind(event.reaction_key.as_deref())
        .bind(event.reacted_at.0)
        .bind(&event.sender.0)
        .bind(&event.recipient.0)
        .execute(&mut *tx)
        .await
        .map_err(sqlx_error)?;

        let latest = sqlx::query(
            r#"
            SELECT event_message_id, reaction_key, reacted_at_millis
            FROM message_reaction_events
            WHERE target_message_id = ? AND reactor_user_id = ?
            ORDER BY reacted_at_millis DESC, event_message_id DESC
            LIMIT 1
            "#,
        )
        .bind(&event.target_message_id.0)
        .bind(&event.reactor_user_id.0)
        .fetch_optional(&mut *tx)
        .await
        .map_err(sqlx_error)?;

        if let Some(latest) = latest {
            let latest_event_message_id: String =
                latest.try_get("event_message_id").map_err(sqlx_error)?;

            if latest_event_message_id == event.event_message_id.0 {
                let latest_reaction_key: Option<String> =
                    latest.try_get("reaction_key").map_err(sqlx_error)?;
                let latest_reacted_at_millis: i64 =
                    latest.try_get("reacted_at_millis").map_err(sqlx_error)?;

                if let Some(reaction_key) = latest_reaction_key {
                    sqlx::query(
                        r#"
                        INSERT INTO message_reactions (
                            target_message_id,
                            reactor_user_id,
                            reaction_key,
                            reacted_at_millis,
                            event_message_id
                        )
                        VALUES (?, ?, ?, ?, ?)
                        ON CONFLICT(target_message_id, reactor_user_id) DO UPDATE SET
                            reaction_key = excluded.reaction_key,
                            reacted_at_millis = excluded.reacted_at_millis,
                            event_message_id = excluded.event_message_id
                        "#,
                    )
                    .bind(&event.target_message_id.0)
                    .bind(&event.reactor_user_id.0)
                    .bind(reaction_key)
                    .bind(latest_reacted_at_millis)
                    .bind(latest_event_message_id)
                    .execute(&mut *tx)
                    .await
                    .map_err(sqlx_error)?;
                } else {
                    sqlx::query(
                        r#"
                        DELETE FROM message_reactions
                        WHERE target_message_id = ? AND reactor_user_id = ?
                        "#,
                    )
                    .bind(&event.target_message_id.0)
                    .bind(&event.reactor_user_id.0)
                    .execute(&mut *tx)
                    .await
                    .map_err(sqlx_error)?;
                }
            }
        }

        tx.commit().await.map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn list_all_message_reaction_events(
        &self,
    ) -> StorageResult<Vec<StoredReactionEvent>> {
        let rows = sqlx::query(
            r#"
            SELECT event_message_id, target_message_id, reactor_user_id, reaction_key,
                   reacted_at_millis, sender, recipient
            FROM message_reaction_events
            ORDER BY reacted_at_millis, event_message_id
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(sqlx_error)?;

        rows.into_iter()
            .map(stored_reaction_event_from_row)
            .collect()
    }

    pub async fn list_reaction_summaries_for_messages(
        &self,
        message_ids: &[MessageId],
        local_user_id: &UserId,
    ) -> StorageResult<Vec<StoredReactionSummary>> {
        if message_ids.is_empty() {
            return Ok(Vec::new());
        }

        let mut builder: QueryBuilder<Sqlite> = QueryBuilder::new(
            r#"
            SELECT target_message_id, reaction_key, reactor_user_id
            FROM message_reactions
            WHERE target_message_id IN (
            "#,
        );
        let mut separated = builder.separated(", ");
        for message_id in message_ids {
            separated.push_bind(&message_id.0);
        }
        separated.push_unseparated(
            r#")
            ORDER BY target_message_id, reaction_key, reactor_user_id
            "#,
        );

        let rows = builder
            .build()
            .fetch_all(&self.pool)
            .await
            .map_err(sqlx_error)?;
        let mut grouped: BTreeMap<(String, String), Vec<UserId>> = BTreeMap::new();

        for row in rows {
            let target_message_id: String = row.try_get("target_message_id").map_err(sqlx_error)?;
            let reaction_key: String = row.try_get("reaction_key").map_err(sqlx_error)?;
            let reactor_user_id: String = row.try_get("reactor_user_id").map_err(sqlx_error)?;

            grouped
                .entry((target_message_id, reaction_key))
                .or_default()
                .push(UserId(reactor_user_id));
        }

        Ok(grouped
            .into_iter()
            .map(|((target_message_id, reaction_key), mut user_ids)| {
                user_ids.sort_by(|left, right| left.0.cmp(&right.0));
                let reacted_by_local_user = user_ids.iter().any(|user_id| user_id == local_user_id);

                StoredReactionSummary {
                    target_message_id: MessageId(target_message_id),
                    reaction_key,
                    count: user_ids.len(),
                    reacted_by_local_user,
                    user_ids,
                }
            })
            .collect())
    }

    pub async fn list_messages_for_conversation(
        &self,
        local_user_id: &UserId,
        contact_user_id: &UserId,
    ) -> StorageResult<Vec<StoredMessage>> {
        let rows = sqlx::query(
            r#"
            SELECT message_id, sender, recipient, ciphertext, created_at_millis, delivery_status,
                   reply_to_message_id, reply_author_user_id, reply_preview_text, reply_file_name,
                   forwarded_source_message_id, forwarded_source_author_user_id,
                   forwarded_source_author_name, forwarded_original_sent_at_millis,
                   is_deleted, pending_delete, deleted_at_millis, delete_event_message_id
            FROM messages
            WHERE ((sender = ? AND recipient = ?) OR (sender = ? AND recipient = ?))
              AND is_deleted = 0
              AND pending_delete = 0
              AND NOT EXISTS (
                  SELECT 1 FROM local_hidden_messages hidden
                  WHERE hidden.message_id = messages.message_id
              )
            ORDER BY created_at_millis, message_id
            "#,
        )
        .bind(&local_user_id.0)
        .bind(&contact_user_id.0)
        .bind(&contact_user_id.0)
        .bind(&local_user_id.0)
        .fetch_all(&self.pool)
        .await
        .map_err(sqlx_error)?;

        rows.into_iter().map(stored_message_from_row).collect()
    }

    pub async fn list_latest_messages_for_conversation(
        &self,
        local_user_id: &UserId,
        contact_user_id: &UserId,
        limit: u32,
    ) -> StorageResult<Vec<StoredMessage>> {
        let mut messages = self
            .list_latest_messages_for_direction(local_user_id, contact_user_id, limit)
            .await?;
        messages.extend(
            self.list_latest_messages_for_direction(contact_user_id, local_user_id, limit)
                .await?,
        );

        Ok(newest_messages_ascending(messages, limit))
    }

    async fn list_latest_messages_for_direction(
        &self,
        sender: &UserId,
        recipient: &UserId,
        limit: u32,
    ) -> StorageResult<Vec<StoredMessage>> {
        let rows = sqlx::query(
            r#"
            SELECT message_id, sender, recipient, ciphertext, created_at_millis, delivery_status,
                   reply_to_message_id, reply_author_user_id, reply_preview_text, reply_file_name,
                   forwarded_source_message_id, forwarded_source_author_user_id,
                   forwarded_source_author_name, forwarded_original_sent_at_millis,
                   is_deleted, pending_delete, deleted_at_millis, delete_event_message_id
            FROM messages INDEXED BY messages_sender_recipient_time_idx
            WHERE sender = ? AND recipient = ?
              AND messages.is_deleted = 0
              AND messages.pending_delete = 0
              AND NOT EXISTS (
                  SELECT 1 FROM local_hidden_messages hidden
                  WHERE hidden.message_id = messages.message_id
              )
            ORDER BY created_at_millis DESC, message_id DESC
            LIMIT ?
            "#,
        )
        .bind(&sender.0)
        .bind(&recipient.0)
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await
        .map_err(sqlx_error)?;

        stored_messages_from_rows(rows)
    }

    pub async fn list_messages_before_cursor(
        &self,
        local_user_id: &UserId,
        contact_user_id: &UserId,
        before: &MessageCursor,
        limit: u32,
    ) -> StorageResult<Vec<StoredMessage>> {
        let mut messages = self
            .list_messages_before_cursor_for_direction(
                local_user_id,
                contact_user_id,
                before,
                limit,
            )
            .await?;
        messages.extend(
            self.list_messages_before_cursor_for_direction(
                contact_user_id,
                local_user_id,
                before,
                limit,
            )
            .await?,
        );

        Ok(newest_messages_ascending(messages, limit))
    }

    async fn list_messages_before_cursor_for_direction(
        &self,
        sender: &UserId,
        recipient: &UserId,
        before: &MessageCursor,
        limit: u32,
    ) -> StorageResult<Vec<StoredMessage>> {
        let rows = sqlx::query(
            r#"
            SELECT message_id, sender, recipient, ciphertext, created_at_millis, delivery_status,
                   reply_to_message_id, reply_author_user_id, reply_preview_text, reply_file_name,
                   forwarded_source_message_id, forwarded_source_author_user_id,
                   forwarded_source_author_name, forwarded_original_sent_at_millis,
                   is_deleted, pending_delete, deleted_at_millis, delete_event_message_id
            FROM messages INDEXED BY messages_sender_recipient_time_idx
            WHERE sender = ? AND recipient = ?
              AND messages.is_deleted = 0
              AND messages.pending_delete = 0
              AND NOT EXISTS (
                  SELECT 1 FROM local_hidden_messages hidden
                  WHERE hidden.message_id = messages.message_id
              )
              AND (created_at_millis, message_id) < (?, ?)
            ORDER BY created_at_millis DESC, message_id DESC
            LIMIT ?
            "#,
        )
        .bind(&sender.0)
        .bind(&recipient.0)
        .bind(before.created_at.0)
        .bind(&before.message_id.0)
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await
        .map_err(sqlx_error)?;

        stored_messages_from_rows(rows)
    }

    pub async fn list_messages_after_cursor(
        &self,
        local_user_id: &UserId,
        contact_user_id: &UserId,
        after: &MessageCursor,
        limit: u32,
    ) -> StorageResult<Vec<StoredMessage>> {
        let mut messages = self
            .list_messages_after_cursor_for_direction(local_user_id, contact_user_id, after, limit)
            .await?;
        messages.extend(
            self.list_messages_after_cursor_for_direction(
                contact_user_id,
                local_user_id,
                after,
                limit,
            )
            .await?,
        );

        Ok(earliest_messages_ascending(messages, limit))
    }

    async fn list_messages_after_cursor_for_direction(
        &self,
        sender: &UserId,
        recipient: &UserId,
        after: &MessageCursor,
        limit: u32,
    ) -> StorageResult<Vec<StoredMessage>> {
        let rows = sqlx::query(
            r#"
            SELECT message_id, sender, recipient, ciphertext, created_at_millis, delivery_status,
                   reply_to_message_id, reply_author_user_id, reply_preview_text, reply_file_name,
                   forwarded_source_message_id, forwarded_source_author_user_id,
                   forwarded_source_author_name, forwarded_original_sent_at_millis,
                   is_deleted, pending_delete, deleted_at_millis, delete_event_message_id
            FROM messages INDEXED BY messages_sender_recipient_time_idx
            WHERE sender = ? AND recipient = ?
              AND messages.is_deleted = 0
              AND messages.pending_delete = 0
              AND NOT EXISTS (
                  SELECT 1 FROM local_hidden_messages hidden
                  WHERE hidden.message_id = messages.message_id
              )
              AND (created_at_millis, message_id) > (?, ?)
            ORDER BY created_at_millis ASC, message_id ASC
            LIMIT ?
            "#,
        )
        .bind(&sender.0)
        .bind(&recipient.0)
        .bind(after.created_at.0)
        .bind(&after.message_id.0)
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await
        .map_err(sqlx_error)?;

        stored_messages_from_rows(rows)
    }

    pub async fn search_messages_in_conversation(
        &self,
        local_user_id: &UserId,
        contact_user_id: &UserId,
        query: &str,
        before: Option<&MessageCursor>,
        limit: u32,
    ) -> StorageResult<Vec<MessageSearchResult>> {
        let Some(pattern) = escaped_like_pattern(query) else {
            return Ok(Vec::new());
        };
        if limit == 0 {
            return Ok(Vec::new());
        }

        let before_created_at = before.map(|cursor| cursor.created_at.0);
        let before_message_id = before.map(|cursor| cursor.message_id.0.as_str());
        let rows = sqlx::query(
            r#"
            SELECT
                m.message_id,
                ? AS contact_user_id,
                m.sender AS sender_user_id,
                m.recipient AS recipient_user_id,
                m.created_at_millis,
                CAST(m.ciphertext AS TEXT) AS preview_text,
                MIN(CASE
                    WHEN fi.file_name LIKE ? ESCAPE '\' COLLATE NOCASE THEN fi.file_name
                END) AS matched_file_name,
                MIN(ft.transfer_id) AS file_transfer_id
            FROM messages m
            LEFT JOIN file_transfers ft ON ft.message_id = m.message_id
            LEFT JOIN file_items fi ON fi.transfer_id = ft.transfer_id
            WHERE ((m.sender = ? AND m.recipient = ?) OR (m.sender = ? AND m.recipient = ?))
              AND m.is_deleted = 0
              AND m.pending_delete = 0
              AND NOT EXISTS (
                  SELECT 1 FROM local_hidden_messages hidden
                  WHERE hidden.message_id = m.message_id
              )
              AND (
                  CAST(m.ciphertext AS TEXT) LIKE ? ESCAPE '\' COLLATE NOCASE
                  OR fi.file_name LIKE ? ESCAPE '\' COLLATE NOCASE
                  OR ft.caption LIKE ? ESCAPE '\' COLLATE NOCASE
              )
              AND (? IS NULL OR (m.created_at_millis, m.message_id) < (?, ?))
            GROUP BY m.message_id, m.sender, m.recipient, m.ciphertext, m.created_at_millis
            ORDER BY m.created_at_millis DESC, contact_user_id DESC, m.message_id DESC
            LIMIT ?
            "#,
        )
        .bind(&contact_user_id.0)
        .bind(&pattern)
        .bind(&local_user_id.0)
        .bind(&contact_user_id.0)
        .bind(&contact_user_id.0)
        .bind(&local_user_id.0)
        .bind(&pattern)
        .bind(&pattern)
        .bind(&pattern)
        .bind(before_created_at)
        .bind(before_created_at)
        .bind(before_message_id)
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await
        .map_err(sqlx_error)?;

        rows.into_iter()
            .map(message_search_result_from_row)
            .collect()
    }

    pub async fn search_messages_across_conversations(
        &self,
        local_user_id: &UserId,
        query: &str,
        before: Option<&MessageSearchCursor>,
        limit: u32,
    ) -> StorageResult<Vec<MessageSearchResult>> {
        let Some(pattern) = escaped_like_pattern(query) else {
            return Ok(Vec::new());
        };
        if limit == 0 {
            return Ok(Vec::new());
        }

        let before_created_at = before.map(|cursor| cursor.created_at.0);
        let before_contact_user_id = before.map(|cursor| cursor.contact_user_id.0.as_str());
        let before_message_id = before.map(|cursor| cursor.message_id.0.as_str());
        let rows = sqlx::query(
            r#"
            SELECT
                m.message_id,
                CASE WHEN m.sender = ? THEN m.recipient ELSE m.sender END AS contact_user_id,
                m.sender AS sender_user_id,
                m.recipient AS recipient_user_id,
                m.created_at_millis,
                CAST(m.ciphertext AS TEXT) AS preview_text,
                MIN(CASE
                    WHEN fi.file_name LIKE ? ESCAPE '\' COLLATE NOCASE THEN fi.file_name
                END) AS matched_file_name,
                MIN(ft.transfer_id) AS file_transfer_id
            FROM messages m
            LEFT JOIN file_transfers ft ON ft.message_id = m.message_id
            LEFT JOIN file_items fi ON fi.transfer_id = ft.transfer_id
            WHERE (m.sender = ? OR m.recipient = ?)
              AND m.is_deleted = 0
              AND m.pending_delete = 0
              AND NOT EXISTS (
                  SELECT 1 FROM local_hidden_messages hidden
                  WHERE hidden.message_id = m.message_id
              )
              AND (
                  CAST(m.ciphertext AS TEXT) LIKE ? ESCAPE '\' COLLATE NOCASE
                  OR fi.file_name LIKE ? ESCAPE '\' COLLATE NOCASE
                  OR ft.caption LIKE ? ESCAPE '\' COLLATE NOCASE
              )
              AND (
                  ? IS NULL
                  OR (
                      m.created_at_millis,
                      CASE WHEN m.sender = ? THEN m.recipient ELSE m.sender END,
                      m.message_id
                  ) < (?, ?, ?)
              )
            GROUP BY m.message_id, m.sender, m.recipient, m.ciphertext, m.created_at_millis
            ORDER BY m.created_at_millis DESC, contact_user_id DESC, m.message_id DESC
            LIMIT ?
            "#,
        )
        .bind(&local_user_id.0)
        .bind(&pattern)
        .bind(&local_user_id.0)
        .bind(&local_user_id.0)
        .bind(&pattern)
        .bind(&pattern)
        .bind(&pattern)
        .bind(before_created_at)
        .bind(&local_user_id.0)
        .bind(before_created_at)
        .bind(before_contact_user_id)
        .bind(before_message_id)
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await
        .map_err(sqlx_error)?;

        rows.into_iter()
            .map(message_search_result_from_row)
            .collect()
    }

    pub async fn find_last_editable_sent_message(
        &self,
        local_user_id: &UserId,
        contact_user_id: &UserId,
    ) -> StorageResult<Option<StoredMessage>> {
        sqlx::query(
            r#"
            SELECT m.message_id, m.sender, m.recipient, m.ciphertext, m.created_at_millis,
                   m.delivery_status, m.reply_to_message_id, m.reply_author_user_id,
                   m.reply_preview_text, m.reply_file_name, m.forwarded_source_message_id,
                   m.forwarded_source_author_user_id, m.forwarded_source_author_name,
                   m.forwarded_original_sent_at_millis, m.is_deleted, m.pending_delete,
                   m.deleted_at_millis, m.delete_event_message_id
            FROM messages m
            WHERE m.sender = ?
              AND m.recipient = ?
              AND m.delivery_status = 'sent'
              AND m.is_deleted = 0
              AND m.pending_delete = 0
              AND NOT EXISTS (
                  SELECT 1 FROM local_hidden_messages hidden
                  WHERE hidden.message_id = m.message_id
              )
              AND NOT EXISTS (
                  SELECT 1
                  FROM file_transfers failed_ft
                  WHERE failed_ft.message_id = m.message_id
                    AND failed_ft.status = 'failed'
              )
              AND (
                  LENGTH(m.ciphertext) > 0
                  OR EXISTS (
                      SELECT 1
                      FROM file_transfers ft
                      WHERE ft.message_id = m.message_id
                  )
              )
            ORDER BY m.created_at_millis DESC, m.message_id DESC
            LIMIT 1
            "#,
        )
        .bind(&local_user_id.0)
        .bind(&contact_user_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(sqlx_error)?
        .map(stored_message_from_row)
        .transpose()
    }

    pub async fn latest_visible_message_from_sender_before(
        &self,
        sender: &UserId,
        recipient: &UserId,
        created_at_or_before: Timestamp,
    ) -> StorageResult<Option<StoredMessage>> {
        sqlx::query(
            r#"
            SELECT m.message_id, m.sender, m.recipient, m.ciphertext, m.created_at_millis,
                   m.delivery_status, m.reply_to_message_id, m.reply_author_user_id,
                   m.reply_preview_text, m.reply_file_name, m.forwarded_source_message_id,
                   m.forwarded_source_author_user_id, m.forwarded_source_author_name,
                   m.forwarded_original_sent_at_millis, m.is_deleted, m.pending_delete,
                   m.deleted_at_millis, m.delete_event_message_id
            FROM messages m INDEXED BY messages_sender_recipient_time_idx
            WHERE m.sender = ?
              AND m.recipient = ?
              AND m.delivery_status = 'sent'
              AND m.is_deleted = 0
              AND m.pending_delete = 0
              AND m.created_at_millis <= ?
              AND NOT EXISTS (
                  SELECT 1 FROM local_hidden_messages hidden
                  WHERE hidden.message_id = m.message_id
              )
            ORDER BY m.created_at_millis DESC, m.message_id DESC
            LIMIT 1
            "#,
        )
        .bind(&sender.0)
        .bind(&recipient.0)
        .bind(created_at_or_before.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(sqlx_error)?
        .map(stored_message_from_row)
        .transpose()
    }

    pub async fn mark_conversation_read(
        &self,
        contact_user_id: &UserId,
        read_at: Timestamp,
    ) -> StorageResult<()> {
        sqlx::query(
            r#"
            INSERT INTO conversation_states (contact_user_id, last_read_at_millis)
            VALUES (?, ?)
            ON CONFLICT(contact_user_id) DO UPDATE SET
                last_read_at_millis = MAX(
                    conversation_states.last_read_at_millis,
                    excluded.last_read_at_millis
                )
            "#,
        )
        .bind(&contact_user_id.0)
        .bind(read_at.0)
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn list_all_conversation_read_states(
        &self,
    ) -> StorageResult<Vec<StoredConversationReadState>> {
        let rows = sqlx::query(
            r#"
            SELECT contact_user_id, last_read_at_millis
            FROM conversation_states
            ORDER BY contact_user_id
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(sqlx_error)?;

        rows.into_iter()
            .map(|row| {
                Ok(StoredConversationReadState {
                    contact_user_id: UserId(row.try_get("contact_user_id").map_err(sqlx_error)?),
                    last_read_at: Timestamp(
                        row.try_get("last_read_at_millis").map_err(sqlx_error)?,
                    ),
                })
            })
            .collect()
    }

    pub async fn list_contact_conversation_summaries(
        &self,
        local_user_id: &UserId,
        now: Timestamp,
    ) -> StorageResult<Vec<ContactConversationSummary>> {
        let rows = sqlx::query(
            r#"
            WITH message_candidates AS (
                SELECT
                    CASE WHEN latest.sender = ? THEN latest.recipient ELSE latest.sender END
                        AS contact_user_id,
                    latest.ciphertext AS preview_text,
                    latest.created_at_millis AS event_at_millis,
                    latest.message_id AS event_id,
                    CASE WHEN latest.sender = ? THEN 1 ELSE 0 END AS is_outgoing,
                    ROW_NUMBER() OVER (
                        PARTITION BY CASE
                            WHEN latest.sender = ? THEN latest.recipient
                            ELSE latest.sender
                        END
                        ORDER BY latest.created_at_millis DESC, latest.message_id DESC
                    ) AS row_number
                FROM messages latest
                WHERE (latest.sender = ? OR latest.recipient = ?)
                  AND latest.is_deleted = 0
                  AND latest.pending_delete = 0
                  AND NOT EXISTS (
                      SELECT 1 FROM local_hidden_messages hidden
                      WHERE hidden.message_id = latest.message_id
                  )
            ),
            latest_messages AS (
                SELECT contact_user_id, preview_text, event_at_millis, event_id, is_outgoing
                FROM message_candidates
                WHERE row_number = 1
            ),
            call_candidates AS (
                SELECT
                    call_id,
                    contact_user_id,
                    direction,
                    status,
                    end_reason,
                    COALESCE(ended_at_millis, answered_at_millis, started_at_millis)
                        AS event_at_millis,
                    CASE WHEN direction = 'outgoing' THEN 1 ELSE 0 END AS is_outgoing,
                    CASE
                        WHEN answered_at_millis IS NOT NULL
                         AND ended_at_millis IS NOT NULL
                         AND ended_at_millis >= answered_at_millis
                        THEN ended_at_millis - answered_at_millis
                        ELSE NULL
                    END AS duration_ms,
                    ROW_NUMBER() OVER (
                        PARTITION BY contact_user_id
                        ORDER BY COALESCE(
                            ended_at_millis,
                            answered_at_millis,
                            started_at_millis
                        ) DESC, call_id DESC
                    ) AS row_number
                FROM call_sessions
            ),
            latest_calls AS (
                SELECT
                    call_id,
                    contact_user_id,
                    direction,
                    status,
                    end_reason,
                    event_at_millis,
                    is_outgoing,
                    duration_ms
                FROM call_candidates
                WHERE row_number = 1
            )
            SELECT
                c.user_id,
                c.display_name,
                c.public_key,
                c.encryption_public_key,
                c.trusted_at_millis,
                cp.avatar_hash,
                cp.avatar_mime_type,
                cp.avatar_cache_bytes AS avatar_bytes,
                (
                    SELECT COUNT(*)
                    FROM messages unread
                    WHERE unread.sender = c.user_id
                      AND unread.recipient = ?
                      AND unread.is_deleted = 0
                      AND unread.pending_delete = 0
                      AND NOT EXISTS (
                          SELECT 1 FROM local_hidden_messages hidden
                          WHERE hidden.message_id = unread.message_id
                      )
                      AND unread.created_at_millis > COALESCE(cs.last_read_at_millis, -1)
                ) AS unread_count,
                CASE
                    WHEN lc.event_at_millis IS NOT NULL
                     AND (
                        lm.event_at_millis IS NULL
                        OR lc.event_at_millis > lm.event_at_millis
                     )
                    THEN CAST(printf(
                        'HOGNET_CALL_PREVIEW|direction=%s|status=%s|reason=%s|duration_ms=%s',
                        lc.direction,
                        lc.status,
                        COALESCE(lc.end_reason, ''),
                        COALESCE(CAST(lc.duration_ms AS TEXT), '')
                    ) AS BLOB)
                    ELSE lm.preview_text
                END AS last_message_text,
                CASE
                    WHEN lc.event_at_millis IS NOT NULL
                     AND (
                        lm.event_at_millis IS NULL
                        OR lc.event_at_millis > lm.event_at_millis
                     )
                    THEN lc.event_at_millis
                    ELSE lm.event_at_millis
                END AS last_message_at_millis,
                CASE
                    WHEN lc.event_at_millis IS NOT NULL
                     AND (
                        lm.event_at_millis IS NULL
                        OR lc.event_at_millis > lm.event_at_millis
                     )
                    THEN lc.call_id
                    ELSE lm.event_id
                END AS last_message_id,
                CASE
                    WHEN lc.event_at_millis IS NOT NULL
                     AND (
                        lm.event_at_millis IS NULL
                        OR lc.event_at_millis > lm.event_at_millis
                     )
                    THEN lc.is_outgoing
                    ELSE lm.is_outgoing
                END AS last_message_is_outgoing,
                (
                    SELECT MAX(presence.last_seen_at_millis)
                    FROM contact_presence_devices presence
                    WHERE presence.contact_user_id = c.user_id
                ) AS last_seen_at_millis,
                (
                    SELECT MAX(CASE
                                   WHEN presence.online_until_millis > ? THEN presence.online_until_millis
                                   ELSE NULL
                               END)
                    FROM contact_presence_devices presence
                    WHERE presence.contact_user_id = c.user_id
                ) AS online_until_millis
            FROM contacts c
            LEFT JOIN conversation_states cs ON cs.contact_user_id = c.user_id
            LEFT JOIN contact_profiles cp ON cp.contact_user_id = c.user_id
            LEFT JOIN latest_messages lm ON lm.contact_user_id = c.user_id
            LEFT JOIN latest_calls lc ON lc.contact_user_id = c.user_id
            ORDER BY COALESCE(last_message_at_millis, c.trusted_at_millis) DESC, c.user_id
            "#,
        )
        .bind(&local_user_id.0)
        .bind(&local_user_id.0)
        .bind(&local_user_id.0)
        .bind(&local_user_id.0)
        .bind(&local_user_id.0)
        .bind(&local_user_id.0)
        .bind(now.0)
        .fetch_all(&self.pool)
        .await
        .map_err(sqlx_error)?;

        rows.into_iter()
            .map(|row| {
                let last_message_text = row
                    .try_get::<Option<Vec<u8>>, _>("last_message_text")
                    .map_err(sqlx_error)?
                    .map(|bytes| {
                        String::from_utf8(bytes)
                            .map_err(|error| StorageError::Backend(error.to_string()))
                    })
                    .transpose()?;
                let last_message_at = row
                    .try_get::<Option<i64>, _>("last_message_at_millis")
                    .map_err(sqlx_error)?
                    .map(Timestamp);
                let last_message_id = row
                    .try_get::<Option<String>, _>("last_message_id")
                    .map_err(sqlx_error)?
                    .map(MessageId);
                let last_message_is_outgoing = row
                    .try_get::<Option<i64>, _>("last_message_is_outgoing")
                    .map_err(sqlx_error)?
                    .unwrap_or(0)
                    != 0;
                let last_seen_at = row
                    .try_get::<Option<i64>, _>("last_seen_at_millis")
                    .map_err(sqlx_error)?
                    .map(Timestamp);
                let online_until = row
                    .try_get::<Option<i64>, _>("online_until_millis")
                    .map_err(sqlx_error)?
                    .map(Timestamp);
                let unread_count: i64 = row.try_get("unread_count").map_err(sqlx_error)?;

                Ok(ContactConversationSummary {
                    contact: Contact {
                        user_id: UserId(row.try_get("user_id").map_err(sqlx_error)?),
                        display_name: row.try_get("display_name").map_err(sqlx_error)?,
                        public_key: row.try_get("public_key").map_err(sqlx_error)?,
                        encryption_public_key: row
                            .try_get("encryption_public_key")
                            .map_err(sqlx_error)?,
                        trusted_at: Timestamp(
                            row.try_get("trusted_at_millis").map_err(sqlx_error)?,
                        ),
                    },
                    avatar_hash: row.try_get("avatar_hash").map_err(sqlx_error)?,
                    avatar_mime_type: row.try_get("avatar_mime_type").map_err(sqlx_error)?,
                    avatar_bytes: row.try_get("avatar_bytes").map_err(sqlx_error)?,
                    last_seen_at,
                    online_until,
                    unread_count: usize::try_from(unread_count)
                        .map_err(|error| StorageError::Backend(error.to_string()))?,
                    last_message_text,
                    last_message_at,
                    last_message_id,
                    last_message_is_outgoing,
                })
            })
            .collect()
    }

    pub async fn save_file_transfer(&self, transfer: StoredFileTransfer) -> StorageResult<()> {
        sqlx::query(
            r#"
            INSERT INTO file_transfers (
                transfer_id,
                message_id,
                sender,
                recipient,
                direction,
                status,
                presentation,
                caption,
                total_size,
                created_at_millis,
                ready_at_millis,
                expires_at_millis,
                relay_targets_json
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(transfer_id) DO UPDATE SET
                message_id = excluded.message_id,
                sender = excluded.sender,
                recipient = excluded.recipient,
                direction = excluded.direction,
                status = excluded.status,
                presentation = excluded.presentation,
                caption = excluded.caption,
                total_size = excluded.total_size,
                created_at_millis = excluded.created_at_millis,
                ready_at_millis = excluded.ready_at_millis,
                expires_at_millis = excluded.expires_at_millis,
                relay_targets_json = excluded.relay_targets_json
            "#,
        )
        .bind(transfer.transfer_id.0)
        .bind(transfer.message_id.0)
        .bind(transfer.sender.0)
        .bind(transfer.recipient.0)
        .bind(transfer.direction.as_str())
        .bind(transfer.status.as_str())
        .bind(transfer.presentation)
        .bind(transfer.caption)
        .bind(i64::try_from(transfer.total_size).map_err(int_error)?)
        .bind(transfer.created_at.0)
        .bind(transfer.ready_at.map(|timestamp| timestamp.0))
        .bind(transfer.expires_at.map(|timestamp| timestamp.0))
        .bind(transfer.relay_targets_json)
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn get_file_transfer(
        &self,
        transfer_id: &FileTransferId,
    ) -> StorageResult<Option<StoredFileTransfer>> {
        sqlx::query(
            r#"
            SELECT transfer_id, message_id, sender, recipient, direction, status, presentation,
                   caption, total_size, created_at_millis, ready_at_millis, expires_at_millis,
                   relay_targets_json
            FROM file_transfers
            WHERE transfer_id = ?
            "#,
        )
        .bind(&transfer_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(sqlx_error)?
        .map(stored_file_transfer_from_row)
        .transpose()
    }

    pub async fn get_file_transfer_for_message(
        &self,
        message_id: &MessageId,
    ) -> StorageResult<Option<StoredFileTransfer>> {
        sqlx::query(
            r#"
            SELECT transfer_id, message_id, sender, recipient, direction, status, presentation,
                   caption, total_size, created_at_millis, ready_at_millis, expires_at_millis,
                   relay_targets_json
            FROM file_transfers
            WHERE message_id = ?
            "#,
        )
        .bind(&message_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(sqlx_error)?
        .map(stored_file_transfer_from_row)
        .transpose()
    }

    pub async fn delete_file_transfer_for_message(
        &self,
        message_id: &MessageId,
    ) -> StorageResult<()> {
        let mut tx = self.pool.begin().await.map_err(sqlx_error)?;

        sqlx::query(
            r#"
            DELETE FROM file_chunks
            WHERE file_id IN (
                SELECT file_id
                FROM file_items
                WHERE transfer_id IN (
                    SELECT transfer_id FROM file_transfers WHERE message_id = ?
                )
            )
            "#,
        )
        .bind(&message_id.0)
        .execute(&mut *tx)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            DELETE FROM voice_message_metadata
            WHERE file_id IN (
                SELECT file_id
                FROM file_items
                WHERE transfer_id IN (
                    SELECT transfer_id FROM file_transfers WHERE message_id = ?
                )
            )
            "#,
        )
        .bind(&message_id.0)
        .execute(&mut *tx)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            DELETE FROM video_note_message_metadata
            WHERE file_id IN (
                SELECT file_id
                FROM file_items
                WHERE transfer_id IN (
                    SELECT transfer_id FROM file_transfers WHERE message_id = ?
                )
            )
            "#,
        )
        .bind(&message_id.0)
        .execute(&mut *tx)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            DELETE FROM file_items
            WHERE transfer_id IN (
                SELECT transfer_id FROM file_transfers WHERE message_id = ?
            )
            "#,
        )
        .bind(&message_id.0)
        .execute(&mut *tx)
        .await
        .map_err(sqlx_error)?;

        sqlx::query("DELETE FROM file_transfers WHERE message_id = ?")
            .bind(&message_id.0)
            .execute(&mut *tx)
            .await
            .map_err(sqlx_error)?;

        tx.commit().await.map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn list_ready_incoming_file_transfers_for_auto_download(
        &self,
        local_user_id: &UserId,
        max_total_size: u64,
        voice_max_total_size: u64,
        video_note_max_total_size: u64,
        limit: u32,
    ) -> StorageResult<Vec<StoredFileTransfer>> {
        let rows = sqlx::query(
            r#"
            SELECT transfer_id, message_id, sender, recipient, direction, status, presentation,
                   caption, total_size, created_at_millis, ready_at_millis, expires_at_millis,
                   relay_targets_json
            FROM file_transfers
            WHERE recipient = ?
              AND direction = 'incoming'
              AND status = 'ready'
              AND total_size <= CASE
                  WHEN presentation = 'video_note'
                    OR EXISTS (
                        SELECT 1
                        FROM file_items video_note_items
                        WHERE video_note_items.transfer_id = file_transfers.transfer_id
                          AND video_note_items.presentation = 'video_note'
                    )
                  THEN ?
                  WHEN presentation = 'voice'
                    OR EXISTS (
                        SELECT 1
                        FROM file_items voice_items
                        WHERE voice_items.transfer_id = file_transfers.transfer_id
                          AND voice_items.presentation = 'voice'
                    )
                  THEN ?
                  ELSE ?
              END
              AND EXISTS (
                  SELECT 1
                  FROM file_items
                  WHERE file_items.transfer_id = file_transfers.transfer_id
                    AND local_path IS NULL
              )
            ORDER BY COALESCE(ready_at_millis, created_at_millis), transfer_id
            LIMIT ?
            "#,
        )
        .bind(&local_user_id.0)
        .bind(i64::try_from(video_note_max_total_size).unwrap_or(i64::MAX))
        .bind(i64::try_from(voice_max_total_size).unwrap_or(i64::MAX))
        .bind(i64::try_from(max_total_size).unwrap_or(i64::MAX))
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await
        .map_err(sqlx_error)?;

        rows.into_iter()
            .map(stored_file_transfer_from_row)
            .collect()
    }

    pub async fn list_all_file_transfers(&self) -> StorageResult<Vec<StoredFileTransfer>> {
        let rows = sqlx::query(
            r#"
            SELECT transfer_id, message_id, sender, recipient, direction, status, presentation,
                   caption, total_size, created_at_millis, ready_at_millis, expires_at_millis,
                   relay_targets_json
            FROM file_transfers
            ORDER BY created_at_millis, transfer_id
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(sqlx_error)?;

        rows.into_iter()
            .map(stored_file_transfer_from_row)
            .collect()
    }

    pub async fn save_file_item(&self, item: StoredFileItem) -> StorageResult<()> {
        sqlx::query(
            r#"
            INSERT INTO file_items (
                file_id,
                transfer_id,
                file_name,
                mime_type,
                presentation,
                size,
                file_hash,
                local_path,
                status,
                file_key
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(file_id) DO UPDATE SET
                transfer_id = excluded.transfer_id,
                file_name = excluded.file_name,
                mime_type = excluded.mime_type,
                presentation = excluded.presentation,
                size = excluded.size,
                file_hash = excluded.file_hash,
                local_path = excluded.local_path,
                status = excluded.status,
                file_key = excluded.file_key
            "#,
        )
        .bind(item.file_id.0)
        .bind(item.transfer_id.0)
        .bind(item.file_name)
        .bind(item.mime_type)
        .bind(item.presentation)
        .bind(i64::try_from(item.size).map_err(int_error)?)
        .bind(item.file_hash)
        .bind(item.local_path)
        .bind(item.status.as_str())
        .bind(item.file_key)
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn save_file_item_with_voice_metadata(
        &self,
        item: StoredFileItem,
        voice: Option<StoredVoiceMessageMetadata>,
    ) -> StorageResult<()> {
        self.save_file_item_with_media_metadata(item, voice, None)
            .await
    }

    pub async fn save_file_item_with_media_metadata(
        &self,
        item: StoredFileItem,
        voice: Option<StoredVoiceMessageMetadata>,
        video_note: Option<StoredVideoNoteMessageMetadata>,
    ) -> StorageResult<()> {
        if voice
            .as_ref()
            .is_some_and(|metadata| metadata.file_id != item.file_id)
        {
            return Err(StorageError::Backend(
                "voice metadata file_id must match file item".to_owned(),
            ));
        }
        if video_note
            .as_ref()
            .is_some_and(|metadata| metadata.file_id != item.file_id)
        {
            return Err(StorageError::Backend(
                "video note metadata file_id must match file item".to_owned(),
            ));
        }

        let mut tx = self.pool.begin().await.map_err(sqlx_error)?;
        let file_id = item.file_id.clone();
        sqlx::query(
            r#"
            INSERT INTO file_items (
                file_id,
                transfer_id,
                file_name,
                mime_type,
                presentation,
                size,
                file_hash,
                local_path,
                status,
                file_key
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(file_id) DO UPDATE SET
                transfer_id = excluded.transfer_id,
                file_name = excluded.file_name,
                mime_type = excluded.mime_type,
                presentation = excluded.presentation,
                size = excluded.size,
                file_hash = excluded.file_hash,
                local_path = excluded.local_path,
                status = excluded.status,
                file_key = excluded.file_key
            "#,
        )
        .bind(item.file_id.0)
        .bind(item.transfer_id.0)
        .bind(item.file_name)
        .bind(item.mime_type)
        .bind(item.presentation)
        .bind(i64::try_from(item.size).map_err(int_error)?)
        .bind(item.file_hash)
        .bind(item.local_path)
        .bind(item.status.as_str())
        .bind(item.file_key)
        .execute(&mut *tx)
        .await
        .map_err(sqlx_error)?;

        if let Some(metadata) = voice {
            sqlx::query(
                r#"
                INSERT INTO voice_message_metadata (file_id, duration_millis, waveform)
                VALUES (?, ?, ?)
                ON CONFLICT(file_id) DO UPDATE SET
                    duration_millis = excluded.duration_millis,
                    waveform = excluded.waveform
                "#,
            )
            .bind(&metadata.file_id.0)
            .bind(i64::from(metadata.duration_millis))
            .bind(metadata.waveform)
            .execute(&mut *tx)
            .await
            .map_err(sqlx_error)?;
        } else {
            sqlx::query("DELETE FROM voice_message_metadata WHERE file_id = ?")
                .bind(&file_id.0)
                .execute(&mut *tx)
                .await
                .map_err(sqlx_error)?;
        }

        if let Some(metadata) = video_note {
            sqlx::query(
                r#"
                INSERT INTO video_note_message_metadata (
                    file_id,
                    duration_millis,
                    width,
                    height,
                    thumbnail_mime_type,
                    thumbnail_width,
                    thumbnail_height,
                    thumbnail_bytes,
                    thumbnail_hash
                )
                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
                ON CONFLICT(file_id) DO UPDATE SET
                    duration_millis = excluded.duration_millis,
                    width = excluded.width,
                    height = excluded.height,
                    thumbnail_mime_type = excluded.thumbnail_mime_type,
                    thumbnail_width = excluded.thumbnail_width,
                    thumbnail_height = excluded.thumbnail_height,
                    thumbnail_bytes = excluded.thumbnail_bytes,
                    thumbnail_hash = excluded.thumbnail_hash
                "#,
            )
            .bind(&metadata.file_id.0)
            .bind(i64::from(metadata.duration_millis))
            .bind(i64::from(metadata.width))
            .bind(i64::from(metadata.height))
            .bind(metadata.thumbnail_mime_type)
            .bind(i64::from(metadata.thumbnail_width))
            .bind(i64::from(metadata.thumbnail_height))
            .bind(metadata.thumbnail_bytes)
            .bind(metadata.thumbnail_hash)
            .execute(&mut *tx)
            .await
            .map_err(sqlx_error)?;
        } else {
            sqlx::query("DELETE FROM video_note_message_metadata WHERE file_id = ?")
                .bind(&file_id.0)
                .execute(&mut *tx)
                .await
                .map_err(sqlx_error)?;
        }

        tx.commit().await.map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn save_voice_message_metadata(
        &self,
        metadata: StoredVoiceMessageMetadata,
    ) -> StorageResult<()> {
        sqlx::query(
            r#"
            INSERT INTO voice_message_metadata (file_id, duration_millis, waveform)
            VALUES (?, ?, ?)
            ON CONFLICT(file_id) DO UPDATE SET
                duration_millis = excluded.duration_millis,
                waveform = excluded.waveform
            "#,
        )
        .bind(metadata.file_id.0)
        .bind(i64::from(metadata.duration_millis))
        .bind(metadata.waveform)
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn get_voice_message_metadata(
        &self,
        file_id: &FileId,
    ) -> StorageResult<Option<StoredVoiceMessageMetadata>> {
        let row = sqlx::query(
            r#"
            SELECT file_id, duration_millis, waveform
            FROM voice_message_metadata
            WHERE file_id = ?
            "#,
        )
        .bind(&file_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(sqlx_error)?;

        row.map(|row| {
            let duration_millis: i64 = row.try_get("duration_millis").map_err(sqlx_error)?;
            Ok(StoredVoiceMessageMetadata {
                file_id: FileId(row.try_get("file_id").map_err(sqlx_error)?),
                duration_millis: u32::try_from(duration_millis).map_err(int_error)?,
                waveform: row.try_get("waveform").map_err(sqlx_error)?,
            })
        })
        .transpose()
    }

    pub async fn save_video_note_message_metadata(
        &self,
        metadata: StoredVideoNoteMessageMetadata,
    ) -> StorageResult<()> {
        sqlx::query(
            r#"
            INSERT INTO video_note_message_metadata (
                file_id,
                duration_millis,
                width,
                height,
                thumbnail_mime_type,
                thumbnail_width,
                thumbnail_height,
                thumbnail_bytes,
                thumbnail_hash
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(file_id) DO UPDATE SET
                duration_millis = excluded.duration_millis,
                width = excluded.width,
                height = excluded.height,
                thumbnail_mime_type = excluded.thumbnail_mime_type,
                thumbnail_width = excluded.thumbnail_width,
                thumbnail_height = excluded.thumbnail_height,
                thumbnail_bytes = excluded.thumbnail_bytes,
                thumbnail_hash = excluded.thumbnail_hash
            "#,
        )
        .bind(metadata.file_id.0)
        .bind(i64::from(metadata.duration_millis))
        .bind(i64::from(metadata.width))
        .bind(i64::from(metadata.height))
        .bind(metadata.thumbnail_mime_type)
        .bind(i64::from(metadata.thumbnail_width))
        .bind(i64::from(metadata.thumbnail_height))
        .bind(metadata.thumbnail_bytes)
        .bind(metadata.thumbnail_hash)
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn get_video_note_message_metadata(
        &self,
        file_id: &FileId,
    ) -> StorageResult<Option<StoredVideoNoteMessageMetadata>> {
        let row = sqlx::query(
            r#"
            SELECT file_id,
                   duration_millis,
                   width,
                   height,
                   thumbnail_mime_type,
                   thumbnail_width,
                   thumbnail_height,
                   thumbnail_bytes,
                   thumbnail_hash
            FROM video_note_message_metadata
            WHERE file_id = ?
            "#,
        )
        .bind(&file_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(sqlx_error)?;

        row.map(|row| {
            let duration_millis: i64 = row.try_get("duration_millis").map_err(sqlx_error)?;
            let width: i64 = row.try_get("width").map_err(sqlx_error)?;
            let height: i64 = row.try_get("height").map_err(sqlx_error)?;
            let thumbnail_width: i64 = row.try_get("thumbnail_width").map_err(sqlx_error)?;
            let thumbnail_height: i64 = row.try_get("thumbnail_height").map_err(sqlx_error)?;
            Ok(StoredVideoNoteMessageMetadata {
                file_id: FileId(row.try_get("file_id").map_err(sqlx_error)?),
                duration_millis: u32::try_from(duration_millis).map_err(int_error)?,
                width: u16::try_from(width).map_err(int_error)?,
                height: u16::try_from(height).map_err(int_error)?,
                thumbnail_mime_type: row.try_get("thumbnail_mime_type").map_err(sqlx_error)?,
                thumbnail_width: u16::try_from(thumbnail_width).map_err(int_error)?,
                thumbnail_height: u16::try_from(thumbnail_height).map_err(int_error)?,
                thumbnail_bytes: row.try_get("thumbnail_bytes").map_err(sqlx_error)?,
                thumbnail_hash: row.try_get("thumbnail_hash").map_err(sqlx_error)?,
            })
        })
        .transpose()
    }

    pub async fn list_file_items(
        &self,
        transfer_id: &FileTransferId,
    ) -> StorageResult<Vec<StoredFileItem>> {
        let rows = sqlx::query(
            r#"
            SELECT file_id, transfer_id, file_name, mime_type, presentation, size, file_hash,
                   local_path, status, file_key
            FROM file_items
            WHERE transfer_id = ?
            ORDER BY file_id
            "#,
        )
        .bind(&transfer_id.0)
        .fetch_all(&self.pool)
        .await
        .map_err(sqlx_error)?;

        rows.into_iter().map(stored_file_item_from_row).collect()
    }

    pub async fn list_all_file_items(&self) -> StorageResult<Vec<StoredFileItem>> {
        let rows = sqlx::query(
            r#"
            SELECT file_id, transfer_id, file_name, mime_type, presentation, size, file_hash,
                   local_path, status, file_key
            FROM file_items
            ORDER BY transfer_id, file_id
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(sqlx_error)?;

        rows.into_iter().map(stored_file_item_from_row).collect()
    }

    pub async fn save_file_chunk(&self, chunk: StoredFileChunk) -> StorageResult<()> {
        sqlx::query(
            r#"
            INSERT INTO file_chunks (
                file_id,
                chunk_index,
                blob_id,
                relay_id,
                size,
                plaintext_hash,
                ciphertext_hash,
                status,
                nonce
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(file_id, chunk_index) DO UPDATE SET
                blob_id = excluded.blob_id,
                relay_id = excluded.relay_id,
                size = excluded.size,
                plaintext_hash = excluded.plaintext_hash,
                ciphertext_hash = excluded.ciphertext_hash,
                status = excluded.status,
                nonce = excluded.nonce
            "#,
        )
        .bind(chunk.file_id.0)
        .bind(i64::from(chunk.chunk_index))
        .bind(chunk.blob_id.0)
        .bind(chunk.relay_id.map(|relay_id| relay_id.0))
        .bind(i64::from(chunk.size))
        .bind(chunk.plaintext_hash)
        .bind(chunk.ciphertext_hash)
        .bind(chunk.status.as_str())
        .bind(chunk.nonce)
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn list_file_chunks(&self, file_id: &FileId) -> StorageResult<Vec<StoredFileChunk>> {
        let rows = sqlx::query(
            r#"
            SELECT file_id, chunk_index, blob_id, relay_id, size, plaintext_hash, ciphertext_hash,
                   status, nonce
            FROM file_chunks
            WHERE file_id = ?
            ORDER BY chunk_index
            "#,
        )
        .bind(&file_id.0)
        .fetch_all(&self.pool)
        .await
        .map_err(sqlx_error)?;

        rows.into_iter().map(stored_file_chunk_from_row).collect()
    }

    pub async fn list_all_voice_message_metadata(
        &self,
    ) -> StorageResult<Vec<StoredVoiceMessageMetadata>> {
        let rows = sqlx::query(
            r#"
            SELECT file_id, duration_millis, waveform
            FROM voice_message_metadata
            ORDER BY file_id
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(sqlx_error)?;

        rows.into_iter()
            .map(stored_voice_message_metadata_from_row)
            .collect()
    }

    pub async fn list_all_video_note_message_metadata(
        &self,
    ) -> StorageResult<Vec<StoredVideoNoteMessageMetadata>> {
        let rows = sqlx::query(
            r#"
            SELECT file_id,
                   duration_millis,
                   width,
                   height,
                   thumbnail_mime_type,
                   thumbnail_width,
                   thumbnail_height,
                   thumbnail_bytes,
                   thumbnail_hash
            FROM video_note_message_metadata
            ORDER BY file_id
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(sqlx_error)?;

        rows.into_iter()
            .map(stored_video_note_message_metadata_from_row)
            .collect()
    }

    pub async fn list_all_file_chunks(&self) -> StorageResult<Vec<StoredFileChunk>> {
        let rows = sqlx::query(
            r#"
            SELECT file_id, chunk_index, blob_id, relay_id, size, plaintext_hash, ciphertext_hash,
                   status, nonce
            FROM file_chunks
            ORDER BY file_id, chunk_index
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(sqlx_error)?;

        rows.into_iter().map(stored_file_chunk_from_row).collect()
    }

    pub async fn update_file_transfer_status(
        &self,
        transfer_id: &FileTransferId,
        status: FileTransferStatus,
    ) -> StorageResult<()> {
        sqlx::query(
            r#"
            UPDATE file_transfers
            SET status = ?
            WHERE transfer_id = ?
            "#,
        )
        .bind(status.as_str())
        .bind(&transfer_id.0)
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn mark_file_item_stored_local(
        &self,
        file_id: &FileId,
        local_path: impl AsRef<str>,
        status: FileItemStatus,
    ) -> StorageResult<()> {
        sqlx::query(
            r#"
            UPDATE file_items
            SET local_path = ?, status = ?
            WHERE file_id = ?
            "#,
        )
        .bind(local_path.as_ref())
        .bind(status.as_str())
        .bind(&file_id.0)
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn archive_file_chunks(&self, file_id: &FileId) -> StorageResult<()> {
        sqlx::query(
            r#"
            UPDATE file_chunks
            SET status = ?
            WHERE file_id = ?
            "#,
        )
        .bind(FileChunkStatus::Archived.as_str())
        .bind(&file_id.0)
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn delete_network_state(&self) -> StorageResult<()> {
        sqlx::query("DELETE FROM route_query_reverse_routes")
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;
        sqlx::query("DELETE FROM route_query_seen")
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;
        sqlx::query("DELETE FROM node_endpoint_scores")
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;
        sqlx::query("DELETE FROM node_scores")
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;
        sqlx::query("DELETE FROM node_gossip_seen")
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;
        sqlx::query("DELETE FROM node_descriptor_sources")
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;
        sqlx::query("DELETE FROM node_descriptors")
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;
        sqlx::query("DELETE FROM user_route_advertisements")
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;
        sqlx::query("DELETE FROM local_route_policy")
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;
        sqlx::query("DELETE FROM file_chunks")
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;
        sqlx::query("DELETE FROM voice_message_metadata")
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;
        sqlx::query("DELETE FROM video_note_message_metadata")
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;
        sqlx::query("DELETE FROM file_items")
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;
        sqlx::query("DELETE FROM file_transfers")
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;
        sqlx::query("DELETE FROM call_signal_events")
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;
        sqlx::query("DELETE FROM call_sessions")
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;
        sqlx::query("DELETE FROM message_reactions")
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;
        sqlx::query("DELETE FROM message_reaction_events")
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;
        sqlx::query("DELETE FROM message_edits")
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;
        sqlx::query("DELETE FROM message_edit_events")
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;
        sqlx::query("DELETE FROM message_deletes")
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;
        sqlx::query("DELETE FROM message_delete_events")
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;
        sqlx::query("DELETE FROM local_hidden_messages")
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;
        sqlx::query("DELETE FROM contact_profiles")
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;
        sqlx::query("DELETE FROM profile_update_deliveries")
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;
        sqlx::query("DELETE FROM contact_presence_devices")
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;
        sqlx::query("DELETE FROM local_profile_state")
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;
        sqlx::query("DELETE FROM local_presence_settings")
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;
        sqlx::query("DELETE FROM contacts")
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;
        sqlx::query("DELETE FROM relay_descriptors")
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;
        sqlx::query("DELETE FROM messages")
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;
        sqlx::query("DELETE FROM conversation_states")
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;

        Ok(())
    }

    async fn migrate(&self) -> StorageResult<()> {
        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS identity_vaults (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                vault_json TEXT NOT NULL,
                updated_at_millis INTEGER NOT NULL
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS contacts (
                user_id TEXT PRIMARY KEY,
                display_name TEXT NOT NULL,
                public_key BLOB NOT NULL DEFAULT X'',
                encryption_public_key BLOB NOT NULL DEFAULT X'',
                trusted_at_millis INTEGER NOT NULL
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;
        self.ensure_column("contacts", "public_key", "BLOB NOT NULL DEFAULT X''")
            .await?;
        self.ensure_column(
            "contacts",
            "encryption_public_key",
            "BLOB NOT NULL DEFAULT X''",
        )
        .await?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS relay_descriptors (
                relay_id TEXT PRIMARY KEY,
                descriptor_json TEXT NOT NULL,
                updated_at_millis INTEGER NOT NULL
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        self.migrate_routing_tables().await?;
        self.migrate_call_tables().await?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS messages (
                message_id TEXT PRIMARY KEY,
                sender TEXT NOT NULL,
                recipient TEXT NOT NULL,
                ciphertext BLOB NOT NULL,
                created_at_millis INTEGER NOT NULL,
                delivery_status TEXT NOT NULL DEFAULT 'sent'
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;
        self.ensure_column(
            "messages",
            "delivery_status",
            "TEXT NOT NULL DEFAULT 'sent'",
        )
        .await?;
        self.ensure_column("messages", "reply_to_message_id", "TEXT")
            .await?;
        self.ensure_column("messages", "reply_author_user_id", "TEXT")
            .await?;
        self.ensure_column("messages", "reply_preview_text", "TEXT")
            .await?;
        self.ensure_column("messages", "reply_file_name", "TEXT")
            .await?;
        self.ensure_column("messages", "forwarded_source_message_id", "TEXT")
            .await?;
        self.ensure_column("messages", "forwarded_source_author_user_id", "TEXT")
            .await?;
        self.ensure_column("messages", "forwarded_source_author_name", "TEXT")
            .await?;
        self.ensure_column("messages", "forwarded_original_sent_at_millis", "INTEGER")
            .await?;
        self.ensure_column("messages", "is_deleted", "INTEGER NOT NULL DEFAULT 0")
            .await?;
        self.ensure_column("messages", "pending_delete", "INTEGER NOT NULL DEFAULT 0")
            .await?;
        self.ensure_column("messages", "deleted_at_millis", "INTEGER")
            .await?;
        self.ensure_column("messages", "delete_event_message_id", "TEXT")
            .await?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS message_reaction_events (
                event_message_id TEXT PRIMARY KEY,
                target_message_id TEXT NOT NULL,
                reactor_user_id TEXT NOT NULL,
                reaction_key TEXT,
                reacted_at_millis INTEGER NOT NULL,
                sender TEXT NOT NULL,
                recipient TEXT NOT NULL
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS message_reactions (
                target_message_id TEXT NOT NULL,
                reactor_user_id TEXT NOT NULL,
                reaction_key TEXT NOT NULL,
                reacted_at_millis INTEGER NOT NULL,
                event_message_id TEXT NOT NULL,
                PRIMARY KEY (target_message_id, reactor_user_id)
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS message_edit_events (
                event_message_id TEXT PRIMARY KEY,
                target_message_id TEXT NOT NULL,
                editor_user_id TEXT NOT NULL,
                edit_kind TEXT NOT NULL,
                edited_text TEXT NULL,
                edited_caption TEXT NULL,
                edited_at_millis INTEGER NOT NULL,
                sender TEXT NOT NULL,
                recipient TEXT NOT NULL
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS message_edits (
                target_message_id TEXT PRIMARY KEY,
                editor_user_id TEXT NOT NULL,
                edit_kind TEXT NOT NULL,
                edited_text TEXT NULL,
                edited_caption TEXT NULL,
                edited_at_millis INTEGER NOT NULL,
                event_message_id TEXT NOT NULL
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS message_delete_events (
                event_message_id TEXT PRIMARY KEY,
                target_message_id TEXT NOT NULL,
                deleter_user_id TEXT NOT NULL,
                deleted_at_millis INTEGER NOT NULL,
                sender TEXT NOT NULL,
                recipient TEXT NOT NULL
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS message_deletes (
                target_message_id TEXT PRIMARY KEY,
                deleter_user_id TEXT NOT NULL,
                deleted_at_millis INTEGER NOT NULL,
                event_message_id TEXT NOT NULL
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS local_hidden_messages (
                message_id TEXT PRIMARY KEY,
                hidden_at_millis INTEGER NOT NULL,
                reason TEXT NOT NULL
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS message_receipt_events (
                event_message_id TEXT PRIMARY KEY,
                receipt_kind TEXT NOT NULL,
                receipt_at_millis INTEGER NOT NULL,
                read_up_to_message_id TEXT,
                read_up_to_created_at_millis INTEGER,
                sender TEXT NOT NULL,
                recipient TEXT NOT NULL
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS message_receipt_event_targets (
                event_message_id TEXT NOT NULL,
                target_message_id TEXT NOT NULL,
                PRIMARY KEY (event_message_id, target_message_id)
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS message_receipts (
                target_message_id TEXT PRIMARY KEY,
                delivered_at_millis INTEGER,
                delivered_event_message_id TEXT,
                read_at_millis INTEGER,
                read_event_message_id TEXT
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS local_profile_state (
                local_user_id TEXT PRIMARY KEY,
                profile_version INTEGER NOT NULL,
                display_name TEXT NOT NULL,
                avatar_hash BLOB,
                avatar_mime_type TEXT,
                avatar_bytes BLOB,
                avatar_width INTEGER,
                avatar_height INTEGER,
                updated_at_millis INTEGER NOT NULL
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS contact_profiles (
                contact_user_id TEXT PRIMARY KEY,
                profile_version INTEGER NOT NULL,
                display_name TEXT NOT NULL,
                avatar_hash BLOB,
                avatar_mime_type TEXT,
                avatar_width INTEGER,
                avatar_height INTEGER,
                avatar_ref_json TEXT,
                avatar_cache_bytes BLOB,
                avatar_cached_at_millis INTEGER,
                updated_at_millis INTEGER NOT NULL,
                source_event_message_id TEXT NOT NULL
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS profile_update_deliveries (
                contact_user_id TEXT PRIMARY KEY,
                profile_version INTEGER NOT NULL,
                avatar_hash BLOB,
                avatar_ref_json TEXT,
                state TEXT NOT NULL,
                attempt_count INTEGER NOT NULL,
                last_sent_at_millis INTEGER,
                next_retry_at_millis INTEGER,
                acked_at_millis INTEGER
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS local_presence_settings (
                local_user_id TEXT PRIMARY KEY,
                presence_policy TEXT NOT NULL,
                online_policy TEXT NOT NULL,
                updated_at_millis INTEGER NOT NULL
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS contact_presence_devices (
                contact_user_id TEXT NOT NULL,
                device_id TEXT NOT NULL,
                presence_seq INTEGER NOT NULL,
                last_seen_at_millis INTEGER,
                online_until_millis INTEGER,
                updated_at_millis INTEGER NOT NULL,
                source_event_message_id TEXT NOT NULL,
                PRIMARY KEY (contact_user_id, device_id)
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE INDEX IF NOT EXISTS message_reaction_events_target_reactor_idx
            ON message_reaction_events (
                target_message_id,
                reactor_user_id,
                reacted_at_millis,
                event_message_id
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE INDEX IF NOT EXISTS message_reactions_target_idx
            ON message_reactions (target_message_id, reaction_key)
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE INDEX IF NOT EXISTS message_edit_events_target_idx
            ON message_edit_events (target_message_id, edited_at_millis, event_message_id)
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE INDEX IF NOT EXISTS message_delete_events_target_idx
            ON message_delete_events (target_message_id, deleted_at_millis, event_message_id)
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE INDEX IF NOT EXISTS message_receipt_events_sender_recipient_idx
            ON message_receipt_events (
                sender,
                recipient,
                receipt_kind,
                receipt_at_millis,
                event_message_id
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE INDEX IF NOT EXISTS message_receipt_event_targets_target_idx
            ON message_receipt_event_targets (target_message_id)
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE INDEX IF NOT EXISTS profile_update_deliveries_due_idx
            ON profile_update_deliveries (state, next_retry_at_millis, contact_user_id)
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE INDEX IF NOT EXISTS contact_presence_devices_contact_idx
            ON contact_presence_devices (contact_user_id, online_until_millis, last_seen_at_millis)
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE INDEX IF NOT EXISTS messages_sender_recipient_time_idx
            ON messages (sender, recipient, created_at_millis, message_id)
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE INDEX IF NOT EXISTS messages_recipient_sender_time_idx
            ON messages (recipient, sender, created_at_millis, message_id)
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS file_transfers (
                transfer_id TEXT PRIMARY KEY,
                message_id TEXT NOT NULL,
                sender TEXT NOT NULL,
                recipient TEXT NOT NULL,
                direction TEXT NOT NULL,
                status TEXT NOT NULL,
                presentation TEXT NOT NULL,
                caption TEXT,
                total_size INTEGER NOT NULL,
                created_at_millis INTEGER NOT NULL,
                ready_at_millis INTEGER,
                expires_at_millis INTEGER,
                relay_targets_json TEXT
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;
        self.ensure_column("file_transfers", "caption", "TEXT")
            .await?;
        self.ensure_column("file_transfers", "relay_targets_json", "TEXT")
            .await?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS file_items (
                file_id TEXT PRIMARY KEY,
                transfer_id TEXT NOT NULL,
                file_name TEXT NOT NULL,
                mime_type TEXT NOT NULL,
                presentation TEXT NOT NULL,
                size INTEGER NOT NULL,
                file_hash BLOB NOT NULL,
                local_path TEXT,
                status TEXT NOT NULL,
                file_key BLOB,
                FOREIGN KEY(transfer_id) REFERENCES file_transfers(transfer_id)
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;
        self.ensure_column("file_items", "file_key", "BLOB").await?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS voice_message_metadata (
                file_id TEXT PRIMARY KEY,
                duration_millis INTEGER NOT NULL,
                waveform BLOB NOT NULL
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS video_note_message_metadata (
                file_id TEXT PRIMARY KEY,
                duration_millis INTEGER NOT NULL,
                width INTEGER NOT NULL,
                height INTEGER NOT NULL,
                thumbnail_mime_type TEXT NOT NULL,
                thumbnail_width INTEGER NOT NULL,
                thumbnail_height INTEGER NOT NULL,
                thumbnail_bytes BLOB NOT NULL,
                thumbnail_hash BLOB NOT NULL
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS file_chunks (
                file_id TEXT NOT NULL,
                chunk_index INTEGER NOT NULL,
                blob_id TEXT NOT NULL,
                relay_id TEXT,
                size INTEGER NOT NULL,
                plaintext_hash BLOB NOT NULL,
                ciphertext_hash BLOB NOT NULL,
                status TEXT NOT NULL,
                nonce BLOB,
                PRIMARY KEY(file_id, chunk_index),
                FOREIGN KEY(file_id) REFERENCES file_items(file_id)
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;
        self.ensure_column("file_chunks", "nonce", "BLOB").await?;

        sqlx::query(
            r#"
            CREATE INDEX IF NOT EXISTS file_transfers_message_idx
            ON file_transfers (message_id)
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE INDEX IF NOT EXISTS file_items_transfer_idx
            ON file_items (transfer_id)
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS conversation_states (
                contact_user_id TEXT PRIMARY KEY,
                last_read_at_millis INTEGER NOT NULL
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    async fn ensure_column(
        &self,
        table: &str,
        column: &str,
        definition: &str,
    ) -> StorageResult<()> {
        let pragma = format!("PRAGMA table_info({table})");
        let rows = sqlx::query(&pragma)
            .fetch_all(&self.pool)
            .await
            .map_err(sqlx_error)?;
        let exists = rows.iter().any(|row| {
            row.try_get::<String, _>("name")
                .map(|name| name == column)
                .unwrap_or(false)
        });

        if !exists {
            let alter = format!("ALTER TABLE {table} ADD COLUMN {column} {definition}");
            sqlx::query(&alter)
                .execute(&self.pool)
                .await
                .map_err(sqlx_error)?;
        }

        Ok(())
    }
}

async fn table_has_rows(pool: &SqlitePool, table: &str) -> StorageResult<bool> {
    let sql = format!("SELECT EXISTS(SELECT 1 FROM {table} LIMIT 1)");
    let has_rows: i64 = sqlx::query_scalar(&sql)
        .fetch_one(pool)
        .await
        .map_err(sqlx_error)?;

    Ok(has_rows != 0)
}

async fn table_has_rows_tx(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    table: &str,
) -> StorageResult<bool> {
    let sql = format!("SELECT EXISTS(SELECT 1 FROM {table} LIMIT 1)");
    let has_rows: i64 = sqlx::query_scalar(&sql)
        .fetch_one(&mut **tx)
        .await
        .map_err(sqlx_error)?;

    Ok(has_rows != 0)
}

async fn restore_backup_snapshot_tx(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    snapshot: BackupRestoreSnapshot,
    imported_at_millis: i64,
) -> StorageResult<()> {
    for table in BACKUP_RESTORE_STATE_TABLES {
        if table_has_rows_tx(&mut *tx, table).await? {
            return Err(StorageError::BackupRestoreTargetNotEmpty);
        }
    }

    save_identity_vault_tx(&mut *tx, snapshot.identity_vault_json, imported_at_millis).await?;

    if let Some(profile) = snapshot.local_profile {
        save_local_profile_tx(&mut *tx, profile).await?;
    }
    for contact in snapshot.contacts {
        save_contact_tx(&mut *tx, contact).await?;
    }
    for profile in snapshot.contact_profiles {
        save_contact_profile_tx(&mut *tx, profile).await?;
    }
    for relay in snapshot.relay_descriptors {
        save_relay_descriptor_tx(&mut *tx, relay, imported_at_millis).await?;
    }
    for descriptor in snapshot.node_descriptors {
        save_node_descriptor_tx(&mut *tx, descriptor, imported_at_millis).await?;
    }
    for source in snapshot.node_descriptor_sources {
        record_node_descriptor_source_tx(&mut *tx, source).await?;
    }
    for policy in snapshot.local_route_policies {
        save_local_route_policy_tx(&mut *tx, policy).await?;
    }
    for stored in snapshot.user_route_advertisements {
        save_user_route_advertisement_tx(&mut *tx, stored).await?;
    }
    for settings in snapshot.local_presence_settings {
        save_local_presence_settings_tx(&mut *tx, settings).await?;
    }

    Ok(())
}

async fn restore_backup_messages_tx(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    messages: BackupRestoreMessagesSnapshot,
) -> StorageResult<()> {
    for message in messages.messages {
        save_backup_message_tx(&mut *tx, message).await?;
    }
    for transfer in messages.file_transfers {
        save_backup_file_transfer_tx(&mut *tx, transfer).await?;
    }
    for item in messages.file_items {
        save_backup_file_item_tx(&mut *tx, item).await?;
    }
    for metadata in messages.voice_message_metadata {
        save_backup_voice_message_metadata_tx(&mut *tx, metadata).await?;
    }
    for metadata in messages.video_note_message_metadata {
        save_backup_video_note_message_metadata_tx(&mut *tx, metadata).await?;
    }
    for chunk in messages.file_chunks {
        save_backup_file_chunk_tx(&mut *tx, chunk).await?;
    }
    for event in messages.reaction_events {
        save_backup_message_reaction_event_tx(&mut *tx, event).await?;
    }
    for event in messages.edit_events {
        save_backup_message_edit_event_tx(&mut *tx, event).await?;
    }
    for event in messages.delete_events {
        save_backup_message_delete_event_tx(&mut *tx, event).await?;
    }
    for event in messages.receipt_events {
        save_backup_message_receipt_event_tx(&mut *tx, event).await?;
    }
    for hidden in messages.local_hidden_messages {
        hide_message_locally_tx(&mut *tx, hidden).await?;
    }
    for read_state in messages.conversation_read_states {
        mark_conversation_read_tx(&mut *tx, read_state).await?;
    }

    Ok(())
}

async fn save_backup_message_tx(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    message: StoredMessage,
) -> StorageResult<()> {
    let reply = message.reply;
    let forwarded = message.forwarded;
    sqlx::query(
        r#"
        INSERT INTO messages (
            message_id,
            sender,
            recipient,
            ciphertext,
            created_at_millis,
            delivery_status,
            reply_to_message_id,
            reply_author_user_id,
            reply_preview_text,
            reply_file_name,
            forwarded_source_message_id,
            forwarded_source_author_user_id,
            forwarded_source_author_name,
            forwarded_original_sent_at_millis,
            is_deleted,
            pending_delete,
            deleted_at_millis,
            delete_event_message_id
        )
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        ON CONFLICT(message_id) DO UPDATE SET
            sender = excluded.sender,
            recipient = excluded.recipient,
            ciphertext = excluded.ciphertext,
            created_at_millis = excluded.created_at_millis,
            delivery_status = excluded.delivery_status,
            reply_to_message_id = excluded.reply_to_message_id,
            reply_author_user_id = excluded.reply_author_user_id,
            reply_preview_text = excluded.reply_preview_text,
            reply_file_name = excluded.reply_file_name,
            forwarded_source_message_id = excluded.forwarded_source_message_id,
            forwarded_source_author_user_id = excluded.forwarded_source_author_user_id,
            forwarded_source_author_name = excluded.forwarded_source_author_name,
            forwarded_original_sent_at_millis = excluded.forwarded_original_sent_at_millis,
            is_deleted = excluded.is_deleted,
            pending_delete = excluded.pending_delete,
            deleted_at_millis = excluded.deleted_at_millis,
            delete_event_message_id = excluded.delete_event_message_id
        "#,
    )
    .bind(message.message_id.0)
    .bind(message.sender.0)
    .bind(message.recipient.0)
    .bind(message.ciphertext)
    .bind(message.created_at.0)
    .bind(message.delivery_status.as_str())
    .bind(
        reply
            .as_ref()
            .map(|reply| reply.reply_to_message_id.0.clone()),
    )
    .bind(
        reply
            .as_ref()
            .map(|reply| reply.reply_author_user_id.0.clone()),
    )
    .bind(reply.as_ref().map(|reply| reply.reply_preview_text.clone()))
    .bind(
        reply
            .as_ref()
            .and_then(|reply| reply.reply_file_name.clone()),
    )
    .bind(
        forwarded
            .as_ref()
            .map(|forwarded| forwarded.source_message_id.0.clone()),
    )
    .bind(
        forwarded
            .as_ref()
            .map(|forwarded| forwarded.source_author_user_id.0.clone()),
    )
    .bind(
        forwarded
            .as_ref()
            .map(|forwarded| forwarded.source_author_name.clone()),
    )
    .bind(
        forwarded
            .as_ref()
            .map(|forwarded| forwarded.original_sent_at.0),
    )
    .bind(if message.is_deleted { 1_i64 } else { 0_i64 })
    .bind(if message.pending_delete { 1_i64 } else { 0_i64 })
    .bind(message.deleted_at.map(|timestamp| timestamp.0))
    .bind(
        message
            .delete_event_message_id
            .as_ref()
            .map(|message_id| message_id.0.clone()),
    )
    .execute(&mut **tx)
    .await
    .map_err(sqlx_error)?;

    Ok(())
}

async fn save_backup_file_transfer_tx(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    transfer: StoredFileTransfer,
) -> StorageResult<()> {
    sqlx::query(
        r#"
        INSERT INTO file_transfers (
            transfer_id,
            message_id,
            sender,
            recipient,
            direction,
            status,
            presentation,
            caption,
            total_size,
            created_at_millis,
            ready_at_millis,
            expires_at_millis,
            relay_targets_json
        )
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        ON CONFLICT(transfer_id) DO UPDATE SET
            message_id = excluded.message_id,
            sender = excluded.sender,
            recipient = excluded.recipient,
            direction = excluded.direction,
            status = excluded.status,
            presentation = excluded.presentation,
            caption = excluded.caption,
            total_size = excluded.total_size,
            created_at_millis = excluded.created_at_millis,
            ready_at_millis = excluded.ready_at_millis,
            expires_at_millis = excluded.expires_at_millis,
            relay_targets_json = excluded.relay_targets_json
        "#,
    )
    .bind(transfer.transfer_id.0)
    .bind(transfer.message_id.0)
    .bind(transfer.sender.0)
    .bind(transfer.recipient.0)
    .bind(transfer.direction.as_str())
    .bind(transfer.status.as_str())
    .bind(transfer.presentation)
    .bind(transfer.caption)
    .bind(i64::try_from(transfer.total_size).map_err(int_error)?)
    .bind(transfer.created_at.0)
    .bind(transfer.ready_at.map(|timestamp| timestamp.0))
    .bind(transfer.expires_at.map(|timestamp| timestamp.0))
    .bind(transfer.relay_targets_json)
    .execute(&mut **tx)
    .await
    .map_err(sqlx_error)?;

    Ok(())
}

async fn save_backup_file_item_tx(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    item: StoredFileItem,
) -> StorageResult<()> {
    sqlx::query(
        r#"
        INSERT INTO file_items (
            file_id,
            transfer_id,
            file_name,
            mime_type,
            presentation,
            size,
            file_hash,
            local_path,
            status,
            file_key
        )
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        ON CONFLICT(file_id) DO UPDATE SET
            transfer_id = excluded.transfer_id,
            file_name = excluded.file_name,
            mime_type = excluded.mime_type,
            presentation = excluded.presentation,
            size = excluded.size,
            file_hash = excluded.file_hash,
            local_path = excluded.local_path,
            status = excluded.status,
            file_key = excluded.file_key
        "#,
    )
    .bind(item.file_id.0)
    .bind(item.transfer_id.0)
    .bind(item.file_name)
    .bind(item.mime_type)
    .bind(item.presentation)
    .bind(i64::try_from(item.size).map_err(int_error)?)
    .bind(item.file_hash)
    .bind(item.local_path)
    .bind(item.status.as_str())
    .bind(item.file_key)
    .execute(&mut **tx)
    .await
    .map_err(sqlx_error)?;

    Ok(())
}

async fn save_backup_voice_message_metadata_tx(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    metadata: StoredVoiceMessageMetadata,
) -> StorageResult<()> {
    sqlx::query(
        r#"
        INSERT INTO voice_message_metadata (file_id, duration_millis, waveform)
        VALUES (?, ?, ?)
        ON CONFLICT(file_id) DO UPDATE SET
            duration_millis = excluded.duration_millis,
            waveform = excluded.waveform
        "#,
    )
    .bind(metadata.file_id.0)
    .bind(i64::from(metadata.duration_millis))
    .bind(metadata.waveform)
    .execute(&mut **tx)
    .await
    .map_err(sqlx_error)?;

    Ok(())
}

async fn save_backup_video_note_message_metadata_tx(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    metadata: StoredVideoNoteMessageMetadata,
) -> StorageResult<()> {
    sqlx::query(
        r#"
        INSERT INTO video_note_message_metadata (
            file_id,
            duration_millis,
            width,
            height,
            thumbnail_mime_type,
            thumbnail_width,
            thumbnail_height,
            thumbnail_bytes,
            thumbnail_hash
        )
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
        ON CONFLICT(file_id) DO UPDATE SET
            duration_millis = excluded.duration_millis,
            width = excluded.width,
            height = excluded.height,
            thumbnail_mime_type = excluded.thumbnail_mime_type,
            thumbnail_width = excluded.thumbnail_width,
            thumbnail_height = excluded.thumbnail_height,
            thumbnail_bytes = excluded.thumbnail_bytes,
            thumbnail_hash = excluded.thumbnail_hash
        "#,
    )
    .bind(metadata.file_id.0)
    .bind(i64::from(metadata.duration_millis))
    .bind(i64::from(metadata.width))
    .bind(i64::from(metadata.height))
    .bind(metadata.thumbnail_mime_type)
    .bind(i64::from(metadata.thumbnail_width))
    .bind(i64::from(metadata.thumbnail_height))
    .bind(metadata.thumbnail_bytes)
    .bind(metadata.thumbnail_hash)
    .execute(&mut **tx)
    .await
    .map_err(sqlx_error)?;

    Ok(())
}

async fn save_backup_file_chunk_tx(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    chunk: StoredFileChunk,
) -> StorageResult<()> {
    sqlx::query(
        r#"
        INSERT INTO file_chunks (
            file_id,
            chunk_index,
            blob_id,
            relay_id,
            size,
            plaintext_hash,
            ciphertext_hash,
            status,
            nonce
        )
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
        ON CONFLICT(file_id, chunk_index) DO UPDATE SET
            blob_id = excluded.blob_id,
            relay_id = excluded.relay_id,
            size = excluded.size,
            plaintext_hash = excluded.plaintext_hash,
            ciphertext_hash = excluded.ciphertext_hash,
            status = excluded.status,
            nonce = excluded.nonce
        "#,
    )
    .bind(chunk.file_id.0)
    .bind(i64::from(chunk.chunk_index))
    .bind(chunk.blob_id.0)
    .bind(chunk.relay_id.map(|relay_id| relay_id.0))
    .bind(i64::from(chunk.size))
    .bind(chunk.plaintext_hash)
    .bind(chunk.ciphertext_hash)
    .bind(chunk.status.as_str())
    .bind(chunk.nonce)
    .execute(&mut **tx)
    .await
    .map_err(sqlx_error)?;

    Ok(())
}

async fn save_backup_message_reaction_event_tx(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    event: StoredReactionEvent,
) -> StorageResult<()> {
    sqlx::query(
        r#"
        INSERT OR IGNORE INTO message_reaction_events (
            event_message_id,
            target_message_id,
            reactor_user_id,
            reaction_key,
            reacted_at_millis,
            sender,
            recipient
        )
        VALUES (?, ?, ?, ?, ?, ?, ?)
        "#,
    )
    .bind(&event.event_message_id.0)
    .bind(&event.target_message_id.0)
    .bind(&event.reactor_user_id.0)
    .bind(event.reaction_key.as_deref())
    .bind(event.reacted_at.0)
    .bind(&event.sender.0)
    .bind(&event.recipient.0)
    .execute(&mut **tx)
    .await
    .map_err(sqlx_error)?;

    let latest = sqlx::query(
        r#"
        SELECT event_message_id, reaction_key, reacted_at_millis
        FROM message_reaction_events
        WHERE target_message_id = ? AND reactor_user_id = ?
        ORDER BY reacted_at_millis DESC, event_message_id DESC
        LIMIT 1
        "#,
    )
    .bind(&event.target_message_id.0)
    .bind(&event.reactor_user_id.0)
    .fetch_optional(&mut **tx)
    .await
    .map_err(sqlx_error)?;

    if let Some(latest) = latest {
        let latest_event_message_id: String =
            latest.try_get("event_message_id").map_err(sqlx_error)?;

        if latest_event_message_id == event.event_message_id.0 {
            let latest_reaction_key: Option<String> =
                latest.try_get("reaction_key").map_err(sqlx_error)?;
            let latest_reacted_at_millis: i64 =
                latest.try_get("reacted_at_millis").map_err(sqlx_error)?;

            if let Some(reaction_key) = latest_reaction_key {
                sqlx::query(
                    r#"
                    INSERT INTO message_reactions (
                        target_message_id,
                        reactor_user_id,
                        reaction_key,
                        reacted_at_millis,
                        event_message_id
                    )
                    VALUES (?, ?, ?, ?, ?)
                    ON CONFLICT(target_message_id, reactor_user_id) DO UPDATE SET
                        reaction_key = excluded.reaction_key,
                        reacted_at_millis = excluded.reacted_at_millis,
                        event_message_id = excluded.event_message_id
                    "#,
                )
                .bind(&event.target_message_id.0)
                .bind(&event.reactor_user_id.0)
                .bind(reaction_key)
                .bind(latest_reacted_at_millis)
                .bind(latest_event_message_id)
                .execute(&mut **tx)
                .await
                .map_err(sqlx_error)?;
            } else {
                sqlx::query(
                    r#"
                    DELETE FROM message_reactions
                    WHERE target_message_id = ? AND reactor_user_id = ?
                    "#,
                )
                .bind(&event.target_message_id.0)
                .bind(&event.reactor_user_id.0)
                .execute(&mut **tx)
                .await
                .map_err(sqlx_error)?;
            }
        }
    }

    Ok(())
}

async fn save_backup_message_edit_event_tx(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    event: StoredMessageEditEvent,
) -> StorageResult<()> {
    sqlx::query(
        r#"
        INSERT OR IGNORE INTO message_edit_events (
            event_message_id,
            target_message_id,
            editor_user_id,
            edit_kind,
            edited_text,
            edited_caption,
            edited_at_millis,
            sender,
            recipient
        )
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
        "#,
    )
    .bind(&event.event_message_id.0)
    .bind(&event.target_message_id.0)
    .bind(&event.editor_user_id.0)
    .bind(event.edit_kind.as_str())
    .bind(event.edited_text.as_deref())
    .bind(event.edited_caption.as_deref())
    .bind(event.edited_at.0)
    .bind(&event.sender.0)
    .bind(&event.recipient.0)
    .execute(&mut **tx)
    .await
    .map_err(sqlx_error)?;

    let latest = sqlx::query(
        r#"
        SELECT event_message_id, editor_user_id, edit_kind, edited_text, edited_caption,
               edited_at_millis
        FROM message_edit_events
        WHERE target_message_id = ?
        ORDER BY edited_at_millis DESC, event_message_id DESC
        LIMIT 1
        "#,
    )
    .bind(&event.target_message_id.0)
    .fetch_optional(&mut **tx)
    .await
    .map_err(sqlx_error)?;

    if let Some(latest) = latest {
        let latest_event_message_id: String =
            latest.try_get("event_message_id").map_err(sqlx_error)?;

        if latest_event_message_id == event.event_message_id.0 {
            let latest_edited_at_millis: i64 =
                latest.try_get("edited_at_millis").map_err(sqlx_error)?;
            let delete = sqlx::query(
                r#"
                SELECT deleted_at_millis, event_message_id
                FROM message_deletes
                WHERE target_message_id = ?
                "#,
            )
            .bind(&event.target_message_id.0)
            .fetch_optional(&mut **tx)
            .await
            .map_err(sqlx_error)?;

            if delete.is_some() {
                sqlx::query("DELETE FROM message_edits WHERE target_message_id = ?")
                    .bind(&event.target_message_id.0)
                    .execute(&mut **tx)
                    .await
                    .map_err(sqlx_error)?;
            } else {
                let latest_editor_user_id: String =
                    latest.try_get("editor_user_id").map_err(sqlx_error)?;
                let latest_edit_kind: String = latest.try_get("edit_kind").map_err(sqlx_error)?;
                let latest_edited_text: Option<String> =
                    latest.try_get("edited_text").map_err(sqlx_error)?;
                let latest_edited_caption: Option<String> =
                    latest.try_get("edited_caption").map_err(sqlx_error)?;

                sqlx::query(
                    r#"
                    INSERT INTO message_edits (
                        target_message_id,
                        editor_user_id,
                        edit_kind,
                        edited_text,
                        edited_caption,
                        edited_at_millis,
                        event_message_id
                    )
                    VALUES (?, ?, ?, ?, ?, ?, ?)
                    ON CONFLICT(target_message_id) DO UPDATE SET
                        editor_user_id = excluded.editor_user_id,
                        edit_kind = excluded.edit_kind,
                        edited_text = excluded.edited_text,
                        edited_caption = excluded.edited_caption,
                        edited_at_millis = excluded.edited_at_millis,
                        event_message_id = excluded.event_message_id
                    "#,
                )
                .bind(&event.target_message_id.0)
                .bind(latest_editor_user_id)
                .bind(latest_edit_kind)
                .bind(latest_edited_text)
                .bind(latest_edited_caption)
                .bind(latest_edited_at_millis)
                .bind(latest_event_message_id)
                .execute(&mut **tx)
                .await
                .map_err(sqlx_error)?;
            }
        }
    }

    Ok(())
}

async fn save_backup_message_delete_event_tx(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    event: StoredMessageDeleteEvent,
) -> StorageResult<()> {
    sqlx::query(
        r#"
        INSERT OR IGNORE INTO message_delete_events (
            event_message_id,
            target_message_id,
            deleter_user_id,
            deleted_at_millis,
            sender,
            recipient
        )
        VALUES (?, ?, ?, ?, ?, ?)
        "#,
    )
    .bind(&event.event_message_id.0)
    .bind(&event.target_message_id.0)
    .bind(&event.deleter_user_id.0)
    .bind(event.deleted_at.0)
    .bind(&event.sender.0)
    .bind(&event.recipient.0)
    .execute(&mut **tx)
    .await
    .map_err(sqlx_error)?;

    if let Some(target_sender) =
        target_sender_for_message(&mut *tx, &event.target_message_id).await?
        && let Some(latest_delete) = latest_delete_event_for_target_author(
            &mut *tx,
            &event.target_message_id,
            &target_sender,
        )
        .await?
    {
        materialize_delete_for_target(&mut *tx, &event.target_message_id, &latest_delete).await?;
    }

    Ok(())
}

async fn save_backup_message_receipt_event_tx(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    event: StoredMessageReceiptEvent,
) -> StorageResult<()> {
    sqlx::query(
        r#"
        INSERT OR IGNORE INTO message_receipt_events (
            event_message_id,
            receipt_kind,
            receipt_at_millis,
            read_up_to_message_id,
            read_up_to_created_at_millis,
            sender,
            recipient
        )
        VALUES (?, ?, ?, ?, ?, ?, ?)
        "#,
    )
    .bind(&event.event_message_id.0)
    .bind(event.receipt_kind.as_str())
    .bind(event.receipt_at.0)
    .bind(event.read_up_to_message_id.as_ref().map(|id| id.0.as_str()))
    .bind(event.read_up_to_created_at.map(|timestamp| timestamp.0))
    .bind(&event.sender.0)
    .bind(&event.recipient.0)
    .execute(&mut **tx)
    .await
    .map_err(sqlx_error)?;

    for target_message_id in &event.target_message_ids {
        sqlx::query(
            r#"
            INSERT OR IGNORE INTO message_receipt_event_targets (
                event_message_id,
                target_message_id
            )
            VALUES (?, ?)
            "#,
        )
        .bind(&event.event_message_id.0)
        .bind(&target_message_id.0)
        .execute(&mut **tx)
        .await
        .map_err(sqlx_error)?;
    }

    match event.receipt_kind {
        StoredMessageReceiptKind::Delivered => {
            for target_message_id in &event.target_message_ids {
                materialize_delivered_receipt(
                    &mut *tx,
                    target_message_id,
                    event.receipt_at,
                    &event.event_message_id,
                )
                .await?;
            }
        }
        StoredMessageReceiptKind::Read => {
            if let Some(read_up_to_created_at) = event.read_up_to_created_at {
                materialize_read_receipt_for_conversation(
                    &mut *tx,
                    &event.sender,
                    &event.recipient,
                    read_up_to_created_at,
                    event.receipt_at,
                    &event.event_message_id,
                )
                .await?;
            }
        }
    }

    Ok(())
}

async fn hide_message_locally_tx(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    hidden: StoredLocalHiddenMessage,
) -> StorageResult<()> {
    sqlx::query(
        r#"
        INSERT INTO local_hidden_messages (message_id, hidden_at_millis, reason)
        VALUES (?, ?, ?)
        ON CONFLICT(message_id) DO UPDATE SET
            hidden_at_millis = excluded.hidden_at_millis,
            reason = excluded.reason
        "#,
    )
    .bind(hidden.message_id.0)
    .bind(hidden.hidden_at.0)
    .bind(hidden.reason)
    .execute(&mut **tx)
    .await
    .map_err(sqlx_error)?;

    Ok(())
}

async fn mark_conversation_read_tx(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    read_state: StoredConversationReadState,
) -> StorageResult<()> {
    sqlx::query(
        r#"
        INSERT INTO conversation_states (contact_user_id, last_read_at_millis)
        VALUES (?, ?)
        ON CONFLICT(contact_user_id) DO UPDATE SET
            last_read_at_millis = MAX(
                conversation_states.last_read_at_millis,
                excluded.last_read_at_millis
            )
        "#,
    )
    .bind(read_state.contact_user_id.0)
    .bind(read_state.last_read_at.0)
    .execute(&mut **tx)
    .await
    .map_err(sqlx_error)?;

    Ok(())
}

async fn save_identity_vault_tx(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    vault_json: String,
    updated_at_millis: i64,
) -> StorageResult<()> {
    sqlx::query(
        r#"
        INSERT INTO identity_vaults (id, vault_json, updated_at_millis)
        VALUES (1, ?, ?)
        ON CONFLICT(id) DO UPDATE SET
            vault_json = excluded.vault_json,
            updated_at_millis = excluded.updated_at_millis
        "#,
    )
    .bind(vault_json)
    .bind(updated_at_millis)
    .execute(&mut **tx)
    .await
    .map_err(sqlx_error)?;

    Ok(())
}

async fn save_contact_tx(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    contact: Contact,
) -> StorageResult<()> {
    sqlx::query(
        r#"
        INSERT INTO contacts (
            user_id,
            display_name,
            public_key,
            encryption_public_key,
            trusted_at_millis
        )
        VALUES (?, ?, ?, ?, ?)
        ON CONFLICT(user_id) DO UPDATE SET
            display_name = excluded.display_name,
            public_key = excluded.public_key,
            encryption_public_key = excluded.encryption_public_key,
            trusted_at_millis = excluded.trusted_at_millis
        "#,
    )
    .bind(contact.user_id.0)
    .bind(contact.display_name)
    .bind(contact.public_key)
    .bind(contact.encryption_public_key)
    .bind(contact.trusted_at.0)
    .execute(&mut **tx)
    .await
    .map_err(sqlx_error)?;

    Ok(())
}

async fn save_relay_descriptor_tx(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    descriptor: RelayDescriptor,
    updated_at_millis: i64,
) -> StorageResult<()> {
    let descriptor_json = serde_json::to_string(&descriptor)
        .map_err(|error| StorageError::Backend(error.to_string()))?;

    sqlx::query(
        r#"
        INSERT INTO relay_descriptors (relay_id, descriptor_json, updated_at_millis)
        VALUES (?, ?, ?)
        ON CONFLICT(relay_id) DO UPDATE SET
            descriptor_json = excluded.descriptor_json,
            updated_at_millis = excluded.updated_at_millis
        "#,
    )
    .bind(descriptor.relay_id.0)
    .bind(descriptor_json)
    .bind(updated_at_millis)
    .execute(&mut **tx)
    .await
    .map_err(sqlx_error)?;

    Ok(())
}

async fn save_local_profile_tx(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    profile: StoredLocalProfile,
) -> StorageResult<()> {
    let profile_version = i64::try_from(profile.profile_version).map_err(int_error)?;

    sqlx::query(
        r#"
        INSERT INTO local_profile_state (
            local_user_id,
            profile_version,
            display_name,
            avatar_hash,
            avatar_mime_type,
            avatar_bytes,
            avatar_width,
            avatar_height,
            updated_at_millis
        )
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
        ON CONFLICT(local_user_id) DO UPDATE SET
            profile_version = excluded.profile_version,
            display_name = excluded.display_name,
            avatar_hash = excluded.avatar_hash,
            avatar_mime_type = excluded.avatar_mime_type,
            avatar_bytes = excluded.avatar_bytes,
            avatar_width = excluded.avatar_width,
            avatar_height = excluded.avatar_height,
            updated_at_millis = excluded.updated_at_millis
        "#,
    )
    .bind(profile.local_user_id.0)
    .bind(profile_version)
    .bind(profile.display_name)
    .bind(profile.avatar_hash)
    .bind(profile.avatar_mime_type)
    .bind(profile.avatar_bytes)
    .bind(profile.avatar_width.map(i64::from))
    .bind(profile.avatar_height.map(i64::from))
    .bind(profile.updated_at.0)
    .execute(&mut **tx)
    .await
    .map_err(sqlx_error)?;

    Ok(())
}

async fn save_contact_profile_tx(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    profile: StoredContactProfile,
) -> StorageResult<()> {
    let profile_version = i64::try_from(profile.profile_version).map_err(int_error)?;

    sqlx::query(
        r#"
        INSERT INTO contact_profiles (
            contact_user_id,
            profile_version,
            display_name,
            avatar_hash,
            avatar_mime_type,
            avatar_width,
            avatar_height,
            avatar_ref_json,
            avatar_cache_bytes,
            avatar_cached_at_millis,
            updated_at_millis,
            source_event_message_id
        )
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        ON CONFLICT(contact_user_id) DO UPDATE SET
            profile_version = excluded.profile_version,
            display_name = excluded.display_name,
            avatar_hash = excluded.avatar_hash,
            avatar_mime_type = excluded.avatar_mime_type,
            avatar_width = excluded.avatar_width,
            avatar_height = excluded.avatar_height,
            avatar_ref_json = excluded.avatar_ref_json,
            avatar_cache_bytes = excluded.avatar_cache_bytes,
            avatar_cached_at_millis = excluded.avatar_cached_at_millis,
            updated_at_millis = excluded.updated_at_millis,
            source_event_message_id = excluded.source_event_message_id
        WHERE excluded.profile_version > contact_profiles.profile_version
        "#,
    )
    .bind(profile.contact_user_id.0)
    .bind(profile_version)
    .bind(profile.display_name)
    .bind(profile.avatar_hash)
    .bind(profile.avatar_mime_type)
    .bind(profile.avatar_width.map(i64::from))
    .bind(profile.avatar_height.map(i64::from))
    .bind(profile.avatar_ref_json)
    .bind(profile.avatar_cache_bytes)
    .bind(profile.avatar_cached_at.map(|timestamp| timestamp.0))
    .bind(profile.updated_at.0)
    .bind(profile.source_event_message_id.0)
    .execute(&mut **tx)
    .await
    .map_err(sqlx_error)?;

    Ok(())
}

async fn save_node_descriptor_tx(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    descriptor: NodeDescriptor,
    updated_at_millis: i64,
) -> StorageResult<()> {
    let descriptor_json = serde_json::to_string(&descriptor)
        .map_err(|error| StorageError::Backend(error.to_string()))?;

    sqlx::query(
        r#"
        INSERT INTO node_descriptors (node_id, descriptor_json, updated_at_millis)
        VALUES (?, ?, ?)
        ON CONFLICT(node_id) DO UPDATE SET
            descriptor_json = excluded.descriptor_json,
            updated_at_millis = excluded.updated_at_millis
        "#,
    )
    .bind(descriptor.node_id.0)
    .bind(descriptor_json)
    .bind(updated_at_millis)
    .execute(&mut **tx)
    .await
    .map_err(sqlx_error)?;

    Ok(())
}

async fn record_node_descriptor_source_tx(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    source: StoredNodeDescriptorSource,
) -> StorageResult<()> {
    let received_from_key = node_descriptor_source_key(source.received_from_user_id.as_ref());

    sqlx::query(
        r#"
        INSERT INTO node_descriptor_sources (
            node_id,
            descriptor_hash,
            received_from_key,
            received_from_user_id,
            received_at_millis,
            source
        )
        VALUES (?, ?, ?, ?, ?, ?)
        ON CONFLICT(node_id, descriptor_hash, received_from_key) DO UPDATE SET
            received_from_user_id = excluded.received_from_user_id,
            received_at_millis = excluded.received_at_millis,
            source = excluded.source
        "#,
    )
    .bind(source.node_id.0)
    .bind(source.descriptor_hash)
    .bind(received_from_key)
    .bind(source.received_from_user_id.map(|user_id| user_id.0))
    .bind(source.received_at.0)
    .bind(source.source)
    .execute(&mut **tx)
    .await
    .map_err(sqlx_error)?;

    Ok(())
}

async fn save_local_route_policy_tx(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    policy: StoredLocalRoutePolicy,
) -> StorageResult<()> {
    sqlx::query(
        r#"
        INSERT INTO local_route_policy (local_user_id, policy_json, updated_at_millis)
        VALUES (?, ?, ?)
        ON CONFLICT(local_user_id) DO UPDATE SET
            policy_json = excluded.policy_json,
            updated_at_millis = excluded.updated_at_millis
        "#,
    )
    .bind(policy.local_user_id.0)
    .bind(policy.policy_json)
    .bind(policy.updated_at.0)
    .execute(&mut **tx)
    .await
    .map_err(sqlx_error)?;

    Ok(())
}

async fn save_user_route_advertisement_tx(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    stored: StoredUserRouteAdvertisement,
) -> StorageResult<()> {
    let advertisement_json = serde_json::to_string(&stored.advertisement)
        .map_err(|error| StorageError::Backend(error.to_string()))?;
    let sequence = i64::try_from(stored.advertisement.sequence).map_err(int_error)?;
    let received_from_user_id = stored.received_from_user_id.map(|user_id| user_id.0);

    sqlx::query(
        r#"
        INSERT INTO user_route_advertisements (
            user_id,
            advertisement_json,
            sequence,
            issued_at_millis,
            expires_at_millis,
            received_at_millis,
            received_from_user_id,
            source
        )
        VALUES (?, ?, ?, ?, ?, ?, ?, ?)
        ON CONFLICT(user_id) DO UPDATE SET
            advertisement_json = excluded.advertisement_json,
            sequence = excluded.sequence,
            issued_at_millis = excluded.issued_at_millis,
            expires_at_millis = excluded.expires_at_millis,
            received_at_millis = excluded.received_at_millis,
            received_from_user_id = excluded.received_from_user_id,
            source = excluded.source
        "#,
    )
    .bind(stored.advertisement.user_id.0)
    .bind(advertisement_json)
    .bind(sequence)
    .bind(stored.advertisement.issued_at.0)
    .bind(stored.advertisement.expires_at.0)
    .bind(stored.received_at.0)
    .bind(received_from_user_id)
    .bind(stored.source)
    .execute(&mut **tx)
    .await
    .map_err(sqlx_error)?;

    Ok(())
}

async fn save_local_presence_settings_tx(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    settings: StoredLocalPresenceSettings,
) -> StorageResult<()> {
    sqlx::query(
        r#"
        INSERT INTO local_presence_settings (
            local_user_id,
            presence_policy,
            online_policy,
            updated_at_millis
        )
        VALUES (?, ?, ?, ?)
        ON CONFLICT(local_user_id) DO UPDATE SET
            presence_policy = excluded.presence_policy,
            online_policy = excluded.online_policy,
            updated_at_millis = excluded.updated_at_millis
        "#,
    )
    .bind(settings.local_user_id.0)
    .bind(settings.presence_policy.as_str())
    .bind(settings.online_policy.as_str())
    .bind(settings.updated_at.0)
    .execute(&mut **tx)
    .await
    .map_err(sqlx_error)?;

    Ok(())
}

fn node_descriptor_source_key(received_from_user_id: Option<&UserId>) -> String {
    received_from_user_id
        .map(|user_id| format!("user:{}", user_id.0))
        .unwrap_or_else(|| "anonymous:".to_owned())
}

async fn materialize_delivered_receipt(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    target_message_id: &MessageId,
    delivered_at: Timestamp,
    event_message_id: &MessageId,
) -> StorageResult<()> {
    let current = receipt_status_for_target_tx(tx, target_message_id).await?;
    if let Some(current) = current.as_ref() {
        if current.read_at.is_some() {
            return Ok(());
        }

        if let (Some(current_delivered_at), Some(current_event_message_id)) = (
            current.delivered_at,
            current.delivered_event_message_id.as_ref(),
        ) && !receipt_event_is_newer(
            delivered_at,
            event_message_id,
            current_delivered_at,
            current_event_message_id,
        ) {
            return Ok(());
        }
    }

    sqlx::query(
        r#"
        INSERT INTO message_receipts (
            target_message_id,
            delivered_at_millis,
            delivered_event_message_id
        )
        VALUES (?, ?, ?)
        ON CONFLICT(target_message_id) DO UPDATE SET
            delivered_at_millis = excluded.delivered_at_millis,
            delivered_event_message_id = excluded.delivered_event_message_id
        "#,
    )
    .bind(&target_message_id.0)
    .bind(delivered_at.0)
    .bind(&event_message_id.0)
    .execute(&mut **tx)
    .await
    .map_err(sqlx_error)?;

    Ok(())
}

async fn materialize_read_receipt_for_conversation(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    reader_user_id: &UserId,
    local_author_user_id: &UserId,
    read_up_to_created_at: Timestamp,
    read_at: Timestamp,
    event_message_id: &MessageId,
) -> StorageResult<()> {
    let rows = sqlx::query(
        r#"
        SELECT m.message_id
        FROM messages m
        WHERE m.sender = ?
          AND m.recipient = ?
          AND m.delivery_status = 'sent'
          AND m.is_deleted = 0
          AND m.pending_delete = 0
          AND m.created_at_millis <= ?
          AND NOT EXISTS (
              SELECT 1 FROM local_hidden_messages hidden
              WHERE hidden.message_id = m.message_id
          )
        "#,
    )
    .bind(&local_author_user_id.0)
    .bind(&reader_user_id.0)
    .bind(read_up_to_created_at.0)
    .fetch_all(&mut **tx)
    .await
    .map_err(sqlx_error)?;

    for row in rows {
        let target_message_id = MessageId(row.try_get("message_id").map_err(sqlx_error)?);
        materialize_read_receipt(tx, &target_message_id, read_at, event_message_id).await?;
    }

    Ok(())
}

async fn materialize_read_receipt(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    target_message_id: &MessageId,
    read_at: Timestamp,
    event_message_id: &MessageId,
) -> StorageResult<()> {
    let current = receipt_status_for_target_tx(tx, target_message_id).await?;
    if let Some(current) = current.as_ref()
        && let (Some(current_read_at), Some(current_event_message_id)) =
            (current.read_at, current.read_event_message_id.as_ref())
        && !receipt_event_is_newer(
            read_at,
            event_message_id,
            current_read_at,
            current_event_message_id,
        )
    {
        return Ok(());
    }

    sqlx::query(
        r#"
        INSERT INTO message_receipts (
            target_message_id,
            read_at_millis,
            read_event_message_id
        )
        VALUES (?, ?, ?)
        ON CONFLICT(target_message_id) DO UPDATE SET
            read_at_millis = excluded.read_at_millis,
            read_event_message_id = excluded.read_event_message_id
        "#,
    )
    .bind(&target_message_id.0)
    .bind(read_at.0)
    .bind(&event_message_id.0)
    .execute(&mut **tx)
    .await
    .map_err(sqlx_error)?;

    Ok(())
}

async fn receipt_status_for_target_tx(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    target_message_id: &MessageId,
) -> StorageResult<Option<StoredMessageReceiptStatus>> {
    sqlx::query(
        r#"
        SELECT target_message_id, delivered_at_millis, delivered_event_message_id,
               read_at_millis, read_event_message_id
        FROM message_receipts
        WHERE target_message_id = ?
        "#,
    )
    .bind(&target_message_id.0)
    .fetch_optional(&mut **tx)
    .await
    .map_err(sqlx_error)?
    .map(message_receipt_status_from_row)
    .transpose()
}

fn receipt_event_is_newer(
    next_at: Timestamp,
    next_event_message_id: &MessageId,
    current_at: Timestamp,
    current_event_message_id: &MessageId,
) -> bool {
    (next_at.0, next_event_message_id.0.as_str())
        > (current_at.0, current_event_message_id.0.as_str())
}

struct MaterializedDelete {
    deleter_user_id: UserId,
    deleted_at_millis: i64,
    event_message_id: MessageId,
}

async fn latest_delete_event_for_target_author(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    target_message_id: &MessageId,
    deleter_user_id: &UserId,
) -> StorageResult<Option<MaterializedDelete>> {
    sqlx::query(
        r#"
        SELECT event_message_id, deleter_user_id, deleted_at_millis
        FROM message_delete_events
        WHERE target_message_id = ?
          AND deleter_user_id = ?
        ORDER BY deleted_at_millis DESC, event_message_id DESC
        LIMIT 1
        "#,
    )
    .bind(&target_message_id.0)
    .bind(&deleter_user_id.0)
    .fetch_optional(&mut **tx)
    .await
    .map_err(sqlx_error)?
    .map(|row| {
        Ok::<_, StorageError>(MaterializedDelete {
            deleter_user_id: UserId(row.try_get("deleter_user_id").map_err(sqlx_error)?),
            deleted_at_millis: row.try_get("deleted_at_millis").map_err(sqlx_error)?,
            event_message_id: MessageId(row.try_get("event_message_id").map_err(sqlx_error)?),
        })
    })
    .transpose()
}

async fn target_sender_for_message(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    message_id: &MessageId,
) -> StorageResult<Option<UserId>> {
    sqlx::query_scalar("SELECT sender FROM messages WHERE message_id = ?")
        .bind(&message_id.0)
        .fetch_optional(&mut **tx)
        .await
        .map_err(sqlx_error)
        .map(|sender: Option<String>| sender.map(UserId))
}

async fn materialize_delete_for_target(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    target_message_id: &MessageId,
    delete: &MaterializedDelete,
) -> StorageResult<()> {
    sqlx::query(
        r#"
        INSERT INTO message_deletes (
            target_message_id,
            deleter_user_id,
            deleted_at_millis,
            event_message_id
        )
        VALUES (?, ?, ?, ?)
        ON CONFLICT(target_message_id) DO UPDATE SET
            deleter_user_id = excluded.deleter_user_id,
            deleted_at_millis = excluded.deleted_at_millis,
            event_message_id = excluded.event_message_id
        "#,
    )
    .bind(&target_message_id.0)
    .bind(&delete.deleter_user_id.0)
    .bind(delete.deleted_at_millis)
    .bind(&delete.event_message_id.0)
    .execute(&mut **tx)
    .await
    .map_err(sqlx_error)?;

    redact_message_for_delete(
        tx,
        target_message_id,
        delete.deleted_at_millis,
        &delete.event_message_id,
    )
    .await
}

async fn redact_message_for_delete(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    message_id: &MessageId,
    deleted_at_millis: i64,
    delete_event_message_id: &MessageId,
) -> StorageResult<()> {
    sqlx::query(
        r#"
        DELETE FROM file_chunks
        WHERE file_id IN (
            SELECT fi.file_id
            FROM file_items fi
            JOIN file_transfers ft ON ft.transfer_id = fi.transfer_id
            WHERE ft.message_id = ?
        )
        "#,
    )
    .bind(&message_id.0)
    .execute(&mut **tx)
    .await
    .map_err(sqlx_error)?;

    sqlx::query(
        r#"
        DELETE FROM voice_message_metadata
        WHERE file_id IN (
            SELECT fi.file_id
            FROM file_items fi
            JOIN file_transfers ft ON ft.transfer_id = fi.transfer_id
            WHERE ft.message_id = ?
        )
        "#,
    )
    .bind(&message_id.0)
    .execute(&mut **tx)
    .await
    .map_err(sqlx_error)?;

    sqlx::query(
        r#"
        DELETE FROM video_note_message_metadata
        WHERE file_id IN (
            SELECT fi.file_id
            FROM file_items fi
            JOIN file_transfers ft ON ft.transfer_id = fi.transfer_id
            WHERE ft.message_id = ?
        )
        "#,
    )
    .bind(&message_id.0)
    .execute(&mut **tx)
    .await
    .map_err(sqlx_error)?;

    sqlx::query(
        r#"
        DELETE FROM file_items
        WHERE transfer_id IN (
            SELECT transfer_id FROM file_transfers WHERE message_id = ?
        )
        "#,
    )
    .bind(&message_id.0)
    .execute(&mut **tx)
    .await
    .map_err(sqlx_error)?;

    sqlx::query("DELETE FROM file_transfers WHERE message_id = ?")
        .bind(&message_id.0)
        .execute(&mut **tx)
        .await
        .map_err(sqlx_error)?;

    sqlx::query("DELETE FROM message_reactions WHERE target_message_id = ?")
        .bind(&message_id.0)
        .execute(&mut **tx)
        .await
        .map_err(sqlx_error)?;

    sqlx::query("DELETE FROM message_edits WHERE target_message_id = ?")
        .bind(&message_id.0)
        .execute(&mut **tx)
        .await
        .map_err(sqlx_error)?;

    sqlx::query(
        r#"
        UPDATE messages
        SET ciphertext = X'',
            reply_to_message_id = NULL,
            reply_author_user_id = NULL,
            reply_preview_text = NULL,
            reply_file_name = NULL,
            forwarded_source_message_id = NULL,
            forwarded_source_author_user_id = NULL,
            forwarded_source_author_name = NULL,
            forwarded_original_sent_at_millis = NULL,
            is_deleted = 1,
            pending_delete = 0,
            deleted_at_millis = ?,
            delete_event_message_id = ?
        WHERE message_id = ?
        "#,
    )
    .bind(deleted_at_millis)
    .bind(&delete_event_message_id.0)
    .bind(&message_id.0)
    .execute(&mut **tx)
    .await
    .map_err(sqlx_error)?;

    Ok(())
}

fn sqlx_error(error: sqlx::Error) -> StorageError {
    StorageError::Backend(error.to_string())
}

fn int_error(error: std::num::TryFromIntError) -> StorageError {
    StorageError::Backend(error.to_string())
}

fn escaped_like_pattern(query: &str) -> Option<String> {
    let trimmed = query.trim();
    if trimmed.chars().count() < 2 {
        return None;
    }

    let mut escaped = String::from("%");
    for ch in trimmed.chars() {
        match ch {
            '%' | '_' | '\\' => {
                escaped.push('\\');
                escaped.push(ch);
            }
            _ => escaped.push(ch),
        }
    }
    escaped.push('%');
    Some(escaped)
}

fn stored_messages_from_rows(
    rows: Vec<sqlx::sqlite::SqliteRow>,
) -> StorageResult<Vec<StoredMessage>> {
    rows.into_iter().map(stored_message_from_row).collect()
}

fn stored_reaction_event_from_row(
    row: sqlx::sqlite::SqliteRow,
) -> StorageResult<StoredReactionEvent> {
    Ok(StoredReactionEvent {
        event_message_id: MessageId(row.try_get("event_message_id").map_err(sqlx_error)?),
        target_message_id: MessageId(row.try_get("target_message_id").map_err(sqlx_error)?),
        reactor_user_id: UserId(row.try_get("reactor_user_id").map_err(sqlx_error)?),
        reaction_key: row.try_get("reaction_key").map_err(sqlx_error)?,
        reacted_at: Timestamp(row.try_get("reacted_at_millis").map_err(sqlx_error)?),
        sender: UserId(row.try_get("sender").map_err(sqlx_error)?),
        recipient: UserId(row.try_get("recipient").map_err(sqlx_error)?),
    })
}

fn stored_message_edit_event_from_row(
    row: sqlx::sqlite::SqliteRow,
) -> StorageResult<StoredMessageEditEvent> {
    let edit_kind: String = row.try_get("edit_kind").map_err(sqlx_error)?;

    Ok(StoredMessageEditEvent {
        event_message_id: MessageId(row.try_get("event_message_id").map_err(sqlx_error)?),
        target_message_id: MessageId(row.try_get("target_message_id").map_err(sqlx_error)?),
        editor_user_id: UserId(row.try_get("editor_user_id").map_err(sqlx_error)?),
        edit_kind: stored_message_edit_kind_from_str(&edit_kind)?,
        edited_text: row.try_get("edited_text").map_err(sqlx_error)?,
        edited_caption: row.try_get("edited_caption").map_err(sqlx_error)?,
        edited_at: Timestamp(row.try_get("edited_at_millis").map_err(sqlx_error)?),
        sender: UserId(row.try_get("sender").map_err(sqlx_error)?),
        recipient: UserId(row.try_get("recipient").map_err(sqlx_error)?),
    })
}

fn stored_message_delete_event_from_row(
    row: sqlx::sqlite::SqliteRow,
) -> StorageResult<StoredMessageDeleteEvent> {
    Ok(StoredMessageDeleteEvent {
        event_message_id: MessageId(row.try_get("event_message_id").map_err(sqlx_error)?),
        target_message_id: MessageId(row.try_get("target_message_id").map_err(sqlx_error)?),
        deleter_user_id: UserId(row.try_get("deleter_user_id").map_err(sqlx_error)?),
        deleted_at: Timestamp(row.try_get("deleted_at_millis").map_err(sqlx_error)?),
        sender: UserId(row.try_get("sender").map_err(sqlx_error)?),
        recipient: UserId(row.try_get("recipient").map_err(sqlx_error)?),
    })
}

fn stored_message_receipt_event_from_row(
    row: sqlx::sqlite::SqliteRow,
) -> StorageResult<StoredMessageReceiptEvent> {
    let receipt_kind: String = row.try_get("receipt_kind").map_err(sqlx_error)?;
    let target_message_ids = row
        .try_get::<Option<String>, _>("target_message_ids")
        .map_err(sqlx_error)?
        .map(|ids| {
            ids.split('\x1f')
                .map(|id| MessageId(id.to_owned()))
                .collect()
        })
        .unwrap_or_default();

    Ok(StoredMessageReceiptEvent {
        event_message_id: MessageId(row.try_get("event_message_id").map_err(sqlx_error)?),
        receipt_kind: stored_message_receipt_kind_from_str(&receipt_kind)?,
        target_message_ids,
        read_up_to_message_id: row
            .try_get::<Option<String>, _>("read_up_to_message_id")
            .map_err(sqlx_error)?
            .map(MessageId),
        read_up_to_created_at: row
            .try_get::<Option<i64>, _>("read_up_to_created_at_millis")
            .map_err(sqlx_error)?
            .map(Timestamp),
        receipt_at: Timestamp(row.try_get("receipt_at_millis").map_err(sqlx_error)?),
        sender: UserId(row.try_get("sender").map_err(sqlx_error)?),
        recipient: UserId(row.try_get("recipient").map_err(sqlx_error)?),
    })
}

fn stored_message_edit_kind_from_str(value: &str) -> StorageResult<StoredMessageEditKind> {
    match value {
        "text" => Ok(StoredMessageEditKind::Text),
        "file_caption" => Ok(StoredMessageEditKind::FileCaption),
        _ => Err(StorageError::Backend(format!(
            "unknown message edit kind: {value}"
        ))),
    }
}

fn stored_message_receipt_kind_from_str(value: &str) -> StorageResult<StoredMessageReceiptKind> {
    match value {
        "delivered" => Ok(StoredMessageReceiptKind::Delivered),
        "read" => Ok(StoredMessageReceiptKind::Read),
        _ => Err(StorageError::Backend(format!(
            "unknown message receipt kind: {value}"
        ))),
    }
}

fn local_profile_from_row(row: sqlx::sqlite::SqliteRow) -> StorageResult<StoredLocalProfile> {
    let profile_version: i64 = row.try_get("profile_version").map_err(sqlx_error)?;
    let avatar_width: Option<i64> = row.try_get("avatar_width").map_err(sqlx_error)?;
    let avatar_height: Option<i64> = row.try_get("avatar_height").map_err(sqlx_error)?;

    Ok(StoredLocalProfile {
        local_user_id: UserId(row.try_get("local_user_id").map_err(sqlx_error)?),
        profile_version: u64::try_from(profile_version).map_err(int_error)?,
        display_name: row.try_get("display_name").map_err(sqlx_error)?,
        avatar_hash: row.try_get("avatar_hash").map_err(sqlx_error)?,
        avatar_mime_type: row.try_get("avatar_mime_type").map_err(sqlx_error)?,
        avatar_bytes: row.try_get("avatar_bytes").map_err(sqlx_error)?,
        avatar_width: avatar_width
            .map(u16::try_from)
            .transpose()
            .map_err(int_error)?,
        avatar_height: avatar_height
            .map(u16::try_from)
            .transpose()
            .map_err(int_error)?,
        updated_at: Timestamp(row.try_get("updated_at_millis").map_err(sqlx_error)?),
    })
}

fn contact_profile_from_row(row: sqlx::sqlite::SqliteRow) -> StorageResult<StoredContactProfile> {
    let profile_version: i64 = row.try_get("profile_version").map_err(sqlx_error)?;
    let avatar_width: Option<i64> = row.try_get("avatar_width").map_err(sqlx_error)?;
    let avatar_height: Option<i64> = row.try_get("avatar_height").map_err(sqlx_error)?;

    Ok(StoredContactProfile {
        contact_user_id: UserId(row.try_get("contact_user_id").map_err(sqlx_error)?),
        profile_version: u64::try_from(profile_version).map_err(int_error)?,
        display_name: row.try_get("display_name").map_err(sqlx_error)?,
        avatar_hash: row.try_get("avatar_hash").map_err(sqlx_error)?,
        avatar_mime_type: row.try_get("avatar_mime_type").map_err(sqlx_error)?,
        avatar_width: avatar_width
            .map(u16::try_from)
            .transpose()
            .map_err(int_error)?,
        avatar_height: avatar_height
            .map(u16::try_from)
            .transpose()
            .map_err(int_error)?,
        avatar_ref_json: row.try_get("avatar_ref_json").map_err(sqlx_error)?,
        avatar_cache_bytes: row.try_get("avatar_cache_bytes").map_err(sqlx_error)?,
        avatar_cached_at: row
            .try_get::<Option<i64>, _>("avatar_cached_at_millis")
            .map_err(sqlx_error)?
            .map(Timestamp),
        updated_at: Timestamp(row.try_get("updated_at_millis").map_err(sqlx_error)?),
        source_event_message_id: MessageId(
            row.try_get("source_event_message_id").map_err(sqlx_error)?,
        ),
    })
}

fn profile_delivery_from_row(
    row: sqlx::sqlite::SqliteRow,
) -> StorageResult<StoredProfileUpdateDelivery> {
    let state: String = row.try_get("state").map_err(sqlx_error)?;
    let profile_version: i64 = row.try_get("profile_version").map_err(sqlx_error)?;
    let attempt_count: i64 = row.try_get("attempt_count").map_err(sqlx_error)?;

    Ok(StoredProfileUpdateDelivery {
        contact_user_id: UserId(row.try_get("contact_user_id").map_err(sqlx_error)?),
        profile_version: u64::try_from(profile_version).map_err(int_error)?,
        avatar_hash: row.try_get("avatar_hash").map_err(sqlx_error)?,
        avatar_ref_json: row.try_get("avatar_ref_json").map_err(sqlx_error)?,
        state: StoredProfileDeliveryState::from_str(&state)?,
        attempt_count: u32::try_from(attempt_count).map_err(int_error)?,
        last_sent_at: row
            .try_get::<Option<i64>, _>("last_sent_at_millis")
            .map_err(sqlx_error)?
            .map(Timestamp),
        next_retry_at: row
            .try_get::<Option<i64>, _>("next_retry_at_millis")
            .map_err(sqlx_error)?
            .map(Timestamp),
        acked_at: row
            .try_get::<Option<i64>, _>("acked_at_millis")
            .map_err(sqlx_error)?
            .map(Timestamp),
    })
}

fn local_presence_settings_from_row(
    row: sqlx::sqlite::SqliteRow,
) -> StorageResult<StoredLocalPresenceSettings> {
    let presence_policy: String = row.try_get("presence_policy").map_err(sqlx_error)?;
    let online_policy: String = row.try_get("online_policy").map_err(sqlx_error)?;

    Ok(StoredLocalPresenceSettings {
        local_user_id: UserId(row.try_get("local_user_id").map_err(sqlx_error)?),
        presence_policy: StoredPresencePolicy::from_str(&presence_policy)?,
        online_policy: StoredOnlinePolicy::from_str(&online_policy)?,
        updated_at: Timestamp(row.try_get("updated_at_millis").map_err(sqlx_error)?),
    })
}

fn newest_messages_ascending(mut messages: Vec<StoredMessage>, limit: u32) -> Vec<StoredMessage> {
    messages.sort_by(|left, right| message_order(right, left));
    messages.truncate(limit as usize);
    messages.reverse();
    messages
}

fn earliest_messages_ascending(mut messages: Vec<StoredMessage>, limit: u32) -> Vec<StoredMessage> {
    messages.sort_by(message_order);
    messages.truncate(limit as usize);
    messages
}

fn message_order(left: &StoredMessage, right: &StoredMessage) -> std::cmp::Ordering {
    left.created_at
        .0
        .cmp(&right.created_at.0)
        .then_with(|| left.message_id.0.cmp(&right.message_id.0))
}

fn stored_message_from_row(row: sqlx::sqlite::SqliteRow) -> StorageResult<StoredMessage> {
    let delivery_status: String = row.try_get("delivery_status").map_err(sqlx_error)?;
    let reply_to_message_id: Option<String> =
        row.try_get("reply_to_message_id").map_err(sqlx_error)?;
    let reply_author_user_id: Option<String> =
        row.try_get("reply_author_user_id").map_err(sqlx_error)?;
    let reply_preview_text: Option<String> =
        row.try_get("reply_preview_text").map_err(sqlx_error)?;
    let reply_file_name: Option<String> = row.try_get("reply_file_name").map_err(sqlx_error)?;
    let reply = match (
        reply_to_message_id,
        reply_author_user_id,
        reply_preview_text,
    ) {
        (Some(reply_to_message_id), Some(reply_author_user_id), Some(reply_preview_text)) => {
            Some(StoredMessageReply {
                reply_to_message_id: MessageId(reply_to_message_id),
                reply_author_user_id: UserId(reply_author_user_id),
                reply_preview_text,
                reply_file_name,
            })
        }
        _ => None,
    };
    let forwarded_source_message_id: Option<String> = row
        .try_get("forwarded_source_message_id")
        .map_err(sqlx_error)?;
    let forwarded_source_author_user_id: Option<String> = row
        .try_get("forwarded_source_author_user_id")
        .map_err(sqlx_error)?;
    let forwarded_source_author_name: Option<String> = row
        .try_get("forwarded_source_author_name")
        .map_err(sqlx_error)?;
    let forwarded_original_sent_at_millis: Option<i64> = row
        .try_get("forwarded_original_sent_at_millis")
        .map_err(sqlx_error)?;
    let forwarded = match (
        forwarded_source_message_id,
        forwarded_source_author_user_id,
        forwarded_source_author_name,
        forwarded_original_sent_at_millis,
    ) {
        (
            Some(source_message_id),
            Some(source_author_user_id),
            Some(source_author_name),
            Some(original_sent_at_millis),
        ) => Some(StoredMessageForward {
            source_message_id: MessageId(source_message_id),
            source_author_user_id: UserId(source_author_user_id),
            source_author_name,
            original_sent_at: Timestamp(original_sent_at_millis),
        }),
        _ => None,
    };

    Ok(StoredMessage {
        message_id: MessageId(row.try_get("message_id").map_err(sqlx_error)?),
        sender: UserId(row.try_get("sender").map_err(sqlx_error)?),
        recipient: UserId(row.try_get("recipient").map_err(sqlx_error)?),
        ciphertext: row.try_get("ciphertext").map_err(sqlx_error)?,
        created_at: Timestamp(row.try_get("created_at_millis").map_err(sqlx_error)?),
        delivery_status: MessageDeliveryStatus::from_str(&delivery_status)?,
        reply,
        forwarded,
        is_deleted: row.try_get::<i64, _>("is_deleted").map_err(sqlx_error)? != 0,
        pending_delete: row
            .try_get::<i64, _>("pending_delete")
            .map_err(sqlx_error)?
            != 0,
        deleted_at: row
            .try_get::<Option<i64>, _>("deleted_at_millis")
            .map_err(sqlx_error)?
            .map(Timestamp),
        delete_event_message_id: row
            .try_get::<Option<String>, _>("delete_event_message_id")
            .map_err(sqlx_error)?
            .map(MessageId),
    })
}

fn message_receipt_status_from_row(
    row: sqlx::sqlite::SqliteRow,
) -> StorageResult<StoredMessageReceiptStatus> {
    Ok(StoredMessageReceiptStatus {
        target_message_id: MessageId(row.try_get("target_message_id").map_err(sqlx_error)?),
        delivered_at: row
            .try_get::<Option<i64>, _>("delivered_at_millis")
            .map_err(sqlx_error)?
            .map(Timestamp),
        delivered_event_message_id: row
            .try_get::<Option<String>, _>("delivered_event_message_id")
            .map_err(sqlx_error)?
            .map(MessageId),
        read_at: row
            .try_get::<Option<i64>, _>("read_at_millis")
            .map_err(sqlx_error)?
            .map(Timestamp),
        read_event_message_id: row
            .try_get::<Option<String>, _>("read_event_message_id")
            .map_err(sqlx_error)?
            .map(MessageId),
    })
}

fn message_search_result_from_row(
    row: sqlx::sqlite::SqliteRow,
) -> StorageResult<MessageSearchResult> {
    Ok(MessageSearchResult {
        message_id: MessageId(row.try_get("message_id").map_err(sqlx_error)?),
        contact_user_id: UserId(row.try_get("contact_user_id").map_err(sqlx_error)?),
        sender_user_id: UserId(row.try_get("sender_user_id").map_err(sqlx_error)?),
        recipient_user_id: UserId(row.try_get("recipient_user_id").map_err(sqlx_error)?),
        created_at: Timestamp(row.try_get("created_at_millis").map_err(sqlx_error)?),
        preview_text: row.try_get("preview_text").map_err(sqlx_error)?,
        matched_file_name: row.try_get("matched_file_name").map_err(sqlx_error)?,
        file_transfer_id: row
            .try_get::<Option<String>, _>("file_transfer_id")
            .map_err(sqlx_error)?
            .map(FileTransferId),
    })
}

fn stored_file_transfer_from_row(
    row: sqlx::sqlite::SqliteRow,
) -> StorageResult<StoredFileTransfer> {
    let direction: String = row.try_get("direction").map_err(sqlx_error)?;
    let status: String = row.try_get("status").map_err(sqlx_error)?;
    let total_size: i64 = row.try_get("total_size").map_err(sqlx_error)?;

    Ok(StoredFileTransfer {
        transfer_id: FileTransferId(row.try_get("transfer_id").map_err(sqlx_error)?),
        message_id: MessageId(row.try_get("message_id").map_err(sqlx_error)?),
        sender: UserId(row.try_get("sender").map_err(sqlx_error)?),
        recipient: UserId(row.try_get("recipient").map_err(sqlx_error)?),
        direction: FileTransferDirection::from_str(&direction)?,
        status: FileTransferStatus::from_str(&status)?,
        presentation: row.try_get("presentation").map_err(sqlx_error)?,
        caption: row.try_get("caption").map_err(sqlx_error)?,
        total_size: u64::try_from(total_size).map_err(int_error)?,
        created_at: Timestamp(row.try_get("created_at_millis").map_err(sqlx_error)?),
        ready_at: row
            .try_get::<Option<i64>, _>("ready_at_millis")
            .map_err(sqlx_error)?
            .map(Timestamp),
        expires_at: row
            .try_get::<Option<i64>, _>("expires_at_millis")
            .map_err(sqlx_error)?
            .map(Timestamp),
        relay_targets_json: row.try_get("relay_targets_json").map_err(sqlx_error)?,
    })
}

fn stored_file_item_from_row(row: sqlx::sqlite::SqliteRow) -> StorageResult<StoredFileItem> {
    let status: String = row.try_get("status").map_err(sqlx_error)?;
    let size: i64 = row.try_get("size").map_err(sqlx_error)?;

    Ok(StoredFileItem {
        file_id: FileId(row.try_get("file_id").map_err(sqlx_error)?),
        transfer_id: FileTransferId(row.try_get("transfer_id").map_err(sqlx_error)?),
        file_name: row.try_get("file_name").map_err(sqlx_error)?,
        mime_type: row.try_get("mime_type").map_err(sqlx_error)?,
        presentation: row.try_get("presentation").map_err(sqlx_error)?,
        size: u64::try_from(size).map_err(int_error)?,
        file_hash: row.try_get("file_hash").map_err(sqlx_error)?,
        local_path: row.try_get("local_path").map_err(sqlx_error)?,
        status: FileItemStatus::from_str(&status)?,
        file_key: row.try_get("file_key").map_err(sqlx_error)?,
    })
}

fn stored_file_chunk_from_row(row: sqlx::sqlite::SqliteRow) -> StorageResult<StoredFileChunk> {
    let status: String = row.try_get("status").map_err(sqlx_error)?;
    let chunk_index: i64 = row.try_get("chunk_index").map_err(sqlx_error)?;
    let size: i64 = row.try_get("size").map_err(sqlx_error)?;
    let relay_id = row
        .try_get::<Option<String>, _>("relay_id")
        .map_err(sqlx_error)?
        .map(RelayId);

    Ok(StoredFileChunk {
        file_id: FileId(row.try_get("file_id").map_err(sqlx_error)?),
        chunk_index: u32::try_from(chunk_index).map_err(int_error)?,
        blob_id: BlobId(row.try_get("blob_id").map_err(sqlx_error)?),
        relay_id,
        size: u32::try_from(size).map_err(int_error)?,
        plaintext_hash: row.try_get("plaintext_hash").map_err(sqlx_error)?,
        ciphertext_hash: row.try_get("ciphertext_hash").map_err(sqlx_error)?,
        status: FileChunkStatus::from_str(&status)?,
        nonce: row.try_get("nonce").map_err(sqlx_error)?,
    })
}

fn stored_voice_message_metadata_from_row(
    row: sqlx::sqlite::SqliteRow,
) -> StorageResult<StoredVoiceMessageMetadata> {
    let duration_millis: i64 = row.try_get("duration_millis").map_err(sqlx_error)?;

    Ok(StoredVoiceMessageMetadata {
        file_id: FileId(row.try_get("file_id").map_err(sqlx_error)?),
        duration_millis: u32::try_from(duration_millis).map_err(int_error)?,
        waveform: row.try_get("waveform").map_err(sqlx_error)?,
    })
}

fn stored_video_note_message_metadata_from_row(
    row: sqlx::sqlite::SqliteRow,
) -> StorageResult<StoredVideoNoteMessageMetadata> {
    let duration_millis: i64 = row.try_get("duration_millis").map_err(sqlx_error)?;
    let width: i64 = row.try_get("width").map_err(sqlx_error)?;
    let height: i64 = row.try_get("height").map_err(sqlx_error)?;
    let thumbnail_width: i64 = row.try_get("thumbnail_width").map_err(sqlx_error)?;
    let thumbnail_height: i64 = row.try_get("thumbnail_height").map_err(sqlx_error)?;

    Ok(StoredVideoNoteMessageMetadata {
        file_id: FileId(row.try_get("file_id").map_err(sqlx_error)?),
        duration_millis: u32::try_from(duration_millis).map_err(int_error)?,
        width: u16::try_from(width).map_err(int_error)?,
        height: u16::try_from(height).map_err(int_error)?,
        thumbnail_mime_type: row.try_get("thumbnail_mime_type").map_err(sqlx_error)?,
        thumbnail_width: u16::try_from(thumbnail_width).map_err(int_error)?,
        thumbnail_height: u16::try_from(thumbnail_height).map_err(int_error)?,
        thumbnail_bytes: row.try_get("thumbnail_bytes").map_err(sqlx_error)?,
        thumbnail_hash: row.try_get("thumbnail_hash").map_err(sqlx_error)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[tokio::test]
    async fn restore_backup_snapshot_rejects_non_empty_target() {
        let database_path = temp_database_path("restore-non-empty");
        let storage = SqliteStorage::connect(&database_path)
            .await
            .expect("connect storage");
        storage
            .save_identity_vault("existing vault".to_owned(), 1)
            .await
            .expect("save existing vault");

        let err = storage
            .restore_backup_snapshot(
                BackupRestoreSnapshot {
                    identity_vault_json: "restored vault".to_owned(),
                    local_profile: None,
                    contacts: Vec::new(),
                    contact_profiles: Vec::new(),
                    relay_descriptors: Vec::new(),
                    node_descriptors: Vec::new(),
                    node_descriptor_sources: Vec::new(),
                    local_route_policies: Vec::new(),
                    user_route_advertisements: Vec::new(),
                    local_presence_settings: Vec::new(),
                },
                2,
            )
            .await
            .expect_err("non-empty target rejected");

        assert_eq!(err, StorageError::BackupRestoreTargetNotEmpty);
        assert_eq!(
            storage
                .load_identity_vault()
                .await
                .expect("load identity vault"),
            Some("existing vault".to_owned())
        );

        let _ = std::fs::remove_file(database_path);
    }

    fn temp_database_path(label: &str) -> String {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time")
            .as_nanos();

        std::env::temp_dir()
            .join(format!("hognet-storage-{label}-{nanos}.sqlite3"))
            .to_string_lossy()
            .into_owned()
    }
}
