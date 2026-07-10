use hognet_protocol::{MessageSend, Versioned};
use hognet_types::{MessageId, Timestamp, UserId};
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
    time::Duration,
};

use crate::store::{RelayStore, StoredMailboxMessage};

pub const CAPABILITY: &str = "mailbox";

#[derive(Clone, Debug, Default)]
pub struct Mailbox {
    messages: Arc<Mutex<HashMap<UserId, Vec<Versioned<MessageSend>>>>>,
}

impl Mailbox {
    pub fn enqueue(&self, message: Versioned<MessageSend>) {
        let recipient = message.payload.recipient.clone();
        let mut messages = self.messages.lock().expect("mailbox lock is not poisoned");

        messages.entry(recipient).or_default().push(message);
    }

    pub fn list(&self, recipient: &UserId) -> Vec<Versioned<MessageSend>> {
        let messages = self.messages.lock().expect("mailbox lock is not poisoned");

        messages.get(recipient).cloned().unwrap_or_default()
    }

    pub fn acknowledge(
        &self,
        recipient: &UserId,
        message_ids: &[MessageId],
    ) -> Vec<Versioned<MessageSend>> {
        let acknowledged: HashSet<&MessageId> = message_ids.iter().collect();
        let mut messages = self.messages.lock().expect("mailbox lock is not poisoned");
        let recipient_messages = messages.entry(recipient.clone()).or_default();

        recipient_messages.retain(|message| !acknowledged.contains(&message.payload.message_id));

        recipient_messages.clone()
    }
}

#[derive(Clone, Debug)]
pub struct StoreMailbox<S> {
    store: S,
    message_ttl: Duration,
    max_fetch_messages: u32,
    max_mailbox_messages: u64,
}

impl<S> StoreMailbox<S>
where
    S: RelayStore,
{
    pub fn new(
        store: S,
        message_ttl: Duration,
        max_fetch_messages: usize,
        max_mailbox_messages: usize,
    ) -> Self {
        Self {
            store,
            message_ttl,
            max_fetch_messages: u32::try_from(max_fetch_messages).unwrap_or(u32::MAX),
            max_mailbox_messages: u64::try_from(max_mailbox_messages).unwrap_or(u64::MAX),
        }
    }

    pub async fn enqueue(
        &self,
        message: Versioned<MessageSend>,
        now: Timestamp,
    ) -> Result<(), StoreMailboxError> {
        let stored_message = StoredMailboxMessage {
            message,
            received_at: now,
            expires_at: timestamp_after(now, self.message_ttl),
        };

        match self
            .store
            .try_enqueue_message_below_limit(stored_message, now, self.max_mailbox_messages)
            .await
        {
            Ok(true) => {
                let _ = self.store.increment_accepted_messages(1).await;
                Ok(())
            }
            Ok(false) => {
                let _ = self.store.increment_rejected_messages(1).await;
                Err(StoreMailboxError::Full)
            }
            Err(error) => {
                let _ = self.store.increment_rejected_messages(1).await;
                Err(StoreMailboxError::Store(error))
            }
        }
    }

    pub async fn list(
        &self,
        recipient: &UserId,
        now: Timestamp,
    ) -> Result<Vec<Versioned<MessageSend>>, StoreMailboxError> {
        let messages = self
            .store
            .list_messages(recipient, now, self.max_fetch_messages)
            .await
            .map_err(StoreMailboxError::Store)?;

        Ok(messages
            .into_iter()
            .map(|stored_message| stored_message.message)
            .collect())
    }

    pub async fn acknowledge(
        &self,
        recipient: &UserId,
        message_ids: &[MessageId],
        now: Timestamp,
    ) -> Result<Vec<Versioned<MessageSend>>, StoreMailboxError> {
        let deleted = self
            .store
            .acknowledge_messages(recipient, message_ids)
            .await
            .map_err(StoreMailboxError::Store)?;

        if deleted > 0 {
            let _ = self.store.increment_acknowledged_messages(deleted).await;
        }

        self.list(recipient, now).await
    }
}

#[derive(Debug, thiserror::Error)]
pub enum StoreMailboxError {
    #[error("mailbox is full")]
    Full,
    #[error(transparent)]
    Store(#[from] crate::store::RelayStoreError),
}

fn timestamp_after(base: Timestamp, duration: Duration) -> Timestamp {
    let duration_millis = i64::try_from(duration.as_millis()).unwrap_or(i64::MAX);

    Timestamp(base.0.saturating_add(duration_millis))
}
