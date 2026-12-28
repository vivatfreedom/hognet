use hognet_identity::LocalIdentity;
use hognet_protocol::{MailboxStreamEvent, NodeCapability, NodeTransport, Versioned};
use hognet_storage::SqliteStorage;
use reqwest::{StatusCode, header::ACCEPT};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::sync::Notify;

use crate::{
    HognetSdkError, current_time_millis, mailbox_client, mailbox_sync_endpoints, node_descriptor,
    open_storage,
};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const READ_IDLE_TIMEOUT: Duration = Duration::from_secs(75);
const RECONCILE_INTERVAL: Duration = Duration::from_secs(30);
const UNSUPPORTED_RETRY_INTERVAL: Duration = Duration::from_secs(600);
const INITIAL_BACKOFF: Duration = Duration::from_secs(1);
const MAX_BACKOFF: Duration = Duration::from_secs(30);
const LEGACY_MAILBOX_STREAM_CAPABILITY: &str = "mailbox-stream";

#[derive(Clone, Debug, Default)]
pub struct MailboxStreamCancelToken {
    state: Arc<CancelState>,
}

#[derive(Debug, Default)]
struct CancelState {
    cancelled: AtomicBool,
    notify: Notify,
}

impl MailboxStreamCancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.state.cancelled.store(true, Ordering::SeqCst);
        self.state.notify.notify_waiters();
    }

    pub fn is_cancelled(&self) -> bool {
        self.state.cancelled.load(Ordering::SeqCst)
    }

    pub(crate) async fn cancelled(&self) {
        if self.is_cancelled() {
            return;
        }
        let notified = self.state.notify.notified();
        if self.is_cancelled() {
            return;
        }
        notified.await;
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailboxStreamUpdate {
    pub kind: String,
    pub active_stream_count: usize,
    pub total_endpoint_count: usize,
    pub all_endpoints_streaming: bool,
    pub endpoint: Option<String>,
    pub message_id: Option<String>,
    pub received_at_millis: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SseEvent {
    pub event: Option<String>,
    pub data: String,
}

#[derive(Debug, Default)]
pub struct SseParser {
    byte_buffer: Vec<u8>,
    current_event: Option<String>,
    data_lines: Vec<String>,
}

impl SseParser {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_bytes(&mut self, bytes: &[u8]) -> Vec<SseEvent> {
        self.byte_buffer.extend_from_slice(bytes);
        let mut events = Vec::new();

        while let Some(newline_pos) = self.byte_buffer.iter().position(|&b| b == b'\n') {
            let mut raw_line: Vec<u8> = self.byte_buffer.drain(..=newline_pos).collect();
            raw_line.pop(); // remove '\n'
            if raw_line.last() == Some(&b'\r') {
                raw_line.pop();
            }
            let line = String::from_utf8_lossy(&raw_line);
            if line.is_empty() {
                if !self.data_lines.is_empty() {
                    events.push(SseEvent {
                        event: self.current_event.take(),
                        data: self.data_lines.join("\n"),
                    });
                    self.data_lines.clear();
                } else {
                    self.current_event = None;
                }
                continue;
            }

            if line.starts_with(':') {
                continue;
            }

            let (field, value) = match line.split_once(':') {
                Some((field, rest)) => (field, rest.strip_prefix(' ').unwrap_or(rest)),
                None => (line.as_ref(), ""),
            };

            match field {
                "event" => {
                    self.current_event = Some(value.to_owned());
                }
                "data" => {
                    self.data_lines.push(value.to_owned());
                }
                _ => {}
            }
        }

        events
    }
}

#[derive(Debug, Default)]
struct WatcherState {
    total_endpoints: HashSet<String>,
    active_endpoints: HashSet<String>,
}

impl WatcherState {
    fn snapshot_status(&self) -> MailboxStreamUpdate {
        let total_endpoint_count = self.total_endpoints.len();
        let active_stream_count = self
            .active_endpoints
            .iter()
            .filter(|endpoint| self.total_endpoints.contains(*endpoint))
            .count();
        let all_endpoints_streaming =
            total_endpoint_count > 0 && active_stream_count == total_endpoint_count;

        MailboxStreamUpdate {
            kind: "status".to_owned(),
            active_stream_count,
            total_endpoint_count,
            all_endpoints_streaming,
            endpoint: None,
            message_id: None,
            received_at_millis: None,
        }
    }

    fn snapshot_message(
        &self,
        endpoint: String,
        event: Option<MailboxStreamEvent>,
    ) -> MailboxStreamUpdate {
        let status = self.snapshot_status();
        MailboxStreamUpdate {
            kind: "message".to_owned(),
            active_stream_count: status.active_stream_count,
            total_endpoint_count: status.total_endpoint_count,
            all_endpoints_streaming: status.all_endpoints_streaming,
            endpoint: Some(endpoint),
            message_id: event
                .as_ref()
                .and_then(|e| e.message_id.as_ref().map(|id| id.0.clone())),
            received_at_millis: event.as_ref().map(|e| e.received_at.0),
        }
    }
}

struct SharedWatcher {
    state: Mutex<WatcherState>,
    on_update: Box<dyn Fn(MailboxStreamUpdate) + Send + Sync>,
}

impl SharedWatcher {
    fn new(on_update: impl Fn(MailboxStreamUpdate) + Send + Sync + 'static) -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(WatcherState::default()),
            on_update: Box::new(on_update),
        })
    }

    fn set_total_endpoints(&self, total: HashSet<String>, emit_always: bool) {
        let update = {
            let mut state = self
                .state
                .lock()
                .expect("watcher state lock is not poisoned");
            let changed = state.total_endpoints != total;
            state.total_endpoints = total;
            let active_to_keep: HashSet<String> = state
                .active_endpoints
                .iter()
                .filter(|endpoint| state.total_endpoints.contains(*endpoint))
                .cloned()
                .collect();
            state.active_endpoints = active_to_keep;
            if changed || emit_always {
                Some(state.snapshot_status())
            } else {
                None
            }
        };

        if let Some(update) = update {
            (self.on_update)(update);
        }
    }

    fn set_endpoint_active(&self, endpoint: &str, active: bool) {
        let update = {
            let mut state = self
                .state
                .lock()
                .expect("watcher state lock is not poisoned");
            let changed = if active {
                state.active_endpoints.insert(endpoint.to_owned())
            } else {
                state.active_endpoints.remove(endpoint)
            };
            if changed {
                Some(state.snapshot_status())
            } else {
                None
            }
        };

        if let Some(update) = update {
            (self.on_update)(update);
        }
    }

    fn emit_message(&self, endpoint: &str, event: Option<MailboxStreamEvent>) {
        let update = {
            let mut state = self
                .state
                .lock()
                .expect("watcher state lock is not poisoned");
            state.active_endpoints.insert(endpoint.to_owned());
            state.snapshot_message(endpoint.to_owned(), event)
        };

        (self.on_update)(update);
    }
}

