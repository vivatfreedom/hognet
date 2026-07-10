//! Embedded TURN backend backed by `turn-server 4.1.4`.
//!
//! The selected auth path is the crate's in-process `ServiceHandler::get_password`
//! hook. The top-level `turn_server::start_server(Config)` helper only wires the
//! crate's built-in config handler, so HOGNET starts a small UDP/TCP listener
//! boundary around the public `turn_server::service::Service` and `Router`
//! types. The handler only returns TURN REST password digests for usernames
//! issued by this relay process, rejects usernames past their embedded expiry,
//! and reserves configured allocation quota before authentication succeeds.
//!
//! The adapter registers relay writers only after `turn-server` reports an
//! `ALLOCATE_RESPONSE`. Relayed data is then delivered through a small switch
//! that mirrors upstream provider behavior. `allocation_idle_timeout_seconds`
//! removes idle switch/session entries, `max_relayed_call_seconds` closes
//! entries after their configured lifetime, and
//! `max_bandwidth_bps_per_allocation` is converted to a one-second byte budget
//! for each target allocation at the forwarding boundary.

use std::{
    collections::HashMap,
    fmt,
    net::{IpAddr, SocketAddr},
    sync::{Arc, Mutex},
};

use async_trait::async_trait;
use bytes::BytesMut;
use hognet_protocol::CallRelayCredentials;
use hognet_types::{NodeId, Timestamp, UserId};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream, UdpSocket, tcp::OwnedReadHalf, tcp::OwnedWriteHalf},
    sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
    task::JoinHandle,
    time::{Duration, interval, sleep},
};
use turn_server::{
    codec::{
        Decoder,
        crypto::{Password, static_auth_secret},
        message::{
            attributes::{ErrorCode, PasswordAlgorithm, error::ErrorType},
            methods::{ALLOCATE_REQUEST, ALLOCATE_RESPONSE, Method},
        },
    },
    service::{
        InterfaceAddr, Service, ServiceHandler, ServiceOptions, Transport,
        routing::Router,
        session::{Identifier, Session, ports::PortRange},
    },
};

use super::{
    backend::{
        CallRelayBackend, CallRelayBackendError, CallRelayCredentialIssueRequest, expires_at,
        ice_server_urls, random_url_safe_token,
    },
    config::EmbeddedCallRelayConfig,
    sidecar::turn_rest_credential,
};

const DEFAULT_EMBEDDED_NODE_ID: &str = "node:embedded";

pub struct EmbeddedRustTurnBackend {
    node_id: NodeId,
    urls: Vec<String>,
    realm: String,
    udp_addr: SocketAddr,
    tcp_addr: SocketAddr,
    auth: EmbeddedTurnAuth,
    switch: RelaySwitch,
    tasks: Vec<JoinHandle<()>>,
}

impl EmbeddedRustTurnBackend {
    pub async fn start(
        config: EmbeddedCallRelayConfig,
        realm: String,
    ) -> Result<Self, CallRelayBackendError> {
        Self::start_with_node(config, realm, NodeId(DEFAULT_EMBEDDED_NODE_ID.to_owned())).await
    }

    pub async fn shutdown(&self) {
        for task in &self.tasks {
            task.abort();
        }
    }

    pub(crate) async fn start_for_node(
        config: EmbeddedCallRelayConfig,
        realm: String,
        node_id: NodeId,
    ) -> Result<Self, CallRelayBackendError> {
        Self::start_with_node(config, realm, node_id).await
    }

    async fn start_with_node(
        config: EmbeddedCallRelayConfig,
        realm: String,
        node_id: NodeId,
    ) -> Result<Self, CallRelayBackendError> {
        if realm.trim().is_empty() {
            return Err(CallRelayBackendError::Config(
                "call_relay.realm must not be empty when embedded call relay is enabled".to_owned(),
            ));
        }

        let udp_socket = Arc::new(UdpSocket::bind(config.listen_udp).await.map_err(|error| {
            CallRelayBackendError::Internal(format!(
                "failed to bind embedded TURN UDP listener {}: {error}",
                config.listen_udp
            ))
        })?);
        let udp_addr = udp_socket.local_addr().map_err(|error| {
            CallRelayBackendError::Internal(format!(
                "failed to read embedded TURN UDP listener address: {error}"
            ))
        })?;
        let tcp_listener = TcpListener::bind(config.listen_tcp)
            .await
            .map_err(|error| {
                CallRelayBackendError::Internal(format!(
                    "failed to bind embedded TURN TCP listener {}: {error}",
                    config.listen_tcp
                ))
            })?;
        let tcp_addr = tcp_listener.local_addr().map_err(|error| {
            CallRelayBackendError::Internal(format!(
                "failed to read embedded TURN TCP listener address: {error}"
            ))
        })?;
        let udp_external_addr = relay_external_addr(udp_addr, config.external_udp, "external_udp")?;
        let tcp_external_addr = relay_external_addr(tcp_addr, config.external_tcp, "external_tcp")?;

        let shared_secret = random_url_safe_token(32);
        let idle_timeout = duration_from_seconds(config.allocation_idle_timeout_seconds);
        let switch = RelaySwitch::new(RelaySwitchLimits {
            idle_timeout_millis: idle_timeout.as_millis().min(i64::MAX as u128) as i64,
            max_relayed_call_millis: seconds_to_millis(config.max_relayed_call_seconds),
            max_bandwidth_bytes_per_second_per_allocation: bandwidth_bps_to_bytes_per_second(
                config.max_bandwidth_bps_per_allocation,
            ),
        });
        let auth = EmbeddedTurnAuth::new(
            realm.clone(),
            shared_secret,
            AllocationLimits {
                max_allocations: config.max_allocations,
                max_allocations_per_user: config.max_allocations_per_user,
                max_allocations_per_source_ip: config.max_allocations_per_source_ip,
                reservation_ttl_millis: idle_timeout.as_millis().min(i64::MAX as u128) as i64,
            },
        );
        let handler = HognetTurnHandler {
            auth: auth.clone(),
            switch: switch.clone(),
        };
        let service = Service::new(ServiceOptions {
            port_range: PortRange::default(),
            realm: realm.clone(),
            interfaces: vec![
                InterfaceAddr {
                    addr: udp_addr,
                    external: udp_external_addr,
                    transport: Transport::Udp,
                },
                InterfaceAddr {
                    addr: tcp_addr,
                    external: tcp_external_addr,
                    transport: Transport::Tcp,
                },
            ],
            handler,
        });
        let tasks = vec![
            tokio::spawn(run_udp_server(
                udp_socket,
                udp_addr,
                udp_external_addr,
                service.clone(),
                auth.clone(),
                switch.clone(),
            )),
            tokio::spawn(run_tcp_server(
                tcp_listener,
                tcp_addr,
                tcp_external_addr,
                service.clone(),
                auth.clone(),
                switch.clone(),
                idle_timeout,
            )),
            tokio::spawn(run_relay_switch_cleanup(service, switch.clone())),
        ];

        Ok(Self {
            node_id,
            urls: ice_server_urls(&config.ice_servers),
            realm,
            udp_addr,
            tcp_addr,
            auth,
            switch,
            tasks,
        })
    }
}

