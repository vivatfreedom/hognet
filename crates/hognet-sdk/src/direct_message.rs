use base64::Engine;
use hognet_crypto::{
    EncryptedMessage, X25519PublicKey, X25519Secret, decrypt_message, derive_shared_key,
    encrypt_message,
};
use hognet_identity::{LocalIdentity, derive_user_id, verify_identity_signature};
use hognet_protocol::{
    DirectMessageMetadata, DirectMessagePayload, DirectMessagePlaintext, EncryptedDirectMessage,
    MessageSend, PublicProfile, Versioned,
};
use hognet_storage::Contact;
use hognet_storage::SqliteStorage;
use hognet_types::{MessageId, Timestamp, UserId};
use sha2::{Digest, Sha256};

use crate::{HognetSdkError, route_advertisement, route_policy};

pub struct DecryptedDirectMessage {
    pub sender_profile: PublicProfile,
    pub metadata: DirectMessageMetadata,
    pub payload: DirectMessagePayload,
}

pub fn encrypt_direct_message(
    sender: &LocalIdentity,
    recipient: &Contact,
    payload: DirectMessagePayload,
    created_at: Timestamp,
) -> Result<Versioned<MessageSend>, HognetSdkError> {
    encrypt_direct_message_with_metadata(
        sender,
        recipient,
        DirectMessageMetadata::default(),
        payload,
        created_at,
    )
}

pub fn encrypt_direct_message_with_metadata(
    sender: &LocalIdentity,
    recipient: &Contact,
    metadata: DirectMessageMetadata,
    payload: DirectMessagePayload,
    created_at: Timestamp,
) -> Result<Versioned<MessageSend>, HognetSdkError> {
    let plaintext = DirectMessagePlaintext { metadata, payload };
    let plaintext = serde_json::to_vec(&Versioned::current(plaintext))
        .map_err(|_| HognetSdkError::InvalidMessageText)?;
    encrypt_direct_plaintext(sender, recipient, plaintext, created_at)
}

pub(crate) async fn metadata_with_route_advertisement(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    metadata: DirectMessageMetadata,
    now_millis: i64,
) -> Result<DirectMessageMetadata, HognetSdkError> {
    if metadata.route_advertisement.is_some() {
        return Ok(metadata);
    }

    let mut metadata = metadata;
    if let Some(advertisement) =
        current_valid_route_advertisement(storage, identity, now_millis).await?
    {
        metadata.route_advertisement = Some(advertisement);
        return Ok(metadata);
    }

    if route_policy::refresh_route_advertisement(storage, identity, now_millis)
        .await
        .is_err()
    {
        return Ok(metadata);
    }

    if let Some(advertisement) =
        current_valid_route_advertisement(storage, identity, now_millis).await?
    {
        metadata.route_advertisement = Some(advertisement);
    }

    Ok(metadata)
}

async fn current_valid_route_advertisement(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    now_millis: i64,
) -> Result<Option<hognet_protocol::UserRouteAdvertisement>, HognetSdkError> {
    let Some(stored) = storage
        .get_user_route_advertisement(&identity.user_id)
        .await?
    else {
        return Ok(None);
    };

    if route_advertisement::validate_user_route_advertisement(
        &stored.advertisement,
        &identity.public_key,
        now_millis,
    )
    .is_ok()
        && !stored.advertisement.candidates.is_empty()
    {
        Ok(Some(stored.advertisement))
    } else {
        Ok(None)
    }
}

fn encrypt_direct_plaintext(
    sender: &LocalIdentity,
    recipient: &Contact,
    plaintext: Vec<u8>,
    created_at: Timestamp,
) -> Result<Versioned<MessageSend>, HognetSdkError> {
    let shared_key = derive_shared_key(
        &identity_encryption_secret(sender)?,
        &encryption_public_key(&recipient.encryption_public_key)?,
    );
    let encrypted = encrypt_message(&shared_key, &plaintext)
        .map_err(|_| HognetSdkError::MessageEncryptionFailed)?;
    let envelope = Versioned::current(EncryptedDirectMessage {
        sender_profile: public_profile(sender),
        recipient: recipient.user_id.clone(),
        nonce: encrypted.nonce.to_vec(),
        ciphertext: encrypted.ciphertext,
    });
    let ciphertext =
        serde_json::to_vec(&envelope).map_err(|_| HognetSdkError::MessageEncryptionFailed)?;
    let message_id =
        direct_message_id(&sender.user_id, &recipient.user_id, &ciphertext, created_at);

    Ok(Versioned::current(MessageSend {
        message_id,
        sender: sender.user_id.clone(),
        recipient: recipient.user_id.clone(),
        relay_hint: None,
        ciphertext,
        created_at,
    }))
}