#[derive(Debug, Default)]
pub(crate) struct MailboxStreamTargets {
    pub(crate) all_mailbox_endpoints: Vec<String>,
    pub(crate) stream_capable_endpoints: Vec<String>,
}

pub(crate) async fn resolve_mailbox_stream_targets(
    storage: &SqliteStorage,
    now_millis: i64,
) -> Result<MailboxStreamTargets, HognetSdkError> {
    let all_mailbox_endpoints = mailbox_sync_endpoints(storage, now_millis).await?;
    let all_set: HashSet<&str> = all_mailbox_endpoints.iter().map(String::as_str).collect();
    let mut capable = Vec::new();
    let mut seen = HashSet::new();

    for descriptor in storage.list_node_descriptors().await? {
        if node_descriptor::validate_node_descriptor(&descriptor, now_millis).is_err()
            || !descriptor.capabilities.contains(&NodeCapability::Mailbox)
            || !descriptor
                .capabilities
                .contains(&NodeCapability::MailboxStream)
        {
            continue;
        }

        for endpoint in &descriptor.endpoints {
            if endpoint.transport != NodeTransport::Https {
                continue;
            }
            let normalized = endpoint.address.trim_end_matches('/').to_owned();
            if all_set.contains(normalized.as_str()) && seen.insert(normalized.clone()) {
                capable.push(normalized);
            }
        }
    }

    for relay in storage.list_relay_descriptors().await? {
        let has_stream_cap = relay
            .capabilities
            .iter()
            .any(|cap| cap == LEGACY_MAILBOX_STREAM_CAPABILITY || cap == "mailbox_stream");
        if !has_stream_cap {
            continue;
        }

        for endpoint in relay.endpoints {
            let normalized = endpoint.trim_end_matches('/').to_owned();
            if all_set.contains(normalized.as_str()) && seen.insert(normalized.clone()) {
                capable.push(normalized);
            }
        }
    }

    Ok(MailboxStreamTargets {
        all_mailbox_endpoints,
        stream_capable_endpoints: capable,
    })
}