impl Drop for EmbeddedRustTurnBackend {
    fn drop(&mut self) {
        for task in &self.tasks {
            task.abort();
        }
    }
}

impl fmt::Debug for EmbeddedRustTurnBackend {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("EmbeddedRustTurnBackend")
            .field("node_id", &self.node_id)
            .field("urls", &self.urls)
            .field("realm", &self.realm)
            .field("udp_addr", &self.udp_addr)
            .field("tcp_addr", &self.tcp_addr)
            .field("switch_sessions", &self.switch.len())
            .field("tasks", &self.tasks.len())
            .finish()
    }
}

#[async_trait]
impl CallRelayBackend for EmbeddedRustTurnBackend {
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
        let credential =
            self.auth
                .issue(username.clone(), request.authenticated_user_id, expires_at);

        Ok(CallRelayCredentials {
            node_id: self.node_id.clone(),
            urls: self.urls.clone(),
            username,
            credential,
            realm: self.realm.clone(),
            expires_at,
        })
    }
}

#[derive(Clone)]
struct HognetTurnHandler {
    auth: EmbeddedTurnAuth,
    switch: RelaySwitch,
}

impl ServiceHandler for HognetTurnHandler {
    async fn get_password(
        &self,
        id: &Identifier,
        username: &str,
        algorithm: PasswordAlgorithm,
    ) -> Option<Password> {
        self.auth
            .password_for(id, username, crate::now(), algorithm)
    }

    fn on_allocated(&self, id: &Identifier, username: &str, _port: u16) {
        if !self.auth.record_allocation(*id, username) {
            self.switch.remove(id);
        }
    }

    fn on_destroy(&self, id: &Identifier, _username: &str) {
        self.auth.record_destroy(id);
        self.switch.remove(id);
    }
}

#[derive(Clone)]
struct EmbeddedTurnAuth {
    realm: String,
    shared_secret: String,
    limits: AllocationLimits,
    state: Arc<Mutex<EmbeddedTurnAuthState>>,
}

impl EmbeddedTurnAuth {
    fn new(realm: String, shared_secret: String, limits: AllocationLimits) -> Self {
        Self {
            realm,
            shared_secret,
            limits,
            state: Arc::new(Mutex::new(EmbeddedTurnAuthState::default())),
        }
    }

    fn issue(&self, username: String, user_id: UserId, expires_at: Timestamp) -> String {
        let credential = turn_rest_credential(&self.shared_secret, &username);
        let mut state = self
            .state
            .lock()
            .expect("embedded TURN auth state poisoned");
        state.prune_expired(crate::now());
        state.issued.insert(
            username,
            IssuedTurnCredential {
                user_id,
                expires_at,
            },
        );

        credential
    }

    fn password_for(
        &self,
        id: &Identifier,
        username: &str,
        now: Timestamp,
        algorithm: PasswordAlgorithm,
    ) -> Option<Password> {
        let mut state = self
            .state
            .lock()
            .expect("embedded TURN auth state poisoned");
        state.prune_expired(now);

        if let Some(active) = state.active_sessions.get(id)
            && active.username == username
        {
            return Some(static_auth_secret(
                username,
                &self.shared_secret,
                &self.realm,
                algorithm,
            ));
        }

        if let Some(pending) = state.pending_reservations.get(id)
            && pending.username == username
        {
            return Some(static_auth_secret(
                username,
                &self.shared_secret,
                &self.realm,
                algorithm,
            ));
        }

        if state.pending_reservations.contains_key(id) {
            state.release_pending(id);
        }

        let issued = state.issued.get(username)?.clone();
        if issued.expires_at.0 <= now.0 {
            return None;
        }
        if state
            .active_allocations
            .saturating_add(state.pending_allocations)
            >= self.limits.max_allocations
        {
            return None;
        }

        let user_allocations = state
            .allocations_by_user
            .get(&issued.user_id)
            .copied()
            .unwrap_or_default()
            .saturating_add(
                state
                    .pending_allocations_by_user
                    .get(&issued.user_id)
                    .copied()
                    .unwrap_or_default(),
            );
        if user_allocations >= self.limits.max_allocations_per_user {
            return None;
        }

        let source_ip = id.source.ip();
        let source_ip_allocations = state
            .allocations_by_source_ip
            .get(&source_ip)
            .copied()
            .unwrap_or_default()
            .saturating_add(
                state
                    .pending_allocations_by_source_ip
                    .get(&source_ip)
                    .copied()
                    .unwrap_or_default(),
            );
        if source_ip_allocations >= self.limits.max_allocations_per_source_ip {
            return None;
        }

        state.reserve_pending(
            *id,
            username.to_owned(),
            issued.user_id,
            source_ip,
            Timestamp(
                issued
                    .expires_at
                    .0
                    .min(now.0.saturating_add(self.limits.reservation_ttl_millis)),
            ),
        );

        Some(static_auth_secret(
            username,
            &self.shared_secret,
            &self.realm,
            algorithm,
        ))
    }

    fn record_allocation(&self, id: Identifier, username: &str) -> bool {
        let mut state = self
            .state
            .lock()
            .expect("embedded TURN auth state poisoned");
        state.prune_expired(crate::now());
        if state.active_sessions.contains_key(&id) {
            return true;
        }

        let Some(reservation) = state.release_pending(&id) else {
            return false;
        };
        if reservation.username != username {
            return false;
        }

        state.record_active(
            id,
            username.to_owned(),
            reservation.user_id,
            reservation.source_ip,
        );
        true
    }

    fn record_destroy(&self, id: &Identifier) {
        let mut state = self
            .state
            .lock()
            .expect("embedded TURN auth state poisoned");
        state.release_active(id);
        state.release_pending(id);
    }

    fn has_valid_active_or_pending(&self, id: &Identifier, now: Timestamp) -> bool {
        let mut state = self
            .state
            .lock()
            .expect("embedded TURN auth state poisoned");
        state.prune_expired(now);

        state.active_sessions.contains_key(id) || state.pending_reservations.contains_key(id)
    }

    fn has_active_allocation(&self, id: &Identifier) -> bool {
        self.state
            .lock()
            .expect("embedded TURN auth state poisoned")
            .active_sessions
            .contains_key(id)
    }
}

#[derive(Clone, Copy)]
struct AllocationLimits {
    max_allocations: u32,
    max_allocations_per_user: u32,
    max_allocations_per_source_ip: u32,
    reservation_ttl_millis: i64,
}

