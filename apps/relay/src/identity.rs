use crate::store::{RelayStore, RelayStoreError, RelayStoreResult, StoredRelayIdentity};
use hognet_crypto::{SigningKeypair, generate_signing_keypair, sign};
use hognet_protocol::{RelayDescriptor, Versioned};
use hognet_types::{RelayId, Timestamp};
use sha2::{Digest, Sha256};

pub async fn load_or_create_keypair<S: RelayStore>(
    store: &S,
    now: Timestamp,
) -> RelayStoreResult<SigningKeypair> {
    if let Some(identity) = store.load_relay_identity().await? {
        let secret_key = identity
            .secret_key
            .try_into()
            .map_err(|secret_key: Vec<u8>| {
                RelayStoreError::Serialization(format!(
                    "stored relay secret key has {} bytes, expected 32",
                    secret_key.len()
                ))
            })?;

        return Ok(SigningKeypair::from_bytes(secret_key));
    }

    let keypair = generate_signing_keypair();
    store
        .save_relay_identity(StoredRelayIdentity {
            secret_key: keypair.to_bytes().to_vec(),
            public_key: keypair.public_key().0.to_vec(),
            created_at: now,
        })
        .await?;

    Ok(keypair)
}

pub fn descriptor_from_keypair(
    keypair: &SigningKeypair,
    endpoints: Vec<String>,
    expires_at: Timestamp,
    capabilities: Vec<String>,
) -> Versioned<RelayDescriptor> {
    let public_key = keypair.public_key().0.to_vec();
    let relay_id = RelayId(format!("relay:{}", relay_fingerprint(&public_key)));
    let mut descriptor = RelayDescriptor {
        relay_id,
        public_key,
        endpoints,
        capabilities,
        expires_at,
        signature: Vec::new(),
    };
    descriptor.signature = sign(keypair, &descriptor.signing_bytes()).0.to_vec();

    Versioned::current(descriptor)
}

fn relay_fingerprint(public_key: &[u8]) -> String {
    let digest = Sha256::digest(public_key);
    hex::encode(&digest[..8])
}
