use axum::{
    Json, Router,
    body::Bytes,
    extract::{ConnectInfo, DefaultBodyLimit, OriginalUri, Path, Request, State},
    http::{HeaderMap, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use hognet_protocol::{
    BlobSessionAck, BlobSessionCancel, BlobSessionComplete, BlobSessionCreate, BlobSessionCreated,
    BlobSessionState, CallRelayCredentials, MailboxAcknowledge, MailboxMessages, MessageAck,
    MessageSend, NodeDescriptor, RelayDescriptor, Versioned,
};
use hognet_types::{BlobId, FileTransferId, Timestamp, UserId};
use serde::Serialize;
use std::{
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use store::RelayStore;
use tokio::{net::TcpListener, sync::OnceCell};

pub mod auth;
pub mod blob_store;
pub mod call_relay;
pub mod cleanup;
pub mod config;
pub mod descriptor;
pub mod error;
pub mod identity;
pub mod mailbox;
pub mod mailbox_stream;
pub mod rate_limit;
pub mod relay;
pub mod rendezvous;
pub mod stats;
pub mod store;

#[derive(Debug, Serialize)]
pub struct HealthResponse {
    pub status: &'static str,
}

pub fn app() -> Router {
    let node = RelayNode::development(
        vec!["http://127.0.0.1:8080".to_owned()],
        Timestamp(1_800_000_000_000),
    );

    app_with_node(node)
}

pub async fn app_with_config(config: config::RelayConfig) -> Result<Router, RelayInitError> {
    config.validate().map_err(RelayInitError::Config)?;
    let store = store::sqlite::SqliteRelayStore::connect(&config.database_path).await?;
    let public_endpoints = config.effective_public_endpoints(config.listen);

    app_with_store(config, store, public_endpoints).await
}

pub async fn app_with_store(
    config: config::RelayConfig,
    store: store::sqlite::SqliteRelayStore,
    public_endpoints: Vec<String>,
) -> Result<Router, RelayInitError> {
    config.validate().map_err(RelayInitError::Config)?;
    let now = now();
    cleanup::run_once(&store, now).await;
    let keypair = identity::load_or_create_keypair(&store, now).await?;
    let descriptor = descriptor::RelayDescriptorManager::new(
        keypair,
        public_endpoints,
        node_capabilities(),
        config.call_relay.clone(),
        config.descriptor_ttl,
        now,
    );
    let call_relay_backend = call_relay::backend::backend_from_config(
        &config.call_relay,
        descriptor.current_node(now).payload.node_id,
    )
    .await
    .map_err(|error| RelayInitError::Config(error.to_string()))?;

    let limiter =
        rate_limit::RateLimiter::new(config.rate_limit_per_minute, Duration::from_secs(60));

    Ok(app_with_node(RelayNode::from_store(
        descriptor,
        store,
        config.clone(),
        call_relay_backend,
    ))
    .layer(middleware::from_fn(move |request, next| {
        let limiter = limiter.clone();
        async move { enforce_rate_limit(limiter, request, next).await }
    })))
}

pub fn app_with_node(node: RelayNode) -> Router {
    let max_message_body_bytes = node.max_message_body_bytes();
    let max_blob_chunk_bytes = node.max_blob_chunk_body_bytes();

    Router::new()
        .route("/health", get(health))
        .route("/stats", get(relay_stats))
        .route("/descriptor", get(descriptor))
        .route("/node-descriptor", get(node_descriptor))
        .route(
            "/v1/messages",
            post(send_message).layer(DefaultBodyLimit::max(max_message_body_bytes)),
        )
        .route("/v1/mailbox/{user_id}", get(fetch_mailbox))
        .route("/v1/mailbox/{user_id}/stream", get(stream_mailbox))
        .route(
            "/v1/mailbox/{user_id}/ack",
            post(ack_mailbox).layer(DefaultBodyLimit::max(max_message_body_bytes)),
        )
        .route(
            "/v1/blob-sessions",
            post(create_blob_session).layer(DefaultBodyLimit::max(max_message_body_bytes)),
        )
        .route(
            "/v1/blob-sessions/{transfer_id}/chunks/{blob_id}",
            put(upload_blob_chunk)
                .get(download_blob_chunk)
                .layer(DefaultBodyLimit::max(max_blob_chunk_bytes)),
        )
        .route(
            "/v1/blob-sessions/{transfer_id}/complete",
            post(complete_blob_session).layer(DefaultBodyLimit::max(max_message_body_bytes)),
        )
        .route(
            "/v1/blob-sessions/{transfer_id}/ack",
            post(ack_blob_session).layer(DefaultBodyLimit::max(max_message_body_bytes)),
        )
        .route(
            "/v1/blob-sessions/{transfer_id}/cancel",
            post(cancel_blob_session).layer(DefaultBodyLimit::max(max_message_body_bytes)),
        )
        .route(
            "/v1/call-relay/credentials",
            post(call_relay::credentials::issue_credentials)
                .layer(DefaultBodyLimit::max(max_message_body_bytes)),
        )
        .with_state(node)
}

#[derive(Debug, thiserror::Error)]
pub enum RelayInitError {
    #[error(transparent)]
    Store(#[from] store::RelayStoreError),
    #[error("relay startup I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("relay startup config error: {0}")]
    Config(String),
}

pub struct ResolvedStartup {
    pub listener: TcpListener,
    pub bind_addr: SocketAddr,
    pub public_endpoints: Vec<String>,
}

pub async fn resolve_startup_listener<S: store::RelayStore>(
    config: &config::RelayConfig,
    _store: &S,
) -> Result<ResolvedStartup, RelayInitError> {
    let listener = TcpListener::bind(config.listen).await?;
    let bind_addr = listener.local_addr()?;
    let public_endpoints = config.effective_public_endpoints(bind_addr);

    Ok(ResolvedStartup {
        listener,
        bind_addr,
        public_endpoints,
    })
}

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse { status: "ok" })
}

async fn enforce_rate_limit(
    limiter: rate_limit::RateLimiter,
    request: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    let ip = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ConnectInfo(addr)| addr.ip())
        .unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST));

    if limiter.check(ip, SystemTime::now()) {
        Ok(next.run(request).await)
    } else {
        Err(StatusCode::TOO_MANY_REQUESTS)
    }
}

