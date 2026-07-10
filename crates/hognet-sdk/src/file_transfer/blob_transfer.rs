use hognet_identity::LocalIdentity;
use hognet_protocol::{
    BlobChunkDeclaration, BlobRelayTarget, BlobSessionAck, BlobSessionCancel, BlobSessionComplete,
    BlobSessionCreate, Versioned,
};
use hognet_storage::{StoredFileChunk, StoredFileTransfer};
use hognet_types::{FileTransferId, Timestamp, UserId};

use crate::{HognetSdkError, blob_client, route_blob};

use super::types::{BlobUploadTarget, FileUploadOptions, FileUploadProgress, PreparedFile};

pub(super) async fn select_blob_upload_targets(
    storage: &hognet_storage::SqliteStorage,
    identity: &LocalIdentity,
    target_user_id: &UserId,
    now_millis: i64,
    _total_size: u64,
) -> Result<Vec<BlobUploadTarget>, HognetSdkError> {
    Ok(
        route_blob::resolve_blob_upload_targets(storage, identity, target_user_id, now_millis)
            .await?
            .into_iter()
            .map(|target| BlobUploadTarget {
                relay_id: target.relay_id,
                endpoints: target.endpoints,
            })
            .collect(),
    )
}

pub(super) async fn upload_prepared_files(
    targets: &[BlobUploadTarget],
    identity: &LocalIdentity,
    transfer: &StoredFileTransfer,
    files: &[PreparedFile],
    now_millis: i64,
    options: FileUploadOptions<impl Fn(FileUploadProgress) + Send + Sync>,
) -> Result<(BlobRelayTarget, Timestamp), HognetSdkError> {
    let FileUploadOptions {
        cancel_token,
        on_progress,
    } = options;
    let chunks = files
        .iter()
        .flat_map(|file| file.chunks.iter().map(move |chunk| (file, chunk)))
        .collect::<Vec<_>>();
    let total_encrypted_bytes = chunks
        .iter()
        .map(|(_, chunk)| chunk.encrypted.ciphertext.len() as u64)
        .sum();
    let transfer_total_bytes = files.iter().map(|file| file.item.size).sum();
    let declarations = chunks
        .iter()
        .map(|(_, chunk)| BlobChunkDeclaration {
            blob_id: chunk.manifest.blob_id.clone(),
            size: chunk.manifest.size,
        })
        .collect::<Vec<_>>();

    if cancel_token.is_cancelled() {
        return Err(HognetSdkError::FileTransferCanceled);
    }

    let mut last_failure = None;

    for target in targets {
        for endpoint in &target.endpoints {
            if cancel_token.is_cancelled() {
                return Err(HognetSdkError::FileTransferCanceled);
            }

            let created = match blob_client::create_session(
                endpoint,
                identity,
                &Versioned::current(BlobSessionCreate {
                    transfer_id: transfer.transfer_id.clone(),
                    sender: transfer.sender.clone(),
                    recipient: transfer.recipient.clone(),
                    total_encrypted_bytes,
                    chunks: declarations.clone(),
                    requested_at: Timestamp(now_millis),
                }),
                now_millis,
            )
            .await
            {
                Ok(created) => created,
                Err(error) => {
                    last_failure = Some(blob_upload_failure(
                        "create session",
                        target,
                        endpoint,
                        &error,
                    ));
                    continue;
                }
            };

            let mut failure = None;
            let mut canceled = false;
            let mut transfer_uploaded_bytes = 0_u64;
            let mut uploaded_by_file = std::collections::HashMap::new();
            for (file, chunk) in &chunks {
                if cancel_token.is_cancelled() {
                    canceled = true;
                    break;
                }

                match blob_client::upload_chunk(
                    endpoint,
                    identity,
                    &transfer.transfer_id,
                    &chunk.manifest.blob_id,
                    chunk.encrypted.ciphertext.clone(),
                    now_millis,
                )
                .await
                {
                    Ok(_) => {}
                    Err(error) => {
                        failure = Some(blob_upload_failure(
                            "upload chunk",
                            target,
                            endpoint,
                            &error,
                        ));
                        break;
                    }
                }

                let uploaded_bytes = uploaded_by_file
                    .entry(file.item.file_id.0.clone())
                    .or_insert(0_u64);
                *uploaded_bytes = uploaded_bytes
                    .checked_add(chunk.plaintext_size)
                    .ok_or_else(|| {
                        HognetSdkError::FileTransferFailed("file too large".to_owned())
                    })?;
                transfer_uploaded_bytes = transfer_uploaded_bytes
                    .checked_add(chunk.plaintext_size)
                    .ok_or_else(|| {
                        HognetSdkError::FileTransferFailed("file too large".to_owned())
                    })?;
                on_progress(FileUploadProgress {
                    transfer_id: transfer.transfer_id.0.clone(),
                    file_id: file.item.file_id.0.clone(),
                    file_name: file.item.file_name.clone(),
                    uploaded_bytes: *uploaded_bytes,
                    total_bytes: file.item.size,
                    transfer_uploaded_bytes,
                    transfer_total_bytes,
                });
            }

            if canceled || cancel_token.is_cancelled() {
                let _ = cancel_blob_session(endpoint, identity, &transfer.transfer_id, now_millis)
                    .await;
                return Err(HognetSdkError::FileTransferCanceled);
            }

            if let Some(failure) = failure {
                last_failure = Some(failure);
                let _ = cancel_blob_session(endpoint, identity, &transfer.transfer_id, now_millis)
                    .await;
                continue;
            }

            match blob_client::complete_session(
                endpoint,
                identity,
                &Versioned::current(BlobSessionComplete {
                    transfer_id: transfer.transfer_id.clone(),
                }),
                now_millis,
            )
            .await
            {
                Ok(_) => {}
                Err(error) => {
                    last_failure = Some(blob_upload_failure(
                        "complete session",
                        target,
                        endpoint,
                        &error,
                    ));
                    let _ =
                        cancel_blob_session(endpoint, identity, &transfer.transfer_id, now_millis)
                            .await;
                    continue;
                }
            }

            return Ok((
                BlobRelayTarget {
                    relay_id: target.relay_id.clone(),
                    endpoints: vec![endpoint.clone()],
                    session_id: created.payload.session_id,
                },
                created.payload.blob_expires_at,
            ));
        }
    }

    Err(HognetSdkError::FileTransferFailed(format!(
        "blob upload failed: {}",
        last_failure.unwrap_or_else(|| "no endpoint was attempted".to_owned()),
    )))
}

