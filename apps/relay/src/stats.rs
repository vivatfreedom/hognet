use crate::{
    config::RelayConfig,
    store::{RelayCounters, RelayStore, RelayStoreError},
};
use hognet_protocol::RelayDescriptor;
use hognet_types::Timestamp;
use serde::{Deserialize, Serialize};
use std::time::Instant;

#[derive(Clone, Debug)]
pub(crate) struct RelayStatsState {
    pub(crate) started_at: Instant,
    pub(crate) config: RelayConfig,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelayStatsResponse {
    pub relay_id: String,
    pub uptime_seconds: u64,
    pub descriptor_expires_at_millis: i64,
    pub queued_message_count: u64,
    pub mailbox_count: u64,
    pub active_blob_session_count: u64,
    pub active_blob_bytes: u64,
    pub accepted_messages: u64,
    pub rejected_messages: u64,
    pub acknowledged_messages: u64,
    pub expired_messages: u64,
    pub accepted_auth: u64,
    pub rejected_auth: u64,
    pub max_body_bytes: usize,
    pub max_blob_bytes: u64,
    pub blob_chunk_bytes: u32,
    pub max_fetch_messages: usize,
    pub max_mailbox_messages: usize,
    pub rate_limit_per_minute: u32,
}

impl RelayStatsState {
    pub(crate) async fn response<S: RelayStore>(
        &self,
        store: &S,
        now: Timestamp,
        descriptor: &RelayDescriptor,
    ) -> Result<RelayStatsResponse, RelayStoreError> {
        let counters = store.counters().await?;
        let queued_message_count = store.queued_message_count(now).await?;
        let mailbox_count = store.mailbox_count(now).await?;
        let active_blob_session_count = store.active_blob_session_count(now).await?;
        let active_blob_bytes = store.active_blob_bytes(now).await?;

        Ok(self.response_from_aggregates(
            descriptor,
            counters,
            queued_message_count,
            mailbox_count,
            active_blob_session_count,
            active_blob_bytes,
        ))
    }

    pub(crate) fn empty_response(&self, descriptor: &RelayDescriptor) -> RelayStatsResponse {
        self.response_from_aggregates(descriptor, RelayCounters::default(), 0, 0, 0, 0)
    }

    fn response_from_aggregates(
        &self,
        descriptor: &RelayDescriptor,
        counters: RelayCounters,
        queued_message_count: u64,
        mailbox_count: u64,
        active_blob_session_count: u64,
        active_blob_bytes: u64,
    ) -> RelayStatsResponse {
        RelayStatsResponse {
            relay_id: descriptor.relay_id.0.clone(),
            uptime_seconds: self.started_at.elapsed().as_secs(),
            descriptor_expires_at_millis: descriptor.expires_at.0,
            queued_message_count,
            mailbox_count,
            active_blob_session_count,
            active_blob_bytes,
            accepted_messages: counters.accepted_messages,
            rejected_messages: counters.rejected_messages,
            acknowledged_messages: counters.acknowledged_messages,
            expired_messages: counters.expired_messages,
            accepted_auth: counters.accepted_auth,
            rejected_auth: counters.rejected_auth,
            max_body_bytes: self.config.max_body_bytes,
            max_blob_bytes: self.config.max_blob_bytes,
            blob_chunk_bytes: self.config.blob_chunk_bytes,
            max_fetch_messages: self.config.max_fetch_messages,
            max_mailbox_messages: self.config.max_mailbox_messages,
            rate_limit_per_minute: self.config.rate_limit_per_minute,
        }
    }
}