async fn descriptor(State(node): State<RelayNode>) -> Json<Versioned<RelayDescriptor>> {
    Json(node.descriptor.current(now()))
}

async fn node_descriptor(State(node): State<RelayNode>) -> Json<Versioned<NodeDescriptor>> {
    Json(node.descriptor.current_node(now()))
}

async fn relay_stats(
    State(node): State<RelayNode>,
) -> Result<Json<stats::RelayStatsResponse>, error::RelayError> {
    Ok(Json(node.stats_response(now()).await?))
}

#[derive(Clone, Debug)]
pub struct RelayNode {
    descriptor: descriptor::RelayDescriptorManager,
    stats: stats::RelayStatsState,
    services: RelayServices,
    mailbox_notifier: mailbox_stream::MailboxNotifier,
    stream_keep_alive: Duration,
    call_relay_backend: Arc<dyn call_relay::backend::CallRelayBackend>,
    call_relay_credential_limiter: call_relay::credentials::CallRelayCredentialRateLimiter,
}

type SqliteBlobStore = blob_store::StoreBlobStore<store::sqlite::SqliteRelayStore>;

#[derive(Clone, Debug)]
enum RelayServices {
    Memory {
        auth: auth::RelayAuthVerifier,
        mailbox: mailbox::Mailbox,
        blob: LazyMemoryBlobServices,
    },
    Store {
        auth: auth::RelayAuthVerifier,
        mailbox: mailbox::StoreMailbox<store::sqlite::SqliteRelayStore>,
        blob: SqliteBlobStore,
        store: store::sqlite::SqliteRelayStore,
        auth_max_ttl: Duration,
    },
}

#[derive(Clone, Debug)]
struct LazyMemoryBlobServices {
    limits: blob_store::BlobStoreLimits,
    services: Arc<OnceCell<MemoryBlobServices>>,
}

#[derive(Clone, Debug)]
struct MemoryBlobServices {
    blob: SqliteBlobStore,
    store: store::sqlite::SqliteRelayStore,
}

impl LazyMemoryBlobServices {
    fn new(limits: blob_store::BlobStoreLimits) -> Self {
        Self {
            limits,
            services: Arc::new(OnceCell::new()),
        }
    }