fn blob_upload_failure(
    stage: &str,
    target: &BlobUploadTarget,
    endpoint: &str,
    error: &HognetSdkError,
) -> String {
    format!(
        "{stage} failed for {} at {endpoint}: {error}",
        target.relay_id.0
    )
}

pub(super) async fn cancel_blob_session(
    endpoint: &str,
    identity: &LocalIdentity,
    transfer_id: &FileTransferId,
    now_millis: i64,
) -> Result<(), HognetSdkError> {
    blob_client::cancel_session(
        endpoint,
        identity,
        &Versioned::current(BlobSessionCancel {
            transfer_id: transfer_id.clone(),
        }),
        now_millis,
    )
    .await
    .map(|_| ())
}

pub(super) async fn download_chunk_from_targets(
    storage: &hognet_storage::SqliteStorage,
    relay_targets: &[BlobRelayTarget],
    identity: &LocalIdentity,
    target_user_id: &UserId,
    transfer_id: &FileTransferId,
    chunk: &StoredFileChunk,
    now_millis: i64,
) -> Result<Vec<u8>, HognetSdkError> {
    let ordered_targets = route_blob::order_blob_relay_targets(
        storage,
        identity,
        target_user_id,
        relay_targets,
        now_millis,
    )
    .await;

    for target in &ordered_targets {
        for endpoint in &target.endpoints {
            if let Ok(bytes) = blob_client::download_chunk(
                endpoint,
                identity,
                transfer_id,
                &chunk.blob_id,
                now_millis,
            )
            .await
            {
                return Ok(bytes);
            }
        }
    }

    Err(HognetSdkError::RelayDeliveryFailed)
}

