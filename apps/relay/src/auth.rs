use axum::http::{HeaderMap, StatusCode};
use base64::{Engine, engine::general_purpose::STANDARD};
use hognet_identity::{derive_user_id, verify_identity_signature};
use hognet_protocol::RelayAuth;
use hognet_types::{Timestamp, UserId};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
    time::Duration,
};

use crate::store::RelayStore;

const AUTH_CLOCK_SKEW: Duration = Duration::from_secs(10);

pub const HEADER_USER_ID: &str = "x-hognet-user-id";
pub const HEADER_PUBLIC_KEY: &str = "x-hognet-public-key";
pub const HEADER_CREATED_AT: &str = "x-hognet-created-at";
pub const HEADER_EXPIRES_AT: &str = "x-hognet-expires-at";
pub const HEADER_NONCE: &str = "x-hognet-nonce";
pub const HEADER_SIGNATURE: &str = "x-hognet-signature";

#[derive(Clone, Debug, Default)]
pub struct RelayAuthVerifier {
    used_nonces: Arc<Mutex<HashSet<AuthNonce>>>,
}

#[derive(Clone, Copy, Debug)]
pub struct RelayAuthRequest<'a> {
    pub headers: &'a HeaderMap,
    pub expected_user_id: &'a UserId,
    pub method: &'a str,
    pub path: &'a str,
    pub body: &'a [u8],
    pub now: Timestamp,
}

impl RelayAuthVerifier {
    pub fn verify(
        &self,
        headers: &HeaderMap,
        expected_user_id: &UserId,
        method: &str,
        path: &str,
        body: &[u8],
        now: Timestamp,
    ) -> Result<(), StatusCode> {
        let request = RelayAuthRequest {
            headers,
            expected_user_id,
            method,
            path,
            body,
            now,
        };
        let auth = validate_auth(request, AuthTtl::Any)?;

        let nonce = AuthNonce {
            user_id: auth.user_id,
            nonce: auth.nonce,
        };
        let mut used_nonces = self
            .used_nonces
            .lock()
            .expect("relay auth nonce lock is not poisoned");

        if !used_nonces.insert(nonce) {
            return Err(StatusCode::UNAUTHORIZED);
        }

        Ok(())
    }

    pub async fn verify_with_store(
        &self,
        store: &impl RelayStore,
        request: RelayAuthRequest<'_>,
        auth_max_ttl: Duration,
    ) -> Result<(), StatusCode> {
        let auth = match validate_auth(request, AuthTtl::Max(auth_max_ttl)) {
            Ok(auth) => auth,
            Err(status) => {
                let _ = store.increment_rejected_auth(1).await;
                return Err(status);
            }
        };

        match store
            .reserve_nonce(
                &auth.user_id,
                &auth.nonce,
                replay_nonce_expires_at(auth.expires_at, request.now),
            )
            .await
        {
            Ok(true) => {
                let _ = store.increment_accepted_auth(1).await;
                Ok(())
            }
            Ok(false) => {
                let _ = store.increment_rejected_auth(1).await;
                Err(StatusCode::UNAUTHORIZED)
            }
            Err(_) => {
                let _ = store.increment_rejected_auth(1).await;
                Err(StatusCode::INTERNAL_SERVER_ERROR)
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct AuthNonce {
    user_id: UserId,
    nonce: String,
}

pub fn body_sha256_hex(body: &[u8]) -> String {
    let digest = Sha256::digest(body);
    hex::encode(digest)
}

#[derive(Clone, Copy, Debug)]
enum AuthTtl {
    Any,
    Max(Duration),
}

fn validate_auth(
    request: RelayAuthRequest<'_>,
    auth_ttl: AuthTtl,
) -> Result<RelayAuth, StatusCode> {
    let auth = relay_auth_from_headers(request.headers)?;

    if auth.user_id != *request.expected_user_id {
        return Err(StatusCode::UNAUTHORIZED);
    }

    if auth.nonce.trim().is_empty() || auth.expires_at < auth.created_at {
        return Err(StatusCode::UNAUTHORIZED);
    }

    if is_too_far_in_future(auth.created_at, request.now)
        || is_too_far_expired(auth.expires_at, request.now)
    {
        return Err(StatusCode::UNAUTHORIZED);
    }

    if let AuthTtl::Max(auth_max_ttl) = auth_ttl {
        let ttl_millis = auth.expires_at.0.saturating_sub(auth.created_at.0);
        let max_ttl_millis = i64::try_from(auth_max_ttl.as_millis()).unwrap_or(i64::MAX);

        if ttl_millis > max_ttl_millis {
            return Err(StatusCode::UNAUTHORIZED);
        }
    }

    if derive_user_id(&auth.public_key) != auth.user_id {
        return Err(StatusCode::UNAUTHORIZED);
    }

    let body_sha256 = body_sha256_hex(request.body);
    let signing_bytes = auth.signing_bytes(request.method, request.path, &body_sha256);
    verify_identity_signature(&auth.public_key, &signing_bytes, &auth.signature)
        .map_err(|_| StatusCode::UNAUTHORIZED)?;

    Ok(auth)
}

fn is_too_far_in_future(created_at: Timestamp, now: Timestamp) -> bool {
    created_at.0 > now.0.saturating_add(clock_skew_millis())
}

fn is_too_far_expired(expires_at: Timestamp, now: Timestamp) -> bool {
    now.0 > expires_at.0.saturating_add(clock_skew_millis())
}

fn replay_nonce_expires_at(auth_expires_at: Timestamp, now: Timestamp) -> Timestamp {
    Timestamp(
        auth_expires_at
            .0
            .max(now.0.saturating_add(clock_skew_millis())),
    )
}

fn clock_skew_millis() -> i64 {
    i64::try_from(AUTH_CLOCK_SKEW.as_millis()).unwrap_or(i64::MAX)
}

fn relay_auth_from_headers(headers: &HeaderMap) -> Result<RelayAuth, StatusCode> {
    Ok(RelayAuth {
        user_id: UserId(header_str(headers, HEADER_USER_ID)?.to_owned()),
        public_key: decode_base64_header(headers, HEADER_PUBLIC_KEY)?,
        created_at: Timestamp(parse_timestamp_header(headers, HEADER_CREATED_AT)?),
        expires_at: Timestamp(parse_timestamp_header(headers, HEADER_EXPIRES_AT)?),
        nonce: header_str(headers, HEADER_NONCE)?.to_owned(),
        signature: decode_base64_header(headers, HEADER_SIGNATURE)?,
    })
}

fn header_str<'a>(headers: &'a HeaderMap, name: &str) -> Result<&'a str, StatusCode> {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .ok_or(StatusCode::UNAUTHORIZED)
}

fn parse_timestamp_header(headers: &HeaderMap, name: &str) -> Result<i64, StatusCode> {
    header_str(headers, name)?
        .parse()
        .map_err(|_| StatusCode::UNAUTHORIZED)
}

fn decode_base64_header(headers: &HeaderMap, name: &str) -> Result<Vec<u8>, StatusCode> {
    STANDARD
        .decode(header_str(headers, name)?)
        .map_err(|_| StatusCode::UNAUTHORIZED)
}