    async fn services(&self) -> Result<&MemoryBlobServices, error::RelayError> {
        self.services
            .get_or_try_init(|| async {
                let store = store::sqlite::SqliteRelayStore::connect_in_memory()
                    .await
                    .map_err(|error| error::RelayError::Storage(error.to_string()))?;

                Ok(MemoryBlobServices {
                    blob: SqliteBlobStore::new(store.clone(), self.limits.clone()),
                    store,
                })
            })
            .await
    }
}

impl RelayNode {
    pub fn development(public_endpoints: Vec<String>, expires_at: Timestamp) -> Self {
        let keypair = hognet_crypto::generate_signing_keypair();
        let descriptor = descriptor::RelayDescriptorManager::fixed(
            keypair,
            public_endpoints,
            node_capabilities(),
            config::RelayConfig::local_default().call_relay,
            expires_at,
        );

        Self::from_manager(descriptor)
    }

    pub fn development_with_ttl(public_endpoints: Vec<String>, descriptor_ttl: Duration) -> Self {
        Self::development_with_generated_at(public_endpoints, descriptor_ttl, now())
    }

    fn development_with_generated_at(
        public_endpoints: Vec<String>,
        descriptor_ttl: Duration,
        generated_at: Timestamp,
    ) -> Self {
        let keypair = hognet_crypto::generate_signing_keypair();
        let descriptor = descriptor::RelayDescriptorManager::new(
            keypair,
            public_endpoints,
            node_capabilities(),
            config::RelayConfig::local_default().call_relay,
            descriptor_ttl,
            generated_at,
        );

        Self::from_manager(descriptor)
    }

    fn from_manager(descriptor: descriptor::RelayDescriptorManager) -> Self {
        Self {
            stats: stats::RelayStatsState {
                started_at: std::time::Instant::now(),
                config: default_stats_config(),
            },
            descriptor,
            services: RelayServices::Memory {
                auth: auth::RelayAuthVerifier::default(),
                mailbox: mailbox::Mailbox::default(),
                blob: LazyMemoryBlobServices::new(development_blob_limits()),
            },
            mailbox_notifier: mailbox_stream::MailboxNotifier::default(),
            stream_keep_alive: mailbox_stream::DEFAULT_KEEP_ALIVE_INTERVAL,
            call_relay_backend: Arc::new(call_relay::backend::DisabledBackend),
            call_relay_credential_limiter:
                call_relay::credentials::CallRelayCredentialRateLimiter::default(),
        }
    }

    fn from_store(
        descriptor: descriptor::RelayDescriptorManager,
        store: store::sqlite::SqliteRelayStore,
        config: config::RelayConfig,
        call_relay_backend: Arc<dyn call_relay::backend::CallRelayBackend>,
    ) -> Self {
        Self {
            stats: stats::RelayStatsState {
                started_at: std::time::Instant::now(),
                config: config.clone(),
            },
            descriptor,
            services: RelayServices::Store {
                auth: auth::RelayAuthVerifier::default(),
                mailbox: mailbox::StoreMailbox::new(
                    store.clone(),
                    config.message_ttl,
                    config.max_fetch_messages,
                    config.max_mailbox_messages,
                ),
                blob: SqliteBlobStore::new(store.clone(), config.blob_limits()),
                store,
                auth_max_ttl: config.auth_max_ttl,
            },
            mailbox_notifier: mailbox_stream::MailboxNotifier::default(),
            stream_keep_alive: mailbox_stream::DEFAULT_KEEP_ALIVE_INTERVAL,
            call_relay_backend,
            call_relay_credential_limiter:
                call_relay::credentials::CallRelayCredentialRateLimiter::default(),
        }
    }

    async fn stats_response(
        &self,
        now: Timestamp,
    ) -> Result<stats::RelayStatsResponse, error::RelayError> {
        let descriptor = self.descriptor.current(now);

        match &self.services {
            RelayServices::Memory { .. } => Ok(self.stats.empty_response(&descriptor.payload)),
            RelayServices::Store { store, .. } => self
                .stats
                .response(store, now, &descriptor.payload)
                .await
                .map_err(|error| error::RelayError::Storage(error.to_string())),
        }
    }

