use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hognet_crypto::{EncryptedFileChunk, decrypt_file_chunk, encrypt_file_chunk};
use hognet_identity::LocalIdentity;
use hognet_protocol::{
    AvatarRef, BlobChunkDeclaration, BlobRelayTarget, BlobSessionAck, BlobSessionCancel,
    BlobSessionComplete, BlobSessionCreate, Versioned,
};
use hognet_storage::{Contact, SqliteStorage, StoredLocalProfile, StoredProfileUpdateDelivery};
use hognet_types::{BlobId, FileTransferId, Timestamp, UserId};
use rand_core::{OsRng, RngCore};
use sha2::{Digest, Sha256};

use crate::{HognetSdkError, blob_client, route_blob};

use super::MAX_AVATAR_BYTES;

pub(super) fn reusable_avatar_ref(
    delivery: &StoredProfileUpdateDelivery,
    profile: &StoredLocalProfile,
    now_millis: i64,
) -> Option<AvatarRef> {
    let avatar_ref_json = delivery.avatar_ref_json.as_ref()?;
    let avatar_ref = serde_json::from_str::<AvatarRef>(avatar_ref_json).ok()?;
    if validate_incoming_avatar_ref(&avatar_ref, now_millis).is_err() {
        return None;
    }
    if Some(&avatar_ref.hash) != profile.avatar_hash.as_ref() {
        return None;
    }

    Some(avatar_ref)
}

pub(super) async fn upload_avatar_blob(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    contact: &Contact,
    profile: &StoredLocalProfile,
    now_millis: i64,
) -> Result<Option<AvatarRef>, HognetSdkError> {
    let Some(avatar_bytes) = profile.avatar_bytes.as_ref() else {
        return Ok(None);
    };
    let avatar_hash = profile
        .avatar_hash
        .clone()
        .unwrap_or_else(|| digest_vec(avatar_bytes));
    let mime_type = profile
        .avatar_mime_type
        .clone()
        .ok_or(HognetSdkError::InvalidAvatarInput)?;
    let width = profile
        .avatar_width
        .ok_or(HognetSdkError::InvalidAvatarInput)?;
    let height = profile
        .avatar_height
        .ok_or(HognetSdkError::InvalidAvatarInput)?;
    let targets =
        select_avatar_blob_targets(storage, identity, &contact.user_id, now_millis).await?;
    let relay_auth_millis = crate::current_time_millis();
    let mut avatar_key = [0_u8; 32];
    OsRng.fill_bytes(&mut avatar_key);
    let encrypted = encrypt_file_chunk(&avatar_key, avatar_bytes)
        .map_err(|_| HognetSdkError::FileTransferFailed("avatar encryption failed".into()))?;
    let ciphertext_hash = digest_vec(&encrypted.ciphertext);
    let transfer_id = make_avatar_transfer_id(
        &identity.user_id,
        &contact.user_id,
        profile.profile_version,
        &avatar_hash,
        now_millis,
    );
    let blob_id = make_avatar_blob_id(&transfer_id);
    let chunk_size = u32::try_from(encrypted.ciphertext.len())
        .map_err(|_| HognetSdkError::InvalidAvatarInput)?;
    let encrypted_size = u64::try_from(encrypted.ciphertext.len())
        .map_err(|_| HognetSdkError::InvalidAvatarInput)?;
    let avatar_size =
        u64::try_from(avatar_bytes.len()).map_err(|_| HognetSdkError::InvalidAvatarInput)?;
    let declaration = BlobChunkDeclaration {
        blob_id: blob_id.clone(),
        size: chunk_size,
    };
    let mut last_failure = None;

    for target in targets {
        for endpoint in &target.endpoints {
            let created = match blob_client::create_session(
                endpoint,
                identity,
                &Versioned::current(BlobSessionCreate {
                    transfer_id: transfer_id.clone(),
                    sender: identity.user_id.clone(),
                    recipient: contact.user_id.clone(),
                    total_encrypted_bytes: encrypted_size,
                    chunks: vec![declaration.clone()],
                    requested_at: Timestamp(now_millis),
                }),
                relay_auth_millis,
            )
            .await
            {
                Ok(created) => created,
                Err(error) => {
                    last_failure = Some(error);
                    continue;
                }
            };

            if let Err(error) = blob_client::upload_chunk(
                endpoint,
                identity,
                &transfer_id,
                &blob_id,
                encrypted.ciphertext.clone(),
                relay_auth_millis,
            )
            .await
            {
                last_failure = Some(error);
                let _ = cancel_avatar_blob_session(endpoint, identity, &transfer_id).await;
                continue;
            }

            if let Err(error) = blob_client::complete_session(
                endpoint,
                identity,
                &Versioned::current(BlobSessionComplete {
                    transfer_id: transfer_id.clone(),
                }),
                relay_auth_millis,
            )
            .await
            {
                last_failure = Some(error);
                let _ = cancel_avatar_blob_session(endpoint, identity, &transfer_id).await;
                continue;
            }

            return Ok(Some(AvatarRef {
                transfer_id,
                relay_targets: vec![BlobRelayTarget {
                    relay_id: target.relay_id,
                    endpoints: vec![endpoint.clone()],
                    session_id: created.payload.session_id,
                }],
                blob_id,
                hash: avatar_hash,
                ciphertext_hash,
                mime_type,
                size: avatar_size,
                encrypted_size,
                width,
                height,
                encrypted_key: avatar_key.to_vec(),
                nonce: encrypted.nonce.to_vec(),
                expires_at: created.payload.blob_expires_at,
            }));
        }
    }

    Err(last_failure.unwrap_or(HognetSdkError::RelayDeliveryFailed))
}