#[derive(Default)]
struct EmbeddedTurnAuthState {
    issued: HashMap<String, IssuedTurnCredential>,
    active_sessions: HashMap<Identifier, ActiveTurnAllocation>,
    active_allocations: u32,
    allocations_by_user: HashMap<UserId, u32>,
    allocations_by_source_ip: HashMap<IpAddr, u32>,
    pending_reservations: HashMap<Identifier, PendingTurnReservation>,
    pending_allocations: u32,
    pending_allocations_by_user: HashMap<UserId, u32>,
    pending_allocations_by_source_ip: HashMap<IpAddr, u32>,
}

impl EmbeddedTurnAuthState {
    fn prune_expired(&mut self, now: Timestamp) {
        self.issued
            .retain(|_, credential| credential.expires_at.0 > now.0);

        let expired_reservations = self
            .pending_reservations
            .iter()
            .filter_map(|(id, reservation)| (reservation.expires_at.0 <= now.0).then_some(*id))
            .collect::<Vec<_>>();
        for id in expired_reservations {
            self.release_pending(&id);
        }
    }

    fn reserve_pending(
        &mut self,
        id: Identifier,
        username: String,
        user_id: UserId,
        source_ip: IpAddr,
        expires_at: Timestamp,
    ) {
        self.pending_reservations.insert(
            id,
            PendingTurnReservation {
                user_id: user_id.clone(),
                username,
                source_ip,
                expires_at,
            },
        );
        self.pending_allocations = self.pending_allocations.saturating_add(1);
        *self.pending_allocations_by_user.entry(user_id).or_default() += 1;
        *self
            .pending_allocations_by_source_ip
            .entry(source_ip)
            .or_default() += 1;
    }

    fn release_pending(&mut self, id: &Identifier) -> Option<PendingTurnReservation> {
        let reservation = self.pending_reservations.remove(id)?;
        self.pending_allocations = self.pending_allocations.saturating_sub(1);
        decrement_user_count(&mut self.pending_allocations_by_user, &reservation.user_id);
        decrement_ip_count(
            &mut self.pending_allocations_by_source_ip,
            &reservation.source_ip,
        );

        Some(reservation)
    }

    fn record_active(
        &mut self,
        id: Identifier,
        username: String,
        user_id: UserId,
        source_ip: IpAddr,
    ) {
        if self
            .active_sessions
            .insert(
                id,
                ActiveTurnAllocation {
                    user_id: user_id.clone(),
                    source_ip,
                    username,
                },
            )
            .is_none()
        {
            self.active_allocations = self.active_allocations.saturating_add(1);
            *self.allocations_by_user.entry(user_id).or_default() += 1;
            *self.allocations_by_source_ip.entry(source_ip).or_default() += 1;
        }
    }

    fn release_active(&mut self, id: &Identifier) {
        let Some(active) = self.active_sessions.remove(id) else {
            return;
        };
        self.active_allocations = self.active_allocations.saturating_sub(1);
        decrement_user_count(&mut self.allocations_by_user, &active.user_id);
        decrement_ip_count(&mut self.allocations_by_source_ip, &active.source_ip);
    }
}

#[derive(Clone)]
struct IssuedTurnCredential {
    user_id: UserId,
    expires_at: Timestamp,
}

struct ActiveTurnAllocation {
    user_id: UserId,
    source_ip: IpAddr,
    username: String,
}

struct PendingTurnReservation {
    user_id: UserId,
    username: String,
    source_ip: IpAddr,
    expires_at: Timestamp,
}

async fn run_udp_server(
    socket: Arc<UdpSocket>,
    local_addr: SocketAddr,
    external_addr: SocketAddr,
    service: Service<HognetTurnHandler>,
    auth: EmbeddedTurnAuth,
    switch: RelaySwitch,
) {
    let mut packet = vec![0_u8; 65_536];

    loop {
        let Ok((len, source)) = socket.recv_from(&mut packet).await else {
            break;
        };
        if len < 4 {
            continue;
        }

        let id = Identifier {
            source,
            external: external_addr,
            interface: local_addr,
            transport: Transport::Udp,
        };
        switch.touch(&id, crate::now());
        clear_stale_cached_pre_allocation_auth(&service, &auth, &id, &packet[..len]);
        let mut router = service.make_router(id);
        let mut response = BytesMut::with_capacity(2048);

        if let Ok(Some(result)) = router.route(&packet[..len], &mut response).await {
            clear_failed_pre_allocation_auth(&service, &auth, &switch, &id, &response);

            if result.method == Some(ALLOCATE_RESPONSE) {
                if !auth.has_active_allocation(&id) {
                    service.get_session_manager().refresh(&id, 0);
                    switch.remove(&id);
                    continue;
                }

                if let Some(receiver) = switch.register(id, crate::now()) {
                    tokio::spawn(run_udp_relay_writer(socket.clone(), source, receiver));
                }
            }

            if let Some(relay) = result.relay {
                forward_relayed_response(&switch, &relay, result.method, response);
            } else if !response.is_empty() {
                let _ = socket.send_to(&response, source).await;
            }
        }
    }
}

async fn run_udp_relay_writer(
    socket: Arc<UdpSocket>,
    target: SocketAddr,
    mut receiver: UnboundedReceiver<BytesMut>,
) {
    while let Some(bytes) = receiver.recv().await {
        let _ = socket.send_to(&bytes, target).await;
    }
}

async fn run_relay_switch_cleanup(service: Service<HognetTurnHandler>, switch: RelaySwitch) {
    let mut cleanup = interval(Duration::from_secs(1));

    loop {
        cleanup.tick().await;
        for id in switch.expired_ids(crate::now()) {
            service.get_session_manager().refresh(&id, 0);
            switch.remove(&id);
        }
    }
}

async fn run_tcp_server(
    listener: TcpListener,
    local_addr: SocketAddr,
    external_addr: SocketAddr,
    service: Service<HognetTurnHandler>,
    auth: EmbeddedTurnAuth,
    switch: RelaySwitch,
    idle_timeout: Duration,
) {
    let context = TcpServerContext {
        local_addr,
        external_addr,
        service,
        auth,
        switch,
        idle_timeout,
    };

    loop {
        let Ok((stream, source)) = listener.accept().await else {
            break;
        };
        let context = context.clone();
        tokio::spawn(async move {
            run_tcp_stream(stream, source, context).await;
        });
    }
}

#[derive(Clone)]
struct TcpServerContext {
    local_addr: SocketAddr,
    external_addr: SocketAddr,
    service: Service<HognetTurnHandler>,
    auth: EmbeddedTurnAuth,
    switch: RelaySwitch,
    idle_timeout: Duration,
}