    pub fn max_message_body_bytes(&self) -> usize {
        self.stats.config.max_body_bytes
    }

    pub fn with_stream_keep_alive(mut self, interval: Duration) -> Self {
        self.stream_keep_alive = interval;
        self
    }

    pub fn active_mailbox_stream_count(&self, user_id: &UserId) -> usize {
        self.mailbox_notifier.active_subscriber_count(user_id)
    }

    fn max_blob_chunk_body_bytes(&self) -> usize {
        usize::try_from(self.stats.config.blob_chunk_bytes).unwrap_or(usize::MAX)
    }

    async fn verify_auth(
        &self,
        request: auth::RelayAuthRequest<'_>,
    ) -> Result<(), error::RelayError> {
        match &self.services {
            RelayServices::Memory { auth, .. } => auth
                .verify(
                    request.headers,
                    request.expected_user_id,
                    request.method,
                    request.path,
                    request.body,
                    request.now,
                )
                .map_err(relay_error_from_status),
            RelayServices::Store {
                auth,
                store,
                auth_max_ttl,
                ..
            } => auth
                .verify_with_store(store, request, *auth_max_ttl)
                .await
                .map_err(relay_error_from_status),
        }
    }

    fn check_call_relay_credential_rate_limit(
        &self,
        user_id: &UserId,
        source_ip: IpAddr,
        now: SystemTime,
    ) -> bool {
        self.call_relay_credential_limiter
            .check(user_id, source_ip, now)
    }

    async fn issue_call_relay_credentials(
        &self,
        request: call_relay::backend::CallRelayCredentialIssueRequest,
    ) -> Result<CallRelayCredentials, call_relay::backend::CallRelayBackendError> {
        self.call_relay_backend.issue_credentials(request).await
    }

    async fn enqueue_message(
        &self,
        message: Versioned<MessageSend>,
        now: Timestamp,
    ) -> Result<(), error::RelayError> {
        match &self.services {
            RelayServices::Memory { mailbox, .. } => {
                mailbox.enqueue(message);
                Ok(())
            }
            RelayServices::Store { mailbox, .. } => {
                mailbox_error_to_relay_error(mailbox.enqueue(message, now).await)
            }
        }
    }

    async fn list_mailbox(
        &self,
        recipient: &UserId,
        now: Timestamp,
    ) -> Result<Vec<Versioned<MessageSend>>, error::RelayError> {
        match &self.services {
            RelayServices::Memory { mailbox, .. } => Ok(mailbox.list(recipient)),
            RelayServices::Store { mailbox, .. } => {
                mailbox_error_to_relay_error(mailbox.list(recipient, now).await)
            }
        }
    }

    async fn acknowledge_mailbox(
        &self,
        recipient: &UserId,
        message_ids: &[hognet_types::MessageId],
        now: Timestamp,
    ) -> Result<Vec<Versioned<MessageSend>>, error::RelayError> {
        match &self.services {
            RelayServices::Memory { mailbox, .. } => {
                Ok(mailbox.acknowledge(recipient, message_ids))
            }
            RelayServices::Store { mailbox, .. } => {
                mailbox_error_to_relay_error(mailbox.acknowledge(recipient, message_ids, now).await)
            }
        }
    }

    async fn create_blob_session(
        &self,
        request: BlobSessionCreate,
        now: Timestamp,
    ) -> Result<BlobSessionCreated, error::RelayError> {
        match &self.services {
            RelayServices::Memory { blob, .. } => blob
                .services()
                .await?
                .blob
                .create_session(request, now)
                .await
                .map_err(blob_store_error_to_relay_error),
            RelayServices::Store { blob, .. } => blob
                .create_session(request, now)
                .await
                .map_err(blob_store_error_to_relay_error),
        }
    }

    async fn upload_blob_chunk(
        &self,
        transfer_id: &FileTransferId,
        blob_id: &BlobId,
        bytes: Vec<u8>,
        now: Timestamp,
    ) -> Result<BlobSessionState, error::RelayError> {
        match &self.services {
            RelayServices::Memory { blob, .. } => blob
                .services()
                .await?
                .blob
                .put_chunk(transfer_id, blob_id, bytes, now)
                .await
                .map_err(blob_store_error_to_relay_error),
            RelayServices::Store { blob, .. } => blob
                .put_chunk(transfer_id, blob_id, bytes, now)
                .await
                .map_err(blob_store_error_to_relay_error),
        }
    }

