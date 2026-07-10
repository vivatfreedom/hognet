use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::{
    ChaCha20Poly1305, Nonce, XChaCha20Poly1305, XNonce,
    aead::{Aead, KeyInit},
};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use hkdf::Hkdf;
use rand_core::{OsRng, RngCore};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use thiserror::Error;
use x25519_dalek::{PublicKey as X25519DalekPublicKey, StaticSecret};

#[derive(Debug, Error, PartialEq, Eq)]
pub enum CryptoError {
    #[error("invalid public key")]
    InvalidPublicKey,
    #[error("invalid signature")]
    InvalidSignature,
    #[error("message encryption failed")]
    EncryptionFailed,
    #[error("message decryption failed")]
    DecryptionFailed,
    #[error("passphrase key derivation failed")]
    KeyDerivationFailed,
}

#[derive(Clone)]
pub struct SigningKeypair {
    signing_key: SigningKey,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ed25519PublicKey(pub [u8; 32]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SignatureBytes(pub [u8; 64]);

#[derive(Clone)]
pub struct X25519Secret {
    secret: StaticSecret,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct X25519PublicKey(pub [u8; 32]);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncryptedMessage {
    pub nonce: [u8; 12],
    pub ciphertext: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncryptedFileChunk {
    pub nonce: [u8; 24],
    pub ciphertext: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PassphraseKdfParams {
    pub salt: [u8; 16],
    pub memory_cost_kib: u32,
    pub time_cost: u32,
    pub parallelism: u32,
}

pub fn generate_signing_keypair() -> SigningKeypair {
    SigningKeypair {
        signing_key: SigningKey::generate(&mut OsRng),
    }
}

pub fn generate_passphrase_kdf_params() -> PassphraseKdfParams {
    let mut salt = [0_u8; 16];
    OsRng.fill_bytes(&mut salt);

    PassphraseKdfParams {
        salt,
        memory_cost_kib: 19_456,
        time_cost: 2,
        parallelism: 1,
    }
}

pub fn derive_passphrase_key(
    passphrase: &str,
    kdf_params: &PassphraseKdfParams,
) -> Result<[u8; 32], CryptoError> {
    let params = Params::new(
        kdf_params.memory_cost_kib,
        kdf_params.time_cost,
        kdf_params.parallelism,
        Some(32),
    )
    .map_err(|_| CryptoError::KeyDerivationFailed)?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut key = [0_u8; 32];

    argon2
        .hash_password_into(passphrase.as_bytes(), &kdf_params.salt, &mut key)
        .map_err(|_| CryptoError::KeyDerivationFailed)?;

    Ok(key)
}

impl SigningKeypair {
    pub fn public_key(&self) -> Ed25519PublicKey {
        Ed25519PublicKey(self.signing_key.verifying_key().to_bytes())
    }

    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self {
            signing_key: SigningKey::from_bytes(&bytes),
        }
    }

    pub fn to_bytes(&self) -> [u8; 32] {
        self.signing_key.to_bytes()
    }
}

pub fn sign(keypair: &SigningKeypair, message: &[u8]) -> SignatureBytes {
    SignatureBytes(keypair.signing_key.sign(message).to_bytes())
}

pub fn verify(
    public_key: &Ed25519PublicKey,
    message: &[u8],
    signature: &SignatureBytes,
) -> Result<(), CryptoError> {
    let verifying_key =
        VerifyingKey::from_bytes(&public_key.0).map_err(|_| CryptoError::InvalidPublicKey)?;
    let signature = Signature::from_bytes(&signature.0);

    verifying_key
        .verify(message, &signature)
        .map_err(|_| CryptoError::InvalidSignature)
}

pub fn generate_x25519_secret() -> X25519Secret {
    X25519Secret {
        secret: StaticSecret::random_from_rng(OsRng),
    }
}

impl X25519Secret {
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self {
            secret: StaticSecret::from(bytes),
        }
    }

    pub fn to_bytes(&self) -> [u8; 32] {
        self.secret.to_bytes()
    }

    pub fn public_key(&self) -> X25519PublicKey {
        X25519PublicKey(X25519DalekPublicKey::from(&self.secret).to_bytes())
    }
}

pub fn derive_shared_key(secret: &X25519Secret, peer_public: &X25519PublicKey) -> [u8; 32] {
    let peer_public = X25519DalekPublicKey::from(peer_public.0);
    let shared_secret = secret.secret.diffie_hellman(&peer_public);
    let hkdf = Hkdf::<Sha256>::new(None, shared_secret.as_bytes());
    let mut key = [0_u8; 32];

    hkdf.expand(b"hognet-x25519-v1", &mut key)
        .expect("32-byte HKDF output is valid");
    key
}

pub fn encrypt_message(key: &[u8; 32], plaintext: &[u8]) -> Result<EncryptedMessage, CryptoError> {
    let cipher = ChaCha20Poly1305::new_from_slice(key).expect("key length is fixed");
    let mut nonce = [0_u8; 12];
    OsRng.fill_bytes(&mut nonce);
    let ciphertext = cipher
        .encrypt(Nonce::from_slice(&nonce), plaintext)
        .map_err(|_| CryptoError::EncryptionFailed)?;

    Ok(EncryptedMessage { nonce, ciphertext })
}

pub fn decrypt_message(
    key: &[u8; 32],
    encrypted: &EncryptedMessage,
) -> Result<Vec<u8>, CryptoError> {
    let cipher = ChaCha20Poly1305::new_from_slice(key).expect("key length is fixed");

    cipher
        .decrypt(
            Nonce::from_slice(&encrypted.nonce),
            encrypted.ciphertext.as_ref(),
        )
        .map_err(|_| CryptoError::DecryptionFailed)
}

pub fn encrypt_file_chunk(
    key: &[u8; 32],
    plaintext: &[u8],
) -> Result<EncryptedFileChunk, CryptoError> {
    let cipher = XChaCha20Poly1305::new_from_slice(key).expect("key length is fixed");
    let mut nonce = [0_u8; 24];
    OsRng.fill_bytes(&mut nonce);
    let ciphertext = cipher
        .encrypt(XNonce::from_slice(&nonce), plaintext)
        .map_err(|_| CryptoError::EncryptionFailed)?;

    Ok(EncryptedFileChunk { nonce, ciphertext })
}

pub fn decrypt_file_chunk(
    key: &[u8; 32],
    encrypted: &EncryptedFileChunk,
) -> Result<Vec<u8>, CryptoError> {
    let cipher = XChaCha20Poly1305::new_from_slice(key).expect("key length is fixed");

    cipher
        .decrypt(
            XNonce::from_slice(&encrypted.nonce),
            encrypted.ciphertext.as_ref(),
        )
        .map_err(|_| CryptoError::DecryptionFailed)
}