async fn run_tcp_stream(stream: TcpStream, source: SocketAddr, context: TcpServerContext) {
    let id = Identifier {
        source,
        external: context.external_addr,
        interface: context.local_addr,
        transport: Transport::Tcp,
    };
    let mut router = context.service.make_router(id);
    let (mut reader, mut writer) = stream.into_split();
    let mut receiver = loop {
        let idle = sleep(context.idle_timeout);
        tokio::pin!(idle);

        tokio::select! {
            packet = read_tcp_packet(&mut reader) => {
                let Some(packet) = packet else {
                    context.service.get_session_manager().refresh(&id, 0);
                    context.switch.remove(&id);
                    return;
                };

                clear_stale_cached_pre_allocation_auth(&context.service, &context.auth, &id, &packet);
                match route_tcp_packet(
                    &mut router,
                    &mut writer,
                    &context.service,
                    &context.auth,
                    &context.switch,
                    id,
                    packet,
                )
                .await
                {
                    TcpRouteOutcome::Continue => {}
                    TcpRouteOutcome::Allocated => {
                        if let Some(receiver) = context.switch.register(id, crate::now()) {
                            break receiver;
                        }
                    }
                    TcpRouteOutcome::Disconnect => {
                        context.service.get_session_manager().refresh(&id, 0);
                        context.switch.remove(&id);
                        return;
                    }
                }
            }
            _ = &mut idle => {
                context.service.get_session_manager().refresh(&id, 0);
                context.switch.remove(&id);
                return;
            }
        }
    };

    loop {
        let idle = sleep(context.idle_timeout);
        tokio::pin!(idle);

        tokio::select! {
            packet = read_tcp_packet(&mut reader) => {
                let Some(packet) = packet else {
                    break;
                };

                context.switch.touch(&id, crate::now());
                clear_stale_cached_pre_allocation_auth(&context.service, &context.auth, &id, &packet);
                match route_tcp_packet(
                    &mut router,
                    &mut writer,
                    &context.service,
                    &context.auth,
                    &context.switch,
                    id,
                    packet,
                )
                .await
                {
                    TcpRouteOutcome::Continue | TcpRouteOutcome::Allocated => {}
                    TcpRouteOutcome::Disconnect => break,
                }
            }
            Some(bytes) = receiver.recv() => {
                context.switch.touch(&id, crate::now());
                if writer.write_all(&bytes).await.is_err() {
                    break;
                }
            }
            _ = &mut idle => break,
            else => break,
        }
    }

    context.service.get_session_manager().refresh(&id, 0);
    context.switch.remove(&id);
}

enum TcpRouteOutcome {
    Continue,
    Allocated,
    Disconnect,
}

async fn route_tcp_packet(
    router: &mut Router<HognetTurnHandler>,
    writer: &mut OwnedWriteHalf,
    service: &Service<HognetTurnHandler>,
    auth: &EmbeddedTurnAuth,
    switch: &RelaySwitch,
    id: Identifier,
    packet: Vec<u8>,
) -> TcpRouteOutcome {
    let mut response = BytesMut::with_capacity(2048);
    let Ok(Some(result)) = router.route(&packet, &mut response).await else {
        return TcpRouteOutcome::Continue;
    };

    let allocated = result.method == Some(ALLOCATE_RESPONSE);
    clear_failed_pre_allocation_auth(service, auth, switch, &id, &response);

    if allocated && !auth.has_active_allocation(&id) {
        service.get_session_manager().refresh(&id, 0);
        switch.remove(&id);
        return TcpRouteOutcome::Disconnect;
    }

    if let Some(relay) = result.relay {
        forward_relayed_response(switch, &relay, result.method, response);
    } else if !response.is_empty() && writer.write_all(&response).await.is_err() {
        return TcpRouteOutcome::Disconnect;
    }

    if allocated {
        TcpRouteOutcome::Allocated
    } else {
        TcpRouteOutcome::Continue
    }
}

fn clear_stale_cached_pre_allocation_auth(
    service: &Service<HognetTurnHandler>,
    auth: &EmbeddedTurnAuth,
    id: &Identifier,
    packet: &[u8],
) {
    if !is_allocate_request(packet) {
        return;
    }

    let now = crate::now();
    let should_clear = {
        let session = service.get_session_manager().get_session(id);
        matches!(
            session.get_ref(),
            Some(Session::Authenticated {
                allocated_port: None,
                ..
            })
        ) && !auth.has_valid_active_or_pending(id, now)
    };

    if should_clear {
        service.get_session_manager().refresh(id, 0);
    }
}

fn clear_failed_pre_allocation_auth(
    service: &Service<HognetTurnHandler>,
    auth: &EmbeddedTurnAuth,
    switch: &RelaySwitch,
    id: &Identifier,
    response: &[u8],
) {
    if !is_unauthorized_response(response) || auth.has_active_allocation(id) {
        return;
    }

    service.get_session_manager().refresh(id, 0);
    auth.record_destroy(id);
    switch.remove(id);
}

fn is_allocate_request(packet: &[u8]) -> bool {
    let mut decoder = Decoder::default();
    let Ok(decoded) = decoder.decode(packet) else {
        return false;
    };
    let Some(message) = decoded.into_message() else {
        return false;
    };

    message.method() == ALLOCATE_REQUEST
}

fn is_unauthorized_response(response: &[u8]) -> bool {
    if response.is_empty() {
        return false;
    }

    let mut decoder = Decoder::default();
    let Ok(decoded) = decoder.decode(response) else {
        return false;
    };
    let Some(message) = decoded.into_message() else {
        return false;
    };

    message.get::<ErrorCode>() == Some(ErrorCode::from(ErrorType::Unauthorized))
}

async fn read_tcp_packet(reader: &mut OwnedReadHalf) -> Option<Vec<u8>> {
    let mut header = [0_u8; 4];
    reader.read_exact(&mut header).await.ok()?;
    let size = Decoder::message_size(&header, true).ok()?;
    if size < header.len() || size > 65_536 {
        return None;
    }

    let mut packet = vec![0_u8; size];
    packet[..header.len()].copy_from_slice(&header);
    reader.read_exact(&mut packet[header.len()..]).await.ok()?;

    Some(packet)
}

fn forward_relayed_response(
    switch: &RelaySwitch,
    relay: &Identifier,
    method: Option<Method>,
    mut response: BytesMut,
) {
    if response.is_empty() {
        return;
    }

    if relay.transport == Transport::Tcp && method.is_none() {
        let pad = response.len() % 4;
        if pad > 0 {
            response.extend_from_slice(&[0_u8; 8][..(4 - pad)]);
        }
    }

    switch.forward(relay, response);
}

#[derive(Clone)]
struct RelaySwitch {
    sessions: Arc<Mutex<HashMap<Identifier, RelaySwitchSession>>>,
    limits: RelaySwitchLimits,
}

impl RelaySwitch {
    fn new(limits: RelaySwitchLimits) -> Self {
        Self {
            sessions: Arc::new(Mutex::new(HashMap::new())),
            limits,
        }
    }

    fn register(&self, id: Identifier, now: Timestamp) -> Option<UnboundedReceiver<BytesMut>> {
        let mut sessions = self
            .sessions
            .lock()
            .expect("embedded TURN relay switch lock poisoned");
        if sessions.contains_key(&id) {
            return None;
        }

        let (sender, receiver) = unbounded_channel();
        sessions.insert(
            id,
            RelaySwitchSession {
                sender,
                registered_at: now,
                last_used_at: now,
                bandwidth_window_started_at: now,
                relayed_bytes_in_window: 0,
            },
        );

        Some(receiver)
    }

