use hognet_crypto::{
    CryptoError, PassphraseKdfParams, decrypt_file_chunk, decrypt_message, derive_passphrase_key,
    derive_shared_key, encrypt_file_chunk, encrypt_message, generate_signing_keypair,
    generate_x25519_secret, sign, verify,
};

#[test]
fn signs_and_verifies_messages() {
    let keypair = generate_signing_keypair();
    let public_key = keypair.public_key();
    let signature = sign(&keypair, b"hello hognet");

    verify(&public_key, b"hello hognet", &signature).expect("valid signature");
}

#[test]
fn rejects_modified_messages() {
    let keypair = generate_signing_keypair();
    let public_key = keypair.public_key();
    let signature = sign(&keypair, b"hello hognet");

    assert!(verify(&public_key, b"modified", &signature).is_err());
}

#[test]
fn derives_matching_x25519_shared_keys() {
    let alice = generate_x25519_secret();
    let bob = generate_x25519_secret();

    let alice_key = derive_shared_key(&alice, &bob.public_key());
    let bob_key = derive_shared_key(&bob, &alice.public_key());

    assert_eq!(alice_key, bob_key);
}

#[test]
fn x25519_secret_round_trips_from_bytes() {
    let secret = generate_x25519_secret();
    let restored = hognet_crypto::X25519Secret::from_bytes(secret.to_bytes());

    assert_eq!(restored.public_key(), secret.public_key());
}

#[test]
fn encrypts_and_decrypts_messages() {
    let key = [7_u8; 32];
    let encrypted = encrypt_message(&key, b"relay-backed delivery").expect("encrypt");
    let plaintext = decrypt_message(&key, &encrypted).expect("decrypt");

    assert_eq!(plaintext, b"relay-backed delivery");
}

#[test]
fn file_chunk_encryption_round_trips_with_24_byte_nonce() {
    let key = [11_u8; 32];
    let plaintext = b"chunk data for relay blob storage";

    let encrypted = encrypt_file_chunk(&key, plaintext).expect("encrypt file chunk");
    let decrypted = decrypt_file_chunk(&key, &encrypted).expect("decrypt file chunk");

    assert_eq!(encrypted.nonce.len(), 24);
    assert_ne!(encrypted.ciphertext, plaintext);
    assert_eq!(decrypted, plaintext);
}

#[test]
fn file_chunk_decryption_rejects_wrong_key() {
    let key = [13_u8; 32];
    let wrong_key = [17_u8; 32];
    let encrypted = encrypt_file_chunk(&key, b"private file chunk").expect("encrypt file chunk");

    let error = decrypt_file_chunk(&wrong_key, &encrypted).expect_err("wrong key should fail");

    assert_eq!(error, CryptoError::DecryptionFailed);
}

#[test]
fn derives_stable_passphrase_key_from_same_salt() {
    let params = PassphraseKdfParams {
        salt: [9_u8; 16],
        memory_cost_kib: 8,
        time_cost: 1,
        parallelism: 1,
    };

    let first = derive_passphrase_key("correct horse battery staple", &params).expect("first key");
    let second =
        derive_passphrase_key("correct horse battery staple", &params).expect("second key");

    assert_eq!(first, second);
}
