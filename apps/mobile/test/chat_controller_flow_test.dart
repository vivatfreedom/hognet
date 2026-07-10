import 'dart:async';

// ignore: depend_on_referenced_packages
import 'package:fake_async/fake_async.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/chat/chat_polling_controller.dart';
import 'package:hognet_mobile/src/hognet_api.dart';
import 'package:hognet_mobile/src/notifications/hognet_notification_service.dart';
import 'package:hognet_mobile/src/notifications/message_notification_dedupe_store.dart';
// ignore: depend_on_referenced_packages

import 'support/hognet_test_harness.dart';

void main() {
  test('notification id is grouped on Android and unique on Linux', () {
    const first = HognetMessageNotification(
      contactUserId: 'user:alice',
      messageId: 'message:1',
      title: 'Alice',
      body: 'first',
    );
    const second = HognetMessageNotification(
      contactUserId: 'user:alice',
      messageId: 'message:2',
      title: 'Alice',
      body: 'second',
    );

    expect(
      notificationIdForMessage(first, TargetPlatform.android),
      notificationIdForMessage(second, TargetPlatform.android),
    );
    expect(
      notificationIdForMessage(first, TargetPlatform.linux),
      isNot(notificationIdForMessage(second, TargetPlatform.linux)),
    );
  });

  test(
    'memory notification dedupe allows each message id once per contact',
    () async {
      final store = MemoryMessageNotificationDedupeStore();

      expect(
        await store.shouldNotify(contactUserId: 'user:alice', messageId: 'm1'),
        isTrue,
      );

      await store.markNotified(contactUserId: 'user:alice', messageId: 'm1');

      expect(
        await store.shouldNotify(contactUserId: 'user:alice', messageId: 'm1'),
        isFalse,
      );
      expect(
        await store.shouldNotify(contactUserId: 'user:alice', messageId: 'm2'),
        isTrue,
      );
      expect(
        await store.shouldNotify(contactUserId: 'user:bob', messageId: 'm1'),
        isTrue,
      );
    },
  );

  test('notification candidate skips outgoing and empty previews', () {
    const outgoing = ContactSummary(
      userId: 'user:alice',
      displayName: 'Alice',
      publicKey: [],
      encryptionPublicKey: [],
      unreadCount: 1,
      lastMessageId: 'm1',
      lastMessageText: 'sent by me',
      lastMessageIsOutgoing: true,
    );
    const empty = ContactSummary(
      userId: 'user:bob',
      displayName: 'Bob',
      publicKey: [],
      encryptionPublicKey: [],
      unreadCount: 1,
      lastMessageId: 'm2',
      lastMessageText: '',
    );

    expect(messageNotificationCandidate(outgoing), isNull);
    expect(messageNotificationCandidate(empty), isNull);
  });

  test('FileItemSummary exposes voice metadata fields', () {
    const item = FileItemSummary(
      fileId: 'file:voice',
      fileName: 'voice-message.m4a',
      mimeType: 'audio/mp4',
      presentation: 'voice',
      size: 4096,
      localPath: '/tmp/voice-message.m4a',
      status: 'stored_local',
      voiceDurationMillis: 4200,
      voiceWaveform: [0, 128, 255],
    );

    expect(item.voiceDurationMillis, 4200);
    expect(item.voiceWaveform, [0, 128, 255]);
  });

  test('fake API pages and windows conversation messages', () async {
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedMessages(const [
        ChatMessageSummary(
          messageId: 'message:ignored',
          senderUserId: 'user:local',
          recipientUserId: 'user:carol',
          text: 'outside',
          createdAtMillis: 50,
          isOutgoing: true,
        ),
        ChatMessageSummary(
          messageId: 'message:4',
          senderUserId: 'user:alice',
          recipientUserId: 'user:local',
          text: 'fourth',
          createdAtMillis: 400,
          isOutgoing: false,
        ),
        ChatMessageSummary(
          messageId: 'message:1',
          senderUserId: 'user:local',
          recipientUserId: 'user:alice',
          text: 'first',
          createdAtMillis: 100,
          isOutgoing: true,
        ),
        ChatMessageSummary(
          messageId: 'message:3',
          senderUserId: 'user:local',
          recipientUserId: 'user:alice',
          text: 'third',
          createdAtMillis: 300,
          isOutgoing: true,
        ),
        ChatMessageSummary(
          messageId: 'message:2',
          senderUserId: 'user:alice',
          recipientUserId: 'user:local',
          text: 'second',
          createdAtMillis: 200,
          isOutgoing: false,
        ),
      ]);

    final latest = await api.listChatMessagePage(
      localUserId: 'user:local',
      contactUserId: 'user:alice',
      limit: 2,
    );
    expect(latest.map((message) => message.messageId), [
      'message:3',
      'message:4',
    ]);

    final zeroLimitLatest = await api.listChatMessagePage(
      localUserId: 'user:local',
      contactUserId: 'user:alice',
      limit: 0,
    );
    expect(zeroLimitLatest.map((message) => message.messageId), ['message:4']);

    final before = await api.listChatMessagePage(
      localUserId: 'user:local',
      contactUserId: 'user:alice',
      before: const ChatMessageCursor(
        createdAtMillis: 300,
        messageId: 'message:3',
      ),
      limit: 1,
    );
    expect(before.map((message) => message.messageId), ['message:2']);

    final after = await api.listChatMessagePage(
      localUserId: 'user:local',
      contactUserId: 'user:alice',
      after: const ChatMessageCursor(
        createdAtMillis: 200,
        messageId: 'message:2',
      ),
      limit: 2,
    );
    expect(after.map((message) => message.messageId), [
      'message:3',
      'message:4',
    ]);

    await expectLater(
      api.listChatMessagePage(
        localUserId: 'user:local',
        contactUserId: 'user:alice',
        before: const ChatMessageCursor(
          createdAtMillis: 300,
          messageId: 'message:3',
        ),
        after: const ChatMessageCursor(
          createdAtMillis: 200,
          messageId: 'message:2',
        ),
      ),
      throwsA(
        isA<ArgumentError>().having(
          (error) => error.message,
          'message',
          'before and after cannot both be set',
        ),
      ),
    );

    final zeroLimitWindow = await api.listChatMessageWindow(
      localUserId: 'user:local',
      contactUserId: 'user:alice',
      around: const ChatMessageCursor(
        createdAtMillis: 300,
        messageId: 'message:3',
      ),
      beforeLimit: 0,
      afterLimit: 0,
    );
    expect(zeroLimitWindow.map((message) => message.messageId), [
      'message:2',
      'message:3',
      'message:4',
    ]);

    final window = await api.listChatMessageWindow(
      localUserId: 'user:local',
      contactUserId: 'user:alice',
      around: const ChatMessageCursor(
        createdAtMillis: 300,
        messageId: 'message:3',
      ),
      beforeLimit: 1,
      afterLimit: 1,
    );
    expect(window.map((message) => message.messageId), [
      'message:2',
      'message:3',
      'message:4',
    ]);
    expect(api.listChatMessagePageCount, 4);
    expect(api.listChatMessageWindowCount, 2);
  });

  test('chat controller loads newest page before older messages', () async {
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedMessages(
        List.generate(100, (index) {
          final number = index + 1;
          return ChatMessageSummary(
            messageId: 'message:${number.toString().padLeft(3, '0')}',
            senderUserId: number.isEven ? 'user:local' : 'user:alice',
            recipientUserId: number.isEven ? 'user:alice' : 'user:local',
            text: 'message $number',
            createdAtMillis: number,
            isOutgoing: number.isEven,
          );
        }),
      );
    const contact = ContactSummary(
      userId: 'user:alice',
      displayName: 'Alice',
      publicKey: [1, 2, 3],
      encryptionPublicKey: [4, 5, 6],
    );
    final controller = ChatPollingController(
      localUserId: 'user:local',
      contact: contact,
      loadMessages:
          (contact, {before, after, required limit, required syncMailbox}) {
            return api.listChatMessagePage(
              localUserId: 'user:local',
              contactUserId: contact.userId,
              before: before,
              after: after,
              limit: limit,
              syncMailbox: syncMailbox,
            );
          },
      loadMessagesByIds: (contact, messageIds) {
        return api.listChatMessagesByIds(
          localUserId: 'user:local',
          contactUserId: contact.userId,
          messageIds: messageIds,
        );
      },
      sendMessage: (_, _, {replyToMessageId}) => throw UnimplementedError(),
      retryMessage: (_, _) => throw UnimplementedError(),
    );
    addTearDown(controller.dispose);

    await controller.loadInitial();

    expect(api.listChatMessagePageCount, 1);
    expect(api.listChatMessagesCount, 0);
    expect(
      controller.messages,
      hasLength(ChatPollingController.defaultPageSize),
    );
    expect(controller.messages.first.messageId, 'message:021');
    expect(controller.messages.last.messageId, 'message:100');
    expect(controller.oldestCursor?.messageId, 'message:021');
    expect(controller.newestCursor?.messageId, 'message:100');
    expect(controller.hasMoreBefore, isTrue);

    await controller.loadOlder();

    expect(api.listChatMessagePageCount, 2);
    expect(api.listChatMessagesCount, 0);
    expect(controller.messages, hasLength(100));
    expect(controller.messages.first.messageId, 'message:001');
    expect(controller.messages.last.messageId, 'message:100');
    expect(controller.hasMoreBefore, isFalse);
  });

  test(
    'chat controller polls newer page and deduplicates saved local send',
    () async {
      final api = FakeHognetApi(hasIdentityVault: true)
        ..seedMessages(const [
          ChatMessageSummary(
            messageId: 'message:1',
            senderUserId: 'user:alice',
            recipientUserId: 'user:local',
            text: 'hello',
            createdAtMillis: 1,
            isOutgoing: false,
          ),
        ]);
      const contact = ContactSummary(
        userId: 'user:alice',
        displayName: 'Alice',
        publicKey: [1, 2, 3],
        encryptionPublicKey: [4, 5, 6],
      );
      final controller = ChatPollingController(
        localUserId: 'user:local',
        contact: contact,
        loadMessages:
            (contact, {before, after, required limit, required syncMailbox}) {
              return api.listChatMessagePage(
                localUserId: 'user:local',
                contactUserId: contact.userId,
                before: before,
                after: after,
                limit: limit,
                syncMailbox: syncMailbox,
              );
            },
        loadMessagesByIds: (contact, messageIds) {
          return api.listChatMessagesByIds(
            localUserId: 'user:local',
            contactUserId: contact.userId,
            messageIds: messageIds,
          );
        },
        sendMessage: (contact, text, {replyToMessageId}) {
          return api.saveLocalChatMessage(
            senderUserId: 'user:local',
            recipientUserId: contact.userId,
            text: text,
            createdAtMillis: DateTime.now().millisecondsSinceEpoch,
            replyToMessageId: replyToMessageId,
          );
        },
        retryMessage: (_, _) => throw UnimplementedError(),
      );
      addTearDown(controller.dispose);

      await controller.loadInitial();
      await controller.send('pending hello');
      await controller.pollNewer();

      expect(api.listChatMessagePageCount, greaterThan(1));
      expect(api.listChatMessagesCount, 0);
      expect(
        controller.messages.where((message) => message.text == 'pending hello'),
        hasLength(1),
      );
      expect(
        controller.messages.map((message) => message.messageId),
        isNot(contains('message:2')),
      );
    },
  );

  test(
    'chat controller preserves forwarded summary when replacing pending local send',
    () async {
      const contact = ContactSummary(
        userId: 'user:alice',
        displayName: 'Alice',
        publicKey: [1, 2, 3],
        encryptionPublicKey: [4, 5, 6],
      );
      const forwarded = ChatForwardSummary(
        sourceMessageId: 'message:source',
        sourceAuthorUserId: 'user:bob',
        sourceAuthorName: 'Bob',
        originalSentAtMillis: 10,
      );
      final controller = ChatPollingController(
        localUserId: 'user:local',
        contact: contact,
        loadMessages:
            (contact, {before, after, required limit, required syncMailbox}) {
              return Future.value(const []);
            },
        loadMessagesByIds: (contact, messageIds) {
          return Future.value(const []);
        },
        sendMessage: (contact, text, {replyToMessageId}) {
          return Future.value(
            ChatMessageSummary(
              messageId: 'message:forwarded',
              senderUserId: 'user:local',
              recipientUserId: contact.userId,
              text: text,
              createdAtMillis: 20,
              isOutgoing: true,
              forwarded: forwarded,
            ),
          );
        },
        retryMessage: (_, _) => throw UnimplementedError(),
      );
      addTearDown(controller.dispose);

      await controller.loadInitial();
      await controller.send('forwarded text');

      expect(controller.messages.single.forwarded, forwarded);
    },
  );

  test('chat controller polling refreshes updated loaded summaries', () async {
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedMessages(
        List.generate(100, (index) {
          final number = index + 1;
          return ChatMessageSummary(
            messageId: 'message:${number.toString().padLeft(3, '0')}',
            senderUserId: number.isEven ? 'user:local' : 'user:alice',
            recipientUserId: number.isEven ? 'user:alice' : 'user:local',
            text: 'message $number',
            createdAtMillis: number,
            isOutgoing: number.isEven,
          );
        }),
      );
    const contact = ContactSummary(
      userId: 'user:alice',
      displayName: 'Alice',
      publicKey: [1, 2, 3],
      encryptionPublicKey: [4, 5, 6],
    );
    final controller = ChatPollingController(
      localUserId: 'user:local',
      contact: contact,
      loadMessages:
          (contact, {before, after, required limit, required syncMailbox}) {
            return api.listChatMessagePage(
              localUserId: 'user:local',
              contactUserId: contact.userId,
              before: before,
              after: after,
              limit: limit,
              syncMailbox: syncMailbox,
            );
          },
      loadMessagesByIds: (contact, messageIds) {
        return api.listChatMessagesByIds(
          localUserId: 'user:local',
          contactUserId: contact.userId,
          messageIds: messageIds,
        );
      },
      sendMessage: (_, _, {replyToMessageId}) => throw UnimplementedError(),
      retryMessage: (_, _) => throw UnimplementedError(),
    );
    addTearDown(controller.dispose);

    await controller.loadInitial();
    await controller.loadOlder();

    api.seedMessages(
      List.generate(100, (index) {
        final number = index + 1;
        return ChatMessageSummary(
          messageId: 'message:${number.toString().padLeft(3, '0')}',
          senderUserId: number.isEven ? 'user:local' : 'user:alice',
          recipientUserId: number.isEven ? 'user:alice' : 'user:local',
          text: 'message $number',
          createdAtMillis: number,
          isOutgoing: number.isEven,
          reactions: number == 1
              ? const [
                  ChatReactionSummary(
                    reactionKey: 'thumbs_up',
                    emoji: '👍',
                    count: 1,
                    reactedByMe: false,
                    userIds: ['user:alice'],
                  ),
                ]
              : const [],
        );
      }),
    );

    await controller.pollNewer();

    final oldest = controller.messages.firstWhere(
      (message) => message.messageId == 'message:001',
    );
    expect(oldest.reactions, hasLength(1));
    expect(oldest.reactions.single.reactionKey, 'thumbs_up');
  });

  test(
    'chat controller pauses newer polling while showing a message window',
    () async {
      final api = FakeHognetApi(hasIdentityVault: true)
        ..seedMessages(
          List.generate(130, (index) {
            final number = index + 1;
            return ChatMessageSummary(
              messageId: 'message:${number.toString().padLeft(3, '0')}',
              senderUserId: number.isEven ? 'user:local' : 'user:alice',
              recipientUserId: number.isEven ? 'user:alice' : 'user:local',
              text: 'message $number',
              createdAtMillis: number,
              isOutgoing: number.isEven,
            );
          }),
        );
      const contact = ContactSummary(
        userId: 'user:alice',
        displayName: 'Alice',
        publicKey: [1, 2, 3],
        encryptionPublicKey: [4, 5, 6],
      );
      final controller = ChatPollingController(
        localUserId: 'user:local',
        contact: contact,
        loadMessages:
            (contact, {before, after, required limit, required syncMailbox}) {
              return api.listChatMessagePage(
                localUserId: 'user:local',
                contactUserId: contact.userId,
                before: before,
                after: after,
                limit: limit,
                syncMailbox: syncMailbox,
              );
            },
        loadMessagesByIds: (contact, messageIds) {
          return api.listChatMessagesByIds(
            localUserId: 'user:local',
            contactUserId: contact.userId,
            messageIds: messageIds,
          );
        },
        sendMessage: (_, _, {replyToMessageId}) => throw UnimplementedError(),
        retryMessage: (_, _) => throw UnimplementedError(),
      );
      addTearDown(controller.dispose);

      await controller.loadInitial();
      controller.setMessagesFromWindow(
        List.generate(50, (index) {
          final number = index + 1;
          return ChatMessageSummary(
            messageId: 'message:${number.toString().padLeft(3, '0')}',
            senderUserId: number.isEven ? 'user:local' : 'user:alice',
            recipientUserId: number.isEven ? 'user:alice' : 'user:local',
            text: 'message $number',
            createdAtMillis: number,
            isOutgoing: number.isEven,
          );
        }),
      );

      await controller.pollNewer();

      expect(api.listChatMessagePageCount, 1);
      expect(controller.messages.first.messageId, 'message:001');
      expect(controller.messages.last.messageId, 'message:050');
    },
  );

  test('chat controller loads newer messages after a message window', () async {
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedMessages(
        List.generate(100, (index) {
          final number = index + 1;
          return ChatMessageSummary(
            messageId: 'message:${number.toString().padLeft(3, '0')}',
            senderUserId: number.isEven ? 'user:local' : 'user:alice',
            recipientUserId: number.isEven ? 'user:alice' : 'user:local',
            text: 'message $number',
            createdAtMillis: number,
            isOutgoing: number.isEven,
          );
        }),
      );
    const contact = ContactSummary(
      userId: 'user:alice',
      displayName: 'Alice',
      publicKey: [1, 2, 3],
      encryptionPublicKey: [4, 5, 6],
    );
    final controller = ChatPollingController(
      localUserId: 'user:local',
      contact: contact,
      loadMessages:
          (contact, {before, after, required limit, required syncMailbox}) {
            return api.listChatMessagePage(
              localUserId: 'user:local',
              contactUserId: contact.userId,
              before: before,
              after: after,
              limit: limit,
              syncMailbox: syncMailbox,
            );
          },
      loadMessagesByIds: (contact, messageIds) {
        return api.listChatMessagesByIds(
          localUserId: 'user:local',
          contactUserId: contact.userId,
          messageIds: messageIds,
        );
      },
      sendMessage: (_, _, {replyToMessageId}) => throw UnimplementedError(),
      retryMessage: (_, _) => throw UnimplementedError(),
    );
    addTearDown(controller.dispose);

    controller.setMessagesFromWindow(
      List.generate(50, (index) {
        final number = index + 1;
        return ChatMessageSummary(
          messageId: 'message:${number.toString().padLeft(3, '0')}',
          senderUserId: number.isEven ? 'user:local' : 'user:alice',
          recipientUserId: number.isEven ? 'user:alice' : 'user:local',
          text: 'message $number',
          createdAtMillis: number,
          isOutgoing: number.isEven,
        );
      }),
    );

    await controller.loadNewer();

    expect(controller.messages.first.messageId, 'message:001');
    expect(controller.messages.last.messageId, 'message:100');
    expect(controller.hasMoreAfter, isFalse);

    api.seedMessages([
      ...List.generate(101, (index) {
        final number = index + 1;
        return ChatMessageSummary(
          messageId: 'message:${number.toString().padLeft(3, '0')}',
          senderUserId: number.isEven ? 'user:local' : 'user:alice',
          recipientUserId: number.isEven ? 'user:alice' : 'user:local',
          text: 'message $number',
          createdAtMillis: number,
          isOutgoing: number.isEven,
        );
      }),
    ]);

    await controller.pollNewer();

    expect(controller.messages.last.messageId, 'message:101');
  });

  test(
    'chat controller start does not create timer after dispose during initial load',
    () {
      fakeAsync((async) {
        final initialLoad = Completer<List<ChatMessageSummary>>();
        var loadCount = 0;
        const contact = ContactSummary(
          userId: 'user:alice',
          displayName: 'Alice',
          publicKey: [1, 2, 3],
          encryptionPublicKey: [4, 5, 6],
        );
        final controller = ChatPollingController(
          localUserId: 'user:local',
          contact: contact,
          loadMessages:
              (contact, {before, after, required limit, required syncMailbox}) {
                loadCount += 1;
                return initialLoad.future;
              },
          loadMessagesByIds: (_, _) => Future.value(const []),
          sendMessage: (_, _, {replyToMessageId}) => throw UnimplementedError(),
          retryMessage: (_, _) => throw UnimplementedError(),
        );

        unawaited(controller.start());
        async.flushMicrotasks();

        expect(loadCount, 1);

        controller.dispose();
        initialLoad.complete(const []);
        async.flushMicrotasks();

        expect(async.periodicTimerCount, 0);

        async.elapse(ChatPollingController.pollInterval * 2);
        async.flushMicrotasks();

        expect(loadCount, 1);
      });
    },
  );

  test(
    'chat controller send completion removes saved id merged by polling',
    () async {
      final saveGate = Completer<ChatMessageSummary>();
      var page = const <ChatMessageSummary>[];
      const savedMessage = ChatMessageSummary(
        messageId: 'message:saved',
        senderUserId: 'user:local',
        recipientUserId: 'user:alice',
        text: 'race hello',
        createdAtMillis: 10,
        isOutgoing: true,
      );
      const contact = ContactSummary(
        userId: 'user:alice',
        displayName: 'Alice',
        publicKey: [1, 2, 3],
        encryptionPublicKey: [4, 5, 6],
      );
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
        sendMessage: (_, _, {replyToMessageId}) => saveGate.future,
        retryMessage: (_, _) => throw UnimplementedError(),
      );
      addTearDown(controller.dispose);

      await controller.loadInitial();
      final sendFuture = controller.send('race hello');
      await Future<void>.delayed(Duration.zero);
      final pendingId = controller.messages.single.messageId;

      page = const [savedMessage];
      await controller.pollNewer();

      saveGate.complete(savedMessage);
      await sendFuture;

      final raceMessages = controller.messages
          .where((message) => message.text == 'race hello')
          .toList(growable: false);
      expect(raceMessages, hasLength(1));
      expect(raceMessages.single.messageId, pendingId);
      expect(
        controller.messages.map((message) => message.messageId),
        isNot(contains(savedMessage.messageId)),
      );
    },
  );

  test('chat controller queues reload during active load', () async {
    final firstLoad = Completer<List<ChatMessageSummary>>();
    var loadCount = 0;
    const oldMessage = ChatMessageSummary(
      messageId: 'message:status',
      senderUserId: 'user:alice',
      recipientUserId: 'user:local',
      text: 'old status',
      createdAtMillis: 10,
      isOutgoing: false,
      deliveryStatus: 'sending',
    );
    const refreshedMessage = ChatMessageSummary(
      messageId: 'message:status',
      senderUserId: 'user:alice',
      recipientUserId: 'user:local',
      text: 'refreshed status',
      createdAtMillis: 10,
      isOutgoing: false,
      deliveryStatus: 'sent',
    );
    const contact = ContactSummary(
      userId: 'user:alice',
      displayName: 'Alice',
      publicKey: [1, 2, 3],
      encryptionPublicKey: [4, 5, 6],
    );
    final controller = ChatPollingController(
      localUserId: 'user:local',
      contact: contact,
      loadMessages:
          (contact, {before, after, required limit, required syncMailbox}) {
            loadCount += 1;
            if (loadCount == 1) {
              return firstLoad.future;
            }

            return Future.value(const [refreshedMessage]);
          },
      loadMessagesByIds: (_, _) => Future.value(const [refreshedMessage]),
      sendMessage: (_, _, {replyToMessageId}) => throw UnimplementedError(),
      retryMessage: (_, _) => throw UnimplementedError(),
    );
    addTearDown(controller.dispose);

    final initialFuture = controller.loadInitial();
    await Future<void>.delayed(Duration.zero);

    final reloadFuture = controller.reload();
    expect(loadCount, 1);

    firstLoad.complete(const [oldMessage]);
    await initialFuture;
    await reloadFuture;

    expect(loadCount, 2);
    expect(controller.messages.single.text, 'refreshed status');
    expect(controller.messages.single.deliveryStatus, 'sent');
  });

  test(
    'chat controller keeps older history exhausted after latest reload',
    () async {
      final api = FakeHognetApi(hasIdentityVault: true)
        ..seedMessages(
          List.generate(100, (index) {
            final number = index + 1;
            return ChatMessageSummary(
              messageId: 'message:${number.toString().padLeft(3, '0')}',
              senderUserId: number.isEven ? 'user:local' : 'user:alice',
              recipientUserId: number.isEven ? 'user:alice' : 'user:local',
              text: 'message $number',
              createdAtMillis: number,
              isOutgoing: number.isEven,
            );
          }),
        );
      const contact = ContactSummary(
        userId: 'user:alice',
        displayName: 'Alice',
        publicKey: [1, 2, 3],
        encryptionPublicKey: [4, 5, 6],
      );
      final controller = ChatPollingController(
        localUserId: 'user:local',
        contact: contact,
        loadMessages:
            (contact, {before, after, required limit, required syncMailbox}) {
              return api.listChatMessagePage(
                localUserId: 'user:local',
                contactUserId: contact.userId,
                before: before,
                after: after,
                limit: limit,
                syncMailbox: syncMailbox,
              );
            },
        loadMessagesByIds: (contact, messageIds) {
          return api.listChatMessagesByIds(
            localUserId: 'user:local',
            contactUserId: contact.userId,
            messageIds: messageIds,
          );
        },
        sendMessage: (_, _, {replyToMessageId}) => throw UnimplementedError(),
        retryMessage: (_, _) => throw UnimplementedError(),
      );
      addTearDown(controller.dispose);

      await controller.loadInitial();
      await controller.loadOlder();

      expect(controller.hasMoreBefore, isFalse);

      await controller.reload();

      expect(controller.hasMoreBefore, isFalse);
      expect(controller.messages, hasLength(100));
    },
  );

  test('fake API filters search results and auto-download transfers', () async {
    final api = FakeHognetApi(hasIdentityVault: true)
      ..searchResults = const [
        ChatMessageSearchResult(
          messageId: 'message:1',
          contactUserId: 'user:alice',
          senderUserId: 'user:local',
          recipientUserId: 'user:alice',
          createdAtMillis: 100,
          previewText: 'resilient relay',
        ),
        ChatMessageSearchResult(
          messageId: 'message:2',
          contactUserId: 'user:bob',
          senderUserId: 'user:bob',
          recipientUserId: 'user:local',
          createdAtMillis: 300,
          previewText: 'file shared',
          matchedFileName: 'Relay-Plan.txt',
          fileTransferId: 'transfer:2',
        ),
        ChatMessageSearchResult(
          messageId: 'message:3',
          contactUserId: 'user:alice',
          senderUserId: 'user:alice',
          recipientUserId: 'user:local',
          createdAtMillis: 300,
          previewText: 'relay gamma',
        ),
        ChatMessageSearchResult(
          messageId: 'message:5',
          contactUserId: 'user:alice',
          senderUserId: 'user:local',
          recipientUserId: 'user:alice',
          createdAtMillis: 300,
          previewText: 'relay delta',
        ),
        ChatMessageSearchResult(
          messageId: 'message:4',
          contactUserId: 'user:carol',
          senderUserId: 'user:carol',
          recipientUserId: 'user:local',
          createdAtMillis: 500,
          previewText: 'unrelated',
        ),
        ChatMessageSearchResult(
          messageId: 'message:6',
          contactUserId: 'user:alice',
          senderUserId: 'user:other-local',
          recipientUserId: 'user:alice',
          createdAtMillis: 600,
          previewText: 'relay private',
        ),
      ]
      ..autoDownloadFileTransfers = const [
        FileTransferSummary(
          transferId: 'transfer:eligible',
          messageId: 'message:file-1',
          contactUserId: 'user:alice',
          direction: 'incoming',
          status: 'ready',
          presentation: 'document',
          totalSize: 100,
          createdAtMillis: 100,
          readyAtMillis: 70,
          expiresAtMillis: 1000,
          files: [
            FileItemSummary(
              fileId: 'file:eligible',
              fileName: 'relay-plan.txt',
              mimeType: 'text/plain',
              presentation: 'document',
              size: 100,
              localPath: null,
              status: 'ready',
            ),
          ],
        ),
        FileTransferSummary(
          transferId: 'transfer:first',
          messageId: 'message:file-0',
          contactUserId: 'user:bob',
          direction: 'incoming',
          status: 'ready',
          presentation: 'document',
          totalSize: 70,
          createdAtMillis: 50,
          readyAtMillis: 90,
          expiresAtMillis: 1000,
          files: [
            FileItemSummary(
              fileId: 'file:first',
              fileName: 'first.txt',
              mimeType: 'text/plain',
              presentation: 'document',
              size: 70,
              localPath: null,
              status: 'ready',
            ),
          ],
        ),
        FileTransferSummary(
          transferId: 'transfer:other-local',
          messageId: 'message:file-other',
          contactUserId: 'user:carol',
          direction: 'incoming',
          status: 'ready',
          presentation: 'document',
          totalSize: 60,
          createdAtMillis: 25,
          readyAtMillis: 80,
          expiresAtMillis: 1000,
          files: [
            FileItemSummary(
              fileId: 'file:other-local',
              fileName: 'other-local.txt',
              mimeType: 'text/plain',
              presentation: 'document',
              size: 60,
              localPath: null,
              status: 'ready',
            ),
          ],
        ),
        FileTransferSummary(
          transferId: 'transfer:stored',
          messageId: 'message:file-2',
          contactUserId: 'user:alice',
          direction: 'incoming',
          status: 'ready',
          presentation: 'document',
          totalSize: 80,
          createdAtMillis: 200,
          readyAtMillis: 220,
          expiresAtMillis: 1000,
          files: [
            FileItemSummary(
              fileId: 'file:stored',
              fileName: 'stored.txt',
              mimeType: 'text/plain',
              presentation: 'document',
              size: 80,
              localPath: '/tmp/stored.txt',
              status: 'stored_local',
            ),
          ],
        ),
        FileTransferSummary(
          transferId: 'transfer:outgoing',
          messageId: 'message:file-3',
          contactUserId: 'user:alice',
          direction: 'outgoing',
          status: 'ready',
          presentation: 'document',
          totalSize: 80,
          createdAtMillis: 300,
          readyAtMillis: 320,
          expiresAtMillis: 1000,
          files: [
            FileItemSummary(
              fileId: 'file:outgoing',
              fileName: 'outgoing.txt',
              mimeType: 'text/plain',
              presentation: 'document',
              size: 80,
              localPath: null,
              status: 'ready',
            ),
          ],
        ),
        FileTransferSummary(
          transferId: 'transfer:pending',
          messageId: 'message:file-4',
          contactUserId: 'user:alice',
          direction: 'incoming',
          status: 'pending',
          presentation: 'document',
          totalSize: 80,
          createdAtMillis: 400,
          readyAtMillis: null,
          expiresAtMillis: 1000,
          files: [
            FileItemSummary(
              fileId: 'file:pending',
              fileName: 'pending.txt',
              mimeType: 'text/plain',
              presentation: 'document',
              size: 80,
              localPath: null,
              status: 'pending',
            ),
          ],
        ),
        FileTransferSummary(
          transferId: 'transfer:large',
          messageId: 'message:file-5',
          contactUserId: 'user:alice',
          direction: 'incoming',
          status: 'ready',
          presentation: 'document',
          totalSize: 500,
          createdAtMillis: 500,
          readyAtMillis: 520,
          expiresAtMillis: 1000,
          files: [
            FileItemSummary(
              fileId: 'file:large',
              fileName: 'large.txt',
              mimeType: 'text/plain',
              presentation: 'document',
              size: 500,
              localPath: null,
              status: 'ready',
            ),
          ],
        ),
      ]
      ..autoDownloadLocalUserIdsByTransferId = const {
        'transfer:eligible': 'user:local',
        'transfer:first': 'user:local',
        'transfer:other-local': 'user:other-local',
      };

    final shortQueryResults = await api.searchMessagesAcrossConversations(
      localUserId: 'user:local',
      query: ' r ',
    );
    expect(shortQueryResults, isEmpty);

    final conversationResults = await api.searchMessagesInConversation(
      localUserId: 'user:local',
      contactUserId: 'user:alice',
      query: ' RELAY ',
    );
    expect(conversationResults.map((result) => result.messageId), [
      'message:5',
      'message:3',
      'message:1',
    ]);

    final conversationZeroLimitResults = await api.searchMessagesInConversation(
      localUserId: 'user:local',
      contactUserId: 'user:alice',
      query: 'relay',
      limit: 0,
    );
    expect(conversationZeroLimitResults.map((result) => result.messageId), [
      'message:5',
    ]);

    final conversationBeforeResults = await api.searchMessagesInConversation(
      localUserId: 'user:local',
      contactUserId: 'user:alice',
      query: 'relay',
      before: const ChatMessageCursor(
        createdAtMillis: 300,
        messageId: 'message:5',
      ),
    );
    expect(conversationBeforeResults.map((result) => result.messageId), [
      'message:3',
      'message:1',
    ]);

    final globalResults = await api.searchMessagesAcrossConversations(
      localUserId: 'user:local',
      query: 'relay',
      limit: 3,
    );
    expect(globalResults.map((result) => result.messageId), [
      'message:2',
      'message:5',
      'message:3',
    ]);

    final globalZeroLimitResults = await api.searchMessagesAcrossConversations(
      localUserId: 'user:local',
      query: 'relay',
      limit: 0,
    );
    expect(globalZeroLimitResults.map((result) => result.messageId), [
      'message:2',
    ]);

    final globalBeforeResults = await api.searchMessagesAcrossConversations(
      localUserId: 'user:local',
      query: 'relay',
      before: const ChatMessageSearchCursor(
        createdAtMillis: 300,
        contactUserId: 'user:alice',
        messageId: 'message:5',
      ),
      limit: 2,
    );
    expect(globalBeforeResults.map((result) => result.messageId), [
      'message:3',
      'message:1',
    ]);

    final transfers = await api.listAutoDownloadFileTransfers(
      localUserId: 'user:local',
      maxTotalSize: 100,
    );
    expect(transfers.map((transfer) => transfer.transferId), [
      'transfer:eligible',
      'transfer:first',
    ]);

    final zeroLimitTransfers = await api.listAutoDownloadFileTransfers(
      localUserId: 'user:local',
      maxTotalSize: 100,
      limit: 0,
    );
    expect(zeroLimitTransfers.map((transfer) => transfer.transferId), [
      'transfer:eligible',
    ]);
    expect(api.searchMessagesInConversationCount, 3);
    expect(api.searchMessagesAcrossConversationsCount, 4);
    expect(api.listAutoDownloadFileTransfersCount, 2);
  });
}
