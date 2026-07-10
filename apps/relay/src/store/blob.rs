use hognet_types::{BlobId, BlobSessionId, FileTransferId, Timestamp, UserId};
use serde::{Deserialize, Serialize};

use super::{RelayStoreError, RelayStoreResult};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlobSessionStatus {
    Uploading,
    Ready,
    Accepted,
    Cancelled,
}

impl BlobSessionStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Uploading => "uploading",
            Self::Ready => "ready",
            Self::Accepted => "accepted",
            Self::Cancelled => "cancelled",
        }
    }

    pub(crate) fn from_str(value: &str) -> RelayStoreResult<Self> {
        match value {
            "uploading" => Ok(Self::Uploading),
            "ready" => Ok(Self::Ready),
            "accepted" => Ok(Self::Accepted),
            "cancelled" => Ok(Self::Cancelled),
            _ => Err(RelayStoreError::Backend(format!(
                "unknown blob session status: {value}"
            ))),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredBlobSession {
    pub transfer_id: FileTransferId,
    pub session_id: BlobSessionId,
    pub sender: UserId,
    pub recipient: UserId,
    pub status: BlobSessionStatus,
    pub expected_chunks: u32,
    pub received_chunks: u32,
    pub total_encrypted_bytes: u64,
    pub received_bytes: u64,
    pub created_at: Timestamp,
    pub upload_expires_at: Timestamp,
    pub blob_expires_at: Timestamp,
    pub cleanup_after: Option<Timestamp>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredBlobChunkDeclaration {
    pub transfer_id: FileTransferId,
    pub blob_id: BlobId,
    pub size: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredBlobChunk {
    pub transfer_id: FileTransferId,
    pub blob_id: BlobId,
    pub bytes: Vec<u8>,
    pub received_at: Timestamp,
}
