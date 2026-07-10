use std::time::Duration;

use hognet_identity::LocalIdentity;
use hognet_protocol::{
    CURRENT_PROTOCOL_VERSION, CallRelayCredentialRequest, CallRelayCredentials, NodeDescriptor,
    RelayDescriptor, Versioned,
};
use hognet_types::Timestamp;

use crate::{
    HognetSdkError,
    mailbox_client::relay_auth_headers,
    node_descriptor::{relay_descriptor_to_node_descriptor, validate_node_descriptor},
    relay_client::{self, RelayEndpointStatus},
};

const NATIVE_NODE_DESCRIPTOR_TIMEOUT: Duration = Duration::from_secs(3);
const CALL_RELAY_CREDENTIAL_TIMEOUT: Duration = Duration::from_secs(5);

pub async fn fetch_node_descriptor(
    endpoint: &str,
    now_millis: i64,
) -> Result<Versioned<NodeDescriptor>, HognetSdkError> {
    Ok(fetch_node_descriptor_with_source(endpoint, now_millis)
        .await?
        .descriptor)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FetchedNodeDescriptor {
    pub descriptor: Versioned<NodeDescriptor>,
    pub source: NodeDescriptorFetchSource,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum NodeDescriptorFetchSource {
    Native,
    LegacyCompatibility {
        relay_descriptor: Versioned<RelayDescriptor>,
    },
}

impl FetchedNodeDescriptor {
    pub fn native(descriptor: Versioned<NodeDescriptor>) -> Self {
        Self {
            descriptor,
            source: NodeDescriptorFetchSource::Native,
        }
    }

    pub fn legacy_compatibility(
        descriptor: Versioned<NodeDescriptor>,
        relay_descriptor: Versioned<RelayDescriptor>,
    ) -> Self {
        Self {
            descriptor,
            source: NodeDescriptorFetchSource::LegacyCompatibility { relay_descriptor },
        }
    }
}

pub(crate) async fn fetch_node_descriptor_with_source(
    endpoint: &str,
    now_millis: i64,
) -> Result<FetchedNodeDescriptor, HognetSdkError> {
    let endpoint = normalize_endpoint(endpoint)?;
    let client = native_node_descriptor_client()?;

    match fetch_native_node_descriptor(&client, endpoint, now_millis).await {
        Ok(descriptor) => Ok(FetchedNodeDescriptor::native(descriptor)),
        Err(NodeFetchError::Unavailable) => {
            fetch_legacy_node_descriptor(endpoint, now_millis).await
        }
        Err(NodeFetchError::Invalid) => Err(HognetSdkError::InvalidNodeDescriptor),
    }
}

pub async fn check_node_status(endpoint: &str, now_millis: i64) -> RelayEndpointStatus {
    let endpoint = match normalize_endpoint(endpoint) {
        Ok(endpoint) => endpoint,
        Err(_) => return RelayEndpointStatus::Invalid,
    };
    let client = match native_node_descriptor_client() {
        Ok(client) => client,
        Err(_) => return RelayEndpointStatus::Invalid,
    };

    match fetch_native_node_descriptor(&client, endpoint, now_millis).await {
        Ok(_) => RelayEndpointStatus::Online,
        Err(NodeFetchError::Unavailable) => {
            relay_client::check_relay_status(endpoint, now_millis).await
        }
        Err(NodeFetchError::Invalid) => RelayEndpointStatus::Invalid,
    }
}

pub async fn fetch_call_relay_credentials(
    endpoint: &str,
    identity: &LocalIdentity,
    request: CallRelayCredentialRequest,
    now: Timestamp,
) -> Result<CallRelayCredentials, HognetSdkError> {
    let endpoint = normalize_endpoint(endpoint)?;
    let path = "/v1/call-relay/credentials";
    let body = serde_json::to_vec(&Versioned::current(request))
        .map_err(|_| HognetSdkError::RelayDeliveryFailed)?;
    let headers = relay_auth_headers(identity, "POST", path, &body, now.0)?;

    let response = reqwest::Client::builder()
        .no_proxy()
        .timeout(CALL_RELAY_CREDENTIAL_TIMEOUT)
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
        .json::<Versioned<CallRelayCredentials>>()
        .await
        .map_err(|_| HognetSdkError::RelayDeliveryFailed)?;

    if response.version != CURRENT_PROTOCOL_VERSION {
        return Err(HognetSdkError::RelayDeliveryFailed);
    }

    Ok(response.payload)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NodeFetchError {
    Unavailable,
    Invalid,
}

async fn fetch_native_node_descriptor(
    client: &reqwest::Client,
    endpoint: &str,
    now_millis: i64,
) -> Result<Versioned<NodeDescriptor>, NodeFetchError> {
    let response = client
        .get(format!("{endpoint}/node-descriptor"))
        .send()
        .await
        .map_err(|_| NodeFetchError::Unavailable)?;
    let status = response.status();
    if !status.is_success() {
        return if status == reqwest::StatusCode::NOT_FOUND
            || status == reqwest::StatusCode::METHOD_NOT_ALLOWED
            || status == reqwest::StatusCode::REQUEST_TIMEOUT
            || status.is_server_error()
        {
            Err(NodeFetchError::Unavailable)
        } else {
            Err(NodeFetchError::Invalid)
        };
    }

    let descriptor = response
        .json::<Versioned<NodeDescriptor>>()
        .await
        .map_err(|_| NodeFetchError::Invalid)?;

    if descriptor.version != CURRENT_PROTOCOL_VERSION {
        return Err(NodeFetchError::Invalid);
    }

    validate_node_descriptor(&descriptor.payload, now_millis)
        .map_err(|_| NodeFetchError::Invalid)?;

    Ok(descriptor)
}

async fn fetch_legacy_node_descriptor(
    endpoint: &str,
    now_millis: i64,
) -> Result<FetchedNodeDescriptor, HognetSdkError> {
    let relay = relay_client::fetch_relay_descriptor(endpoint, now_millis).await?;
    let descriptor = Versioned::current(relay_descriptor_to_node_descriptor(
        &relay.payload,
        Timestamp(now_millis),
    ));

    Ok(FetchedNodeDescriptor::legacy_compatibility(
        descriptor, relay,
    ))
}

fn normalize_endpoint(endpoint: &str) -> Result<&str, HognetSdkError> {
    let endpoint = endpoint.trim_end_matches('/');
    if endpoint.is_empty() {
        return Err(HognetSdkError::InvalidRelayEndpoint);
    }

    Ok(endpoint)
}

fn native_node_descriptor_client() -> Result<reqwest::Client, HognetSdkError> {
    reqwest::Client::builder()
        .no_proxy()
        .timeout(NATIVE_NODE_DESCRIPTOR_TIMEOUT)
        .build()
        .map_err(|_| HognetSdkError::InvalidRelayEndpoint)
}
