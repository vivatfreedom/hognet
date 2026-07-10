use base64::{Engine, engine::general_purpose::STANDARD};
use hognet_identity::LocalIdentity;
use hognet_protocol::{
    MailboxAcknowledge, MailboxMessages, MessageAck, MessageSend, RelayAuth, Versioned,
};
use hognet_types::Timestamp;
use rand_core::{OsRng, RngCore};
use reqwest::header::{HeaderMap, HeaderValue};
use sha2::{Digest, Sha256};

use crate::HognetSdkError;

const AUTH_TTL_MILLIS: i64 = 60_000;

pub async fn send_message(
    endpoint: &str,
    identity: &LocalIdentity,
    message: &Versioned<MessageSend>,
    now_millis: i64,
) -> Result<Versioned<MessageAck>, HognetSdkError> {
    let endpoint = endpoint.trim_end_matches('/');
    let path = "/v1/messages";
    let body = serde_json::to_vec(message).map_err(|_| HognetSdkError::RelayDeliveryFailed)?;
    let headers = relay_auth_headers(identity, "POST", path, &body, now_millis)?;

    reqwest::Client::builder()
        .no_proxy()
        .build()
        .map_err(|_| HognetSdkError::RelayDeliveryFailed)?
        .post(format!("{endpoint}{path}"))
        .headers(headers)
        .body(body)
        .send()
        .await
        .map_err(|_| HognetSdkError::RelayDeliveryFailed)?
        .error_for_status()
        .map_err(|_| HognetSdkError::RelayDeliveryFailed)?
        .json::<Versioned<MessageAck>>()
        .await
        .map_err(|_| HognetSdkError::RelayDeliveryFailed)
}

pub async fn fetch_mailbox(
    endpoint: &str,
    identity: &LocalIdentity,
    now_millis: i64,
) -> Result<Versioned<MailboxMessages>, HognetSdkError> {
    let endpoint = endpoint.trim_end_matches('/');
    let path = format!("/v1/mailbox/{}", identity.user_id.0);
    let headers = relay_auth_headers(identity, "GET", &path, &[], now_millis)?;

    reqwest::Client::builder()
        .no_proxy()
        .build()
        .map_err(|_| HognetSdkError::RelayDeliveryFailed)?
        .get(format!("{endpoint}{path}"))
        .headers(headers)
        .send()
        .await
        .map_err(|_| HognetSdkError::RelayDeliveryFailed)?
        .error_for_status()
        .map_err(|_| HognetSdkError::RelayDeliveryFailed)?
        .json::<Versioned<MailboxMessages>>()
        .await
        .map_err(|_| HognetSdkError::RelayDeliveryFailed)
}

pub async fn acknowledge_mailbox(
    endpoint: &str,
    identity: &LocalIdentity,
    ack: Versioned<MailboxAcknowledge>,
    now_millis: i64,
) -> Result<Versioned<MailboxMessages>, HognetSdkError> {
    let endpoint = endpoint.trim_end_matches('/');
    let path = format!("/v1/mailbox/{}/ack", identity.user_id.0);
    let body = serde_json::to_vec(&ack).map_err(|_| HognetSdkError::RelayDeliveryFailed)?;
    let headers = relay_auth_headers(identity, "POST", &path, &body, now_millis)?;

    reqwest::Client::builder()
        .no_proxy()
        .build()
        .map_err(|_| HognetSdkError::RelayDeliveryFailed)?
        .post(format!("{endpoint}{path}"))
        .headers(headers)
        .body(body)
        .send()
        .await
        .map_err(|_| HognetSdkError::RelayDeliveryFailed)?
        .error_for_status()
        .map_err(|_| HognetSdkError::RelayDeliveryFailed)?
        .json::<Versioned<MailboxMessages>>()
        .await
        .map_err(|_| HognetSdkError::RelayDeliveryFailed)
}

pub(crate) fn relay_auth_headers(
    identity: &LocalIdentity,
    method: &str,
    path: &str,
    body: &[u8],
    now_millis: i64,
) -> Result<HeaderMap, HognetSdkError> {
    let body_sha256 = body_sha256_hex(body);
    let mut auth = RelayAuth {
        user_id: identity.user_id.clone(),
        public_key: identity.public_key.clone(),
        created_at: Timestamp(now_millis),
        expires_at: Timestamp(now_millis + AUTH_TTL_MILLIS),
        nonce: nonce(),
        signature: Vec::new(),
    };
    auth.signature = identity.sign(&auth.signing_bytes(method, path, &body_sha256));

    let mut headers = HeaderMap::new();
    insert_header(&mut headers, "x-hognet-user-id", &auth.user_id.0)?;
    insert_header(
        &mut headers,
        "x-hognet-public-key",
        &STANDARD.encode(auth.public_key),
    )?;
    insert_header(
        &mut headers,
        "x-hognet-created-at",
        &auth.created_at.0.to_string(),
    )?;
    insert_header(
        &mut headers,
        "x-hognet-expires-at",
        &auth.expires_at.0.to_string(),
    )?;
    insert_header(&mut headers, "x-hognet-nonce", &auth.nonce)?;
    insert_header(
        &mut headers,
        "x-hognet-signature",
        &STANDARD.encode(auth.signature),
    )?;

    Ok(headers)
}

fn insert_header(
    headers: &mut HeaderMap,
    name: &'static str,
    value: &str,
) -> Result<(), HognetSdkError> {
    headers.insert(
        name,
        HeaderValue::from_str(value).map_err(|_| HognetSdkError::RelayDeliveryFailed)?,
    );

    Ok(())
}

fn body_sha256_hex(body: &[u8]) -> String {
    let digest = Sha256::digest(body);
    hex::encode(digest)
}

fn nonce() -> String {
    let mut bytes = [0_u8; 16];
    OsRng.fill_bytes(&mut bytes);
    STANDARD.encode(bytes)
}