pub(super) async fn download_avatar_blob(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    contact_user_id: &UserId,
    avatar_ref: &AvatarRef,
    now_millis: i64,
) -> Result<Vec<u8>, HognetSdkError> {
    validate_incoming_avatar_ref(avatar_ref, now_millis)?;
    let encrypted_bytes =
        download_avatar_blob_bytes(storage, identity, contact_user_id, avatar_ref, now_millis)
            .await?;
    validate_encrypted_avatar_bytes(avatar_ref, &encrypted_bytes)?;
    if digest_vec(&encrypted_bytes) != avatar_ref.ciphertext_hash {
        return Err(HognetSdkError::InvalidContactProfile);
    }

    let encrypted = EncryptedFileChunk {
        nonce: fixed_24(&avatar_ref.nonce)?,
        ciphertext: encrypted_bytes,
    };
    let plaintext = decrypt_file_chunk(&fixed_32(&avatar_ref.encrypted_key)?, &encrypted)
        .map_err(|_| HognetSdkError::InvalidContactProfile)?;

    if u64::try_from(plaintext.len()).map_err(|_| HognetSdkError::InvalidContactProfile)?
        != avatar_ref.size
        || digest_vec(&plaintext) != avatar_ref.hash
    {
        return Err(HognetSdkError::InvalidContactProfile);
    }

    acknowledge_avatar_blob(storage, identity, contact_user_id, avatar_ref, now_millis).await;

    Ok(plaintext)
}

pub(super) fn validate_incoming_avatar_ref(
    avatar_ref: &AvatarRef,
    now_millis: i64,
) -> Result<(), HognetSdkError> {
    if avatar_ref.transfer_id.0.trim().is_empty() || avatar_ref.blob_id.0.trim().is_empty() {
        return Err(HognetSdkError::InvalidContactProfile);
    }
    if avatar_ref.expires_at.0 <= now_millis {
        return Err(HognetSdkError::InvalidContactProfile);
    }
    if avatar_ref.size == 0 || avatar_ref.size > MAX_AVATAR_BYTES as u64 {
        return Err(HognetSdkError::InvalidContactProfile);
    }
    if avatar_ref.encrypted_size == 0 || usize::try_from(avatar_ref.encrypted_size).is_err() {
        return Err(HognetSdkError::InvalidContactProfile);
    }
    if avatar_ref.encrypted_size > (MAX_AVATAR_BYTES as u64).saturating_add(16) {
        return Err(HognetSdkError::InvalidContactProfile);
    }
    if !matches!(
        avatar_ref.mime_type.as_str(),
        "image/png" | "image/jpeg" | "image/webp"
    ) {
        return Err(HognetSdkError::InvalidContactProfile);
    }
    if avatar_ref.width == 0
        || avatar_ref.height == 0
        || avatar_ref.width > 512
        || avatar_ref.height > 512
    {
        return Err(HognetSdkError::InvalidContactProfile);
    }
    if avatar_ref.hash.len() != 32
        || avatar_ref.ciphertext_hash.len() != 32
        || avatar_ref.encrypted_key.len() != 32
        || avatar_ref.nonce.len() != 24
    {
        return Err(HognetSdkError::InvalidContactProfile);
    }
    if avatar_ref.relay_targets.is_empty()
        || avatar_ref.relay_targets.iter().any(|target| {
            target.relay_id.0.trim().is_empty()
                || target.session_id.0.trim().is_empty()
                || target.endpoints.is_empty()
                || target
                    .endpoints
                    .iter()
                    .any(|endpoint| !is_valid_avatar_endpoint(endpoint))
        })
    {
        return Err(HognetSdkError::InvalidContactProfile);
    }

    Ok(())
}

pub(super) async fn cancel_avatar_ref(identity: &LocalIdentity, avatar_ref: &AvatarRef) {
    for target in &avatar_ref.relay_targets {
        for endpoint in &target.endpoints {
            let _ = cancel_avatar_blob_session(endpoint, identity, &avatar_ref.transfer_id).await;
        }
    }
}