    async fn complete_blob_session(
        &self,
        transfer_id: &FileTransferId,
        now: Timestamp,
    ) -> Result<BlobSessionState, error::RelayError> {
        match &self.services {
            RelayServices::Memory { blob, .. } => blob
                .services()
                .await?
                .blob
                .complete_session(transfer_id, now)
                .await
                .map_err(blob_store_error_to_relay_error),
            RelayServices::Store { blob, .. } => blob
                .complete_session(transfer_id, now)
                .await
                .map_err(blob_store_error_to_relay_error),
        }
    }

    async fn download_blob_chunk(
        &self,
        transfer_id: &FileTransferId,
        blob_id: &BlobId,
        now: Timestamp,
    ) -> Result<Vec<u8>, error::RelayError> {
        match &self.services {
            RelayServices::Memory { blob, .. } => blob
                .services()
                .await?
                .blob
                .get_chunk(transfer_id, blob_id, now)
                .await
                .map_err(blob_store_error_to_relay_error),
            RelayServices::Store { blob, .. } => blob
                .get_chunk(transfer_id, blob_id, now)
                .await
                .map_err(blob_store_error_to_relay_error),
        }
    }

    async fn acknowledge_blob_session(
        &self,
        transfer_id: &FileTransferId,
        now: Timestamp,
    ) -> Result<BlobSessionState, error::RelayError> {
        match &self.services {
            RelayServices::Memory { blob, .. } => blob
                .services()
                .await?
                .blob
                .acknowledge_session(transfer_id, now)
                .await
                .map_err(blob_store_error_to_relay_error),
            RelayServices::Store { blob, .. } => blob
                .acknowledge_session(transfer_id, now)
                .await
                .map_err(blob_store_error_to_relay_error),
        }
    }

    async fn cancel_blob_session(
        &self,
        transfer_id: &FileTransferId,
        now: Timestamp,
    ) -> Result<BlobSessionState, error::RelayError> {
        match &self.services {
            RelayServices::Memory { blob, .. } => blob
                .services()
                .await?
                .blob
                .cancel_session(transfer_id, now)
                .await
                .map_err(blob_store_error_to_relay_error),
            RelayServices::Store { blob, .. } => blob
                .cancel_session(transfer_id, now)
                .await
                .map_err(blob_store_error_to_relay_error),
        }
    }

    async fn blob_session_sender(
        &self,
        transfer_id: &FileTransferId,
    ) -> Result<UserId, error::RelayError> {
        match &self.services {
            RelayServices::Memory { blob, .. } => blob
                .services()
                .await?
                .store
                .get_blob_session(transfer_id)
                .await
                .map_err(|error| error::RelayError::Storage(error.to_string()))?
                .map(|session| session.sender)
                .ok_or(error::RelayError::Unauthorized),
            RelayServices::Store { store, .. } => store
                .get_blob_session(transfer_id)
                .await
                .map_err(|error| error::RelayError::Storage(error.to_string()))?
                .map(|session| session.sender)
                .ok_or(error::RelayError::Unauthorized),
        }
    }

    async fn blob_session_recipient(
        &self,
        transfer_id: &FileTransferId,
    ) -> Result<UserId, error::RelayError> {
        match &self.services {
            RelayServices::Memory { blob, .. } => blob
                .services()
                .await?
                .store
                .get_blob_session(transfer_id)
                .await
                .map_err(|error| error::RelayError::Storage(error.to_string()))?
                .map(|session| session.recipient)
                .ok_or(error::RelayError::Unauthorized),
            RelayServices::Store { store, .. } => store
                .get_blob_session(transfer_id)
                .await
                .map_err(|error| error::RelayError::Storage(error.to_string()))?
                .map(|session| session.recipient)
                .ok_or(error::RelayError::Unauthorized),
        }
    }
}