pub fn decrypt_direct_message(
    recipient: &LocalIdentity,
    message: &Versioned<MessageSend>,
) -> Result<DecryptedDirectMessage, HognetSdkError> {
    if message.payload.recipient != recipient.user_id {
        return Err(HognetSdkError::MessageDecryptionFailed);
    }

    let envelope: Versioned<EncryptedDirectMessage> =
        serde_json::from_slice(&message.payload.ciphertext)
            .map_err(|_| HognetSdkError::MessageDecryptionFailed)?;

    verify_public_profile(&envelope.payload.sender_profile)?;

    if envelope.payload.sender_profile.user_id != message.payload.sender {
        return Err(HognetSdkError::MessageDecryptionFailed);
    }

    let shared_key = derive_shared_key(
        &identity_encryption_secret(recipient)?,
        &encryption_public_key(&envelope.payload.sender_profile.encryption_public_key)?,
    );
    let encrypted = EncryptedMessage {
        nonce: fixed_nonce(&envelope.payload.nonce)?,
        ciphertext: envelope.payload.ciphertext.clone(),
    };
    let plaintext = decrypt_message(&shared_key, &encrypted)
        .map_err(|_| HognetSdkError::MessageDecryptionFailed)?;
    let (metadata, payload) = decode_direct_plaintext(&plaintext)?;

    Ok(DecryptedDirectMessage {
        sender_profile: envelope.payload.sender_profile,
        metadata,
        payload,
    })
}

fn decode_direct_plaintext(
    plaintext: &[u8],
) -> Result<(DirectMessageMetadata, DirectMessagePayload), HognetSdkError> {
    if let Ok(decoded) = serde_json::from_slice::<Versioned<DirectMessagePlaintext>>(plaintext) {
        return Ok((decoded.payload.metadata, decoded.payload.payload));
    }

    let legacy: Versioned<DirectMessagePayload> =
        serde_json::from_slice(plaintext).map_err(|_| HognetSdkError::MessageDecryptionFailed)?;
    Ok((DirectMessageMetadata::default(), legacy.payload))
}

pub(crate) fn contact_from_profile(profile: &PublicProfile, trusted_at: Timestamp) -> Contact {
    Contact {
        user_id: profile.user_id.clone(),
        display_name: profile.display_name.clone(),
        public_key: profile.public_key.clone(),
        encryption_public_key: profile.encryption_public_key.clone(),
        trusted_at,
    }
}

fn public_profile(identity: &LocalIdentity) -> PublicProfile {
    let mut profile = PublicProfile {
        user_id: identity.user_id.clone(),
        display_name: identity.display_name.clone(),
        public_key: identity.public_key.clone(),
        encryption_public_key: identity.encryption_public_key.clone(),
        signature: Vec::new(),
    };

    profile.signature = identity.sign(&profile.signing_bytes());
    profile
}

fn verify_public_profile(profile: &PublicProfile) -> Result<(), HognetSdkError> {
    if derive_user_id(&profile.public_key) != profile.user_id {
        return Err(HognetSdkError::InvalidContactProfile);
    }

    if profile.encryption_public_key.len() != 32 {
        return Err(HognetSdkError::InvalidContactProfile);
    }

    verify_identity_signature(
        &profile.public_key,
        &profile.signing_bytes(),
        &profile.signature,
    )
    .map_err(|_| HognetSdkError::InvalidContactProfile)
}

fn identity_encryption_secret(identity: &LocalIdentity) -> Result<X25519Secret, HognetSdkError> {
    let bytes: [u8; 32] = identity
        .encryption_secret_key
        .as_slice()
        .try_into()
        .map_err(|_| HognetSdkError::MessageEncryptionFailed)?;

    Ok(X25519Secret::from_bytes(bytes))
}

fn encryption_public_key(bytes: &[u8]) -> Result<X25519PublicKey, HognetSdkError> {
    let bytes: [u8; 32] = bytes
        .try_into()
        .map_err(|_| HognetSdkError::InvalidContactProfile)?;

    Ok(X25519PublicKey(bytes))
}

fn fixed_nonce(bytes: &[u8]) -> Result<[u8; 12], HognetSdkError> {
    bytes
        .try_into()
        .map_err(|_| HognetSdkError::MessageDecryptionFailed)
}

fn direct_message_id(
    sender: &UserId,
    recipient: &UserId,
    ciphertext: &[u8],
    created_at: Timestamp,
) -> MessageId {
    let mut hasher = Sha256::new();

    hasher.update(sender.0.as_bytes());
    hasher.update([0]);
    hasher.update(recipient.0.as_bytes());
    hasher.update([0]);
    hasher.update(created_at.0.to_be_bytes());
    hasher.update([0]);
    hasher.update(ciphertext);

    MessageId(format!(
        "message:{}",
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(hasher.finalize())
    ))
}
