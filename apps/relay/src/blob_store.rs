use crate::store::{
    BlobSessionStatus as StoredBlobSessionStatus, RelayStore, StoredBlobChunk,
    StoredBlobChunkDeclaration, StoredBlobSession,
};
use hognet_protocol::{BlobSessionCreate, BlobSessionCreated, BlobSessionState, BlobSessionStatus};
use hognet_types::{BlobId, BlobSessionId, FileTransferId, Timestamp};
use std::{collections::HashSet, time::Duration};

pub const CAPABILITY: &str = "blob-store";
pub const CHUNK_CONTENT_TYPE: &str = "application/vnd.hognet.blob-chunk.v1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlobStoreLimits {
    pub max_blob_bytes: u64,
    pub chunk_bytes: u32,
    pub upload_ttl: Duration,
    pub blob_ttl: Duration,
}

#[derive(Debug, thiserror::Error)]
pub enum BlobStoreError {
    #[error("bad blob request")]
    BadRequest,
    #[error("blob session not found")]
    NotFound,
    #[error("blob session state conflict")]
    Conflict,
    #[error("blob payload too large")]
    PayloadTooLarge,
    #[error(transparent)]
    Store(#[from] crate::store::RelayStoreError),
}

#[derive(Clone, Debug)]
pub struct StoreBlobStore<S> {
    store: S,
    limits: BlobStoreLimits,
}

impl<S> StoreBlobStore<S>
where
    S: RelayStore,
{
    pub fn new(store: S, limits: BlobStoreLimits) -> Self {
        Self { store, limits }
    }

    pub async fn create_session(
        &self,
        request: BlobSessionCreate,
        now: Timestamp,
    ) -> Result<BlobSessionCreated, BlobStoreError> {
        self.validate_create_request(&request)?;

        let upload_expires_at = timestamp_after(now, self.limits.upload_ttl);
        let blob_expires_at = timestamp_after(now, self.limits.blob_ttl);
        let session_id = BlobSessionId(format!("blob-session:{}", request.transfer_id.0));
        let session = StoredBlobSession {
            transfer_id: request.transfer_id.clone(),
            session_id: session_id.clone(),
            sender: request.sender,
            recipient: request.recipient,
            status: StoredBlobSessionStatus::Uploading,
            expected_chunks: u32::try_from(request.chunks.len())
                .map_err(|_| BlobStoreError::BadRequest)?,
            received_chunks: 0,
            total_encrypted_bytes: request.total_encrypted_bytes,
            received_bytes: 0,
            created_at: now,
            upload_expires_at,
            blob_expires_at,
            cleanup_after: None,
        };
        let chunks = request
            .chunks
            .into_iter()
            .map(|chunk| StoredBlobChunkDeclaration {
                transfer_id: session.transfer_id.clone(),
                blob_id: chunk.blob_id,
                size: chunk.size,
            })
            .collect();

        if !self.store.create_blob_session(session, chunks).await? {
            return Err(BlobStoreError::Conflict);
        }

        Ok(BlobSessionCreated {
            transfer_id: request.transfer_id,
            session_id,
            upload_expires_at,
            blob_expires_at,
        })
    }

    pub async fn session_state(
        &self,
        transfer_id: &FileTransferId,
    ) -> Result<BlobSessionState, BlobStoreError> {
        let session = self.get_session(transfer_id).await?;

        Ok(session_state_from_stored(session))
    }

    pub async fn put_chunk(
        &self,
        transfer_id: &FileTransferId,
        blob_id: &BlobId,
        bytes: Vec<u8>,
        now: Timestamp,
    ) -> Result<BlobSessionState, BlobStoreError> {
        let session = self.get_session(transfer_id).await?;
        if session.status != StoredBlobSessionStatus::Uploading || now >= session.upload_expires_at
        {
            return Err(BlobStoreError::Conflict);
        }

        let declaration = self
            .store
            .get_blob_chunk_declaration(transfer_id, blob_id)
            .await?
            .ok_or(BlobStoreError::NotFound)?;
        let bytes_len = u32::try_from(bytes.len()).map_err(|_| BlobStoreError::PayloadTooLarge)?;
        if bytes_len != declaration.size {
            return Err(BlobStoreError::BadRequest);
        }

        self.store
            .put_blob_chunk(StoredBlobChunk {
                transfer_id: transfer_id.clone(),
                blob_id: blob_id.clone(),
                bytes,
                received_at: now,
            })
            .await?;

        self.session_state(transfer_id).await
    }

    pub async fn complete_session(
        &self,
        transfer_id: &FileTransferId,
        now: Timestamp,
    ) -> Result<BlobSessionState, BlobStoreError> {
        let session = self.get_session(transfer_id).await?;
        if session.status != StoredBlobSessionStatus::Uploading
            || now >= session.upload_expires_at
            || session.received_chunks != session.expected_chunks
            || session.received_bytes != session.total_encrypted_bytes
        {
            return Err(BlobStoreError::Conflict);
        }

        if !self.store.mark_blob_session_ready(transfer_id).await? {
            return Err(BlobStoreError::Conflict);
        }

        self.session_state(transfer_id).await
    }

    pub async fn get_chunk(
        &self,
        transfer_id: &FileTransferId,
        blob_id: &BlobId,
        now: Timestamp,
    ) -> Result<Vec<u8>, BlobStoreError> {
        let session = self.get_session(transfer_id).await?;
        if session.status != StoredBlobSessionStatus::Ready || now >= session.blob_expires_at {
            return Err(BlobStoreError::Conflict);
        }

        let chunk = self
            .store
            .get_blob_chunk(transfer_id, blob_id)
            .await?
            .ok_or(BlobStoreError::NotFound)?;

        Ok(chunk.bytes)
    }

    pub async fn acknowledge_session(
        &self,
        transfer_id: &FileTransferId,
        now: Timestamp,
    ) -> Result<BlobSessionState, BlobStoreError> {
        let session = self.get_session(transfer_id).await?;
        if session.status != StoredBlobSessionStatus::Ready || now >= session.blob_expires_at {
            return Err(BlobStoreError::Conflict);
        }

        if !self
            .store
            .mark_blob_session_accepted(transfer_id, now)
            .await?
        {
            return Err(BlobStoreError::Conflict);
        }

        self.session_state(transfer_id).await
    }

    pub async fn cancel_session(
        &self,
        transfer_id: &FileTransferId,
        now: Timestamp,
    ) -> Result<BlobSessionState, BlobStoreError> {
        let session = self.get_session(transfer_id).await?;
        if session.status != StoredBlobSessionStatus::Uploading {
            return Err(BlobStoreError::Conflict);
        }

        if !self.store.cancel_blob_session(transfer_id, now).await? {
            return Err(BlobStoreError::Conflict);
        }

        self.session_state(transfer_id).await
    }

    fn validate_create_request(&self, request: &BlobSessionCreate) -> Result<(), BlobStoreError> {
        if request.total_encrypted_bytes == 0 {
            return Err(BlobStoreError::BadRequest);
        }
        if request.total_encrypted_bytes > self.limits.max_blob_bytes {
            return Err(BlobStoreError::PayloadTooLarge);
        }
        if request.chunks.is_empty() {
            return Err(BlobStoreError::BadRequest);
        }

        let mut blob_ids = HashSet::new();
        let mut declared_total = 0_u64;
        for chunk in &request.chunks {
            if chunk.size == 0 {
                return Err(BlobStoreError::BadRequest);
            }
            if chunk.size > self.limits.chunk_bytes {
                return Err(BlobStoreError::PayloadTooLarge);
            }
            if !blob_ids.insert(chunk.blob_id.clone()) {
                return Err(BlobStoreError::BadRequest);
            }
            declared_total = declared_total
                .checked_add(u64::from(chunk.size))
                .ok_or(BlobStoreError::BadRequest)?;
        }

        if declared_total != request.total_encrypted_bytes {
            return Err(BlobStoreError::BadRequest);
        }

        Ok(())
    }

    async fn get_session(
        &self,
        transfer_id: &FileTransferId,
    ) -> Result<StoredBlobSession, BlobStoreError> {
        self.store
            .get_blob_session(transfer_id)
            .await?
            .ok_or(BlobStoreError::NotFound)
    }
}

fn session_state_from_stored(session: StoredBlobSession) -> BlobSessionState {
    BlobSessionState {
        transfer_id: session.transfer_id,
        session_id: session.session_id,
        status: match session.status {
            StoredBlobSessionStatus::Uploading => BlobSessionStatus::Uploading,
            StoredBlobSessionStatus::Ready => BlobSessionStatus::Ready,
            StoredBlobSessionStatus::Accepted => BlobSessionStatus::Accepted,
            StoredBlobSessionStatus::Cancelled => BlobSessionStatus::Cancelled,
        },
        expected_chunks: session.expected_chunks,
        received_chunks: session.received_chunks,
        total_encrypted_bytes: session.total_encrypted_bytes,
        received_bytes: session.received_bytes,
        upload_expires_at: session.upload_expires_at,
        blob_expires_at: session.blob_expires_at,
    }
}

fn timestamp_after(base: Timestamp, duration: Duration) -> Timestamp {
    let duration_millis = i64::try_from(duration.as_millis()).unwrap_or(i64::MAX);

    Timestamp(base.0.saturating_add(duration_millis))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{
        BlobSessionStatus as StoredBlobSessionStatus, RelayStore, sqlite::SqliteRelayStore,
    };
    use hognet_protocol::{BlobChunkDeclaration, BlobSessionCreate};
    use hognet_types::{BlobId, FileTransferId, Timestamp, UserId};
    use std::time::Duration;

    #[tokio::test]
    async fn store_blob_store_rejects_oversized_session() {
        let store = SqliteRelayStore::connect_in_memory()
            .await
            .expect("connect store");
        let service = StoreBlobStore::new(
            store,
            BlobStoreLimits {
                max_blob_bytes: 4,
                chunk_bytes: 4,
                upload_ttl: Duration::from_secs(60),
                blob_ttl: Duration::from_secs(120),
            },
        );

        let request = sample_create_request(5, vec![("blob:1", 5)]);
        let error = service
            .create_session(request, Timestamp(10))
            .await
            .expect_err("oversized session rejected");

        assert!(matches!(error, BlobStoreError::PayloadTooLarge));
    }

    #[tokio::test]
    async fn store_blob_store_completes_only_after_all_chunks() {
        let store = SqliteRelayStore::connect_in_memory()
            .await
            .expect("connect store");
        let service = StoreBlobStore::new(store, default_test_limits());
        let request = sample_create_request(5, vec![("blob:1", 2), ("blob:2", 3)]);
        let transfer_id = request.transfer_id.clone();

        service
            .create_session(request, Timestamp(10))
            .await
            .expect("create session");
        assert!(matches!(
            service.complete_session(&transfer_id, Timestamp(20)).await,
            Err(BlobStoreError::Conflict)
        ));

        service
            .put_chunk(
                &transfer_id,
                &BlobId("blob:1".to_owned()),
                vec![1, 2],
                Timestamp(21),
            )
            .await
            .expect("put first chunk");
        service
            .put_chunk(
                &transfer_id,
                &BlobId("blob:2".to_owned()),
                vec![3, 4, 5],
                Timestamp(22),
            )
            .await
            .expect("put second chunk");
        let state = service
            .complete_session(&transfer_id, Timestamp(23))
            .await
            .expect("complete session");

        assert_eq!(state.status, BlobSessionStatus::Ready);
        assert_eq!(state.received_chunks, 2);
        assert_eq!(state.received_bytes, 5);
    }

    #[tokio::test]
    async fn store_blob_store_rejects_invalid_session_declarations() {
        let service = test_service().await;

        for request in [
            sample_create_request(1, vec![]),
            sample_create_request(1, vec![("blob:1", 0)]),
            sample_create_request(11, vec![("blob:1", 11)]),
            sample_create_request(0, vec![("blob:1", 1)]),
            sample_create_request(4, vec![("blob:1", 2), ("blob:1", 2)]),
            sample_create_request(5, vec![("blob:1", 2)]),
        ] {
            assert!(matches!(
                service.create_session(request, Timestamp(10)).await,
                Err(BlobStoreError::BadRequest | BlobStoreError::PayloadTooLarge)
            ));
        }
    }

    #[tokio::test]
    async fn store_blob_store_rejects_chunk_size_mismatch() {
        let service = test_service().await;
        let request = sample_create_request(2, vec![("blob:1", 2)]);
        let transfer_id = request.transfer_id.clone();
        service
            .create_session(request, Timestamp(10))
            .await
            .expect("create session");

        let error = service
            .put_chunk(
                &transfer_id,
                &BlobId("blob:1".to_owned()),
                vec![1],
                Timestamp(11),
            )
            .await
            .expect_err("chunk size mismatch rejected");

        assert!(matches!(error, BlobStoreError::BadRequest));
    }

    #[tokio::test]
    async fn store_blob_store_rejects_upload_after_ready_or_expired() {
        let service = test_service().await;
        let request = sample_create_request(2, vec![("blob:1", 2)]);
        let transfer_id = request.transfer_id.clone();
        let blob_id = BlobId("blob:1".to_owned());
        service
            .create_session(request, Timestamp(10))
            .await
            .expect("create session");

        assert!(matches!(
            service
                .put_chunk(&transfer_id, &blob_id, vec![1, 2], Timestamp(60_010))
                .await,
            Err(BlobStoreError::Conflict)
        ));

        service
            .put_chunk(&transfer_id, &blob_id, vec![1, 2], Timestamp(11))
            .await
            .expect("put chunk");
        service
            .complete_session(&transfer_id, Timestamp(12))
            .await
            .expect("complete session");

        assert!(matches!(
            service
                .put_chunk(&transfer_id, &blob_id, vec![1, 2], Timestamp(13))
                .await,
            Err(BlobStoreError::Conflict)
        ));
    }

    #[tokio::test]
    async fn store_blob_store_rejects_complete_after_upload_expiry() {
        let service = test_service().await;
        let request = sample_create_request(2, vec![("blob:1", 2)]);
        let transfer_id = request.transfer_id.clone();
        let blob_id = BlobId("blob:1".to_owned());
        service
            .create_session(request, Timestamp(10))
            .await
            .expect("create session");
        service
            .put_chunk(&transfer_id, &blob_id, vec![1, 2], Timestamp(11))
            .await
            .expect("put chunk before expiry");

        let error = service
            .complete_session(&transfer_id, Timestamp(60_010))
            .await
            .expect_err("completion after upload expiry rejected");

        assert!(matches!(error, BlobStoreError::Conflict));
        assert_eq!(
            service
                .session_state(&transfer_id)
                .await
                .expect("session state")
                .status,
            BlobSessionStatus::Uploading
        );
    }

    #[tokio::test]
    async fn store_blob_store_gets_only_ready_unexpired_chunks() {
        let service = test_service().await;
        let request = sample_create_request(2, vec![("blob:1", 2)]);
        let transfer_id = request.transfer_id.clone();
        let blob_id = BlobId("blob:1".to_owned());
        service
            .create_session(request, Timestamp(10))
            .await
            .expect("create session");

        assert!(matches!(
            service
                .get_chunk(&transfer_id, &blob_id, Timestamp(11))
                .await,
            Err(BlobStoreError::Conflict)
        ));

        service
            .put_chunk(&transfer_id, &blob_id, vec![1, 2], Timestamp(12))
            .await
            .expect("put chunk");
        service
            .complete_session(&transfer_id, Timestamp(13))
            .await
            .expect("complete session");

        assert_eq!(
            service
                .get_chunk(&transfer_id, &blob_id, Timestamp(14))
                .await
                .expect("get ready chunk"),
            vec![1, 2]
        );
        assert!(matches!(
            service
                .get_chunk(&transfer_id, &blob_id, Timestamp(120_010))
                .await,
            Err(BlobStoreError::Conflict)
        ));
    }

    #[tokio::test]
    async fn store_blob_store_acknowledges_ready_session() {
        let store = SqliteRelayStore::connect_in_memory()
            .await
            .expect("connect store");
        let service = StoreBlobStore::new(store.clone(), default_test_limits());
        let request = sample_create_request(2, vec![("blob:1", 2)]);
        let transfer_id = request.transfer_id.clone();
        let blob_id = BlobId("blob:1".to_owned());
        service
            .create_session(request, Timestamp(10))
            .await
            .expect("create session");
        service
            .put_chunk(&transfer_id, &blob_id, vec![1, 2], Timestamp(11))
            .await
            .expect("put chunk");
        service
            .complete_session(&transfer_id, Timestamp(12))
            .await
            .expect("complete session");

        let state = service
            .acknowledge_session(&transfer_id, Timestamp(13))
            .await
            .expect("acknowledge session");
        let stored = store
            .get_blob_session(&transfer_id)
            .await
            .expect("get stored session")
            .expect("stored session");

        assert_eq!(state.status, BlobSessionStatus::Accepted);
        assert_eq!(stored.status, StoredBlobSessionStatus::Accepted);
        assert_eq!(stored.cleanup_after, Some(Timestamp(13)));
    }

    #[tokio::test]
    async fn store_blob_store_cancels_uploading_session() {
        let store = SqliteRelayStore::connect_in_memory()
            .await
            .expect("connect store");
        let service = StoreBlobStore::new(store.clone(), default_test_limits());
        let request = sample_create_request(2, vec![("blob:1", 2)]);
        let transfer_id = request.transfer_id.clone();
        service
            .create_session(request, Timestamp(10))
            .await
            .expect("create session");

        let state = service
            .cancel_session(&transfer_id, Timestamp(11))
            .await
            .expect("cancel session");
        let stored = store
            .get_blob_session(&transfer_id)
            .await
            .expect("get stored session")
            .expect("stored session");

        assert_eq!(state.status, BlobSessionStatus::Cancelled);
        assert_eq!(stored.status, StoredBlobSessionStatus::Cancelled);
        assert_eq!(stored.cleanup_after, Some(Timestamp(11)));
    }

    fn sample_create_request(
        total_encrypted_bytes: u64,
        chunks: Vec<(&str, u32)>,
    ) -> BlobSessionCreate {
        BlobSessionCreate {
            transfer_id: FileTransferId("transfer:test".to_owned()),
            sender: UserId("user:sender".to_owned()),
            recipient: UserId("user:recipient".to_owned()),
            total_encrypted_bytes,
            chunks: chunks
                .into_iter()
                .map(|(blob_id, size)| BlobChunkDeclaration {
                    blob_id: BlobId(blob_id.to_owned()),
                    size,
                })
                .collect(),
            requested_at: Timestamp(9),
        }
    }

    fn default_test_limits() -> BlobStoreLimits {
        BlobStoreLimits {
            max_blob_bytes: 100,
            chunk_bytes: 10,
            upload_ttl: Duration::from_secs(60),
            blob_ttl: Duration::from_secs(120),
        }
    }

    async fn test_service() -> StoreBlobStore<SqliteRelayStore> {
        let store = SqliteRelayStore::connect_in_memory()
            .await
            .expect("connect store");

        StoreBlobStore::new(store, default_test_limits())
    }
}
