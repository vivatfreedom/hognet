use crate::{StorageError, StorageResult};
use hognet_types::{BlobId, FileId, FileTransferId, MessageId, RelayId, Timestamp, UserId};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileTransferDirection {
    Outgoing,
    Incoming,
}

impl FileTransferDirection {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Outgoing => "outgoing",
            Self::Incoming => "incoming",
        }
    }

    #[allow(dead_code)]
    pub(crate) fn from_str(value: &str) -> StorageResult<Self> {
        match value {
            "outgoing" => Ok(Self::Outgoing),
            "incoming" => Ok(Self::Incoming),
            _ => Err(StorageError::Backend(format!(
                "unknown file transfer direction: {value}"
            ))),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileTransferStatus {
    Offered,
    Uploading,
    Ready,
    Downloading,
    StoredLocal,
    Failed,
    Expired,
}

impl FileTransferStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Offered => "offered",
            Self::Uploading => "uploading",
            Self::Ready => "ready",
            Self::Downloading => "downloading",
            Self::StoredLocal => "stored_local",
            Self::Failed => "failed",
            Self::Expired => "expired",
        }
    }

    #[allow(dead_code)]
    pub(crate) fn from_str(value: &str) -> StorageResult<Self> {
        match value {
            "offered" => Ok(Self::Offered),
            "uploading" => Ok(Self::Uploading),
            "ready" => Ok(Self::Ready),
            "downloading" => Ok(Self::Downloading),
            "stored_local" => Ok(Self::StoredLocal),
            "failed" => Ok(Self::Failed),
            "expired" => Ok(Self::Expired),
            _ => Err(StorageError::Backend(format!(
                "unknown file transfer status: {value}"
            ))),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileItemStatus {
    Pending,
    Ready,
    StoredLocal,
    Failed,
    Expired,
}

impl FileItemStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Ready => "ready",
            Self::StoredLocal => "stored_local",
            Self::Failed => "failed",
            Self::Expired => "expired",
        }
    }

    #[allow(dead_code)]
    pub(crate) fn from_str(value: &str) -> StorageResult<Self> {
        match value {
            "pending" => Ok(Self::Pending),
            "ready" => Ok(Self::Ready),
            "stored_local" => Ok(Self::StoredLocal),
            "failed" => Ok(Self::Failed),
            "expired" => Ok(Self::Expired),
            _ => Err(StorageError::Backend(format!(
                "unknown file item status: {value}"
            ))),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileChunkStatus {
    Pending,
    Uploaded,
    Downloaded,
    Verified,
    Archived,
    Failed,
}

impl FileChunkStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Uploaded => "uploaded",
            Self::Downloaded => "downloaded",
            Self::Verified => "verified",
            Self::Archived => "archived",
            Self::Failed => "failed",
        }
    }

    #[allow(dead_code)]
    pub(crate) fn from_str(value: &str) -> StorageResult<Self> {
        match value {
            "pending" => Ok(Self::Pending),
            "uploaded" => Ok(Self::Uploaded),
            "downloaded" => Ok(Self::Downloaded),
            "verified" => Ok(Self::Verified),
            "archived" => Ok(Self::Archived),
            "failed" => Ok(Self::Failed),
            _ => Err(StorageError::Backend(format!(
                "unknown file chunk status: {value}"
            ))),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredFileTransfer {
    pub transfer_id: FileTransferId,
    pub message_id: MessageId,
    pub sender: UserId,
    pub recipient: UserId,
    pub direction: FileTransferDirection,
    pub status: FileTransferStatus,
    pub presentation: String,
    pub caption: Option<String>,
    pub total_size: u64,
    pub created_at: Timestamp,
    pub ready_at: Option<Timestamp>,
    pub expires_at: Option<Timestamp>,
    pub relay_targets_json: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredFileItem {
    pub file_id: FileId,
    pub transfer_id: FileTransferId,
    pub file_name: String,
    pub mime_type: String,
    pub presentation: String,
    pub size: u64,
    pub file_hash: Vec<u8>,
    pub local_path: Option<String>,
    pub status: FileItemStatus,
    pub file_key: Option<Vec<u8>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredVoiceMessageMetadata {
    pub file_id: FileId,
    pub duration_millis: u32,
    pub waveform: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredVideoNoteMessageMetadata {
    pub file_id: FileId,
    pub duration_millis: u32,
    pub width: u16,
    pub height: u16,
    pub thumbnail_mime_type: String,
    pub thumbnail_width: u16,
    pub thumbnail_height: u16,
    pub thumbnail_bytes: Vec<u8>,
    pub thumbnail_hash: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredFileChunk {
    pub file_id: FileId,
    pub chunk_index: u32,
    pub blob_id: BlobId,
    pub relay_id: Option<RelayId>,
    pub size: u32,
    pub plaintext_hash: Vec<u8>,
    pub ciphertext_hash: Vec<u8>,
    pub status: FileChunkStatus,
    pub nonce: Option<Vec<u8>>,
}