pub(super) fn validate_encrypted_avatar_bytes(
    avatar_ref: &AvatarRef,
    encrypted_bytes: &[u8],
) -> Result<(), HognetSdkError> {
    if u64::try_from(encrypted_bytes.len()).map_err(|_| HognetSdkError::InvalidContactProfile)?
        != avatar_ref.encrypted_size
    {
        return Err(HognetSdkError::InvalidContactProfile);
    }

    Ok(())
}

fn is_valid_avatar_endpoint(endpoint: &str) -> bool {
    let Ok(url) = reqwest::Url::parse(endpoint) else {
        return false;
    };

    matches!(url.scheme(), "http" | "https") && url.host().is_some()
}

async fn download_avatar_blob_bytes(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    contact_user_id: &UserId,
    avatar_ref: &AvatarRef,
    now_millis: i64,
) -> Result<Vec<u8>, HognetSdkError> {
    let ordered_targets = route_blob::order_blob_relay_targets(
        storage,
        identity,
        contact_user_id,
        &avatar_ref.relay_targets,
        now_millis,
    )
    .await;
    let relay_auth_millis = crate::current_time_millis();

    for target in &ordered_targets {
        for endpoint in &target.endpoints {
            if let Ok(bytes) = blob_client::download_chunk_limited(
                endpoint,
                identity,
                &avatar_ref.transfer_id,
                &avatar_ref.blob_id,
                avatar_ref.encrypted_size,
                relay_auth_millis,
            )
            .await
            {
                return Ok(bytes);
            }
        }
    }

    Err(HognetSdkError::RelayDeliveryFailed)
}

async fn acknowledge_avatar_blob(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    contact_user_id: &UserId,
    avatar_ref: &AvatarRef,
    now_millis: i64,
) {
    let ordered_targets = route_blob::order_blob_relay_targets(
        storage,
        identity,
        contact_user_id,
        &avatar_ref.relay_targets,
        now_millis,
    )
    .await;
    let relay_auth_millis = crate::current_time_millis();

    for target in &ordered_targets {
        for endpoint in &target.endpoints {
            if blob_client::ack_session(
                endpoint,
                identity,
                &Versioned::current(BlobSessionAck {
                    transfer_id: avatar_ref.transfer_id.clone(),
                }),
                relay_auth_millis,
            )
            .await
            .is_ok()
            {
                return;
            }
        }
    }
}

async fn cancel_avatar_blob_session(
    endpoint: &str,
    identity: &LocalIdentity,
    transfer_id: &FileTransferId,
) -> Result<(), HognetSdkError> {
    blob_client::cancel_session(
        endpoint,
        identity,
        &Versioned::current(BlobSessionCancel {
            transfer_id: transfer_id.clone(),
        }),
        crate::current_time_millis(),
    )
    .await
    .map(|_| ())
}

#[derive(Clone)]
struct AvatarBlobTarget {
    relay_id: hognet_types::RelayId,
    endpoints: Vec<String>,
}

async fn select_avatar_blob_targets(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    contact_user_id: &UserId,
    now_millis: i64,
) -> Result<Vec<AvatarBlobTarget>, HognetSdkError> {
    Ok(
        route_blob::resolve_blob_upload_targets(storage, identity, contact_user_id, now_millis)
            .await?
            .into_iter()
            .map(|target| AvatarBlobTarget {
                relay_id: target.relay_id,
                endpoints: target.endpoints,
            })
            .collect(),
    )
}

fn make_avatar_transfer_id(
    sender: &UserId,
    recipient: &UserId,
    profile_version: u64,
    avatar_hash: &[u8],
    now_millis: i64,
) -> FileTransferId {
    let mut hasher = Sha256::new();

    hasher.update(sender.0.as_bytes());
    hasher.update([0]);
    hasher.update(recipient.0.as_bytes());
    hasher.update([0]);
    hasher.update(profile_version.to_be_bytes());
    hasher.update([0]);
    hasher.update(avatar_hash);
    hasher.update([0]);
    hasher.update(now_millis.to_be_bytes());

    FileTransferId(format!(
        "transfer:avatar:{}",
        URL_SAFE_NO_PAD.encode(hasher.finalize())
    ))
}

fn make_avatar_blob_id(transfer_id: &FileTransferId) -> BlobId {
    let mut hasher = Sha256::new();

    hasher.update(transfer_id.0.as_bytes());
    hasher.update([0]);
    hasher.update(b"avatar");

    BlobId(format!(
        "blob:avatar:{}",
        URL_SAFE_NO_PAD.encode(hasher.finalize())
    ))
}

fn digest_vec(bytes: &[u8]) -> Vec<u8> {
    Sha256::digest(bytes).to_vec()
}

fn fixed_32(bytes: &[u8]) -> Result<[u8; 32], HognetSdkError> {
    bytes
        .try_into()
        .map_err(|_| HognetSdkError::InvalidContactProfile)
}

fn fixed_24(bytes: &[u8]) -> Result<[u8; 24], HognetSdkError> {
    bytes
        .try_into()
        .map_err(|_| HognetSdkError::InvalidContactProfile)
}
