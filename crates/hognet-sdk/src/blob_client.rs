use hognet_identity::LocalIdentity;
use hognet_protocol::{
    BlobSessionAck, BlobSessionCancel, BlobSessionComplete, BlobSessionCreate, BlobSessionCreated,
    BlobSessionState, Versioned,
};
use hognet_types::{BlobId, FileTransferId};
use reqwest::header::{CONTENT_TYPE, HeaderMap, HeaderValue};

use crate::{HognetSdkError, mailbox_client::relay_auth_headers};

pub const CHUNK_CONTENT_TYPE: &str = "application/vnd.hognet.blob-chunk.v1";

pub async fn create_session(
    endpoint: &str,
    identity: &LocalIdentity,
    create: &Versioned<BlobSessionCreate>,
    now_millis: i64,
) -> Result<Versioned<BlobSessionCreated>, HognetSdkError> {
    post_json(endpoint, identity, "/v1/blob-sessions", create, now_millis).await
}

pub async fn upload_chunk(
    endpoint: &str,
    identity: &LocalIdentity,
    transfer_id: &FileTransferId,
    blob_id: &BlobId,
    bytes: Vec<u8>,
    now_millis: i64,
) -> Result<Versioned<BlobSessionState>, HognetSdkError> {
    let endpoint = endpoint.trim_end_matches('/');
    let path = chunk_path(transfer_id, blob_id);
    let mut headers = relay_auth_headers(identity, "PUT", &path, &bytes, now_millis)?;
    headers.insert(CONTENT_TYPE, HeaderValue::from_static(CHUNK_CONTENT_TYPE));

    client()?
        .put(format!("{endpoint}{path}"))
        .headers(headers)
        .body(bytes)
        .send()
        .await
        .map_err(|_| HognetSdkError::RelayDeliveryFailed)?
        .error_for_status()
        .map_err(|_| HognetSdkError::RelayDeliveryFailed)?
        .json::<Versioned<BlobSessionState>>()
        .await
        .map_err(|_| HognetSdkError::RelayDeliveryFailed)
}

pub async fn download_chunk(
    endpoint: &str,
    identity: &LocalIdentity,
    transfer_id: &FileTransferId,
    blob_id: &BlobId,
    now_millis: i64,
) -> Result<Vec<u8>, HognetSdkError> {
    let endpoint = endpoint.trim_end_matches('/');
    let path = chunk_path(transfer_id, blob_id);
    let headers = relay_auth_headers(identity, "GET", &path, &[], now_millis)?;

    Ok(client()?
        .get(format!("{endpoint}{path}"))
        .headers(headers)
        .send()
        .await
        .map_err(|_| HognetSdkError::RelayDeliveryFailed)?
        .error_for_status()
        .map_err(|_| HognetSdkError::RelayDeliveryFailed)?
        .bytes()
        .await
        .map_err(|_| HognetSdkError::RelayDeliveryFailed)?
        .to_vec())
}

pub async fn download_chunk_limited(
    endpoint: &str,
    identity: &LocalIdentity,
    transfer_id: &FileTransferId,
    blob_id: &BlobId,
    max_bytes: u64,
    now_millis: i64,
) -> Result<Vec<u8>, HognetSdkError> {
    let endpoint = endpoint.trim_end_matches('/');
    let path = chunk_path(transfer_id, blob_id);
    let headers = relay_auth_headers(identity, "GET", &path, &[], now_millis)?;

    let mut response = client()?
        .get(format!("{endpoint}{path}"))
        .headers(headers)
        .send()
        .await
        .map_err(|_| HognetSdkError::RelayDeliveryFailed)?
        .error_for_status()
        .map_err(|_| HognetSdkError::RelayDeliveryFailed)?;

    if response
        .content_length()
        .is_some_and(|content_length| content_length > max_bytes)
    {
        return Err(HognetSdkError::RelayDeliveryFailed);
    }

    let mut bytes = Vec::new();
    let mut total_bytes = 0_u64;
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| HognetSdkError::RelayDeliveryFailed)?
    {
        let chunk_len =
            u64::try_from(chunk.len()).map_err(|_| HognetSdkError::RelayDeliveryFailed)?;
        total_bytes = total_bytes
            .checked_add(chunk_len)
            .ok_or(HognetSdkError::RelayDeliveryFailed)?;
        if total_bytes > max_bytes {
            return Err(HognetSdkError::RelayDeliveryFailed);
        }
        bytes.extend_from_slice(&chunk);
    }

    Ok(bytes)
}

pub async fn complete_session(
    endpoint: &str,
    identity: &LocalIdentity,
    complete: &Versioned<BlobSessionComplete>,
    now_millis: i64,
) -> Result<Versioned<BlobSessionState>, HognetSdkError> {
    let path = format!(
        "/v1/blob-sessions/{}/complete",
        path_segment(&complete.payload.transfer_id.0)
    );

    post_json(endpoint, identity, &path, complete, now_millis).await
}

pub async fn ack_session(
    endpoint: &str,
    identity: &LocalIdentity,
    ack: &Versioned<BlobSessionAck>,
    now_millis: i64,
) -> Result<Versioned<BlobSessionState>, HognetSdkError> {
    let path = format!(
        "/v1/blob-sessions/{}/ack",
        path_segment(&ack.payload.transfer_id.0)
    );

    post_json(endpoint, identity, &path, ack, now_millis).await
}

pub async fn cancel_session(
    endpoint: &str,
    identity: &LocalIdentity,
    cancel: &Versioned<BlobSessionCancel>,
    now_millis: i64,
) -> Result<Versioned<BlobSessionState>, HognetSdkError> {
    let path = format!(
        "/v1/blob-sessions/{}/cancel",
        path_segment(&cancel.payload.transfer_id.0)
    );

    post_json(endpoint, identity, &path, cancel, now_millis).await
}

async fn post_json<T, R>(
    endpoint: &str,
    identity: &LocalIdentity,
    path: &str,
    body: &Versioned<T>,
    now_millis: i64,
) -> Result<Versioned<R>, HognetSdkError>
where
    Versioned<T>: serde::Serialize,
    R: serde::de::DeserializeOwned,
{
    let endpoint = endpoint.trim_end_matches('/');
    let body = serde_json::to_vec(body).map_err(|_| HognetSdkError::RelayDeliveryFailed)?;
    let mut headers = relay_auth_headers(identity, "POST", path, &body, now_millis)?;
    insert_json_content_type(&mut headers);

    client()?
        .post(format!("{endpoint}{path}"))
        .headers(headers)
        .body(body)
        .send()
        .await
        .map_err(|_| HognetSdkError::RelayDeliveryFailed)?
        .error_for_status()
        .map_err(|_| HognetSdkError::RelayDeliveryFailed)?
        .json::<Versioned<R>>()
        .await
        .map_err(|_| HognetSdkError::RelayDeliveryFailed)
}

fn chunk_path(transfer_id: &FileTransferId, blob_id: &BlobId) -> String {
    format!(
        "/v1/blob-sessions/{}/chunks/{}",
        path_segment(&transfer_id.0),
        path_segment(&blob_id.0)
    )
}

fn path_segment(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());

    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b':' => {
                encoded.push(char::from(byte))
            }
            _ => {
                encoded.push('%');
                encoded.push_str(&hex::encode_upper([byte]));
            }
        }
    }

    encoded
}

fn insert_json_content_type(headers: &mut HeaderMap) {
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
}

fn client() -> Result<reqwest::Client, HognetSdkError> {
    reqwest::Client::builder()
        .no_proxy()
        .build()
        .map_err(|_| HognetSdkError::RelayDeliveryFailed)
}