    fn touch(&self, id: &Identifier, now: Timestamp) {
        if let Some(session) = self
            .sessions
            .lock()
            .expect("embedded TURN relay switch lock poisoned")
            .get_mut(id)
        {
            session.last_used_at = now;
        }
    }

    fn forward(&self, id: &Identifier, bytes: BytesMut) {
        let now = crate::now();
        let sender = {
            let mut sessions = self
                .sessions
                .lock()
                .expect("embedded TURN relay switch lock poisoned");
            let Some(session) = sessions.get_mut(id) else {
                return;
            };

            if session.is_expired(now, self.limits)
                || !session.try_charge_relayed_bytes(
                    now,
                    bytes.len() as u64,
                    self.limits.max_bandwidth_bytes_per_second_per_allocation,
                )
            {
                return;
            }

            session.last_used_at = now;
            session.sender.clone()
        };

        if sender.send(bytes).is_err() {
            self.remove(id);
        }
    }

    fn expired_ids(&self, now: Timestamp) -> Vec<Identifier> {
        self.sessions
            .lock()
            .expect("embedded TURN relay switch lock poisoned")
            .iter()
            .filter_map(|(id, session)| session.is_expired(now, self.limits).then_some(*id))
            .collect()
    }

    fn remove(&self, id: &Identifier) {
        self.sessions
            .lock()
            .expect("embedded TURN relay switch lock poisoned")
            .remove(id);
    }

    fn len(&self) -> usize {
        self.sessions
            .lock()
            .expect("embedded TURN relay switch lock poisoned")
            .len()
    }
}

#[derive(Clone, Copy)]
struct RelaySwitchLimits {
    idle_timeout_millis: i64,
    max_relayed_call_millis: i64,
    max_bandwidth_bytes_per_second_per_allocation: u64,
}

struct RelaySwitchSession {
    sender: UnboundedSender<BytesMut>,
    registered_at: Timestamp,
    last_used_at: Timestamp,
    bandwidth_window_started_at: Timestamp,
    relayed_bytes_in_window: u64,
}

impl RelaySwitchSession {
    fn is_expired(&self, now: Timestamp, limits: RelaySwitchLimits) -> bool {
        elapsed_millis(now, self.last_used_at) >= limits.idle_timeout_millis
            || elapsed_millis(now, self.registered_at) >= limits.max_relayed_call_millis
    }

    fn try_charge_relayed_bytes(
        &mut self,
        now: Timestamp,
        byte_count: u64,
        max_bandwidth_bps: u64,
    ) -> bool {
        if max_bandwidth_bps == 0 {
            return false;
        }

        if elapsed_millis(now, self.bandwidth_window_started_at) >= 1_000 {
            self.bandwidth_window_started_at = now;
            self.relayed_bytes_in_window = 0;
        }

        let Some(next_count) = self.relayed_bytes_in_window.checked_add(byte_count) else {
            return false;
        };
        if next_count > max_bandwidth_bps {
            return false;
        }

        self.relayed_bytes_in_window = next_count;
        true
    }
}

fn decrement_user_count(counts: &mut HashMap<UserId, u32>, user_id: &UserId) {
    let Some(count) = counts.get_mut(user_id) else {
        return;
    };
    *count = count.saturating_sub(1);
    if *count == 0 {
        counts.remove(user_id);
    }
}

fn decrement_ip_count(counts: &mut HashMap<IpAddr, u32>, source_ip: &IpAddr) {
    let Some(count) = counts.get_mut(source_ip) else {
        return;
    };
    *count = count.saturating_sub(1);
    if *count == 0 {
        counts.remove(source_ip);
    }
}

fn relay_external_addr(
    listen: SocketAddr,
    configured: Option<SocketAddr>,
    field_name: &str,
) -> Result<SocketAddr, CallRelayBackendError> {
    let external = configured.unwrap_or(listen);
    if external.ip().is_unspecified() {
        return Err(CallRelayBackendError::Config(format!(
            "call_relay.embedded.{field_name} is required when the matching listener uses a wildcard address"
        )));
    }
    if external.port() == 0 {
        return Err(CallRelayBackendError::Config(format!(
            "call_relay.embedded.{field_name} must use a non-zero port"
        )));
    }

    Ok(external)
}

fn duration_from_seconds(seconds: u64) -> Duration {
    Duration::from_secs(seconds.max(1))
}

fn seconds_to_millis(seconds: u64) -> i64 {
    seconds.saturating_mul(1_000).min(i64::MAX as u64) as i64
}

fn bandwidth_bps_to_bytes_per_second(bps: u64) -> u64 {
    bps / 8 + u64::from(!bps.is_multiple_of(8))
}

