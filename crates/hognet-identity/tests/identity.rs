use base64::{Engine, engine::general_purpose::STANDARD};
use hognet_crypto::{
    decrypt_message, derive_passphrase_key, encrypt_message, generate_passphrase_kdf_params,
};
use hognet_identity::{
    IdentityExportBundleV1, IdentityVaultError, IdentityVaultKdfV1, LocalDevice, LocalIdentity,
    derive_user_id,
};
use hognet_types::{Timestamp, UserId};
use serde::Serialize;

#[test]
fn generates_local_identity_with_one_device() {
    let identity = LocalIdentity::generate("kit".to_owned(), Timestamp(1));

    assert_eq!(identity.display_name, "kit");
    assert_eq!(identity.devices.len(), 1);
    assert_eq!(identity.encryption_public_key.len(), 32);
    assert_eq!(identity.encryption_secret_key.len(), 32);
}

#[test]
fn can_add_device_to_local_identity() {
    let mut identity = LocalIdentity::generate("kit".to_owned(), Timestamp(1));
    let device_id = identity.add_device(Timestamp(2));

    assert_eq!(identity.devices.len(), 2);
    assert_eq!(identity.devices[1].device_id, device_id);
}

#[test]
fn local_identity_signatures_verify_against_public_profile() {
    let identity = LocalIdentity::generate("kit".to_owned(), Timestamp(1));
    let payload = b"invite bootstrap payload";
    let signature = identity.sign(payload);

    hognet_identity::verify_identity_signature(&identity.public_key, payload, &signature)
        .expect("signature verifies");
}

#[test]
fn user_id_is_derived_from_public_key() {
    let identity = LocalIdentity::generate("kit".to_owned(), Timestamp(1));

    assert_eq!(derive_user_id(&identity.public_key), identity.user_id);
}

#[test]
fn identity_export_bundle_round_trips_with_passphrase() {
    let identity = LocalIdentity::generate("kit".to_owned(), Timestamp(1));

    let bundle = identity
        .export_encrypted("correct horse battery staple")
        .expect("export encrypted identity");
    let restored = LocalIdentity::import_encrypted(&bundle, "correct horse battery staple")
        .expect("import encrypted identity");

    assert_eq!(restored.user_id, identity.user_id);
    assert_eq!(restored.display_name, "kit");
    assert_eq!(restored.signing_key, identity.signing_key);
    assert_eq!(
        restored.encryption_public_key,
        identity.encryption_public_key
    );
    assert_eq!(
        restored.encryption_secret_key,
        identity.encryption_secret_key
    );
}

#[test]
fn identity_export_bundle_migrates_missing_encryption_key_material() {
    let legacy = LegacyLocalIdentity::from(LocalIdentity::generate("kit".to_owned(), Timestamp(1)));
    let bundle = legacy_identity_bundle(&legacy, "correct horse battery staple");

    let restored = LocalIdentity::import_encrypted(&bundle, "correct horse battery staple")
        .expect("import legacy encrypted identity");

    assert_eq!(restored.user_id, legacy.user_id);
    assert_eq!(restored.display_name, "kit");
    assert_eq!(restored.signing_key, legacy.signing_key);
    assert_eq!(restored.encryption_public_key.len(), 32);
    assert_eq!(restored.encryption_secret_key.len(), 32);

    let encrypted = hognet_crypto::encrypt_message(
        &hognet_crypto::derive_shared_key(
            &hognet_crypto::X25519Secret::from_bytes(
                restored
                    .encryption_secret_key
                    .as_slice()
                    .try_into()
                    .unwrap(),
            ),
            &hognet_crypto::X25519PublicKey(
                restored
                    .encryption_public_key
                    .as_slice()
                    .try_into()
                    .unwrap(),
            ),
        ),
        b"self-check",
    )
    .expect("encrypt self-check");
    let key = hognet_crypto::derive_shared_key(
        &hognet_crypto::X25519Secret::from_bytes(
            restored
                .encryption_secret_key
                .as_slice()
                .try_into()
                .unwrap(),
        ),
        &hognet_crypto::X25519PublicKey(
            restored
                .encryption_public_key
                .as_slice()
                .try_into()
                .unwrap(),
        ),
    );
    let plaintext = decrypt_message(&key, &encrypted).expect("decrypt self-check");

    assert_eq!(plaintext, b"self-check");
}

#[test]
fn identity_export_bundle_rejects_wrong_passphrase() {
    let identity = LocalIdentity::generate("kit".to_owned(), Timestamp(1));
    let bundle = identity
        .export_encrypted("correct horse battery staple")
        .expect("export encrypted identity");

    let result = LocalIdentity::import_encrypted(&bundle, "wrong passphrase");

    assert_eq!(result, Err(IdentityVaultError::DecryptionFailed));
}

#[test]
fn identity_export_bundle_rejects_empty_passphrase() {
    let identity = LocalIdentity::generate("kit".to_owned(), Timestamp(1));

    let result = identity.export_encrypted("");

    assert_eq!(result, Err(IdentityVaultError::EmptyPassphrase));
}

#[derive(Serialize)]
struct LegacyLocalIdentity {
    user_id: UserId,
    display_name: String,
    public_key: Vec<u8>,
    signing_key: Vec<u8>,
    devices: Vec<LocalDevice>,
}

impl From<LocalIdentity> for LegacyLocalIdentity {
    fn from(identity: LocalIdentity) -> Self {
        Self {
            user_id: identity.user_id,
            display_name: identity.display_name,
            public_key: identity.public_key,
            signing_key: identity.signing_key,
            devices: identity.devices,
        }
    }
}

fn legacy_identity_bundle(identity: &LegacyLocalIdentity, passphrase: &str) -> String {
    let kdf = generate_passphrase_kdf_params();
    let key = derive_passphrase_key(passphrase, &kdf).expect("derive key");
    let plaintext = serde_json::to_vec(identity).expect("serialize legacy identity");
    let encrypted = encrypt_message(&key, &plaintext).expect("encrypt legacy identity");
    let bundle = IdentityExportBundleV1 {
        version: 1,
        kdf: IdentityVaultKdfV1 {
            algorithm: "argon2id-v1".to_owned(),
            salt_b64: STANDARD.encode(kdf.salt),
            memory_cost_kib: kdf.memory_cost_kib,
            time_cost: kdf.time_cost,
            parallelism: kdf.parallelism,
        },
        cipher: "chacha20poly1305-v1".to_owned(),
        nonce_b64: STANDARD.encode(encrypted.nonce),
        ciphertext_b64: STANDARD.encode(encrypted.ciphertext),
    };

    serde_json::to_string(&bundle).expect("serialize legacy bundle")
}