async fn send_message(
    State(node): State<RelayNode>,
    headers: HeaderMap,
    OriginalUri(original_uri): OriginalUri,
    body: Bytes,
) -> Result<Json<Versioned<MessageAck>>, error::RelayError> {
    ensure_non_chunk_body_limit(&node, &body)?;

    let message: Versioned<MessageSend> =
        serde_json::from_slice(&body).map_err(|_| error::RelayError::BadRequest)?;
    let message_id = message.payload.message_id.clone();
    let recipient = message.payload.recipient.clone();

    let received_at = now();

    node.verify_auth(auth::RelayAuthRequest {
        headers: &headers,
        expected_user_id: &message.payload.sender,
        method: "POST",
        path: original_uri.path(),
        body: &body,
        now: received_at,
    })
    .await?;
    node.enqueue_message(message, received_at).await?;
    node.mailbox_notifier
        .notify(&recipient, message_id.clone(), received_at);

    Ok(Json(Versioned::current(MessageAck {
        message_id,
        received_at,
    })))
}

async fn fetch_mailbox(
    State(node): State<RelayNode>,
    Path(user_id): Path<String>,
    headers: HeaderMap,
    OriginalUri(original_uri): OriginalUri,
) -> Result<Json<Versioned<MailboxMessages>>, error::RelayError> {
    let recipient = UserId(user_id);

    let fetched_at = now();

    node.verify_auth(auth::RelayAuthRequest {
        headers: &headers,
        expected_user_id: &recipient,
        method: "GET",
        path: original_uri.path(),
        body: &[],
        now: fetched_at,
    })
    .await?;

    Ok(Json(Versioned::current(MailboxMessages {
        recipient: recipient.clone(),
        messages: node.list_mailbox(&recipient, fetched_at).await?,
    })))
}

async fn stream_mailbox(
    State(node): State<RelayNode>,
    Path(user_id): Path<String>,
    headers: HeaderMap,
    OriginalUri(original_uri): OriginalUri,
) -> Result<Response, error::RelayError> {
    let recipient = UserId(user_id);
    let connected_at = now();

    node.verify_auth(auth::RelayAuthRequest {
        headers: &headers,
        expected_user_id: &recipient,
        method: "GET",
        path: original_uri.path(),
        body: &[],
        now: connected_at,
    })
    .await?;

    // Subscribe before reading the mailbox so messages arriving concurrently cannot be missed.
    let subscription = node
        .mailbox_notifier
        .subscribe(&recipient)
        .map_err(|_| error::RelayError::TooManyRequests)?;
    let has_pending_messages = !node
        .list_mailbox(&recipient, connected_at)
        .await?
        .is_empty();

    Ok(mailbox_stream::build_sse_response(
        recipient,
        subscription,
        has_pending_messages,
        connected_at,
        node.stream_keep_alive,
    ))
}

async fn ack_mailbox(
    State(node): State<RelayNode>,
    Path(user_id): Path<String>,
    headers: HeaderMap,
    OriginalUri(original_uri): OriginalUri,
    body: Bytes,
) -> Result<Json<Versioned<MailboxMessages>>, error::RelayError> {
    ensure_non_chunk_body_limit(&node, &body)?;

    let recipient = UserId(user_id);
    let ack: Versioned<MailboxAcknowledge> =
        serde_json::from_slice(&body).map_err(|_| error::RelayError::BadRequest)?;

    let acknowledged_at = now();

    node.verify_auth(auth::RelayAuthRequest {
        headers: &headers,
        expected_user_id: &recipient,
        method: "POST",
        path: original_uri.path(),
        body: &body,
        now: acknowledged_at,
    })
    .await?;

    Ok(Json(Versioned::current(MailboxMessages {
        recipient: recipient.clone(),
        messages: node
            .acknowledge_mailbox(&recipient, &ack.payload.message_ids, acknowledged_at)
            .await?,
    })))
}

async fn create_blob_session(
    State(node): State<RelayNode>,
    headers: HeaderMap,
    OriginalUri(original_uri): OriginalUri,
    body: Bytes,
) -> Result<Json<Versioned<BlobSessionCreated>>, error::RelayError> {
    ensure_non_chunk_body_limit(&node, &body)?;

    let create: Versioned<BlobSessionCreate> =
        serde_json::from_slice(&body).map_err(|_| error::RelayError::BadRequest)?;
    let created_at = now();

    node.verify_auth(auth::RelayAuthRequest {
        headers: &headers,
        expected_user_id: &create.payload.sender,
        method: "POST",
        path: original_uri.path(),
        body: &body,
        now: created_at,
    })
    .await?;

    Ok(Json(Versioned::current(
        node.create_blob_session(create.payload, created_at).await?,
    )))
}

