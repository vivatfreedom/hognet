use std::{
    collections::HashMap,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::{Arc, Mutex},
    time::{Duration, SystemTime},
};

use axum::{
    Json,
    body::to_bytes,
    extract::{ConnectInfo, OriginalUri, Request, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use hognet_protocol::{CallRelayCredentialRequest, Versioned};
use hognet_types::UserId;

use crate::{
    RelayNode, auth,
    call_relay::backend::{CallRelayBackendError, CallRelayCredentialIssueRequest},
    error::RelayError,
    now,
};

const DEFAULT_CREDENTIAL_TTL_SECONDS: u32 = 600;
const MAX_CREDENTIAL_TTL_SECONDS: u32 = 1_800;
const CREDENTIAL_RATE_LIMIT_PER_MINUTE: u32 = 8;
const REQUESTED_AT_CLOCK_SKEW_MILLIS: i64 = 10_000;

pub async fn issue_credentials(
    State(node): State<RelayNode>,
    OriginalUri(original_uri): OriginalUri,
    request: Request,
) -> Result<Response, RelayError> {
    let max_body_bytes = node.max_message_body_bytes();
    let source_ip = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ConnectInfo(addr)| addr.ip())
        .unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST));
    let headers = request.headers().clone();
    let body = to_bytes(request.into_body(), max_body_bytes.saturating_add(1))
        .await
        .map_err(|_| RelayError::PayloadTooLarge)?;

    if body.len() > max_body_bytes {
        return Err(RelayError::PayloadTooLarge);
    }

    let authenticated_user_id = authenticated_user_id(&headers)?;
    let request: Versioned<CallRelayCredentialRequest> =
        serde_json::from_slice(&body).map_err(|_| RelayError::BadRequest)?;
    let received_at = now();

    node.verify_auth(auth::RelayAuthRequest {
        headers: &headers,
        expected_user_id: &authenticated_user_id,
        method: "POST",
        path: original_uri.path(),
        body: &body,
        now: received_at,
    })
    .await?;

    if !requested_at_within_clock_skew(request.payload.requested_at, received_at) {
        return Err(RelayError::BadRequest);
    }

    if !node.check_call_relay_credential_rate_limit(
        &authenticated_user_id,
        source_ip,
        SystemTime::now(),
    ) {
        return Err(RelayError::TooManyRequests);
    }

    let issue_request = CallRelayCredentialIssueRequest {
        authenticated_user_id,
        source_ip,
        call_id: request.payload.call_id,
        media: request.payload.media,
        requested_ttl_seconds: normalize_requested_ttl(request.payload.requested_ttl_seconds),
        requested_at: received_at,
    };

    let credentials = match node.issue_call_relay_credentials(issue_request).await {
        Ok(credentials) => credentials,
        Err(CallRelayBackendError::Disabled) => {
            return Ok(StatusCode::SERVICE_UNAVAILABLE.into_response());
        }
        Err(CallRelayBackendError::Config(error)) => return Err(RelayError::Storage(error)),
        Err(CallRelayBackendError::Internal(error)) => return Err(RelayError::Storage(error)),
    };

    Ok(Json(Versioned::current(credentials)).into_response())
}

#[derive(Clone, Debug)]
pub struct CallRelayCredentialRateLimiter {
    capacity: u32,
    window: Duration,
    buckets: Arc<Mutex<HashMap<CredentialRateLimitKey, CredentialRateLimitWindow>>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct CredentialRateLimitKey {
    user_id: UserId,
    source_ip: IpAddr,
}

#[derive(Clone, Debug)]
struct CredentialRateLimitWindow {
    started_at: SystemTime,
    count: u32,
}

impl Default for CallRelayCredentialRateLimiter {
    fn default() -> Self {
        Self::new(CREDENTIAL_RATE_LIMIT_PER_MINUTE, Duration::from_secs(60))
    }
}

impl CallRelayCredentialRateLimiter {
    pub fn new(capacity: u32, window: Duration) -> Self {
        Self {
            capacity,
            window,
            buckets: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn check(&self, user_id: &UserId, source_ip: IpAddr, now: SystemTime) -> bool {
        if self.capacity == 0 {
            return true;
        }

        let mut buckets = self
            .buckets
            .lock()
            .expect("credential rate limiter lock poisoned");
        buckets.retain(|_, window| !window.is_expired(now, self.window));

        let window = buckets
            .entry(CredentialRateLimitKey {
                user_id: user_id.clone(),
                source_ip,
            })
            .or_insert(CredentialRateLimitWindow {
                started_at: now,
                count: 0,
            });

        if now
            .duration_since(window.started_at)
            .map_or(true, |elapsed| elapsed >= self.window)
        {
            window.started_at = now;
            window.count = 0;
        }

        if window.count >= self.capacity {
            return false;
        }

        window.count += 1;
        true
    }
}

impl CredentialRateLimitWindow {
    fn is_expired(&self, now: SystemTime, window: Duration) -> bool {
        now.duration_since(self.started_at)
            .map_or(true, |elapsed| elapsed >= window)
    }
}

fn authenticated_user_id(headers: &HeaderMap) -> Result<UserId, RelayError> {
    headers
        .get(auth::HEADER_USER_ID)
        .and_then(|value| value.to_str().ok())
        .map(|value| UserId(value.to_owned()))
        .ok_or(RelayError::Unauthorized)
}

fn normalize_requested_ttl(requested_ttl_seconds: u32) -> u32 {
    if requested_ttl_seconds == 0 {
        DEFAULT_CREDENTIAL_TTL_SECONDS
    } else {
        requested_ttl_seconds.min(MAX_CREDENTIAL_TTL_SECONDS)
    }
}

fn requested_at_within_clock_skew(
    requested_at: hognet_types::Timestamp,
    received_at: hognet_types::Timestamp,
) -> bool {
    let earliest = received_at.0.saturating_sub(REQUESTED_AT_CLOCK_SKEW_MILLIS);
    let latest = received_at.0.saturating_add(REQUESTED_AT_CLOCK_SKEW_MILLIS);

    requested_at.0 >= earliest && requested_at.0 <= latest
}
