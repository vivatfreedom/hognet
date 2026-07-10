use hognet_crypto::{Ed25519PublicKey, SignatureBytes, verify};
use hognet_protocol::{CURRENT_PROTOCOL_VERSION, RelayDescriptor, Versioned};

use crate::HognetSdkError;

const REQUIRED_CAPABILITIES: [&str; 3] = ["relay-forward", "rendezvous", "mailbox"];

pub async fn fetch_relay_descriptor(
    endpoint: &str,
    now_millis: i64,
) -> Result<Versioned<RelayDescriptor>, HognetSdkError> {
    let endpoint = endpoint.trim_end_matches('/');
    if endpoint.is_empty() {
        return Err(HognetSdkError::InvalidRelayEndpoint);
    }

    let descriptor = reqwest::Client::builder()
        .no_proxy()
        .build()
        .map_err(|_| HognetSdkError::InvalidRelayEndpoint)?
        .get(format!("{endpoint}/descriptor"))
        .send()
        .await
        .map_err(|_| HognetSdkError::InvalidRelayEndpoint)?
        .error_for_status()
        .map_err(|_| HognetSdkError::InvalidRelayEndpoint)?
        .json::<Versioned<RelayDescriptor>>()
        .await
        .map_err(|_| HognetSdkError::InvalidRelayDescriptor)?;

    validate_relay_descriptor(&descriptor, now_millis)?;

    Ok(descriptor)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelayEndpointStatus {
    Online,
    Offline,
    Invalid,
}

impl RelayEndpointStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Online => "online",
            Self::Offline => "offline",
            Self::Invalid => "invalid",
        }
    }
}

pub async fn check_relay_status(endpoint: &str, now_millis: i64) -> RelayEndpointStatus {
    let endpoint = endpoint.trim_end_matches('/');
    if endpoint.is_empty() {
        return RelayEndpointStatus::Invalid;
    }

    let client = match reqwest::Client::builder().no_proxy().build() {
        Ok(client) => client,
        Err(_) => return RelayEndpointStatus::Invalid,
    };

    let response = match client.get(format!("{endpoint}/descriptor")).send().await {
        Ok(response) => response,
        Err(_) => return RelayEndpointStatus::Offline,
    };
    let response = match response.error_for_status() {
        Ok(response) => response,
        Err(_) => return RelayEndpointStatus::Offline,
    };
    let descriptor = match response.json::<Versioned<RelayDescriptor>>().await {
        Ok(descriptor) => descriptor,
        Err(_) => return RelayEndpointStatus::Invalid,
    };

    match validate_relay_descriptor(&descriptor, now_millis) {
        Ok(()) => RelayEndpointStatus::Online,
        Err(_) => RelayEndpointStatus::Invalid,
    }
}

fn validate_relay_descriptor(
    descriptor: &Versioned<RelayDescriptor>,
    now_millis: i64,
) -> Result<(), HognetSdkError> {
    if descriptor.version != CURRENT_PROTOCOL_VERSION {
        return Err(HognetSdkError::InvalidRelayDescriptor);
    }

    validate_relay_descriptor_payload(&descriptor.payload, now_millis)
}

pub(crate) fn validate_relay_descriptor_payload(
    descriptor: &RelayDescriptor,
    now_millis: i64,
) -> Result<(), HognetSdkError> {
    if descriptor.expires_at.0 <= now_millis {
        return Err(HognetSdkError::InvalidRelayDescriptor);
    }

    if !REQUIRED_CAPABILITIES
        .iter()
        .all(|capability| descriptor.capabilities.iter().any(|c| c == capability))
    {
        return Err(HognetSdkError::InvalidRelayDescriptor);
    }

    let public_key: [u8; 32] = descriptor
        .public_key
        .as_slice()
        .try_into()
        .map_err(|_| HognetSdkError::InvalidRelayDescriptor)?;
    let signature: [u8; 64] = descriptor
        .signature
        .as_slice()
        .try_into()
        .map_err(|_| HognetSdkError::InvalidRelayDescriptor)?;

    verify(
        &Ed25519PublicKey(public_key),
        &descriptor.signing_bytes(),
        &SignatureBytes(signature),
    )
    .map_err(|_| HognetSdkError::InvalidRelayDescriptor)
}