async fn upload_blob_chunk(
    State(node): State<RelayNode>,
    Path((transfer_id, blob_id)): Path<(String, String)>,
    headers: HeaderMap,
    OriginalUri(original_uri): OriginalUri,
    body: Bytes,
) -> Result<Json<Versioned<BlobSessionState>>, error::RelayError> {
    if !is_blob_chunk_content_type(&headers) {
        return Err(error::RelayError::BadRequest);
    }

    let transfer_id = FileTransferId(transfer_id);
    let blob_id = BlobId(blob_id);
    let uploaded_at = now();
    let sender = node.blob_session_sender(&transfer_id).await?;

    node.verify_auth(auth::RelayAuthRequest {
        headers: &headers,
        expected_user_id: &sender,
        method: "PUT",
        path: original_uri.path(),
        body: &body,
        now: uploaded_at,
    })
    .await?;

    Ok(Json(Versioned::current(
        node.upload_blob_chunk(&transfer_id, &blob_id, body.to_vec(), uploaded_at)
            .await?,
    )))
}

async fn download_blob_chunk(
    State(node): State<RelayNode>,
    Path((transfer_id, blob_id)): Path<(String, String)>,
    headers: HeaderMap,
    OriginalUri(original_uri): OriginalUri,
) -> Result<Response, error::RelayError> {
    let transfer_id = FileTransferId(transfer_id);
    let blob_id = BlobId(blob_id);
    let downloaded_at = now();
    let recipient = node.blob_session_recipient(&transfer_id).await?;

    node.verify_auth(auth::RelayAuthRequest {
        headers: &headers,
        expected_user_id: &recipient,
        method: "GET",
        path: original_uri.path(),
        body: &[],
        now: downloaded_at,
    })
    .await?;

    let bytes = node
        .download_blob_chunk(&transfer_id, &blob_id, downloaded_at)
        .await?;

    Ok((
        [(header::CONTENT_TYPE, blob_store::CHUNK_CONTENT_TYPE)],
        bytes,
    )
        .into_response())
}

async fn complete_blob_session(
    State(node): State<RelayNode>,
    Path(transfer_id): Path<String>,
    headers: HeaderMap,
    OriginalUri(original_uri): OriginalUri,
    body: Bytes,
) -> Result<Json<Versioned<BlobSessionState>>, error::RelayError> {
    ensure_non_chunk_body_limit(&node, &body)?;

    let transfer_id = FileTransferId(transfer_id);
    let complete: Versioned<BlobSessionComplete> =
        serde_json::from_slice(&body).map_err(|_| error::RelayError::BadRequest)?;
    if complete.payload.transfer_id != transfer_id {
        return Err(error::RelayError::BadRequest);
    }

    let completed_at = now();
    let sender = node.blob_session_sender(&transfer_id).await?;

    node.verify_auth(auth::RelayAuthRequest {
        headers: &headers,
        expected_user_id: &sender,
        method: "POST",
        path: original_uri.path(),
        body: &body,
        now: completed_at,
    })
    .await?;

    Ok(Json(Versioned::current(
        node.complete_blob_session(&transfer_id, completed_at)
            .await?,
    )))
}

async fn ack_blob_session(
    State(node): State<RelayNode>,
    Path(transfer_id): Path<String>,
    headers: HeaderMap,
    OriginalUri(original_uri): OriginalUri,
    body: Bytes,
) -> Result<Json<Versioned<BlobSessionState>>, error::RelayError> {
    ensure_non_chunk_body_limit(&node, &body)?;

    let transfer_id = FileTransferId(transfer_id);
    let ack: Versioned<BlobSessionAck> =
        serde_json::from_slice(&body).map_err(|_| error::RelayError::BadRequest)?;
    if ack.payload.transfer_id != transfer_id {
        return Err(error::RelayError::BadRequest);
    }

    let acknowledged_at = now();
    let recipient = node.blob_session_recipient(&transfer_id).await?;

    node.verify_auth(auth::RelayAuthRequest {
        headers: &headers,
        expected_user_id: &recipient,
        method: "POST",
        path: original_uri.path(),
        body: &body,
        now: acknowledged_at,
    })
    .await?;

    Ok(Json(Versioned::current(
        node.acknowledge_blob_session(&transfer_id, acknowledged_at)
            .await?,
    )))
}

