use base64::{Engine, engine::general_purpose::STANDARD};
use hognet_crypto::{
    Ed25519PublicKey, EncryptedMessage, PassphraseKdfParams, SignatureBytes, SigningKeypair,
    decrypt_message, derive_passphrase_key, encrypt_message, generate_passphrase_kdf_params,
    generate_signing_keypair, generate_x25519_secret, sign, verify,
};
use hognet_types::{DeviceId, NodeId, Timestamp, UserId};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum IdentitySignatureError {
    #[error("invalid public key length")]
    InvalidPublicKeyLength,
    #[error("invalid signature length")]
    InvalidSignatureLength,
    #[error("signature verification failed")]
    VerificationFailed,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum IdentityVaultError {
    #[error("passphrase cannot be empty")]
    EmptyPassphrase,
    #[error("identity bundle is not valid json")]
    InvalidBundle,
    #[error("identity bundle version is not supported")]
    UnsupportedVersion,
    #[error("identity bundle payload is malformed")]
    MalformedBundle,
    #[error("identity decryption failed")]
    DecryptionFailed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdentityExportBundleV1 {
    pub version: u16,
    pub kdf: IdentityVaultKdfV1,
    pub cipher: String,
    pub nonce_b64: String,
    pub ciphertext_b64: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdentityVaultKdfV1 {
    pub algorithm: String,
    pub salt_b64: String,
    pub memory_cost_kib: u32,
    pub time_cost: u32,
    pub parallelism: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalIdentity {
    pub user_id: UserId,
    pub display_name: String,
    pub public_key: Vec<u8>,
    pub signing_key: Vec<u8>,
    #[serde(default)]
    pub encryption_public_key: Vec<u8>,
    #[serde(default)]
    pub encryption_secret_key: Vec<u8>,
    pub devices: Vec<LocalDevice>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalDevice {
    pub device_id: DeviceId,
    pub public_key: Vec<u8>,
    pub signing_key: Vec<u8>,
    pub created_at: Timestamp,
}

impl LocalIdentity {
    pub fn generate(display_name: String, created_at: Timestamp) -> Self {
        let user_keypair = generate_signing_keypair();
        let user_public_key = user_keypair.public_key().0;
        let encryption_secret = generate_x25519_secret();
        let encryption_public_key = encryption_secret.public_key().0;
        let device = LocalDevice::generate(created_at);

        Self {
            user_id: derive_user_id(&user_public_key),
            display_name,
            public_key: user_public_key.to_vec(),
            signing_key: user_keypair.to_bytes().to_vec(),
            encryption_public_key: encryption_public_key.to_vec(),
            encryption_secret_key: encryption_secret.to_bytes().to_vec(),
            devices: vec![device],
        }
    }

    pub fn add_device(&mut self, created_at: Timestamp) -> DeviceId {
        let device = LocalDevice::generate(created_at);
        let device_id = device.device_id.clone();

        self.devices.push(device);
        device_id
    }

    pub fn sign(&self, payload: &[u8]) -> Vec<u8> {
        let keypair = SigningKeypair::from_bytes(fixed_32_bytes(&self.signing_key));
        sign(&keypair, payload).0.to_vec()
    }

    pub fn export_encrypted(&self, passphrase: &str) -> Result<String, IdentityVaultError> {
        let passphrase = validate_passphrase(passphrase)?;
        let kdf_params = generate_passphrase_kdf_params();
        let key = derive_passphrase_key(passphrase, &kdf_params)
            .map_err(|_| IdentityVaultError::DecryptionFailed)?;
        let plaintext =
            serde_json::to_vec(self).map_err(|_| IdentityVaultError::MalformedBundle)?;
        let encrypted =
            encrypt_message(&key, &plaintext).map_err(|_| IdentityVaultError::DecryptionFailed)?;
        let bundle = IdentityExportBundleV1::from_encrypted(kdf_params, encrypted);

        serde_json::to_string(&bundle).map_err(|_| IdentityVaultError::MalformedBundle)
    }

    pub fn import_encrypted(
        bundle_json: &str,
        passphrase: &str,
    ) -> Result<Self, IdentityVaultError> {
        let passphrase = validate_passphrase(passphrase)?;
        let bundle: IdentityExportBundleV1 =
            serde_json::from_str(bundle_json).map_err(|_| IdentityVaultError::InvalidBundle)?;

        if bundle.version != 1 {
            return Err(IdentityVaultError::UnsupportedVersion);
        }

        let (kdf_params, encrypted) = bundle.into_encrypted()?;
        let key = derive_passphrase_key(passphrase, &kdf_params)
            .map_err(|_| IdentityVaultError::DecryptionFailed)?;
        let plaintext =
            decrypt_message(&key, &encrypted).map_err(|_| IdentityVaultError::DecryptionFailed)?;

        let mut identity: Self =
            serde_json::from_slice(&plaintext).map_err(|_| IdentityVaultError::MalformedBundle)?;
        identity.ensure_encryption_key_material();

        Ok(identity)
    }

    pub fn ensure_encryption_key_material(&mut self) {
        if self.encryption_public_key.len() == 32 && self.encryption_secret_key.len() == 32 {
            return;
        }

        let encryption_secret = generate_x25519_secret();

        self.encryption_public_key = encryption_secret.public_key().0.to_vec();
        self.encryption_secret_key = encryption_secret.to_bytes().to_vec();
    }
}

impl IdentityExportBundleV1 {
    fn from_encrypted(kdf_params: PassphraseKdfParams, encrypted: EncryptedMessage) -> Self {
        Self {
            version: 1,
            kdf: IdentityVaultKdfV1 {
                algorithm: "argon2id-v1".to_owned(),
                salt_b64: STANDARD.encode(kdf_params.salt),
                memory_cost_kib: kdf_params.memory_cost_kib,
                time_cost: kdf_params.time_cost,
                parallelism: kdf_params.parallelism,
            },
            cipher: "chacha20poly1305-v1".to_owned(),
            nonce_b64: STANDARD.encode(encrypted.nonce),
            ciphertext_b64: STANDARD.encode(encrypted.ciphertext),
        }
    }

    fn into_encrypted(self) -> Result<(PassphraseKdfParams, EncryptedMessage), IdentityVaultError> {
        if self.kdf.algorithm != "argon2id-v1" || self.cipher != "chacha20poly1305-v1" {
            return Err(IdentityVaultError::UnsupportedVersion);
        }

        let salt = decode_fixed_16(&self.kdf.salt_b64)?;
        let nonce = decode_fixed_12(&self.nonce_b64)?;
        let ciphertext = STANDARD
            .decode(self.ciphertext_b64)
            .map_err(|_| IdentityVaultError::MalformedBundle)?;

        Ok((
            PassphraseKdfParams {
                salt,
                memory_cost_kib: self.kdf.memory_cost_kib,
                time_cost: self.kdf.time_cost,
                parallelism: self.kdf.parallelism,
            },
            EncryptedMessage { nonce, ciphertext },
        ))
    }
}

impl LocalDevice {
    pub fn generate(created_at: Timestamp) -> Self {
        let keypair = generate_signing_keypair();
        let public_key = keypair.public_key().0;
        let mut id_material = public_key.to_vec();
        id_material.extend_from_slice(&created_at.0.to_be_bytes());

        Self {
            device_id: DeviceId(derive_prefixed_id("device", &id_material)),
            public_key: public_key.to_vec(),
            signing_key: keypair.to_bytes().to_vec(),
            created_at,
        }
    }
}

pub fn verify_identity_signature(
    public_key: &[u8],
    payload: &[u8],
    signature: &[u8],
) -> Result<(), IdentitySignatureError> {
    let public_key: [u8; 32] = public_key
        .try_into()
        .map_err(|_| IdentitySignatureError::InvalidPublicKeyLength)?;
    let signature: [u8; 64] = signature
        .try_into()
        .map_err(|_| IdentitySignatureError::InvalidSignatureLength)?;

    verify(
        &Ed25519PublicKey(public_key),
        payload,
        &SignatureBytes(signature),
    )
    .map_err(|_| IdentitySignatureError::VerificationFailed)
}

pub fn derive_user_id(public_key: &[u8]) -> UserId {
    UserId(derive_prefixed_id("user", public_key))
}

pub fn derive_node_id(public_key: &[u8]) -> NodeId {
    NodeId(derive_prefixed_id("node", public_key))
}

fn derive_prefixed_id(prefix: &str, material: &[u8]) -> String {
    let digest = Sha256::digest(material);
    format!("{prefix}:{}", &hex::encode(digest)[..32])
}

fn fixed_32_bytes(bytes: &[u8]) -> [u8; 32] {
    bytes
        .try_into()
        .expect("local identity signing key has fixed 32-byte length")
}

fn validate_passphrase(passphrase: &str) -> Result<&str, IdentityVaultError> {
    let passphrase = passphrase.trim();

    if passphrase.is_empty() {
        return Err(IdentityVaultError::EmptyPassphrase);
    }

    Ok(passphrase)
}

fn decode_fixed_16(value: &str) -> Result<[u8; 16], IdentityVaultError> {
    let bytes = STANDARD
        .decode(value)
        .map_err(|_| IdentityVaultError::MalformedBundle)?;

    bytes
        .try_into()
        .map_err(|_| IdentityVaultError::MalformedBundle)
}

fn decode_fixed_12(value: &str) -> Result<[u8; 12], IdentityVaultError> {
    let bytes = STANDARD
        .decode(value)
        .map_err(|_| IdentityVaultError::MalformedBundle)?;

    bytes
        .try_into()
        .map_err(|_| IdentityVaultError::MalformedBundle)
}

#[cfg(test)]
mod tests {
    use super::{derive_node_id, derive_prefixed_id, derive_user_id};

    #[test]
    fn derive_node_id_uses_node_prefix_and_differs_from_user_id() {
        let public_key = [7_u8; 32];

        let node_id = derive_node_id(&public_key);
        let user_id = derive_user_id(&public_key);

        assert_eq!(node_id.0, derive_prefixed_id("node", &public_key));
        assert_ne!(node_id.0, user_id.0);
    }
}