pub(crate) async fn watch_mailbox_stream_for_identity(
    database_path: &str,
    identity: &LocalIdentity,
    cancel_token: MailboxStreamCancelToken,
    on_update: impl Fn(MailboxStreamUpdate) + Send + Sync + 'static,
) -> Result<(), HognetSdkError> {
    let storage = open_storage(database_path).await?;
    let shared = SharedWatcher::new(on_update);
    let mut workers: HashMap<String, (MailboxStreamCancelToken, tokio::task::JoinHandle<()>)> =
        HashMap::new();

    let targets = resolve_mailbox_stream_targets(&storage, current_time_millis()).await?;
    shared.set_total_endpoints(targets.all_mailbox_endpoints.into_iter().collect(), true);
    sync_workers(
        &mut workers,
        &targets.stream_capable_endpoints,
        identity,
        &shared,
    );

    loop {
        tokio::select! {
            _ = cancel_token.cancelled() => break,
            _ = tokio::time::sleep(RECONCILE_INTERVAL) => {
                if let Ok(targets) = resolve_mailbox_stream_targets(&storage, current_time_millis()).await {
                    shared.set_total_endpoints(
                        targets.all_mailbox_endpoints.into_iter().collect(),
                        false,
                    );
                    sync_workers(
                        &mut workers,
                        &targets.stream_capable_endpoints,
                        identity,
                        &shared,
                    );
                }
            }
        }
    }

    for (_, (worker_cancel, handle)) in workers.drain() {
        worker_cancel.cancel();
        let _ = handle.await;
    }

    Ok(())
}

fn sync_workers(
    workers: &mut HashMap<String, (MailboxStreamCancelToken, tokio::task::JoinHandle<()>)>,
    desired_endpoints: &[String],
    identity: &LocalIdentity,
    shared: &Arc<SharedWatcher>,
) {
    let desired_set: HashSet<&str> = desired_endpoints.iter().map(String::as_str).collect();
    let stale: Vec<String> = workers
        .keys()
        .filter(|endpoint| !desired_set.contains(endpoint.as_str()))
        .cloned()
        .collect();

    for endpoint in stale {
        if let Some((worker_cancel, handle)) = workers.remove(&endpoint) {
            worker_cancel.cancel();
            handle.abort();
        }
        shared.set_endpoint_active(&endpoint, false);
    }

    for endpoint in desired_endpoints {
        if workers.contains_key(endpoint) {
            continue;
        }
        let worker_cancel = MailboxStreamCancelToken::new();
        let handle = tokio::spawn(run_endpoint_stream_loop(
            endpoint.clone(),
            identity.clone(),
            worker_cancel.clone(),
            Arc::clone(shared),
        ));
        workers.insert(endpoint.clone(), (worker_cancel, handle));
    }
}

