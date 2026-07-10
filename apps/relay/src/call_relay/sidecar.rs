use async_trait::async_trait;
use base64::{Engine, engine::general_purpose::STANDARD};
use hognet_protocol::CallRelayCredentials;
use hognet_types::NodeId;
use std::fmt;
use turn_server::codec::crypto::hmac_sha1;

use super::{
    backend::{
        CallRelayBackend, CallRelayBackendError, CallRelayCredentialIssueRequest, expires_at,
        ice_server_urls, random_url_safe_token,
    },
    config::SidecarCallRelayConfig,
};

#[derive(Clone)]
pub struct ExternalTurnBackend {
    node_id: NodeId,
    urls: Vec<String>,
    realm: String,
    shared_secret: String,
}

impl ExternalTurnBackend {
    pub fn start(
        config: SidecarCallRelayConfig,
        realm: String,
        node_id: NodeId,
    ) -> Result<Self, CallRelayBackendError> {
        let shared_secret = std::env::var(&config.shared_secret_env).map_err(|error| {
            CallRelayBackendError::Config(format!(
                "call_relay.sidecar shared secret env {} is not readable: {error}",
                config.shared_secret_env
            ))
        })?;

        if shared_secret.is_empty() {
            return Err(CallRelayBackendError::Config(format!(
                "call_relay.sidecar shared secret env {} must not be empty",
                config.shared_secret_env
            )));
        }

        Ok(Self {
            node_id,
            urls: ice_server_urls(&config.ice_servers),
            realm,
            shared_secret,
        })
    }
}

impl fmt::Debug for ExternalTurnBackend {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ExternalTurnBackend")
            .field("node_id", &self.node_id)
            .field("urls", &self.urls)
            .field("realm", &self.realm)
            .field("shared_secret", &"[redacted]")
            .finish()
    }
}

#[async_trait]
impl CallRelayBackend for ExternalTurnBackend {
    async fn issue_credentials(
        &self,
        request: CallRelayCredentialIssueRequest,
    ) -> Result<CallRelayCredentials, CallRelayBackendError> {
        let expires_at = expires_at(&request);
        let username = format!(
            "{}:{}",
            expires_at.0.div_euclid(1_000),
            random_url_safe_token(18)
        );

        Ok(CallRelayCredentials {
            node_id: self.node_id.clone(),
            urls: self.urls.clone(),
            credential: turn_rest_credential(&self.shared_secret, &username),
            username,
            realm: self.realm.clone(),
            expires_at,
        })
    }
}

pub(crate) fn turn_rest_credential(shared_secret: &str, username: &str) -> String {
    STANDARD.encode(hmac_sha1(shared_secret.as_bytes(), &[username.as_bytes()]))
}
