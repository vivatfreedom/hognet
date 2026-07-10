use std::fmt;

use hognet_identity::LocalIdentity;
use hognet_protocol::{
    CallMediaKind, CallRelayCredentialRequest, CallRelayCredentials, RoutePurpose,
};
use hognet_storage::{SqliteStorage, StoredCallDirection, StoredCallStatus};
use hognet_types::{CallId, NodeId, Timestamp};
use serde::{Deserialize, Serialize};

use crate::{HognetSdkError, find_contact, node_client, routing};

const REQUESTED_CALL_RELAY_CREDENTIAL_TTL_SECONDS: u32 = 600;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IceServerSummary {
    pub urls: Vec<String>,
    pub username: String,
    pub credential: String,
}

impl fmt::Debug for IceServerSummary {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("IceServerSummary")
            .field("urls", &self.urls)
            .field("username", &"[redacted]")
            .field("credential", &"[redacted]")
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallRelayCredentialsSummary {
    pub node_id: String,
    pub ice_servers: Vec<IceServerSummary>,
    pub realm: Option<String>,
    pub expires_at_millis: i64,
}

impl fmt::Debug for CallRelayCredentialsSummary {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CallRelayCredentialsSummary")
            .field("node_id", &self.node_id)
            .field("ice_servers", &self.ice_servers)
            .field("realm", &self.realm)
            .field("expires_at_millis", &self.expires_at_millis)
            .finish()
    }
}

pub(crate) async fn fetch_call_relay_credentials_for_identity(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    call_id: CallId,
    now_millis: i64,
) -> Result<CallRelayCredentialsSummary, HognetSdkError> {
    let session = storage
        .get_call_session(&call_id)
        .await?
        .ok_or_else(|| HognetSdkError::Storage("call session not found".to_owned()))?;

    if session.status == StoredCallStatus::Ended {
        return Err(HognetSdkError::Storage("call has ended".to_owned()));
    }
    if session.direction == StoredCallDirection::Incoming
        && session.status == StoredCallStatus::IncomingRinging
    {
        return Err(HognetSdkError::Storage(
            "incoming call has not been accepted".to_owned(),
        ));
    }

    let contact = find_contact(storage, &session.contact_user_id).await?;
    let routes = routing::resolve_routes(
        storage,
        identity,
        contact.user_id.0.clone(),
        route_purpose_string(&RoutePurpose::CallMediaRelay).to_owned(),
        now_millis,
    )
    .await?;
    let route = routes
        .into_iter()
        .find(|route| route.target_kind == "call_relay" && !route.endpoints.is_empty())
        .ok_or_else(|| HognetSdkError::Storage("call relay route not found".to_owned()))?;
    let selected_node_id =
        route.node_id.clone().map(NodeId).ok_or_else(|| {
            HognetSdkError::Storage("call relay route missing node id".to_owned())
        })?;
    let endpoint = route
        .endpoints
        .first()
        .map(|endpoint| endpoint.address.clone())
        .ok_or_else(|| HognetSdkError::Storage("call relay endpoint not found".to_owned()))?;

    let credentials = node_client::fetch_call_relay_credentials(
        &endpoint,
        identity,
        CallRelayCredentialRequest {
            call_id: session.call_id.clone(),
            media: call_media_kind(session.media_kind),
            requested_ttl_seconds: REQUESTED_CALL_RELAY_CREDENTIAL_TTL_SECONDS,
            requested_at: Timestamp(now_millis),
        },
        Timestamp(now_millis),
    )
    .await?;
    validate_call_relay_credentials(&credentials, &selected_node_id, now_millis)?;

    Ok(CallRelayCredentialsSummary {
        node_id: credentials.node_id.0,
        ice_servers: vec![IceServerSummary {
            urls: credentials.urls,
            username: credentials.username,
            credential: credentials.credential,
        }],
        realm: (!credentials.realm.is_empty()).then_some(credentials.realm),
        expires_at_millis: credentials.expires_at.0,
    })
}

fn validate_call_relay_credentials(
    credentials: &CallRelayCredentials,
    selected_node_id: &NodeId,
    now_millis: i64,
) -> Result<(), HognetSdkError> {
    if credentials.node_id != *selected_node_id {
        return Err(HognetSdkError::RelayDeliveryFailed);
    }
    if credentials.expires_at.0 <= now_millis {
        return Err(HognetSdkError::RelayDeliveryFailed);
    }
    if credentials.urls.is_empty() {
        return Err(HognetSdkError::RelayDeliveryFailed);
    }
    if credentials
        .urls
        .iter()
        .any(|url| !is_supported_ice_url(url))
    {
        return Err(HognetSdkError::RelayDeliveryFailed);
    }
    if !credentials
        .urls
        .iter()
        .any(|url| is_usable_turn_relay_url(url))
    {
        return Err(HognetSdkError::RelayDeliveryFailed);
    }
    if credentials.username.is_empty() || credentials.credential.is_empty() {
        return Err(HognetSdkError::RelayDeliveryFailed);
    }

    Ok(())
}

fn is_supported_ice_url(url: &str) -> bool {
    ice_url_has_target(url, "stun:")
        || ice_url_has_target(url, "stuns:")
        || ice_url_has_target(url, "turn:")
        || ice_url_has_target(url, "turns:")
}

fn is_usable_turn_relay_url(url: &str) -> bool {
    ice_url_has_target(url, "turn:") || ice_url_has_target(url, "turns:")
}

fn ice_url_has_target(url: &str, expected_prefix: &str) -> bool {
    let Some(rest) = url.strip_prefix(expected_prefix) else {
        return false;
    };
    let target = rest.split(['?', '#']).next().unwrap_or_default();
    let trimmed = target.trim();

    !trimmed.is_empty()
        && target == trimmed
        && !trimmed.starts_with('/')
        && !trimmed.chars().any(char::is_whitespace)
}

fn route_purpose_string(purpose: &RoutePurpose) -> &'static str {
    match purpose {
        RoutePurpose::CallMediaRelay => "call_media_relay",
        _ => unreachable!("credential fetching only resolves call media relay routes"),
    }
}

fn call_media_kind(media_kind: hognet_storage::StoredCallMediaKind) -> CallMediaKind {
    match media_kind {
        hognet_storage::StoredCallMediaKind::Audio => CallMediaKind::Audio,
        hognet_storage::StoredCallMediaKind::AudioVideo => CallMediaKind::AudioVideo,
    }
}