async fn run_endpoint_stream_loop(
    endpoint: String,
    identity: LocalIdentity,
    cancel_token: MailboxStreamCancelToken,
    shared: Arc<SharedWatcher>,
) {
    let client = match reqwest::Client::builder()
        .no_proxy()
        .connect_timeout(CONNECT_TIMEOUT)
        .build()
    {
        Ok(client) => client,
        Err(_) => return,
    };

    let path = format!("/v1/mailbox/{}/stream", identity.user_id.0);
    let url = format!("{}{path}", endpoint.trim_end_matches('/'));
    let mut backoff = INITIAL_BACKOFF;

    while !cancel_token.is_cancelled() {
        let headers = match mailbox_client::relay_auth_headers(
            &identity,
            "GET",
            &path,
            &[],
            current_time_millis(),
        ) {
            Ok(headers) => headers,
            Err(_) => {
                if sleep_or_cancel(backoff, &cancel_token).await {
                    break;
                }
                backoff = next_backoff(backoff);
                continue;
            }
        };

        let request_future = client
            .get(&url)
            .headers(headers)
            .header(ACCEPT, "text/event-stream")
            .send();

        let response = tokio::select! {
            _ = cancel_token.cancelled() => break,
            result = request_future => result,
        };

        let mut response = match response {
            Ok(response) => response,
            Err(_) => {
                shared.set_endpoint_active(&endpoint, false);
                if sleep_or_cancel(backoff, &cancel_token).await {
                    break;
                }
                backoff = next_backoff(backoff);
                continue;
            }
        };

        let status = response.status();
        if matches!(
            status,
            StatusCode::NOT_FOUND | StatusCode::METHOD_NOT_ALLOWED | StatusCode::NOT_IMPLEMENTED
        ) {
            shared.set_endpoint_active(&endpoint, false);
            if sleep_or_cancel(UNSUPPORTED_RETRY_INTERVAL, &cancel_token).await {
                break;
            }
            backoff = INITIAL_BACKOFF;
            continue;
        }

        if !status.is_success() {
            shared.set_endpoint_active(&endpoint, false);
            if sleep_or_cancel(backoff, &cancel_token).await {
                break;
            }
            backoff = next_backoff(backoff);
            continue;
        }

        let mut parser = SseParser::new();
        loop {
            let chunk_result = tokio::select! {
                _ = cancel_token.cancelled() => {
                    shared.set_endpoint_active(&endpoint, false);
                    return;
                }
                result = tokio::time::timeout(READ_IDLE_TIMEOUT, response.chunk()) => result,
            };

            let chunk = match chunk_result {
                Ok(Ok(Some(bytes))) => bytes,
                Ok(Ok(None)) | Ok(Err(_)) | Err(_) => break,
            };

            for sse_event in parser.push_bytes(&chunk) {
                match sse_event.event.as_deref() {
                    Some("ready") => {
                        backoff = INITIAL_BACKOFF;
                        shared.set_endpoint_active(&endpoint, true);
                    }
                    Some("message") => {
                        backoff = INITIAL_BACKOFF;
                        let parsed =
                            serde_json::from_str::<Versioned<MailboxStreamEvent>>(&sse_event.data)
                                .ok()
                                .map(|versioned| versioned.payload);
                        shared.emit_message(&endpoint, parsed);
                    }
                    _ => {}
                }
            }
        }

        shared.set_endpoint_active(&endpoint, false);
        if sleep_or_cancel(backoff, &cancel_token).await {
            break;
        }
        backoff = next_backoff(backoff);
    }

    shared.set_endpoint_active(&endpoint, false);
}

async fn sleep_or_cancel(duration: Duration, cancel_token: &MailboxStreamCancelToken) -> bool {
    tokio::select! {
        _ = cancel_token.cancelled() => true,
        _ = tokio::time::sleep(duration) => false,
    }
}

fn next_backoff(current: Duration) -> Duration {
    current.saturating_mul(2).min(MAX_BACKOFF)
}
