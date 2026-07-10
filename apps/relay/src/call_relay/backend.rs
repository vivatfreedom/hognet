use std::{net::IpAddr, sync::Arc};

use async_trait::async_trait;
use hognet_protocol::{CallMediaKind, CallRelayCredentials};
use hognet_types::{CallId, NodeId, Timestamp, UserId};

use super::config::{CallRelayMode, RelayCallRelayConfig};
use super::{embedded::EmbeddedRustTurnBackend, sidecar::ExternalTurnBackend};

#[async_trait]
pub trait CallRelayBackend: Send + Sync + std::fmt::Debug {
    async fn issue_credentials(
        &self,
        request: CallRelayCredentialIssueRequest,
    ) -> Result<CallRelayCredentials, CallRelayBackendError>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallRelayCredentialIssueRequest {
    pub authenticated_user_id: UserId,
    pub source_ip: IpAddr,
    pub call_id: CallId,
    pub media: CallMediaKind,
    pub requested_ttl_seconds: u32,
    pub requested_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CallRelayBackendError {
    #[error("call relay is disabled")]
    Disabled,
    #[error("call relay backend config error: {0}")]
    Config(String),
    #[error("call relay backend error: {0}")]
    Internal(String),
}

#[derive(Clone, Debug, Default)]
pub struct DisabledBackend;

#[async_trait]
impl CallRelayBackend for DisabledBackend {
    async fn issue_credentials(
        &self,
        _request: CallRelayCredentialIssueRequest,
    ) -> Result<CallRelayCredentials, CallRelayBackendError> {
        Err(CallRelayBackendError::Disabled)
    }
}

pub async fn backend_from_config(
    config: &RelayCallRelayConfig,
    node_id: NodeId,
) -> Result<Arc<dyn CallRelayBackend>, CallRelayBackendError> {
    if !config.enabled {
        return Ok(Arc::new(DisabledBackend));
    }

    match config.mode {
        CallRelayMode::Embedded => Ok(Arc::new(
            EmbeddedRustTurnBackend::start_for_node(
                config.embedded.clone(),
                config.realm.clone(),
                node_id,
            )
            .await?,
        )),
        CallRelayMode::Sidecar => Ok(Arc::new(ExternalTurnBackend::start(
            config.sidecar.clone(),
            config.realm.clone(),
            node_id,
        )?)),
    }
}

pub(crate) fn expires_at(request: &CallRelayCredentialIssueRequest) -> Timestamp {
    Timestamp(
        request
            .requested_at
            .0
            .saturating_add(i64::from(request.requested_ttl_seconds).saturating_mul(1_000)),
    )
}

pub(crate) fn ice_server_urls(servers: &[super::config::IceServerConfig]) -> Vec<String> {
    servers
        .iter()
        .flat_map(|server| server.urls.iter().cloned())
        .collect()
}

pub(crate) fn random_url_safe_token(byte_len: usize) -> String {
    let mut bytes = vec![0_u8; byte_len];
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    use rand_core::{OsRng, RngCore};

    OsRng.fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

#[cfg(test)]
#[derive(Clone, Debug, Default)]
pub struct NoopBackend;

#[cfg(test)]
#[async_trait]
impl CallRelayBackend for NoopBackend {
    async fn issue_credentials(
        &self,
        _request: CallRelayCredentialIssueRequest,
    ) -> Result<CallRelayCredentials, CallRelayBackendError> {
        Ok(CallRelayCredentials {
            node_id: NodeId("node:noop".to_owned()),
            urls: Vec::new(),
            username: "hognet-turn:0:noop".to_owned(),
            credential: "noop".to_owned(),
            realm: "noop".to_owned(),
            expires_at: Timestamp(0),
        })
    }
}
