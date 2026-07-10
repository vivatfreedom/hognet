use hognet_storage::SqliteStorage;
use hognet_types::UserId;

use crate::{HognetSdkError, calls::session::call_session_summary};

pub(crate) async fn list_call_history(
    storage: &SqliteStorage,
    contact_user_id: UserId,
    limit: u32,
) -> Result<Vec<crate::calls::session::CallSessionSummary>, HognetSdkError> {
    let sessions = storage
        .list_call_sessions_for_contact(&contact_user_id, limit.clamp(1, 200))
        .await?;

    Ok(sessions.into_iter().map(call_session_summary).collect())
}
