use axum::{
    http::{HeaderValue, header},
    response::{
        IntoResponse, Response,
        sse::{Event, KeepAlive, Sse},
    },
};
use futures_util::stream;
use hognet_protocol::{MailboxStreamEvent, Versioned};
use hognet_types::{MessageId, Timestamp, UserId};
use std::{
    collections::HashMap,
    convert::Infallible,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::broadcast::{self, error::RecvError};

pub const CAPABILITY: &str = "mailbox-stream";
pub const DEFAULT_KEEP_ALIVE_INTERVAL: Duration = Duration::from_secs(25);
pub const MAX_STREAMS_PER_USER: usize = 8;
const CHANNEL_CAPACITY: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MailboxNotification {
    pub message_id: MessageId,
    pub received_at: Timestamp,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("too many concurrent mailbox streams for user")]
pub struct MailboxStreamLimitError;

type HubMap = HashMap<UserId, broadcast::Sender<MailboxNotification>>;

#[derive(Clone, Debug, Default)]
pub struct MailboxNotifier {
    hub: Arc<Mutex<HubMap>>,
}

impl MailboxNotifier {
    pub fn subscribe(
        &self,
        user_id: &UserId,
    ) -> Result<MailboxSubscription, MailboxStreamLimitError> {
        let mut hub = self
            .hub
            .lock()
            .expect("mailbox stream hub lock is not poisoned");

        let sender = hub
            .entry(user_id.clone())
            .or_insert_with(|| broadcast::channel(CHANNEL_CAPACITY).0);

        if sender.receiver_count() >= MAX_STREAMS_PER_USER {
            return Err(MailboxStreamLimitError);
        }

        let receiver = sender.subscribe();
        Ok(MailboxSubscription {
            user_id: user_id.clone(),
            receiver: Some(receiver),
            hub: Arc::clone(&self.hub),
        })
    }

    pub fn notify(&self, user_id: &UserId, message_id: MessageId, received_at: Timestamp) {
        let sender = {
            let hub = self
                .hub
                .lock()
                .expect("mailbox stream hub lock is not poisoned");
            hub.get(user_id).cloned()
        };

        if let Some(sender) = sender {
            let _ = sender.send(MailboxNotification {
                message_id,
                received_at,
            });
        }
    }

    pub fn active_subscriber_count(&self, user_id: &UserId) -> usize {
        let hub = self
            .hub
            .lock()
            .expect("mailbox stream hub lock is not poisoned");
        hub.get(user_id)
            .map_or(0, broadcast::Sender::receiver_count)
    }
}

pub struct MailboxSubscription {
    user_id: UserId,
    receiver: Option<broadcast::Receiver<MailboxNotification>>,
    hub: Arc<Mutex<HubMap>>,
}

impl MailboxSubscription {
    async fn recv(&mut self) -> Result<MailboxNotification, RecvError> {
        match self.receiver.as_mut() {
            Some(receiver) => receiver.recv().await,
            None => Err(RecvError::Closed),
        }
    }
}

impl Drop for MailboxSubscription {
    fn drop(&mut self) {
        let mut hub = self
            .hub
            .lock()
            .expect("mailbox stream hub lock is not poisoned");
        // Drop the receiver while holding the lock so subscribe() never observes a stale count
        // or inserts into a sender that is about to be removed.
        drop(self.receiver.take());

        let should_remove = hub
            .get(&self.user_id)
            .is_some_and(|sender| sender.receiver_count() == 0);
        if should_remove {
            hub.remove(&self.user_id);
        }
    }
}

enum StreamState {
    Ready {
        recipient: UserId,
        subscription: MailboxSubscription,
        has_pending_messages: bool,
        connected_at: Timestamp,
    },
    PendingHint {
        recipient: UserId,
        subscription: MailboxSubscription,
        connected_at: Timestamp,
    },
    Live {
        recipient: UserId,
        subscription: MailboxSubscription,
    },
}

pub fn build_sse_response(
    recipient: UserId,
    subscription: MailboxSubscription,
    has_pending_messages: bool,
    connected_at: Timestamp,
    keep_alive_interval: Duration,
) -> Response {
    let initial = StreamState::Ready {
        recipient,
        subscription,
        has_pending_messages,
        connected_at,
    };

    let event_stream = stream::unfold(initial, |state| async move {
        match state {
            StreamState::Ready {
                recipient,
                subscription,
                has_pending_messages,
                connected_at,
            } => {
                let event = sse_event(
                    "ready",
                    &MailboxStreamEvent {
                        recipient: recipient.clone(),
                        message_id: None,
                        received_at: connected_at,
                    },
                );
                let next = if has_pending_messages {
                    StreamState::PendingHint {
                        recipient,
                        subscription,
                        connected_at,
                    }
                } else {
                    StreamState::Live {
                        recipient,
                        subscription,
                    }
                };
                Some((Ok::<Event, Infallible>(event), next))
            }
            StreamState::PendingHint {
                recipient,
                subscription,
                connected_at,
            } => {
                let event = sse_event(
                    "message",
                    &MailboxStreamEvent {
                        recipient: recipient.clone(),
                        message_id: None,
                        received_at: connected_at,
                    },
                );
                Some((
                    Ok::<Event, Infallible>(event),
                    StreamState::Live {
                        recipient,
                        subscription,
                    },
                ))
            }
            StreamState::Live {
                recipient,
                mut subscription,
            } => match subscription.recv().await {
                Ok(notification) => {
                    let event = sse_event(
                        "message",
                        &MailboxStreamEvent {
                            recipient: recipient.clone(),
                            message_id: Some(notification.message_id),
                            received_at: notification.received_at,
                        },
                    );
                    Some((
                        Ok::<Event, Infallible>(event),
                        StreamState::Live {
                            recipient,
                            subscription,
                        },
                    ))
                }
                Err(RecvError::Lagged(_)) => {
                    let event = sse_event(
                        "message",
                        &MailboxStreamEvent {
                            recipient: recipient.clone(),
                            message_id: None,
                            received_at: crate::now(),
                        },
                    );
                    Some((
                        Ok::<Event, Infallible>(event),
                        StreamState::Live {
                            recipient,
                            subscription,
                        },
                    ))
                }
                Err(RecvError::Closed) => None,
            },
        }
    });

    let mut response = Sse::new(event_stream)
        .keep_alive(
            KeepAlive::new()
                .interval(keep_alive_interval)
                .text("keep-alive"),
        )
        .into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    response
        .headers_mut()
        .insert("x-accel-buffering", HeaderValue::from_static("no"));
    response
}

fn sse_event(name: &str, payload: &MailboxStreamEvent) -> Event {
    let data = serde_json::to_string(&Versioned::current(payload.clone()))
        .expect("mailbox stream event is serializable");
    Event::default().event(name).data(data)
}