fn elapsed_millis(now: Timestamp, since: Timestamp) -> i64 {
    now.0.saturating_sub(since.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use hognet_protocol::CallMediaKind;
    use hognet_types::CallId;
    use std::net::{IpAddr, Ipv4Addr, SocketAddr};
    use tokio::net::UdpSocket;
    use turn_server::prelude::*;

    #[tokio::test]
    async fn udp_switch_does_not_register_before_successful_allocation() {
        let config = EmbeddedCallRelayConfig {
            listen_udp: free_udp_addr(),
            listen_tcp: free_tcp_addr(),
            external_udp: None,
            external_tcp: None,
            ice_servers: Vec::new(),
            max_allocations: 10,
            max_allocations_per_user: 10,
            max_allocations_per_source_ip: 64,
            max_bandwidth_bps_per_allocation: 256_000,
            allocation_idle_timeout_seconds: 60,
            max_relayed_call_seconds: 7_200,
        };
        let server_addr = config.listen_udp;
        let backend = EmbeddedRustTurnBackend::start(config, "relay.example".to_owned())
            .await
            .expect("embedded backend starts");

        let socket = UdpSocket::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
            .await
            .expect("bind TURN client socket");
        let transaction_id = [1_u8; 12];
        let mut request = BytesMut::with_capacity(1024);
        let mut encoder = MessageEncoder::new(ALLOCATE_REQUEST, &transaction_id, &mut request);
        encoder.append::<RequestedTransport>(RequestedTransport::Udp);
        encoder.flush(None).expect("first allocate request");

        socket
            .send_to(&request, server_addr)
            .await
            .expect("send unauthenticated allocate request");
        let mut response = [0_u8; 2048];
        let _ = socket
            .recv_from(&mut response)
            .await
            .expect("receive unauthorized allocate response");

        assert_eq!(backend.switch.len(), 0);
        backend.shutdown().await;
    }

    #[tokio::test]
    async fn wildcard_listener_uses_configured_external_relay_address() {
        let listen_udp = SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0));
        let listen_tcp = free_tcp_addr();
        let external_udp = SocketAddr::from((Ipv4Addr::new(203, 0, 113, 10), 3_478));
        let config = EmbeddedCallRelayConfig {
            listen_udp,
            listen_tcp,
            external_udp: Some(external_udp),
            external_tcp: None,
            ice_servers: Vec::new(),
            max_allocations: 10,
            max_allocations_per_user: 10,
            max_allocations_per_source_ip: 64,
            max_bandwidth_bps_per_allocation: 256_000,
            allocation_idle_timeout_seconds: 60,
            max_relayed_call_seconds: 7_200,
        };
        let backend = EmbeddedRustTurnBackend::start(config, "relay.example".to_owned())
            .await
            .expect("embedded backend starts");
        let credentials = backend
            .issue_credentials(credential_issue_request(600, crate::now()))
            .await
            .expect("credentials issued");
        let socket = UdpSocket::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
            .await
            .expect("bind TURN client socket");
        let local_udp_addr =
            SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), backend.udp_addr.port());
        let nonce = request_udp_allocate_nonce(&socket, local_udp_addr).await;
        let password = generate_password(
            &credentials.username,
            &credentials.credential,
            &credentials.realm,
            PasswordAlgorithm::Md5,
        );
        let relayed_addr = authenticated_udp_allocate_relayed_addr(
            &socket,
            local_udp_addr,
            &credentials,
            &password,
            &nonce,
        )
        .await;

        assert_eq!(relayed_addr.ip(), external_udp.ip());
        assert!(!relayed_addr.ip().is_unspecified());
        backend.shutdown().await;
    }

    #[tokio::test]
    async fn cached_pre_allocation_auth_does_not_allow_expired_allocate() {
        let config = EmbeddedCallRelayConfig {
            listen_udp: free_udp_addr(),
            listen_tcp: free_tcp_addr(),
            external_udp: None,
            external_tcp: None,
            ice_servers: Vec::new(),
            max_allocations: 10,
            max_allocations_per_user: 10,
            max_allocations_per_source_ip: 64,
            max_bandwidth_bps_per_allocation: 256_000,
            allocation_idle_timeout_seconds: 60,
            max_relayed_call_seconds: 7_200,
        };
        let server_addr = config.listen_udp;
        let backend = EmbeddedRustTurnBackend::start(config, "relay.example".to_owned())
            .await
            .expect("embedded backend starts");
        let credentials = backend
            .issue_credentials(credential_issue_request(1, crate::now()))
            .await
            .expect("credentials issued");
        let socket = UdpSocket::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
            .await
            .expect("bind TURN client socket");
        let nonce = request_udp_allocate_nonce(&socket, server_addr).await;
        let password = generate_password(
            &credentials.username,
            &credentials.credential,
            &credentials.realm,
            PasswordAlgorithm::Md5,
        );

        send_authenticated_udp_create_permission(
            &socket,
            server_addr,
            &credentials,
            &password,
            &nonce,
        )
        .await;
        sleep(Duration::from_millis(1_100)).await;

        let outcome = authenticated_udp_allocate_outcome(
            &socket,
            server_addr,
            &credentials,
            &password,
            &nonce,
        )
        .await;

        assert_eq!(outcome, TurnAllocateOutcome::Unauthorized);
        assert_eq!(backend.switch.len(), 0);
        backend.shutdown().await;
    }

    #[tokio::test]
    async fn bad_message_integrity_releases_pending_reservation() {
        let config = EmbeddedCallRelayConfig {
            listen_udp: free_udp_addr(),
            listen_tcp: free_tcp_addr(),
            external_udp: None,
            external_tcp: None,
            ice_servers: Vec::new(),
            max_allocations: 10,
            max_allocations_per_user: 1,
            max_allocations_per_source_ip: 64,
            max_bandwidth_bps_per_allocation: 256_000,
            allocation_idle_timeout_seconds: 60,
            max_relayed_call_seconds: 7_200,
        };
        let server_addr = config.listen_udp;
        let backend = EmbeddedRustTurnBackend::start(config, "relay.example".to_owned())
            .await
            .expect("embedded backend starts");
        let credentials = backend
            .issue_credentials(credential_issue_request(600, crate::now()))
            .await
            .expect("credentials issued");
        let bad_socket = UdpSocket::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
            .await
            .expect("bind bad TURN client socket");
        let bad_nonce = request_udp_allocate_nonce(&bad_socket, server_addr).await;
        let wrong_password = generate_password(
            &credentials.username,
            "wrong-credential",
            &credentials.realm,
            PasswordAlgorithm::Md5,
        );

        assert_eq!(
            authenticated_udp_allocate_outcome(
                &bad_socket,
                server_addr,
                &credentials,
                &wrong_password,
                &bad_nonce,
            )
            .await,
            TurnAllocateOutcome::Unauthorized,
        );

        let good_socket = UdpSocket::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
            .await
            .expect("bind good TURN client socket");
        let good_nonce = request_udp_allocate_nonce(&good_socket, server_addr).await;
        let correct_password = generate_password(
            &credentials.username,
            &credentials.credential,
            &credentials.realm,
            PasswordAlgorithm::Md5,
        );

        assert_eq!(
            authenticated_udp_allocate_outcome(
                &good_socket,
                server_addr,
                &credentials,
                &correct_password,
                &good_nonce,
            )
            .await,
            TurnAllocateOutcome::Accepted,
        );

        backend.shutdown().await;
    }

    #[tokio::test]
    async fn tcp_pre_auth_connection_closes_after_idle_timeout() {
        let config = EmbeddedCallRelayConfig {
            listen_udp: free_udp_addr(),
            listen_tcp: free_tcp_addr(),
            external_udp: None,
            external_tcp: None,
            ice_servers: Vec::new(),
            max_allocations: 10,
            max_allocations_per_user: 10,
            max_allocations_per_source_ip: 64,
            max_bandwidth_bps_per_allocation: 256_000,
            allocation_idle_timeout_seconds: 1,
            max_relayed_call_seconds: 7_200,
        };
        let server_addr = config.listen_tcp;
        let backend = EmbeddedRustTurnBackend::start(config, "relay.example".to_owned())
            .await
            .expect("embedded backend starts");
        let mut stream = TcpStream::connect(server_addr)
            .await
            .expect("connect TCP TURN socket");
        let mut byte = [0_u8; 1];

        let read = tokio::time::timeout(Duration::from_millis(1_500), stream.read(&mut byte))
            .await
            .expect("TCP socket closes after idle timeout")
            .expect("read TCP socket");

        assert_eq!(read, 0);
        backend.shutdown().await;
    }

    #[test]
    fn active_allocation_can_reuse_credential_at_user_limit() {
        let now = crate::now();
        let auth = EmbeddedTurnAuth::new(
            "relay.example".to_owned(),
            "shared-secret".to_owned(),
            AllocationLimits {
                max_allocations: 1,
                max_allocations_per_user: 1,
                max_allocations_per_source_ip: 10,
                reservation_ttl_millis: 60_000,
            },
        );
        let id = test_identifier(10_000);
        let username = "1700000600:active-session".to_owned();
        auth.issue(
            username.clone(),
            UserId("user:alice".to_owned()),
            Timestamp(now.0 + 60_000),
        );

        assert!(
            auth.password_for(&id, &username, now, PasswordAlgorithm::Md5)
                .is_some()
        );
        auth.record_allocation(id, &username);

        assert!(
            auth.password_for(&id, &username, now, PasswordAlgorithm::Md5)
                .is_some()
        );
    }

    #[test]
    fn pending_reservation_counts_against_per_user_limit() {
        let now = crate::now();
        let auth = EmbeddedTurnAuth::new(
            "relay.example".to_owned(),
            "shared-secret".to_owned(),
            AllocationLimits {
                max_allocations: 10,
                max_allocations_per_user: 1,
                max_allocations_per_source_ip: 10,
                reservation_ttl_millis: 60_000,
            },
        );
        let user_id = UserId("user:alice".to_owned());
        let first_username = "1700000600:first".to_owned();
        let second_username = "1700000600:second".to_owned();
        auth.issue(
            first_username.clone(),
            user_id.clone(),
            Timestamp(now.0 + 60_000),
        );
        auth.issue(second_username.clone(), user_id, Timestamp(now.0 + 60_000));

        assert!(
            auth.password_for(
                &test_identifier(10_001),
                &first_username,
                now,
                PasswordAlgorithm::Md5,
            )
            .is_some()
        );
        assert!(
            auth.password_for(
                &test_identifier(10_002),
                &second_username,
                now,
                PasswordAlgorithm::Md5,
            )
            .is_none()
        );
    }

    #[test]
    fn source_ip_quota_counts_pending_and_active_allocations() {
        let now = crate::now();
        let auth = EmbeddedTurnAuth::new(
            "relay.example".to_owned(),
            "shared-secret".to_owned(),
            AllocationLimits {
                max_allocations: 10,
                max_allocations_per_user: 10,
                max_allocations_per_source_ip: 1,
                reservation_ttl_millis: 60_000,
            },
        );
        let first = test_identifier(10_100);
        let second = test_identifier(10_101);
        let first_username = "1700000600:first-source".to_owned();
        let second_username = "1700000600:second-source".to_owned();
        auth.issue(
            first_username.clone(),
            UserId("user:first".to_owned()),
            Timestamp(now.0 + 60_000),
        );
        auth.issue(
            second_username.clone(),
            UserId("user:second".to_owned()),
            Timestamp(now.0 + 60_000),
        );

        assert!(
            auth.password_for(&first, &first_username, now, PasswordAlgorithm::Md5)
                .is_some()
        );
        assert!(
            auth.password_for(&second, &second_username, now, PasswordAlgorithm::Md5)
                .is_none()
        );

        auth.record_allocation(first, &first_username);
        assert!(
            auth.password_for(&second, &second_username, now, PasswordAlgorithm::Md5)
                .is_none()
        );

        auth.record_destroy(&first);
        assert!(
            auth.password_for(&second, &second_username, now, PasswordAlgorithm::Md5)
                .is_some()
        );
    }

    #[test]
    fn issue_prunes_expired_unused_credentials() {
        let now = crate::now();
        let auth = EmbeddedTurnAuth::new(
            "relay.example".to_owned(),
            "shared-secret".to_owned(),
            AllocationLimits {
                max_allocations: 10,
                max_allocations_per_user: 10,
                max_allocations_per_source_ip: 10,
                reservation_ttl_millis: 60_000,
            },
        );
        let expired_username = "1700000000:expired".to_owned();
        let valid_username = "1700000600:valid".to_owned();

        auth.issue(
            expired_username.clone(),
            UserId("user:alice".to_owned()),
            Timestamp(now.0 - 1),
        );
        auth.issue(
            valid_username.clone(),
            UserId("user:alice".to_owned()),
            Timestamp(now.0 + 60_000),
        );

        let state = auth
            .state
            .lock()
            .expect("embedded TURN auth state poisoned");
        assert!(!state.issued.contains_key(&expired_username));
        assert!(state.issued.contains_key(&valid_username));
    }

    #[test]
    fn handler_destroy_removes_switch_entry() {
        let now = crate::now();
        let switch = RelaySwitch::new(RelaySwitchLimits {
            idle_timeout_millis: 60_000,
            max_relayed_call_millis: 60_000,
            max_bandwidth_bytes_per_second_per_allocation: bandwidth_bps_to_bytes_per_second(
                256_000,
            ),
        });
        let id = test_identifier(10_003);
        let _receiver = switch
            .register(id, now)
            .expect("switch receiver is registered");
        let handler = HognetTurnHandler {
            auth: EmbeddedTurnAuth::new(
                "relay.example".to_owned(),
                "shared-secret".to_owned(),
                AllocationLimits {
                    max_allocations: 10,
                    max_allocations_per_user: 10,
                    max_allocations_per_source_ip: 10,
                    reservation_ttl_millis: 60_000,
                },
            ),
            switch: switch.clone(),
        };

        handler.on_destroy(&id, "1700000600:destroyed");

        assert_eq!(switch.len(), 0);
    }

    #[test]
    fn relay_switch_enforces_per_target_bandwidth_budget() {
        let now = crate::now();
        let switch = RelaySwitch::new(RelaySwitchLimits {
            idle_timeout_millis: 60_000,
            max_relayed_call_millis: 60_000,
            max_bandwidth_bytes_per_second_per_allocation: bandwidth_bps_to_bytes_per_second(40),
        });
        let id = test_identifier(10_004);
        let mut receiver = switch
            .register(id, now)
            .expect("switch receiver is registered");

        switch.forward(&id, BytesMut::from(&b"12345"[..]));
        switch.forward(&id, BytesMut::from(&b"6"[..]));

        assert_eq!(
            receiver.try_recv().expect("first packet is forwarded"),
            BytesMut::from(&b"12345"[..])
        );
        assert!(receiver.try_recv().is_err());
    }

    #[test]
    fn relay_switch_expires_by_call_duration() {
        let now = crate::now();
        let switch = RelaySwitch::new(RelaySwitchLimits {
            idle_timeout_millis: 60_000,
            max_relayed_call_millis: 1_000,
            max_bandwidth_bytes_per_second_per_allocation: bandwidth_bps_to_bytes_per_second(
                256_000,
            ),
        });
        let id = test_identifier(10_005);
        let mut receiver = switch
            .register(id, Timestamp(now.0 - 1_001))
            .expect("switch receiver is registered");

        switch.forward(&id, BytesMut::from(&b"expired"[..]));

        assert!(receiver.try_recv().is_err());
        assert_eq!(switch.expired_ids(now), vec![id]);
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum TurnAllocateOutcome {
        Accepted,
        Unauthorized,
    }

    async fn request_udp_allocate_nonce(socket: &UdpSocket, server_addr: SocketAddr) -> String {
        let transaction_id = [2_u8; 12];
        let mut request = BytesMut::with_capacity(1024);
        let mut encoder = MessageEncoder::new(ALLOCATE_REQUEST, &transaction_id, &mut request);
        encoder.append::<RequestedTransport>(RequestedTransport::Udp);
        encoder.flush(None).expect("first allocate request");

        socket
            .send_to(&request, server_addr)
            .await
            .expect("send first allocate request");
        let mut response = [0_u8; 2048];
        let (len, _) = socket
            .recv_from(&mut response)
            .await
            .expect("receive first allocate response");

        decode_nonce(&response[..len])
    }

    async fn send_authenticated_udp_create_permission(
        socket: &UdpSocket,
        server_addr: SocketAddr,
        credentials: &CallRelayCredentials,
        password: &Password,
        nonce: &str,
    ) {
        let transaction_id = [3_u8; 12];
        let mut request = BytesMut::with_capacity(1024);
        let mut encoder =
            MessageEncoder::new(CREATE_PERMISSION_REQUEST, &transaction_id, &mut request);
        encoder.append::<XorPeerAddress>(SocketAddr::new(server_addr.ip(), 49_152));
        encoder.append::<UserName>(&credentials.username);
        encoder.append::<Realm>(&credentials.realm);
        encoder.append::<Nonce>(nonce);
        encoder
            .flush(Some(password))
            .expect("create permission request");

        socket
            .send_to(&request, server_addr)
            .await
            .expect("send create permission request");
        let mut response = [0_u8; 2048];
        let (len, _) = socket
            .recv_from(&mut response)
            .await
            .expect("receive create permission response");
        let mut decoder = Decoder::default();
        let message = decoder
            .decode(&response[..len])
            .expect("decode create permission response")
            .into_message()
            .expect("stun message");

        assert_eq!(message.method(), CREATE_PERMISSION_ERROR);
        assert_eq!(
            message.get::<ErrorCode>(),
            Some(ErrorCode::from(ErrorType::Forbidden))
        );
    }

    async fn authenticated_udp_allocate_outcome(
        socket: &UdpSocket,
        server_addr: SocketAddr,
        credentials: &CallRelayCredentials,
        password: &Password,
        nonce: &str,
    ) -> TurnAllocateOutcome {
        let transaction_id = [4_u8; 12];
        let mut request = BytesMut::with_capacity(1024);
        let mut encoder = MessageEncoder::new(ALLOCATE_REQUEST, &transaction_id, &mut request);
        encoder.append::<RequestedTransport>(RequestedTransport::Udp);
        encoder.append::<UserName>(&credentials.username);
        encoder.append::<Realm>(&credentials.realm);
        encoder.append::<Nonce>(nonce);
        encoder
            .flush(Some(password))
            .expect("authenticated allocate request");

        socket
            .send_to(&request, server_addr)
            .await
            .expect("send authenticated allocate request");
        let mut response = [0_u8; 2048];
        let (len, _) = socket
            .recv_from(&mut response)
            .await
            .expect("receive authenticated allocate response");

        decode_allocate_outcome(&response[..len])
    }

    async fn authenticated_udp_allocate_relayed_addr(
        socket: &UdpSocket,
        server_addr: SocketAddr,
        credentials: &CallRelayCredentials,
        password: &Password,
        nonce: &str,
    ) -> SocketAddr {
        let transaction_id = [5_u8; 12];
        let mut request = BytesMut::with_capacity(1024);
        let mut encoder = MessageEncoder::new(ALLOCATE_REQUEST, &transaction_id, &mut request);
        encoder.append::<RequestedTransport>(RequestedTransport::Udp);
        encoder.append::<UserName>(&credentials.username);
        encoder.append::<Realm>(&credentials.realm);
        encoder.append::<Nonce>(nonce);
        encoder
            .flush(Some(password))
            .expect("authenticated allocate request");

        socket
            .send_to(&request, server_addr)
            .await
            .expect("send authenticated allocate request");
        let mut response = [0_u8; 2048];
        let (len, _) = socket
            .recv_from(&mut response)
            .await
            .expect("receive authenticated allocate response");

        decode_relayed_addr(&response[..len])
    }

    fn decode_nonce(bytes: &[u8]) -> String {
        let mut decoder = Decoder::default();
        let message = decoder
            .decode(bytes)
            .expect("decode unauthorized response")
            .into_message()
            .expect("stun message");

        assert_eq!(message.method(), ALLOCATE_ERROR);
        assert_eq!(
            message.get::<ErrorCode>(),
            Some(ErrorCode::from(ErrorType::Unauthorized))
        );

        message.get::<Nonce>().expect("nonce").to_owned()
    }

    fn decode_relayed_addr(bytes: &[u8]) -> SocketAddr {
        let mut decoder = Decoder::default();
        let message = decoder
            .decode(bytes)
            .expect("decode allocate response")
            .into_message()
            .expect("stun message");

        assert_eq!(message.method(), ALLOCATE_RESPONSE);

        message.get::<XorRelayedAddress>().expect("relayed address")
    }

    fn decode_allocate_outcome(bytes: &[u8]) -> TurnAllocateOutcome {
        let mut decoder = Decoder::default();
        let message = decoder
            .decode(bytes)
            .expect("decode allocate response")
            .into_message()
            .expect("stun message");

        match message.method() {
            ALLOCATE_RESPONSE => TurnAllocateOutcome::Accepted,
            ALLOCATE_ERROR => {
                assert_eq!(
                    message.get::<ErrorCode>(),
                    Some(ErrorCode::from(ErrorType::Unauthorized))
                );
                TurnAllocateOutcome::Unauthorized
            }
            method => panic!("unexpected TURN allocate response method: {method:?}"),
        }
    }

    fn credential_issue_request(
        requested_ttl_seconds: u32,
        requested_at: Timestamp,
    ) -> CallRelayCredentialIssueRequest {
        CallRelayCredentialIssueRequest {
            authenticated_user_id: UserId("user:alice".to_owned()),
            source_ip: IpAddr::V4(Ipv4Addr::LOCALHOST),
            call_id: CallId("call:embedded-test".to_owned()),
            media: CallMediaKind::Audio,
            requested_ttl_seconds,
            requested_at,
        }
    }

    fn test_identifier(port: u16) -> Identifier {
        let source = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        Identifier {
            source,
            external: source,
            interface: source,
            transport: Transport::Udp,
        }
    }

    fn free_udp_addr() -> SocketAddr {
        let socket = std::net::UdpSocket::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
            .expect("bind free UDP port");
        socket.local_addr().expect("UDP local addr")
    }

    fn free_tcp_addr() -> SocketAddr {
        let listener = std::net::TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
            .expect("bind free TCP port");
        listener.local_addr().expect("TCP local addr")
    }
}
