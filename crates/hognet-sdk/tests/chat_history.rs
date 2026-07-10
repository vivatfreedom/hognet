use hognet_identity::LocalIdentity;
use hognet_sdk::{ChatMessageCursor, ChatMessageSearchCursor, ChatMessageSummary, HognetSdk};
use hognet_storage::{
    FileItemStatus, FileTransferDirection, FileTransferStatus, MessageDeliveryStatus,
    SqliteStorage, StoredFileItem, StoredFileTransfer, StoredMessage, StoredMessageDeleteEvent,
    StoredMessageForward,
};
use hognet_types::{FileId, FileTransferId, MessageId, Timestamp, UserId};
use std::time::{SystemTime, UNIX_EPOCH};

#[tokio::test]
async fn sdk_pages_and_windows_chat_messages() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("chat-page-window");

    let first = sdk
        .save_local_chat_message(
            &database_path,
            "user:self".to_owned(),
            "user:contact".to_owned(),
            "first".to_owned(),
            10,
            None,
        )
        .await
        .expect("save first");
    let second = sdk
        .save_local_chat_message(
            &database_path,
            "user:self".to_owned(),
            "user:contact".to_owned(),
            "second".to_owned(),
            20,
            None,
        )
        .await
        .expect("save second");
    let third = sdk
        .save_local_chat_message(
            &database_path,
            "user:self".to_owned(),
            "user:contact".to_owned(),
            "third".to_owned(),
            30,
            None,
        )
        .await
        .expect("save third");
    let other_conversation = sdk
        .save_local_chat_message(
            &database_path,
            "user:self".to_owned(),
            "user:other".to_owned(),
            "other".to_owned(),
            25,
            None,
        )
        .await
        .expect("save other conversation");

    let latest = sdk
        .list_chat_message_page(
            &database_path,
            "user:self".to_owned(),
            "user:contact".to_owned(),
            None,
            None,
            2,
        )
        .await
        .expect("list latest page");
    assert_eq!(
        message_ids(&latest),
        vec![second.message_id.clone(), third.message_id.clone()]
    );

    let before_third = sdk
        .list_chat_message_page(
            &database_path,
            "user:self".to_owned(),
            "user:contact".to_owned(),
            Some(message_cursor(&third)),
            None,
            10,
        )
        .await
        .expect("list before cursor");
    assert_eq!(
        message_ids(&before_third),
        vec![first.message_id.clone(), second.message_id.clone()]
    );

    let after_first = sdk
        .list_chat_message_page(
            &database_path,
            "user:self".to_owned(),
            "user:contact".to_owned(),
            None,
            Some(message_cursor(&first)),
            10,
        )
        .await
        .expect("list after cursor");
    assert_eq!(
        message_ids(&after_first),
        vec![second.message_id.clone(), third.message_id.clone()]
    );

    let by_ids = sdk
        .list_chat_messages_by_ids(
            &database_path,
            "user:self".to_owned(),
            "user:contact".to_owned(),
            vec![
                third.message_id.clone(),
                other_conversation.message_id.clone(),
                "message:missing".to_owned(),
                first.message_id.clone(),
                third.message_id.clone(),
            ],
        )
        .await
        .expect("list messages by ids");
    assert_eq!(
        message_ids(&by_ids),
        vec![third.message_id.clone(), first.message_id.clone()]
    );

    let window = sdk
        .list_chat_message_window(
            &database_path,
            "user:self".to_owned(),
            "user:contact".to_owned(),
            message_cursor(&second),
            1,
            1,
        )
        .await
        .expect("list message window");
    assert_eq!(
        message_ids(&window),
        vec![
            first.message_id.clone(),
            second.message_id.clone(),
            third.message_id.clone()
        ]
    );

    let window_with_stale_timestamp = sdk
        .list_chat_message_window(
            &database_path,
            "user:self".to_owned(),
            "user:contact".to_owned(),
            ChatMessageCursor {
                created_at_millis: 25,
                message_id: second.message_id.clone(),
            },
            1,
            1,
        )
        .await
        .expect("list message window with stale timestamp");
    assert_eq!(
        message_ids(&window_with_stale_timestamp),
        vec![
            first.message_id.clone(),
            second.message_id.clone(),
            third.message_id.clone()
        ]
    );

    let window_around_other_conversation = sdk
        .list_chat_message_window(
            &database_path,
            "user:self".to_owned(),
            "user:contact".to_owned(),
            message_cursor(&other_conversation),
            1,
            1,
        )
        .await
        .expect("list window around other conversation cursor");
    assert!(window_around_other_conversation.is_empty());

    let window_around_missing_message = sdk
        .list_chat_message_window(
            &database_path,
            "user:self".to_owned(),
            "user:contact".to_owned(),
            ChatMessageCursor {
                created_at_millis: 25,
                message_id: "message:missing".to_owned(),
            },
            1,
            1,
        )
        .await
        .expect("list window around missing message");
    assert!(window_around_missing_message.is_empty());

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_saves_reply_summary_and_loads_window_by_id() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("chat-reply-window");

    let first = sdk
        .save_local_chat_message(
            &database_path,
            "user:contact".to_owned(),
            "user:self".to_owned(),
            "original message".to_owned(),
            10,
            None,
        )
        .await
        .expect("save first");
    let reply = sdk
        .save_local_chat_message(
            &database_path,
            "user:self".to_owned(),
            "user:contact".to_owned(),
            "reply message".to_owned(),
            20,
            Some(first.message_id.clone()),
        )
        .await
        .expect("save reply");
    let third = sdk
        .save_local_chat_message(
            &database_path,
            "user:contact".to_owned(),
            "user:self".to_owned(),
            "after reply".to_owned(),
            30,
            None,
        )
        .await
        .expect("save third");

    let reply_summary = reply.reply.expect("reply summary");
    assert_eq!(reply_summary.message_id, first.message_id);
    assert_eq!(reply_summary.author_user_id, "user:contact");
    assert_eq!(reply_summary.preview_text, "original message");
    assert_eq!(reply_summary.file_name, None);

    let window = sdk
        .list_chat_message_window_by_id(
            &database_path,
            "user:self".to_owned(),
            "user:contact".to_owned(),
            reply.message_id.clone(),
            1,
            1,
        )
        .await
        .expect("list window by id");
    assert_eq!(
        message_ids(&window),
        vec![
            first.message_id.clone(),
            reply.message_id.clone(),
            third.message_id.clone()
        ]
    );

    let error = sdk
        .list_chat_message_window_by_id(
            &database_path,
            "user:self".to_owned(),
            "user:other".to_owned(),
            reply.message_id,
            1,
            1,
        )
        .await
        .expect_err("outside conversation should fail");
    assert!(error.to_string().contains("message not found"));

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_clamps_chat_message_window_limits() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("chat-window-clamp");

    for index in 0..205 {
        sdk.save_local_chat_message(
            &database_path,
            "user:self".to_owned(),
            "user:contact".to_owned(),
            format!("before {index}"),
            i64::from(index),
            None,
        )
        .await
        .expect("save before message");
    }

    let anchor = sdk
        .save_local_chat_message(
            &database_path,
            "user:self".to_owned(),
            "user:contact".to_owned(),
            "anchor".to_owned(),
            300,
            None,
        )
        .await
        .expect("save anchor");
    let after = sdk
        .save_local_chat_message(
            &database_path,
            "user:self".to_owned(),
            "user:contact".to_owned(),
            "after".to_owned(),
            400,
            None,
        )
        .await
        .expect("save after");

    let window = sdk
        .list_chat_message_window(
            &database_path,
            "user:self".to_owned(),
            "user:contact".to_owned(),
            message_cursor(&anchor),
            500,
            500,
        )
        .await
        .expect("list clamped window");

    assert_eq!(window.len(), 202);
    assert_eq!(window[0].created_at_millis, 5);
    assert_eq!(window[200].message_id, anchor.message_id);
    assert_eq!(window[201].message_id, after.message_id);

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_by_id_and_windows_ignore_deleted_pending_and_local_hidden_messages() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("chat-visible-by-id-window");

    let visible = sdk
        .save_local_chat_message(
            &database_path,
            "user:self".to_owned(),
            "user:contact".to_owned(),
            "visible".to_owned(),
            10,
            None,
        )
        .await
        .expect("save visible");
    let deleted = sdk
        .save_local_chat_message(
            &database_path,
            "user:self".to_owned(),
            "user:contact".to_owned(),
            "deleted".to_owned(),
            20,
            None,
        )
        .await
        .expect("save deleted");
    let pending = sdk
        .save_local_chat_message(
            &database_path,
            "user:self".to_owned(),
            "user:contact".to_owned(),
            "pending".to_owned(),
            30,
            None,
        )
        .await
        .expect("save pending");
    let hidden = sdk
        .save_local_chat_message(
            &database_path,
            "user:self".to_owned(),
            "user:contact".to_owned(),
            "hidden".to_owned(),
            40,
            None,
        )
        .await
        .expect("save hidden");

    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    storage
        .save_message_delete_event(StoredMessageDeleteEvent {
            event_message_id: MessageId("event:delete".to_owned()),
            target_message_id: MessageId(deleted.message_id.clone()),
            deleter_user_id: UserId("user:self".to_owned()),
            deleted_at: Timestamp(50),
            sender: UserId("user:self".to_owned()),
            recipient: UserId("user:contact".to_owned()),
        })
        .await
        .expect("delete message");
    storage
        .mark_message_pending_delete(&MessageId(pending.message_id.clone()))
        .await
        .expect("mark pending");
    storage
        .hide_message_locally(&MessageId(hidden.message_id.clone()), Timestamp(60), "test")
        .await
        .expect("hide message");

    let by_ids = sdk
        .list_chat_messages_by_ids(
            &database_path,
            "user:self".to_owned(),
            "user:contact".to_owned(),
            vec![
                visible.message_id.clone(),
                deleted.message_id.clone(),
                pending.message_id.clone(),
                hidden.message_id.clone(),
            ],
        )
        .await
        .expect("list by ids");
    assert_eq!(message_ids(&by_ids), vec![visible.message_id.clone()]);

    let hidden_window = sdk
        .list_chat_message_window(
            &database_path,
            "user:self".to_owned(),
            "user:contact".to_owned(),
            message_cursor(&hidden),
            1,
            1,
        )
        .await
        .expect("list hidden window");
    assert!(hidden_window.is_empty());

    for message in [&deleted, &pending, &hidden] {
        let error = sdk
            .list_chat_message_window_by_id(
                &database_path,
                "user:self".to_owned(),
                "user:contact".to_owned(),
                message.message_id.clone(),
                1,
                1,
            )
            .await
            .expect_err("invisible anchor should fail");
        assert!(error.to_string().contains("message not found"));
    }

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_searches_messages_and_lists_auto_download_candidates() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("chat-search-auto-download");

    let contact_match = sdk
        .save_local_chat_message(
            &database_path,
            "user:self".to_owned(),
            "user:contact".to_owned(),
            "resilient relay".to_owned(),
            20,
            None,
        )
        .await
        .expect("save contact match");
    let other_match = sdk
        .save_local_chat_message(
            &database_path,
            "user:self".to_owned(),
            "user:other".to_owned(),
            "resilient overlay".to_owned(),
            25,
            None,
        )
        .await
        .expect("save other match");
    sdk.save_local_chat_message(
        &database_path,
        "user:self".to_owned(),
        "user:contact".to_owned(),
        "plain message".to_owned(),
        30,
        None,
    )
    .await
    .expect("save nonmatch");

    let conversation_matches = sdk
        .search_messages_in_conversation(
            &database_path,
            "user:self".to_owned(),
            "user:contact".to_owned(),
            "resilient".to_owned(),
            None,
            10,
        )
        .await
        .expect("search conversation");
    assert_eq!(conversation_matches.len(), 1);
    assert_eq!(conversation_matches[0].message_id, contact_match.message_id);
    assert_eq!(conversation_matches[0].contact_user_id, "user:contact");
    assert_eq!(conversation_matches[0].preview_text, "resilient relay");

    let across_matches = sdk
        .search_messages_across_conversations(
            &database_path,
            "user:self".to_owned(),
            "resilient".to_owned(),
            None,
            10,
        )
        .await
        .expect("search across conversations");
    assert_eq!(
        across_matches
            .iter()
            .map(|result| result.contact_user_id.as_str())
            .collect::<Vec<_>>(),
        vec!["user:other", "user:contact"]
    );

    let across_before_other = sdk
        .search_messages_across_conversations(
            &database_path,
            "user:self".to_owned(),
            "resilient".to_owned(),
            Some(ChatMessageSearchCursor {
                created_at_millis: other_match.created_at_millis,
                contact_user_id: "user:other".to_owned(),
                message_id: other_match.message_id,
            }),
            10,
        )
        .await
        .expect("search across conversations before cursor");
    assert_eq!(across_before_other.len(), 1);
    assert_eq!(across_before_other[0].contact_user_id, "user:contact");

    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    storage
        .save_message(hognet_storage::StoredMessage {
            message_id: MessageId("message:file-ready".to_owned()),
            sender: UserId("user:contact".to_owned()),
            recipient: UserId("user:self".to_owned()),
            ciphertext: b"file ready".to_vec(),
            created_at: Timestamp(40),
            delivery_status: MessageDeliveryStatus::Sent,
            reply: None,
            forwarded: None,
            is_deleted: false,
            pending_delete: false,
            deleted_at: None,
            delete_event_message_id: None,
        })
        .await
        .expect("save file message");
    storage
        .save_file_transfer(StoredFileTransfer {
            transfer_id: FileTransferId("transfer:auto-download".to_owned()),
            message_id: MessageId("message:file-ready".to_owned()),
            sender: UserId("user:contact".to_owned()),
            recipient: UserId("user:self".to_owned()),
            direction: FileTransferDirection::Incoming,
            status: FileTransferStatus::Ready,
            presentation: "file".to_owned(),
            caption: None,
            total_size: 64,
            created_at: Timestamp(40),
            ready_at: Some(Timestamp(41)),
            expires_at: None,
            relay_targets_json: None,
        })
        .await
        .expect("save ready transfer");
    storage
        .save_file_item(StoredFileItem {
            file_id: FileId("file:auto-download".to_owned()),
            transfer_id: FileTransferId("transfer:auto-download".to_owned()),
            file_name: "relay-plan.txt".to_owned(),
            mime_type: "text/plain".to_owned(),
            presentation: "file".to_owned(),
            size: 64,
            file_hash: vec![1; 32],
            local_path: None,
            status: FileItemStatus::Ready,
            file_key: None,
        })
        .await
        .expect("save ready file item");

    let candidates = sdk
        .list_auto_download_file_transfers(
            &database_path,
            "user:self".to_owned(),
            128,
            128,
            128,
            10,
        )
        .await
        .expect("list auto-download candidates");
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].transfer_id, "transfer:auto-download");
    assert_eq!(candidates[0].files[0].file_name, "relay-plan.txt");

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn listing_message_returns_forward_summary() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("chat-forward-summary");
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    let forwarded = StoredMessageForward {
        source_message_id: MessageId("message:source".to_owned()),
        source_author_user_id: UserId("user:alice".to_owned()),
        source_author_name: "Alice".to_owned(),
        original_sent_at: Timestamp(1_000),
    };

    storage
        .save_message(hognet_storage::StoredMessage {
            message_id: MessageId("message:forwarded".to_owned()),
            sender: UserId("user:contact".to_owned()),
            recipient: UserId("user:self".to_owned()),
            ciphertext: b"hello".to_vec(),
            created_at: Timestamp(2_000),
            delivery_status: MessageDeliveryStatus::Sent,
            reply: None,
            forwarded: Some(forwarded),
            is_deleted: false,
            pending_delete: false,
            deleted_at: None,
            delete_event_message_id: None,
        })
        .await
        .expect("save forwarded message");

    let messages = sdk
        .list_chat_message_page(
            &database_path,
            "user:self".to_owned(),
            "user:contact".to_owned(),
            None,
            None,
            10,
        )
        .await
        .expect("list messages");

    assert_eq!(
        messages[0].forwarded.as_ref().unwrap().source_author_name,
        "Alice"
    );
    assert_eq!(
        messages[0].forwarded.as_ref().unwrap().source_message_id,
        "message:source"
    );

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn edit_rejects_non_author_targets() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("edit-non-author");

    let remote = sdk
        .save_local_chat_message(
            &database_path,
            "user:contact".to_owned(),
            "user:self".to_owned(),
            "remote".to_owned(),
            10,
            None,
        )
        .await
        .expect("save remote message");

    let error = sdk
        .edit_chat_message_text_for_identity(
            &database_path,
            &local_identity("user:self"),
            "user:contact".to_owned(),
            remote.message_id,
            "edit".to_owned(),
            20,
        )
        .await
        .expect_err("remote message should not be editable");

    assert_eq!(error.to_string(), "message is not editable");

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn edit_rejects_wrong_kind_targets() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("edit-wrong-kind");
    let text = sdk
        .save_local_chat_message(
            &database_path,
            "user:self".to_owned(),
            "user:contact".to_owned(),
            "text".to_owned(),
            10,
            None,
        )
        .await
        .expect("save text message");

    let error = sdk
        .edit_file_offer_caption_for_identity(
            &database_path,
            &local_identity("user:self"),
            "user:contact".to_owned(),
            text.message_id,
            Some("caption".to_owned()),
            20,
        )
        .await
        .expect_err("text message should not accept caption edit");

    assert_eq!(error.to_string(), "invalid message edit");

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn delete_for_everyone_rejects_remote_author_message() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("delete-remote-author");
    let remote = sdk
        .save_local_chat_message(
            &database_path,
            "user:contact".to_owned(),
            "user:self".to_owned(),
            "remote".to_owned(),
            10,
            None,
        )
        .await
        .expect("save remote message");

    let error = sdk
        .delete_chat_message_for_everyone_for_identity(
            &database_path,
            &local_identity("user:self"),
            "user:contact".to_owned(),
            remote.message_id,
            20,
        )
        .await
        .expect_err("remote message should not be deletable for everyone");

    assert_eq!(error.to_string(), "message is not deletable");

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn delete_for_me_hides_own_and_remote_messages_locally_without_send() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("delete-for-me");
    let own = sdk
        .save_local_chat_message(
            &database_path,
            "user:self".to_owned(),
            "user:contact".to_owned(),
            "own".to_owned(),
            10,
            None,
        )
        .await
        .expect("save own message");
    let remote = sdk
        .save_local_chat_message(
            &database_path,
            "user:contact".to_owned(),
            "user:self".to_owned(),
            "remote".to_owned(),
            20,
            None,
        )
        .await
        .expect("save remote message");

    sdk.hide_chat_message_for_identity(
        &database_path,
        "user:self".to_owned(),
        "user:contact".to_owned(),
        own.message_id,
        30,
    )
    .await
    .expect("hide own");
    sdk.hide_chat_message_for_identity(
        &database_path,
        "user:self".to_owned(),
        "user:contact".to_owned(),
        remote.message_id,
        31,
    )
    .await
    .expect("hide remote");

    let messages = sdk
        .list_chat_messages(
            &database_path,
            "user:self".to_owned(),
            "user:contact".to_owned(),
        )
        .await
        .expect("list messages");

    assert!(messages.is_empty());

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn out_of_order_edit_delete_events_obey_terminal_delete_rules() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("edit-delete-order");
    let message = sdk
        .save_local_chat_message(
            &database_path,
            "user:self".to_owned(),
            "user:contact".to_owned(),
            "original".to_owned(),
            10,
            None,
        )
        .await
        .expect("save message");
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");

    storage
        .save_message_delete_event(StoredMessageDeleteEvent {
            event_message_id: MessageId("event:delete".to_owned()),
            target_message_id: MessageId(message.message_id.clone()),
            deleter_user_id: UserId("user:self".to_owned()),
            deleted_at: Timestamp(30),
            sender: UserId("user:self".to_owned()),
            recipient: UserId("user:contact".to_owned()),
        })
        .await
        .expect("save delete");

    let edit_error = sdk
        .edit_chat_message_text_for_identity(
            &database_path,
            &local_identity("user:self"),
            "user:contact".to_owned(),
            message.message_id.clone(),
            "late edit".to_owned(),
            40,
        )
        .await
        .expect_err("deleted message should stay terminal");

    assert_eq!(edit_error.to_string(), "message is not editable");
    assert!(
        sdk.list_chat_messages(
            &database_path,
            "user:self".to_owned(),
            "user:contact".to_owned(),
        )
        .await
        .expect("list messages")
        .is_empty()
    );

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn last_editable_sent_message_returns_latest_text_or_caption() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("last-editable");
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");

    storage
        .save_message(StoredMessage {
            message_id: MessageId("message:text".to_owned()),
            sender: UserId("user:self".to_owned()),
            recipient: UserId("user:contact".to_owned()),
            ciphertext: b"original".to_vec(),
            created_at: Timestamp(10),
            delivery_status: MessageDeliveryStatus::Sent,
            reply: None,
            forwarded: None,
            is_deleted: false,
            pending_delete: false,
            deleted_at: None,
            delete_event_message_id: None,
        })
        .await
        .expect("save text");
    storage
        .save_message(StoredMessage {
            message_id: MessageId("message:file".to_owned()),
            sender: UserId("user:self".to_owned()),
            recipient: UserId("user:contact".to_owned()),
            ciphertext: Vec::new(),
            created_at: Timestamp(20),
            delivery_status: MessageDeliveryStatus::Sent,
            reply: None,
            forwarded: None,
            is_deleted: false,
            pending_delete: false,
            deleted_at: None,
            delete_event_message_id: None,
        })
        .await
        .expect("save file message");
    storage
        .save_file_transfer(StoredFileTransfer {
            transfer_id: FileTransferId("transfer:last-editable".to_owned()),
            message_id: MessageId("message:file".to_owned()),
            sender: UserId("user:self".to_owned()),
            recipient: UserId("user:contact".to_owned()),
            direction: FileTransferDirection::Outgoing,
            status: FileTransferStatus::Offered,
            presentation: "file".to_owned(),
            caption: Some("caption".to_owned()),
            total_size: 1,
            created_at: Timestamp(20),
            ready_at: None,
            expires_at: None,
            relay_targets_json: None,
        })
        .await
        .expect("save transfer");
    storage
        .save_message(StoredMessage {
            message_id: MessageId("message:captionless-file".to_owned()),
            sender: UserId("user:self".to_owned()),
            recipient: UserId("user:contact".to_owned()),
            ciphertext: Vec::new(),
            created_at: Timestamp(30),
            delivery_status: MessageDeliveryStatus::Sent,
            reply: None,
            forwarded: None,
            is_deleted: false,
            pending_delete: false,
            deleted_at: None,
            delete_event_message_id: None,
        })
        .await
        .expect("save captionless file message");
    storage
        .save_file_transfer(StoredFileTransfer {
            transfer_id: FileTransferId("transfer:captionless-last-editable".to_owned()),
            message_id: MessageId("message:captionless-file".to_owned()),
            sender: UserId("user:self".to_owned()),
            recipient: UserId("user:contact".to_owned()),
            direction: FileTransferDirection::Outgoing,
            status: FileTransferStatus::Offered,
            presentation: "file".to_owned(),
            caption: None,
            total_size: 1,
            created_at: Timestamp(30),
            ready_at: None,
            expires_at: None,
            relay_targets_json: None,
        })
        .await
        .expect("save captionless transfer");
    storage
        .save_message(StoredMessage {
            message_id: MessageId("message:failed-file".to_owned()),
            sender: UserId("user:self".to_owned()),
            recipient: UserId("user:contact".to_owned()),
            ciphertext: Vec::new(),
            created_at: Timestamp(40),
            delivery_status: MessageDeliveryStatus::Sent,
            reply: None,
            forwarded: None,
            is_deleted: false,
            pending_delete: false,
            deleted_at: None,
            delete_event_message_id: None,
        })
        .await
        .expect("save failed file message");
    storage
        .save_file_transfer(StoredFileTransfer {
            transfer_id: FileTransferId("transfer:failed-last-editable".to_owned()),
            message_id: MessageId("message:failed-file".to_owned()),
            sender: UserId("user:self".to_owned()),
            recipient: UserId("user:contact".to_owned()),
            direction: FileTransferDirection::Outgoing,
            status: FileTransferStatus::Failed,
            presentation: "file".to_owned(),
            caption: Some("failed caption".to_owned()),
            total_size: 1,
            created_at: Timestamp(40),
            ready_at: None,
            expires_at: None,
            relay_targets_json: None,
        })
        .await
        .expect("save failed transfer");

    let latest = sdk
        .find_last_editable_sent_message_for_identity(
            &database_path,
            "user:self".to_owned(),
            "user:contact".to_owned(),
        )
        .await
        .expect("find latest")
        .expect("latest editable");

    assert_eq!(latest.message_id, "message:captionless-file");
    assert_eq!(
        latest
            .file_transfer
            .as_ref()
            .and_then(|transfer| transfer.caption.as_deref()),
        None
    );

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn last_editable_sent_message_skips_contact_code_text() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("last-editable-skips-contact-code");
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");

    storage
        .save_message(StoredMessage {
            message_id: MessageId("message:text".to_owned()),
            sender: UserId("user:self".to_owned()),
            recipient: UserId("user:contact".to_owned()),
            ciphertext: b"editable text".to_vec(),
            created_at: Timestamp(10),
            delivery_status: MessageDeliveryStatus::Sent,
            reply: None,
            forwarded: None,
            is_deleted: false,
            pending_delete: false,
            deleted_at: None,
            delete_event_message_id: None,
        })
        .await
        .expect("save text");
    storage
        .save_message(StoredMessage {
            message_id: MessageId("message:contact-code".to_owned()),
            sender: UserId("user:self".to_owned()),
            recipient: UserId("user:contact".to_owned()),
            ciphertext: b"hognet-contact-v1:latest-contact-code".to_vec(),
            created_at: Timestamp(20),
            delivery_status: MessageDeliveryStatus::Sent,
            reply: None,
            forwarded: None,
            is_deleted: false,
            pending_delete: false,
            deleted_at: None,
            delete_event_message_id: None,
        })
        .await
        .expect("save contact code");

    let latest = sdk
        .find_last_editable_sent_message_for_identity(
            &database_path,
            "user:self".to_owned(),
            "user:contact".to_owned(),
        )
        .await
        .expect("find latest")
        .expect("latest editable");

    assert_eq!(latest.message_id, "message:text");
    assert_eq!(latest.text, "editable text");

    let _ = std::fs::remove_file(database_path);
}

fn temp_database_path(label: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_nanos();

    std::env::temp_dir()
        .join(format!("hognet-sdk-{label}-{nanos}.sqlite3"))
        .to_string_lossy()
        .into_owned()
}

fn local_identity(user_id: &str) -> LocalIdentity {
    let mut identity = LocalIdentity::generate("self".to_owned(), Timestamp(1));
    identity.user_id = UserId(user_id.to_owned());
    identity
}

fn message_cursor(message: &ChatMessageSummary) -> ChatMessageCursor {
    ChatMessageCursor {
        created_at_millis: message.created_at_millis,
        message_id: message.message_id.clone(),
    }
}

fn message_ids(messages: &[ChatMessageSummary]) -> Vec<String> {
    messages
        .iter()
        .map(|message| message.message_id.clone())
        .collect()
}
