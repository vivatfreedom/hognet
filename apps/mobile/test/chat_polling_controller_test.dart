import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/chat/chat_polling_controller.dart';
import 'package:hognet_mobile/src/hognet_api.dart';

void main() {
  const contact = ContactSummary(
    userId: 'user:alice',
    displayName: 'Alice',
    publicKey: [1, 2, 3],
    encryptionPublicKey: [4, 5, 6],
  );

  ChatPollingController createController({
    List<ChatMessageSummary> page = const [],
    List<ChatMessageSummary>? refreshed,
    void Function()? onLoadPage,
    void Function(List<String> messageIds)? onLoadByIds,
    bool Function()? canMarkConversationRead,
    ConversationReadMarker? markConversationRead,
    bool Function()? isPushActive,
  }) {
    return ChatPollingController(
      localUserId: 'user:local',
      contact: contact,
      loadMessages:
          (contact, {before, after, required limit, required syncMailbox}) {
            onLoadPage?.call();
            return Future.value(page);
          },
      loadMessagesByIds: (_, messageIds) {
        onLoadByIds?.call(messageIds);
        return Future.value(refreshed ?? page);
      },
      canMarkConversationRead:
          canMarkConversationRead ?? _allowConversationRead,
      markConversationRead:
          markConversationRead ?? _ignoreConversationRead,
      sendMessage: (_, _, {replyToMessageId}) => throw UnimplementedError(),
      retryMessage: (_, _) => throw UnimplementedError(),
      isPushActive: isPushActive,
    );
  }

  const original = ChatMessageSummary(
    messageId: 'message:1',
    senderUserId: 'user:alice',
    recipientUserId: 'user:local',
    text: 'original',
    createdAtMillis: 10,
    isOutgoing: false,
  );

  const other = ChatMessageSummary(
    messageId: 'message:2',
    senderUserId: 'user:local',
    recipientUserId: 'user:alice',
    text: 'other',
    createdAtMillis: 20,
    isOutgoing: true,
  );

  test('apply_message_update_replaces_loaded_message', () async {
    final controller = createController(page: const [original]);
    addTearDown(controller.dispose);
    var notifyCount = 0;
    final subscription = controller.changes.listen((_) => notifyCount += 1);
    addTearDown(subscription.cancel);

    await controller.loadInitial();
    notifyCount = 0;

    controller.applyMessageUpdate(
      const ChatMessageSummary(
        messageId: 'message:1',
        senderUserId: 'user:alice',
        recipientUserId: 'user:local',
        text: 'edited',
        createdAtMillis: 10,
        isOutgoing: false,
        editedAtMillis: 20,
        isEdited: true,
      ),
    );
    await Future<void>.delayed(Duration.zero);

    expect(controller.messages, hasLength(1));
    expect(controller.messages.single.text, 'edited');
    expect(controller.messages.single.editedAtMillis, 20);
    expect(controller.messages.single.isEdited, isTrue);
    expect(notifyCount, 1);
  });

  test('remove_visible_message_hides_loaded_message_without_full_reload', () async {
    var pageLoadCount = 0;
    final controller = createController(
      page: const [original],
      onLoadPage: () => pageLoadCount += 1,
    );
    addTearDown(controller.dispose);

    await controller.loadInitial();
    controller.removeVisibleMessage('message:1');

    expect(controller.messages, isEmpty);
    expect(pageLoadCount, 1);
  });

  test('snap_remove_visible_message_moves_summary_to_deleting_snapshots', () async {
    final controller = createController(page: const [original]);
    addTearDown(controller.dispose);

    await controller.loadInitial();
    controller.snapRemoveVisibleMessage('message:1');

    expect(controller.messages, isEmpty);
    expect(controller.deletingMessages, const [original]);
    expect(
      () => controller.deletingMessages.add(original),
      throwsUnsupportedError,
    );
  });

  test('snap_remove_visible_message_missing_id_is_no_op', () async {
    var pageLoadCount = 0;
    var byIdsLoadCount = 0;
    final controller = createController(
      page: const [original],
      onLoadPage: () => pageLoadCount += 1,
      onLoadByIds: (_) => byIdsLoadCount += 1,
    );
    addTearDown(controller.dispose);

    await controller.loadInitial();
    controller.snapRemoveVisibleMessage('message:missing');

    expect(controller.messages, const [original]);
    expect(controller.deletingMessages, isEmpty);
    expect(pageLoadCount, 1);
    expect(byIdsLoadCount, 0);
  });

  test(
    'mark_message_pending_delete_moves_loaded_message_to_pending_snapshot',
    () async {
      final controller = createController(page: const [original]);
      addTearDown(controller.dispose);

      await controller.loadInitial();
      controller.markMessagePendingDelete('message:1');

      expect(controller.messages, isEmpty);
      expect(controller.deletingMessages, hasLength(1));
      expect(controller.deletingMessages.single.messageId, 'message:1');
      expect(controller.deletingMessages.single.isPendingDelete, isTrue);
    },
  );

  test('complete_snap_removal_removes_only_deleting_snapshot', () async {
    final controller = createController(page: const [original, other]);
    addTearDown(controller.dispose);

    await controller.loadInitial();
    controller.snapRemoveVisibleMessage('message:1');
    controller.completeSnapRemoval('message:1');

    expect(controller.deletingMessages, isEmpty);
    expect(controller.messages, const [other]);
  });

  test('loaded_id_refresh_animates_missing_visible_message', () async {
    final controller = createController(
      page: const [original],
      refreshed: const [],
    );
    addTearDown(controller.dispose);

    await controller.loadInitial();
    await controller.refreshLoadedMessages();

    expect(controller.messages, isEmpty);
    expect(controller.deletingMessages, const [original]);
  });

  test('locally_removed_id_is_not_animated_again_by_refresh', () async {
    var byIdsLoadCount = 0;
    final controller = createController(
      page: const [original, other],
      refreshed: const [other],
      onLoadByIds: (_) => byIdsLoadCount += 1,
    );
    addTearDown(controller.dispose);

    await controller.loadInitial();
    controller.snapRemoveVisibleMessage('message:1');
    controller.completeSnapRemoval('message:1');
    await controller.refreshLoadedMessages();

    expect(controller.messages, const [other]);
    expect(controller.deletingMessages, isEmpty);
    expect(byIdsLoadCount, 1);
  });

  test(
    'edit_update_and_snap_delete_refresh_use_loaded_id_refresh_not_full_load',
    () async {
      var pageLoadCount = 0;
      var byIdsLoadCount = 0;
      var requestedIds = const <String>[];
      final controller = createController(
        page: const [original, other],
        refreshed: const [
          ChatMessageSummary(
            messageId: 'message:1',
            senderUserId: 'user:alice',
            recipientUserId: 'user:local',
            text: 'edited',
            createdAtMillis: 10,
            isOutgoing: false,
            editedAtMillis: 30,
            isEdited: true,
          ),
        ],
        onLoadPage: () => pageLoadCount += 1,
        onLoadByIds: (messageIds) {
          byIdsLoadCount += 1;
          requestedIds = List<String>.of(messageIds);
        },
      );
      addTearDown(controller.dispose);

      await controller.loadInitial();
      controller.applyMessageUpdate(
        const ChatMessageSummary(
          messageId: 'message:2',
          senderUserId: 'user:local',
          recipientUserId: 'user:alice',
          text: 'direct edit update',
          createdAtMillis: 20,
          isOutgoing: true,
          editedAtMillis: 40,
          isEdited: true,
        ),
      );
      controller.snapRemoveVisibleMessage('message:2');
      await controller.refreshLoadedMessages();

      expect(pageLoadCount, 1);
      expect(byIdsLoadCount, 1);
      expect(requestedIds, const ['message:1']);
      expect(controller.messages.single.text, 'edited');
      expect(controller.deletingMessages.single.messageId, 'message:2');
    },
  );

  test('copy_paths_preserve_pending_delete_lifecycle_fields', () async {
    const pendingDelete = ChatMessageSummary(
      messageId: 'message:saved',
      senderUserId: 'user:local',
      recipientUserId: 'user:alice',
      text: 'pending delete',
      createdAtMillis: 50,
      isOutgoing: true,
      editedAtMillis: 60,
      isEdited: true,
      isPendingDelete: true,
    );
    final controller = createController(page: const [pendingDelete]);
    addTearDown(controller.dispose);

    await controller.loadInitial();

    expect(controller.messages.single.editedAtMillis, 60);
    expect(controller.messages.single.isEdited, isTrue);
    expect(controller.messages.single.isPendingDelete, isTrue);
  });

  test('copy_paths_preserve_lifecycle_fields_for_local_ids', () async {
    const saved = ChatMessageSummary(
      messageId: 'message:saved',
      senderUserId: 'user:local',
      recipientUserId: 'user:alice',
      text: 'saved',
      createdAtMillis: 50,
      isOutgoing: true,
      editedAtMillis: 60,
      isEdited: true,
      isPendingDelete: true,
    );
    final saveGate = Future<ChatMessageSummary>.value(saved);
    var page = const <ChatMessageSummary>[];
    final controller = ChatPollingController(
      localUserId: 'user:local',
      contact: contact,
      loadMessages:
          (contact, {before, after, required limit, required syncMailbox}) {
            return Future.value(page);
          },
      loadMessagesByIds: (_, messageIds) {
        final requestedIds = messageIds.toSet();
        return Future.value(
          page
              .where((message) => requestedIds.contains(message.messageId))
              .toList(growable: false),
        );
      },
      sendMessage: (_, _, {replyToMessageId}) => saveGate,
      retryMessage: (_, _) => throw UnimplementedError(),
    );
    addTearDown(controller.dispose);

    await controller.loadInitial();
    await controller.send('saved');
    final localId = controller.messages.single.messageId;

    page = const [saved];
    await controller.refreshLoadedMessages();

    expect(controller.messages.single.messageId, localId);
    expect(controller.messages.single.editedAtMillis, 60);
    expect(controller.messages.single.isEdited, isTrue);
    expect(controller.messages.single.isPendingDelete, isTrue);
  });

  test(
    'apply_message_update_with_stored_id_updates_visible_local_message',
    () async {
      const saved = ChatMessageSummary(
        messageId: 'message:saved',
        senderUserId: 'user:local',
        recipientUserId: 'user:alice',
        text: 'saved',
        createdAtMillis: 50,
        isOutgoing: true,
      );
      final controller = ChatPollingController(
        localUserId: 'user:local',
        contact: contact,
        loadMessages:
            (contact, {before, after, required limit, required syncMailbox}) {
              return Future.value(const <ChatMessageSummary>[]);
            },
        loadMessagesByIds: (_, _) => Future.value(const []),
        sendMessage: (_, _, {replyToMessageId}) => Future.value(saved),
        retryMessage: (_, _) => throw UnimplementedError(),
      );
      addTearDown(controller.dispose);

      await controller.loadInitial();
      await controller.send('saved');
      final localId = controller.messages.single.messageId;

      controller.applyMessageUpdate(
        const ChatMessageSummary(
          messageId: 'message:saved',
          senderUserId: 'user:local',
          recipientUserId: 'user:alice',
          text: 'edited saved',
          createdAtMillis: 50,
          isOutgoing: true,
          editedAtMillis: 70,
          isEdited: true,
          isPendingDelete: true,
        ),
      );

      expect(controller.messages, hasLength(1));
      expect(controller.messages.single.messageId, localId);
      expect(controller.messages.single.text, 'edited saved');
      expect(controller.messages.single.editedAtMillis, 70);
      expect(controller.messages.single.isEdited, isTrue);
      expect(controller.messages.single.isPendingDelete, isTrue);
    },
  );

  test(
    'restore_message_with_stored_id_restores_visible_local_message_once',
    () async {
      const saved = ChatMessageSummary(
        messageId: 'message:saved',
        senderUserId: 'user:local',
        recipientUserId: 'user:alice',
        text: 'saved',
        createdAtMillis: 50,
        isOutgoing: true,
      );
      const restored = ChatMessageSummary(
        messageId: 'message:saved',
        senderUserId: 'user:local',
        recipientUserId: 'user:alice',
        text: 'restored saved',
        createdAtMillis: 50,
        isOutgoing: true,
        editedAtMillis: 80,
        isEdited: true,
      );
      final controller = ChatPollingController(
        localUserId: 'user:local',
        contact: contact,
        loadMessages:
            (contact, {before, after, required limit, required syncMailbox}) {
              return Future.value(const <ChatMessageSummary>[]);
            },
        loadMessagesByIds: (_, _) => Future.value(const []),
        sendMessage: (_, _, {replyToMessageId}) => Future.value(saved),
        retryMessage: (_, _) => throw UnimplementedError(),
      );
      addTearDown(controller.dispose);

      await controller.loadInitial();
      await controller.send('saved');
      final localId = controller.messages.single.messageId;
      controller.markMessagePendingDelete(localId);

      controller.restoreMessage(restored);

      expect(controller.deletingMessages, isEmpty);
      expect(controller.messages, hasLength(1));
      expect(controller.messages.single.messageId, localId);
      expect(controller.messages.single.text, 'restored saved');
      expect(controller.messages.single.editedAtMillis, 80);
      expect(controller.messages.single.isEdited, isTrue);
    },
  );

  test('restore_message_reinserts_after_failed_delete', () async {
    final controller = createController(page: const [original]);
    addTearDown(controller.dispose);

    await controller.loadInitial();
    controller.markMessagePendingDelete('message:1');
    controller.restoreMessage(original);

    expect(controller.messages, const [original]);
    expect(controller.deletingMessages, isEmpty);
  });

  test('load_initial_does_not_mark_incoming_messages_read_when_gate_is_closed',
      () async {
    var readReceiptCount = 0;
    final controller = createController(
      page: const [original],
      canMarkConversationRead: () => false,
      markConversationRead: (_, _) async {
        readReceiptCount += 1;
      },
    );
    addTearDown(controller.dispose);

    await controller.loadInitial();

    expect(readReceiptCount, 0);
  });

  test('loaded_incoming_messages_are_marked_read_when_gate_reopens', () async {
    var canMarkRead = false;
    final markedReadAt = <int>[];
    final controller = createController(
      page: const [original],
      canMarkConversationRead: () => canMarkRead,
      markConversationRead: (_, readAtMillis) async {
        markedReadAt.add(readAtMillis);
      },
    );
    addTearDown(controller.dispose);

    await controller.loadInitial();
    canMarkRead = true;
    await controller.markLoadedIncomingMessagesRead();

    expect(markedReadAt, const [10]);
  });

  test('start skips periodic polling when push is active and resumes on fallback',
      () async {
    var pushActive = true;
    var loadCount = 0;
    final controller = createController(
      page: const [original],
      onLoadPage: () => loadCount += 1,
      isPushActive: () => pushActive,
    );
    addTearDown(controller.dispose);

    await controller.start();
    expect(loadCount, 1);

    await Future<void>.delayed(
      ChatPollingController.pollInterval + const Duration(milliseconds: 200),
    );
    expect(loadCount, 1);

    pushActive = false;
    await Future<void>.delayed(
      ChatPollingController.pollInterval + const Duration(milliseconds: 200),
    );
    expect(loadCount, greaterThanOrEqualTo(2));
  });
}

bool _allowConversationRead() => true;

Future<void> _ignoreConversationRead(
  ContactSummary contact,
  int readAtMillis,
) async {}