async fn cancel_blob_session(
    State(node): State<RelayNode>,
    Path(transfer_id): Path<String>,
    headers: HeaderMap,
    OriginalUri(original_uri): OriginalUri,
    body: Bytes,
) -> Result<Json<Versioned<BlobSessionState>>, error::RelayError> {
    ensure_non_chunk_body_limit(&node, &body)?;

    let transfer_id = FileTransferId(transfer_id);
    let cancel: Versioned<BlobSessionCancel> =
        serde_json::from_slice(&body).map_err(|_| error::RelayError::BadRequest)?;
    if cancel.payload.transfer_id != transfer_id {
        return Err(error::RelayError::BadRequest);
    }

    let cancelled_at = now();
    let sender = node.blob_session_sender(&transfer_id).await?;

    node.verify_auth(auth::RelayAuthRequest {
        headers: &headers,
        expected_user_id: &sender,
        method: "POST",
        path: original_uri.path(),
        body: &body,
        now: cancelled_at,
    })
    .await?;

    Ok(Json(Versioned::current(
        node.cancel_blob_session(&transfer_id, cancelled_at).await?,
    )))
}

pub fn node_capabilities() -> Vec<String> {
    vec![
        relay::CAPABILITY.to_owned(),
        rendezvous::CAPABILITY.to_owned(),
        mailbox::CAPABILITY.to_owned(),
        mailbox_stream::CAPABILITY.to_owned(),
        blob_store::CAPABILITY.to_owned(),
    ]
}

fn now() -> Timestamp {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();

    Timestamp(i64::try_from(millis).unwrap_or(i64::MAX))
}

fn is_blob_chunk_content_type(headers: &HeaderMap) -> bool {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        == Some(blob_store::CHUNK_CONTENT_TYPE)
}

fn ensure_non_chunk_body_limit(node: &RelayNode, body: &Bytes) -> Result<(), error::RelayError> {
    if body.len() > node.max_message_body_bytes() {
        return Err(error::RelayError::PayloadTooLarge);
    }

    Ok(())
}

fn development_blob_limits() -> blob_store::BlobStoreLimits {
    default_stats_config().blob_limits()
}

fn default_stats_config() -> config::RelayConfig {
    config::RelayConfig::local_default()
}

fn mailbox_error_to_relay_error<T>(
    result: Result<T, mailbox::StoreMailboxError>,
) -> Result<T, error::RelayError> {
    result.map_err(|error| match error {
        mailbox::StoreMailboxError::Full => error::RelayError::TooManyRequests,
        mailbox::StoreMailboxError::Store(error) => error::RelayError::Storage(error.to_string()),
    })
}

fn blob_store_error_to_relay_error(error: blob_store::BlobStoreError) -> error::RelayError {
    match error {
        blob_store::BlobStoreError::BadRequest => error::RelayError::BadRequest,
        blob_store::BlobStoreError::NotFound => error::RelayError::NotFound,
        blob_store::BlobStoreError::Conflict => error::RelayError::Conflict,
        blob_store::BlobStoreError::PayloadTooLarge => error::RelayError::PayloadTooLarge,
        blob_store::BlobStoreError::Store(error) => error::RelayError::Storage(error.to_string()),
    }
}

fn relay_error_from_status(status: StatusCode) -> error::RelayError {
    match status {
        StatusCode::BAD_REQUEST => error::RelayError::BadRequest,
        StatusCode::UNAUTHORIZED => error::RelayError::Unauthorized,
        StatusCode::NOT_FOUND => error::RelayError::NotFound,
        StatusCode::CONFLICT => error::RelayError::Conflict,
        StatusCode::PAYLOAD_TOO_LARGE => error::RelayError::PayloadTooLarge,
        StatusCode::TOO_MANY_REQUESTS => error::RelayError::TooManyRequests,
        _ => error::RelayError::Storage(status.to_string()),
    }
}
