use hognet_types::{DeviceId, UserId};
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex, OnceLock},
};
use tokio::sync::{Mutex as AsyncMutex, OwnedMutexGuard};

use crate::HognetSdkError;

pub(crate) struct CallStateTransitionGuard {
    key: String,
}

pub(crate) struct OutgoingCallSignalGuard {
    _guard: OwnedMutexGuard<()>,
}

pub(crate) fn try_acquire_call_transition(
    local_user_id: &UserId,
    local_device_id: &DeviceId,
) -> Result<CallStateTransitionGuard, HognetSdkError> {
    let key = transition_key(local_user_id, local_device_id);
    let mut active = active_transitions()
        .lock()
        .map_err(|_| HognetSdkError::Storage("call transition lock poisoned".to_owned()))?;

    if !active.insert(key.clone()) {
        return Err(HognetSdkError::Storage(
            "call state transition already in progress".to_owned(),
        ));
    }

    Ok(CallStateTransitionGuard { key })
}

impl Drop for CallStateTransitionGuard {
    fn drop(&mut self) {
        if let Ok(mut active) = active_transitions().lock() {
            active.remove(&self.key);
        }
    }
}

fn transition_key(local_user_id: &UserId, local_device_id: &DeviceId) -> String {
    format!("{}\n{}", local_user_id.0, local_device_id.0)
}

fn active_transitions() -> &'static Mutex<HashSet<String>> {
    static ACTIVE_TRANSITIONS: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();

    ACTIVE_TRANSITIONS.get_or_init(|| Mutex::new(HashSet::new()))
}

pub(crate) async fn acquire_outgoing_call_signal(
    call_id: &hognet_types::CallId,
    local_user_id: &UserId,
    local_device_id: &DeviceId,
) -> Result<OutgoingCallSignalGuard, HognetSdkError> {
    let key = format!("{}\n{}\n{}", call_id.0, local_user_id.0, local_device_id.0);
    let lock = {
        let mut locks = outgoing_signal_locks()
            .lock()
            .map_err(|_| HognetSdkError::Storage("call signal lock poisoned".to_owned()))?;
        locks
            .entry(key)
            .or_insert_with(|| Arc::new(AsyncMutex::new(())))
            .clone()
    };
    let guard = lock.lock_owned().await;

    Ok(OutgoingCallSignalGuard { _guard: guard })
}

fn outgoing_signal_locks() -> &'static Mutex<HashMap<String, Arc<AsyncMutex<()>>>> {
    static OUTGOING_SIGNAL_LOCKS: OnceLock<Mutex<HashMap<String, Arc<AsyncMutex<()>>>>> =
        OnceLock::new();

    OUTGOING_SIGNAL_LOCKS.get_or_init(|| Mutex::new(HashMap::new()))
}

#[cfg(test)]
mod tests {
    use hognet_types::{DeviceId, UserId};

    use super::try_acquire_call_transition;

    #[test]
    fn call_transition_guard_is_exclusive_per_local_user_device() {
        let user = UserId("user:call-lock-a".to_owned());
        let device = DeviceId("device:call-lock-a".to_owned());
        let other_user = UserId("user:call-lock-b".to_owned());

        let first = try_acquire_call_transition(&user, &device).expect("acquire first guard");
        assert!(try_acquire_call_transition(&user, &device).is_err());

        let other = try_acquire_call_transition(&other_user, &device).expect("different user");
        drop(other);
        drop(first);

        let reacquired = try_acquire_call_transition(&user, &device).expect("guard released");
        drop(reacquired);
    }
}