pub(super) async fn acknowledge_blob_session(
    storage: &hognet_storage::SqliteStorage,
    relay_targets: &[BlobRelayTarget],
    identity: &LocalIdentity,
    target_user_id: &UserId,
    transfer_id: &FileTransferId,
    now_millis: i64,
) -> Result<(), HognetSdkError> {
    let ordered_targets = route_blob::order_blob_relay_targets(
        storage,
        identity,
        target_user_id,
        relay_targets,
        now_millis,
    )
    .await;

    for target in &ordered_targets {
        for endpoint in &target.endpoints {
            if blob_client::ack_session(
                endpoint,
                identity,
                &Versioned::current(BlobSessionAck {
                    transfer_id: transfer_id.clone(),
                }),
                now_millis,
            )
            .await
            .is_ok()
            {
                return Ok(());
            }
        }
    }

    Err(HognetSdkError::RelayDeliveryFailed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use hognet_crypto::{SigningKeypair, generate_signing_keypair, sign};
    use hognet_identity::{derive_node_id, derive_user_id};
    use hognet_protocol::{
        EndpointMetadata, NodeCapability, NodeDescriptor, NodeEndpoint, NodeServices,
        NodeTransport, RelayDescriptor, RouteCandidate, RouteCandidateTarget, RoutePurpose,
        UserRouteAdvertisement,
    };
    use hognet_storage::SqliteStorage;
    use hognet_types::{EndpointId, RelayId, UserId};
    use std::{
        collections::BTreeSet,
        time::{SystemTime, UNIX_EPOCH},
    };

    #[tokio::test]
    async fn blob_upload_targets_prefer_route_resolver_before_legacy_relay_order() {
        let database_path = temp_database_path("blob-route-targets");
        let storage = SqliteStorage::connect(&database_path)
            .await
            .expect("connect storage");
        let identity = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
        let target = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
        let now = 10_000;
        let legacy = signed_relay_descriptor(
            "relay:000-legacy-blob",
            "https://legacy-blob.example",
            now + 3_600_000,
        );
        let (_route_keypair, route_node) = signed_node_descriptor(
            "endpoint:route-blob",
            "https://route-blob.example",
            BTreeSet::from([NodeCapability::BlobStore]),
            now,
            now + 3_600_000,
        );

        storage
            .save_relay_descriptor(legacy, now)
            .await
            .expect("save legacy relay");
        storage
            .save_node_descriptor(route_node.clone(), now)
            .await
            .expect("save route node");
        save_route_advertisement(&storage, &target, &route_node, now).await;

        let targets = select_blob_upload_targets(&storage, &identity, &target.user_id, now, 1_024)
            .await
            .expect("select upload targets");

        assert_eq!(targets[0].endpoints, vec!["https://route-blob.example"]);

        let _ = std::fs::remove_file(database_path);
    }

    fn temp_database_path(label: &str) -> String {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time")
            .as_nanos();

        std::env::temp_dir()
            .join(format!(
                "hognet-sdk-{label}-{}-{nanos}.sqlite",
                std::process::id()
            ))
            .to_string_lossy()
            .into_owned()
    }

    fn signed_relay_descriptor(
        relay_id: &str,
        endpoint: &str,
        expires_at_millis: i64,
    ) -> RelayDescriptor {
        let keypair = generate_signing_keypair();
        let public_key = keypair.public_key().0.to_vec();
        let mut descriptor = RelayDescriptor {
            relay_id: RelayId(relay_id.to_owned()),
            public_key,
            endpoints: vec![endpoint.to_owned()],
            capabilities: vec![
                "relay-forward".to_owned(),
                "rendezvous".to_owned(),
                "mailbox".to_owned(),
                "blob-store".to_owned(),
            ],
            expires_at: Timestamp(expires_at_millis),
            signature: Vec::new(),
        };
        descriptor.signature = sign(&keypair, &descriptor.signing_bytes()).0.to_vec();
        descriptor
    }

    fn signed_node_descriptor(
        endpoint_id: &str,
        address: &str,
        capabilities: BTreeSet<NodeCapability>,
        issued_at_millis: i64,
        expires_at_millis: i64,
    ) -> (SigningKeypair, NodeDescriptor) {
        let keypair = generate_signing_keypair();
        let public_key = keypair.public_key().0.to_vec();
        let mut descriptor = NodeDescriptor {
            node_id: derive_node_id(&public_key),
            public_key,
            endpoints: vec![NodeEndpoint {
                endpoint_id: EndpointId(endpoint_id.to_owned()),
                transport: NodeTransport::Https,
                address: address.to_owned(),
                priority: 0,
                declared_cost: 0,
                metadata: EndpointMetadata::default(),
            }],
            capabilities,
            services: NodeServices::default(),
            issued_at: Timestamp(issued_at_millis),
            expires_at: Timestamp(expires_at_millis),
            signature: Vec::new(),
        };
        descriptor.signature = sign(&keypair, &descriptor.signing_bytes()).0.to_vec();

        (keypair, descriptor)
    }

    async fn save_route_advertisement(
        storage: &SqliteStorage,
        target: &LocalIdentity,
        node: &NodeDescriptor,
        now_millis: i64,
    ) {
        let mut advertisement = UserRouteAdvertisement {
            user_id: derive_user_id(&target.public_key),
            sequence: 1,
            issued_at: Timestamp(now_millis),
            expires_at: Timestamp(now_millis + 3_600_000),
            candidates: vec![RouteCandidate {
                purpose: RoutePurpose::BlobTransfer,
                target: RouteCandidateTarget::Node {
                    node_id: node.node_id.clone(),
                },
                priority: 0,
                expires_at: Timestamp(now_millis + 3_600_000),
            }],
            signature: Vec::new(),
        };
        advertisement.signature = target.sign(&advertisement.signing_bytes());

        storage
            .save_user_route_advertisement(
                advertisement,
                now_millis,
                Some(UserId("user:test-source".to_owned())),
                "blob_route_test".to_owned(),
            )
            .await
            .expect("save route advertisement");
    }
}
