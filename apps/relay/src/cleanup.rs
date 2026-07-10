use hognet_types::Timestamp;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::store::RelayStore;

pub async fn run_once<S: RelayStore>(store: &S, now: Timestamp) {
    if let Err(error) = store.cleanup_expired(now).await {
        tracing::warn!(?error, "failed to clean up expired relay rows");
    }
}

pub fn spawn_periodic<S: RelayStore>(store: S, interval: Duration) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(interval);

        loop {
            ticker.tick().await;
            run_once(&store, now()).await;
        }
    });
}

fn now() -> Timestamp {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();

    Timestamp(i64::try_from(millis).unwrap_or(i64::MAX))
}
