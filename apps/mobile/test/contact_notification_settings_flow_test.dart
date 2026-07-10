// ignore: depend_on_referenced_packages
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/app_settings.dart';
import 'package:hognet_mobile/src/avatar_image_service.dart';
import 'package:hognet_mobile/src/hognet_api.dart';
import 'package:hognet_mobile/src/notifications/message_notification_dedupe_store.dart';
import 'package:hognet_mobile/src/security/background_unlock_service.dart';
// ignore: depend_on_referenced_packages

import 'support/hognet_test_harness.dart';

void main() {
  testWidgets('chat header opens contact details and contact share screen', (
    tester,
  ) async {
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        contacts: const [
          ContactSummary(
            userId: 'user:friend',
            displayName: 'Friend',
            publicKey: [1, 2, 3],
            encryptionPublicKey: [4, 5, 6],
          ),
        ],
        relays: const [
          RelaySummary(
            relayId: 'relay:seed',
            endpointCount: 1,
            endpoints: ['https://relay.seed'],
            capabilities: ['relay-forward', 'rendezvous', 'mailbox'],
            expiresAtMillis: 4000000000000,
          ),
        ],
      );

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('open-contact-details')));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('contact-detail-screen')), findsOneWidget);
    expect(find.text('Public key'), findsOneWidget);
    expect(find.text('Encryption key'), findsOneWidget);

    await tester.tap(find.byKey(const Key('share-contact')));
    await tester.pumpAndSettle();

    expect(api.sharedContactUserId, 'user:friend');
    expect(find.byKey(const Key('invite-share-screen')), findsOneWidget);
    expect(find.text('Share Friend'), findsOneWidget);
    expect(find.text('hognet-contact-v1:fake-contact-code'), findsOneWidget);
  });

  testWidgets('escape closes contact details screen', (tester) async {
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        contacts: const [
          ContactSummary(
            userId: 'user:friend',
            displayName: 'Friend',
            publicKey: [1, 2, 3],
            encryptionPublicKey: [4, 5, 6],
          ),
        ],
        relays: const [
          RelaySummary(
            relayId: 'relay:seed',
            endpointCount: 1,
            endpoints: ['https://relay.seed'],
            capabilities: ['relay-forward', 'rendezvous', 'mailbox'],
            expiresAtMillis: 4000000000000,
          ),
        ],
      );

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('open-contact-details')));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('contact-detail-screen')), findsOneWidget);

    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('contact-detail-screen')), findsNothing);
    expect(find.byKey(const Key('chat-screen')), findsOneWidget);
  });

  testWidgets('chat attachment menu shares another contact as a contact code', (
    tester,
  ) async {
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        contacts: const [
          ContactSummary(
            userId: 'user:alice',
            displayName: 'Alice',
            publicKey: [1, 2, 3],
            encryptionPublicKey: [4, 5, 6],
          ),
          ContactSummary(
            userId: 'user:bob',
            displayName: 'Bob',
            publicKey: [7, 8, 9],
            encryptionPublicKey: [10, 11, 12],
          ),
        ],
        relays: const [
          RelaySummary(
            relayId: 'relay:seed',
            endpointCount: 1,
            endpoints: ['https://relay.seed'],
            capabilities: ['relay-forward', 'rendezvous', 'mailbox'],
            expiresAtMillis: 4000000000000,
          ),
        ],
      );

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Alice').first);
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('share-contact-in-chat')), findsNothing);

    await tester.tap(find.byKey(const Key('chat-attachment-button')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('chat-attachment-contact')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('share-contact-user:bob')));
    await tester.pumpAndSettle();

    expect(api.sharedContactUserId, 'user:bob');
    expect(api.savedChatRecipientUserId, 'user:alice');
    expect(api.savedChatText, 'hognet-contact-v1:fake-contact-code');
    expect(find.byKey(const Key('contact-card-message:1')), findsOneWidget);
    expect(find.text('Shared'), findsOneWidget);
  });

  testWidgets('contact code message can be added from chat', (tester) async {
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        contacts: const [
          ContactSummary(
            userId: 'user:alice',
            displayName: 'Alice',
            publicKey: [1, 2, 3],
            encryptionPublicKey: [4, 5, 6],
          ),
        ],
        relays: const [
          RelaySummary(
            relayId: 'relay:seed',
            endpointCount: 1,
            endpoints: ['https://relay.seed'],
            capabilities: ['relay-forward', 'rendezvous', 'mailbox'],
            expiresAtMillis: 4000000000000,
          ),
        ],
        messages: const [
          ChatMessageSummary(
            messageId: 'message:contact',
            senderUserId: 'user:alice',
            recipientUserId: 'user:fake',
            text: 'hognet-contact-v1:from-chat',
            createdAtMillis: 10,
            isOutgoing: false,
          ),
        ],
      );

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Alice').first);
    await tester.pumpAndSettle();

    expect(api.previewedContactCode, 'hognet-contact-v1:from-chat');
    expect(
      find.byKey(const Key('contact-card-message:contact')),
      findsOneWidget,
    );

    await tester.tap(find.byKey(const Key('contact-card-add')));
    await tester.pumpAndSettle();

    expect(api.addedContactCode, 'hognet-contact-v1:from-chat');
  });

  testWidgets('chat polling reloads messages', (tester) async {
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        contacts: const [
          ContactSummary(
            userId: 'user:friend',
            displayName: 'Friend',
            publicKey: [1, 2, 3],
            encryptionPublicKey: [4, 5, 6],
          ),
        ],
        relays: const [
          RelaySummary(
            relayId: 'relay:seed',
            endpointCount: 1,
            endpoints: ['https://relay.seed'],
            capabilities: ['relay-forward', 'rendezvous', 'mailbox'],
            expiresAtMillis: 4000000000000,
          ),
        ],
      );

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    api.listChatMessagesCount = 0;
    api.listChatMessagePageCount = 0;
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    api.seedMessages(const [
      ChatMessageSummary(
        messageId: 'message:remote',
        senderUserId: 'user:friend',
        recipientUserId: 'user:fake',
        text: 'new inbound',
        createdAtMillis: 50,
        isOutgoing: false,
      ),
    ]);

    await tester.pump(const Duration(seconds: 6));
    await tester.pump();

    expect(api.listChatMessagePageCount, greaterThan(1));
    expect(api.listChatMessagesCount, 0);
    expect(find.textRange.ofSubstring('new inbound'), findsOneWidget);
    await tester.pump(const Duration(milliseconds: 300));
  });

  testWidgets('mailbox sync shows local notification for new unread message', (
    tester,
  ) async {
    final notifications = FakeNotificationService();
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        contacts: const [
          ContactSummary(
            userId: 'user:friend',
            displayName: 'Friend',
            publicKey: [1, 2, 3],
            encryptionPublicKey: [4, 5, 6],
          ),
        ],
        relays: const [
          RelaySummary(
            relayId: 'relay:seed',
            endpointCount: 1,
            endpoints: ['https://relay.seed'],
            capabilities: ['relay-forward', 'rendezvous', 'mailbox'],
            expiresAtMillis: 4000000000000,
          ),
        ],
      )
      ..contactsAfterMailboxSync = const [
        ContactSummary(
          userId: 'user:friend',
          displayName: 'Friend',
          publicKey: [1, 2, 3],
          encryptionPublicKey: [4, 5, 6],
          unreadCount: 1,
          lastMessageText: 'from relay',
          lastMessageAtMillis: 100,
          lastMessageId: 'message:remote',
        ),
      ]
      ..syncMailboxSummaryToReturn = const MailboxSyncSummary(
        receivedMessages: 1,
        joinAcks: 0,
        acknowledgedMessages: 0,
      );

    await tester.pumpWidget(
      buildTestApp(api: api, notificationService: notifications),
    );
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.pumpAndSettle();

    expect(notifications.initialized, isTrue);
    expect(api.markConversationReadCount, 0);
    expect(notifications.shownMessages, hasLength(1));
    expect(notifications.shownMessages.single.contactUserId, 'user:friend');
    expect(notifications.shownMessages.single.messageId, 'message:remote');
    expect(notifications.shownMessages.single.title, 'Friend');
    expect(notifications.shownMessages.single.body, 'from relay');
  });

  testWidgets('mailbox sync skips already notified message id', (tester) async {
    final notifications = FakeNotificationService();
    final dedupe = MemoryMessageNotificationDedupeStore();
    await dedupe.markNotified(
      contactUserId: 'user:friend',
      messageId: 'message:remote',
    );
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        contacts: const [
          ContactSummary(
            userId: 'user:friend',
            displayName: 'Friend',
            publicKey: [1, 2, 3],
            encryptionPublicKey: [4, 5, 6],
          ),
        ],
        relays: const [
          RelaySummary(
            relayId: 'relay:seed',
            endpointCount: 1,
            endpoints: ['https://relay.seed'],
            capabilities: ['relay-forward', 'rendezvous', 'mailbox'],
            expiresAtMillis: 4000000000000,
          ),
        ],
      )
      ..contactsAfterMailboxSync = const [
        ContactSummary(
          userId: 'user:friend',
          displayName: 'Friend',
          publicKey: [1, 2, 3],
          encryptionPublicKey: [4, 5, 6],
          unreadCount: 1,
          lastMessageText: 'from relay',
          lastMessageAtMillis: 100,
          lastMessageId: 'message:remote',
        ),
      ]
      ..syncMailboxSummaryToReturn = const MailboxSyncSummary(
        receivedMessages: 1,
        joinAcks: 0,
        acknowledgedMessages: 0,
      );

    await tester.pumpWidget(
      buildTestApp(
        api: api,
        notificationService: notifications,
        notificationDedupeStore: dedupe,
      ),
    );
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.pumpAndSettle();

    expect(notifications.shownMessages, isEmpty);
  });

  testWidgets('mailbox sync sends grouped notification metadata', (
    tester,
  ) async {
    final notifications = FakeNotificationService();
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        contacts: const [
          ContactSummary(
            userId: 'user:friend',
            displayName: 'Friend',
            publicKey: [1, 2, 3],
            encryptionPublicKey: [4, 5, 6],
          ),
        ],
        relays: const [
          RelaySummary(
            relayId: 'relay:seed',
            endpointCount: 1,
            endpoints: ['https://relay.seed'],
            capabilities: ['relay-forward', 'rendezvous', 'mailbox'],
            expiresAtMillis: 4000000000000,
          ),
        ],
      )
      ..contactsAfterMailboxSync = const [
        ContactSummary(
          userId: 'user:friend',
          displayName: 'Friend',
          publicKey: [1, 2, 3],
          encryptionPublicKey: [4, 5, 6],
          unreadCount: 2,
          lastMessageText: 'second relay message',
          lastMessageAtMillis: 120,
          lastMessageId: 'message:remote-2',
        ),
      ]
      ..syncMailboxSummaryToReturn = const MailboxSyncSummary(
        receivedMessages: 2,
        joinAcks: 0,
        acknowledgedMessages: 0,
      );

    await tester.pumpWidget(
      buildTestApp(api: api, notificationService: notifications),
    );
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.pumpAndSettle();

    expect(notifications.shownMessages, hasLength(1));
    expect(notifications.shownMessages.single.contactUserId, 'user:friend');
    expect(notifications.shownMessages.single.unreadCount, 2);
    expect(notifications.shownMessages.single.threadSummary, '2 new messages');
  });

  testWidgets('mailbox sync skips notification for focused contact', (
    tester,
  ) async {
    final notifications = FakeNotificationService();
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        contacts: const [
          ContactSummary(
            userId: 'user:friend',
            displayName: 'Friend',
            publicKey: [1, 2, 3],
            encryptionPublicKey: [4, 5, 6],
          ),
        ],
        relays: const [
          RelaySummary(
            relayId: 'relay:seed',
            endpointCount: 1,
            endpoints: ['https://relay.seed'],
            capabilities: ['relay-forward', 'rendezvous', 'mailbox'],
            expiresAtMillis: 4000000000000,
          ),
        ],
      );

    await tester.pumpWidget(
      buildTestApp(api: api, notificationService: notifications),
    );
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.pumpAndSettle();
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    api
      ..contactsAfterMailboxSync = const [
        ContactSummary(
          userId: 'user:friend',
          displayName: 'Friend',
          publicKey: [1, 2, 3],
          encryptionPublicKey: [4, 5, 6],
          unreadCount: 1,
          lastMessageText: 'from open chat',
          lastMessageAtMillis: 100,
          lastMessageId: 'message:remote',
        ),
      ]
      ..syncMailboxSummaryToReturn = const MailboxSyncSummary(
        receivedMessages: 1,
        joinAcks: 0,
        acknowledgedMessages: 0,
      )
      ..seedMessages(const [
        ChatMessageSummary(
          messageId: 'message:remote',
          senderUserId: 'user:friend',
          recipientUserId: 'user:fake',
          text: 'from open chat',
          createdAtMillis: 100,
          isOutgoing: false,
        ),
      ]);

    await tester.pump(const Duration(seconds: 6));
    await tester.pumpAndSettle();

    expect(notifications.shownMessages, isEmpty);
    expect(api.markConversationReadCount, 1);
    expect(api.markedConversationReadContactUserId, 'user:friend');
    expect(api.markedConversationReadAtMillis, 100);
    await tester.pump(const Duration(milliseconds: 300));
  });

  testWidgets('opening a contact clears its message notification', (
    tester,
  ) async {
    final notifications = FakeNotificationService();
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        contacts: const [
          ContactSummary(
            userId: 'user:friend',
            displayName: 'Friend',
            publicKey: [1, 2, 3],
            encryptionPublicKey: [4, 5, 6],
            unreadCount: 2,
            lastMessageText: 'from relay',
            lastMessageAtMillis: 100,
            lastMessageId: 'message:remote',
          ),
        ],
        relays: const [
          RelaySummary(
            relayId: 'relay:seed',
            endpointCount: 1,
            endpoints: ['https://relay.seed'],
            capabilities: ['relay-forward', 'rendezvous', 'mailbox'],
            expiresAtMillis: 4000000000000,
          ),
        ],
      );

    await tester.pumpWidget(
      buildTestApp(api: api, notificationService: notifications),
    );
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.pumpAndSettle();

    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    expect(notifications.clearedContactUserIds, contains('user:friend'));
  });

  testWidgets('tapping message notification opens the contact chat', (
    tester,
  ) async {
    final notifications = FakeNotificationService();
    final messages = [
      const ChatMessageSummary(
        messageId: 'message:remote',
        senderUserId: 'user:friend',
        recipientUserId: 'user:fake',
        text: 'open me from old history',
        createdAtMillis: 1,
        isOutgoing: false,
      ),
      ...List.generate(100, (index) {
        final number = index + 2;
        return ChatMessageSummary(
          messageId: 'message:newer-$number',
          senderUserId: number.isEven ? 'user:fake' : 'user:friend',
          recipientUserId: number.isEven ? 'user:friend' : 'user:fake',
          text: 'newer message $number',
          createdAtMillis: number,
          isOutgoing: number.isEven,
        );
      }),
    ];
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        contacts: const [
          ContactSummary(
            userId: 'user:friend',
            displayName: 'Friend',
            publicKey: [1, 2, 3],
            encryptionPublicKey: [4, 5, 6],
          ),
        ],
        relays: const [
          RelaySummary(
            relayId: 'relay:seed',
            endpointCount: 1,
            endpoints: ['https://relay.seed'],
            capabilities: ['relay-forward', 'rendezvous', 'mailbox'],
            expiresAtMillis: 4000000000000,
          ),
        ],
        messages: messages,
      )
      ..contactsAfterMailboxSync = const [
        ContactSummary(
          userId: 'user:friend',
          displayName: 'Friend',
          publicKey: [1, 2, 3],
          encryptionPublicKey: [4, 5, 6],
          unreadCount: 1,
          lastMessageText: 'open me from old history',
          lastMessageAtMillis: 1,
          lastMessageId: 'message:remote',
        ),
      ]
      ..syncMailboxSummaryToReturn = const MailboxSyncSummary(
        receivedMessages: 1,
        joinAcks: 0,
        acknowledgedMessages: 0,
      );

    await tester.pumpWidget(
      buildTestApp(api: api, notificationService: notifications),
    );
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.pumpAndSettle();

    notifications.tapLast();
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('chat-screen')), findsOneWidget);
    expect(find.text('Friend'), findsWidgets);
    expect(api.listChatMessageWindowMessageIds, contains('message:remote'));
    expect(
      find.byKey(const Key('chat-message-message:remote')),
      findsOneWidget,
    );
    expect(find.text('open me from old history'), findsWidgets);
    await tester.pump(const Duration(milliseconds: 300));
  });

  testWidgets('invite share shows creation error and retry action', (
    tester,
  ) async {
    final api = FakeHognetApi(hasIdentityVault: true)
      ..createInviteShouldFail = true;

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await addRelayFromBootstrap(tester);

    await tester.tap(find.byKey(const Key('open-invite-from-empty')));
    await tester.pumpAndSettle();

    expect(find.textContaining('invite failed'), findsOneWidget);
    expect(find.byKey(const Key('retry-create-invite')), findsOneWidget);
    expect(find.byKey(const Key('invite-share-qr')), findsNothing);
  });

  testWidgets('imports profile backup from selected file into bootstrap', (
    tester,
  ) async {
    final fileService = FakeIdentityFileService(bundleToOpen: '{"version":1}');

    await tester.pumpWidget(
      buildTestApp(
        api: FakeHognetApi(hasIdentityVault: false),
        fileService: fileService,
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('show-import')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('choose-identity-file')));
    await tester.pumpAndSettle();

    expect(
      tester
          .widget<FilledButton>(find.byKey(const Key('import-identity')))
          .onPressed,
      isNull,
    );

    await tester.enterText(
      find.byKey(const Key('import-passphrase')),
      'correct horse battery staple',
    );
    await tester.pump();

    expect(
      tester
          .widget<FilledButton>(find.byKey(const Key('import-identity')))
          .onPressed,
      isNotNull,
    );
    await tester.tap(find.byKey(const Key('import-identity')));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('bootstrap-screen')), findsOneWidget);
    expect(find.textContaining('imported'), findsOneWidget);
  });

  testWidgets(
    'settings exports profile, renames display name, and manages network nodes',
    (tester) async {
      final api = FakeHognetApi(hasIdentityVault: true)
        ..seedBootstrap(
          relays: const [
            RelaySummary(
              relayId: 'relay:seed',
              endpointCount: 1,
              endpoints: ['https://relay.seed'],
              capabilities: ['relay-forward', 'rendezvous', 'mailbox'],
              expiresAtMillis: 4000000000000,
            ),
          ],
        );
      final fileService = FakeIdentityFileService();
      final avatarImageService = FakeAvatarImageService(
        avatar: const PickedAvatarImage(
          bytes: testAvatarPngBytes,
          mimeType: 'image/png',
          width: 256,
          height: 256,
        ),
      );

      await tester.pumpWidget(
        buildTestApp(
          api: api,
          fileService: fileService,
          avatarImageService: avatarImageService,
        ),
      );
      await tester.pumpAndSettle();
      await unlock(tester);

      await tester.tap(find.byKey(const Key('open-main-menu')));
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const Key('open-settings')));
      await tester.pumpAndSettle();

      expect(find.byKey(const Key('settings-screen')), findsOneWidget);
      expect(find.byKey(const Key('settings-open-identity')), findsOneWidget);
      expect(
        find.byKey(const Key('settings-open-network-nodes')),
        findsOneWidget,
      );
      expect(find.byKey(const Key('settings-open-invite')), findsOneWidget);

      await tester.tap(find.byKey(const Key('settings-open-invite')));
      await tester.pumpAndSettle();
      expect(find.byKey(const Key('invite-share-screen')), findsOneWidget);
      expect(find.text('hognet-invite-v1:fake-code'), findsOneWidget);
      await tester.pageBack();
      await tester.pumpAndSettle();

      await tester.tap(find.byKey(const Key('settings-open-identity')));
      await tester.pumpAndSettle();
      expect(find.byKey(const Key('identity-settings-screen')), findsOneWidget);
      await tester.tap(find.byKey(const Key('settings-avatar-action')));
      await tester.pumpAndSettle();
      expect(avatarImageService.pickCount, 1);
      expect(api.updatedAvatarBytes, testAvatarPngBytes);
      expect(api.updatedAvatarMimeType, 'image/png');
      expect(api.updatedAvatarWidth, 256);
      expect(api.updatedAvatarHeight, 256);
      expect(api.updatedAvatarAtMillis, isNotNull);
      await tester.tap(find.byKey(const Key('settings-avatar-action')));
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const Key('settings-clear-avatar')));
      await tester.pumpAndSettle();
      expect(api.removedAvatarAtMillis, isNotNull);

      await tester.enterText(
        find.byKey(const Key('settings-export-passphrase')),
        'correct horse battery staple',
      );
      await tester.pump();
      await tester.scrollUntilVisible(
        find.byKey(const Key('settings-export-identity')),
        120,
        scrollable: identitySettingsScrollable(),
      );
      await tester.ensureVisible(
        find.byKey(const Key('settings-export-identity')),
      );
      await tester.pump();
      await tester.tap(find.byKey(const Key('settings-export-identity')));
      await tester.pumpAndSettle();
      expect(fileService.savedBundle, contains('chacha20poly1305-v1'));

      await tester.enterText(
        find.byKey(const Key('settings-display-name')),
        'Nikita',
      );
      await tester.enterText(
        find.byKey(const Key('settings-rename-passphrase')),
        'correct horse battery staple',
      );
      await tester.pump();
      await tester.tap(find.byKey(const Key('settings-save-display-name')));
      await tester.pumpAndSettle();
      expect(find.text('Nikita'), findsWidgets);

      await tester.enterText(
        find.byKey(const Key('settings-rename-passphrase')),
        'wrong passphrase',
      );
      await tester.pump();
      await tester.tap(find.byKey(const Key('settings-save-display-name')));
      await tester.pumpAndSettle();
      expect(find.textContaining('invalid passphrase'), findsOneWidget);

      await tester.pageBack();
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const Key('settings-open-network-nodes')));
      await tester.pumpAndSettle();
      expect(
        find.byKey(const Key('network-node-settings-screen')),
        findsOneWidget,
      );
      expect(api.refreshNodesCount, 1);
      expect(find.text('https://relay.seed'), findsOneWidget);
      expect(api.checkedNodeEndpoint, 'https://relay.seed');
      expect(find.text('Online'), findsOneWidget);

      await tester.enterText(
        find.byKey(const Key('settings-node-endpoint')),
        'https://node.new',
      );
      await tester.pump();
      await tester.tap(find.byKey(const Key('settings-add-node')));
      await tester.pumpAndSettle();
      expect(api.addedNodeEndpoint, 'https://node.new');
      expect(find.text('https://node.new'), findsOneWidget);
      expect(find.text('Online'), findsNWidgets(2));
    },
  );

  testWidgets('settings exports full backup with selected options', (
    tester,
  ) async {
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        relays: const [
          RelaySummary(
            relayId: 'relay:seed',
            endpointCount: 1,
            endpoints: ['https://relay.seed'],
            capabilities: ['relay-forward', 'rendezvous', 'mailbox'],
            expiresAtMillis: 4000000000000,
          ),
        ],
      )
      ..backupExportSummaryToReturn = const BackupExportSummary(
        bytes: [9, 8, 7, 6],
        sizeBytes: 4,
        includesMessages: true,
        includesMedia: true,
      );
    final fileService = FakeIdentityFileService();

    await tester.pumpWidget(buildTestApp(api: api, fileService: fileService));
    await tester.pumpAndSettle();
    await unlock(tester);

    await tester.tap(find.byKey(const Key('open-main-menu')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('open-settings')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('settings-open-identity')));
    await tester.pumpAndSettle();

    await tester.enterText(
      find.byKey(const Key('settings-export-passphrase')),
      'correct horse battery staple',
    );
    await tester.pump();
    await tester.scrollUntilVisible(
      find.byKey(const Key('settings-backup-include-media')),
      120,
      scrollable: identitySettingsScrollable(),
    );
    await tester.tap(find.byKey(const Key('settings-backup-include-media')));
    await tester.pump();
    await tester.scrollUntilVisible(
      find.byKey(const Key('settings-backup-profile')),
      120,
      scrollable: identitySettingsScrollable(),
    );
    await tester.tap(find.byKey(const Key('settings-backup-profile')));
    await tester.pumpAndSettle();

    expect(api.lastBackupPassphrase, 'correct horse battery staple');
    expect(api.lastBackupIncludeMessages, isTrue);
    expect(api.lastBackupIncludeMedia, isTrue);
    expect(fileService.savedBackupBytes, [9, 8, 7, 6]);
    expect(
      fileService.savedBackupSuggestedName,
      'hognet-backup-user-fake.hognet-backup',
    );
    await tester.pageBack();
    await tester.pumpAndSettle();
    await tester.pageBack();
    await tester.pumpAndSettle();

    expect(find.text('Backup saved.'), findsOneWidget);
  });

  testWidgets('escape closes settings screen', (tester) async {
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        relays: const [
          RelaySummary(
            relayId: 'relay:seed',
            endpointCount: 1,
            endpoints: ['https://relay.seed'],
            capabilities: ['relay-forward', 'rendezvous', 'mailbox'],
            expiresAtMillis: 4000000000000,
          ),
        ],
      );

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);

    await tester.tap(find.byKey(const Key('open-main-menu')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('open-settings')));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('settings-screen')), findsOneWidget);

    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('settings-screen')), findsNothing);
    expect(find.byKey(const Key('main-shell-screen')), findsOneWidget);
  });

  testWidgets('escape closes settings subpage back to settings', (
    tester,
  ) async {
    final settingsStore = MemoryAppSettingsStore();
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        relays: const [
          RelaySummary(
            relayId: 'relay:seed',
            endpointCount: 1,
            endpoints: ['https://relay.seed'],
            capabilities: ['relay-forward', 'rendezvous', 'mailbox'],
            expiresAtMillis: 4000000000000,
          ),
        ],
      );

    await tester.pumpWidget(
      buildTestApp(api: api, settingsStore: settingsStore),
    );
    await tester.pumpAndSettle();
    await unlock(tester);

    await tester.tap(find.byKey(const Key('open-main-menu')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('open-settings')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('settings-open-language')));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('language-settings-screen')), findsOneWidget);

    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('language-settings-screen')), findsNothing);
    expect(find.byKey(const Key('settings-screen')), findsOneWidget);
  });

  testWidgets('settings storage and data page saves file preferences', (
    tester,
  ) async {
    final settingsStore = MemoryAppSettingsStore();
    final fileDownloadService = FakeFileDownloadService(
      directory: '/tmp/default-downloads',
      chosenDirectory: '/tmp/custom-downloads',
    );
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        relays: const [
          RelaySummary(
            relayId: 'relay:seed',
            endpointCount: 1,
            endpoints: ['https://relay.seed'],
            capabilities: ['relay-forward', 'rendezvous', 'mailbox'],
            expiresAtMillis: 4000000000000,
          ),
        ],
      );

    await tester.pumpWidget(
      buildTestApp(
        api: api,
        settingsStore: settingsStore,
        fileDownloadService: fileDownloadService,
      ),
    );
    await tester.pumpAndSettle();
    await unlock(tester);

    await tester.tap(find.byKey(const Key('open-main-menu')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('open-settings')));
    await tester.pumpAndSettle();

    await tester.scrollUntilVisible(
      find.byKey(const Key('settings-open-storage-data')),
      120,
      scrollable: find.byType(Scrollable).last,
    );
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('settings-open-storage-data')), findsOneWidget);

    await tester.tap(find.byKey(const Key('settings-open-storage-data')));
    await tester.pumpAndSettle();

    expect(
      find.byKey(const Key('storage-data-settings-screen')),
      findsOneWidget,
    );
    expect(find.text('/tmp/default-downloads'), findsOneWidget);

    await tester.tap(find.byKey(const Key('storage-auto-downloads')));
    await tester.pumpAndSettle();

    expect(
      await settingsStore.load(),
      const AppSettingsSnapshot(automaticFileDownloads: false),
    );

    await tester.enterText(
      find.byKey(const Key('storage-auto-download-size-mb')),
      '25',
    );
    await tester.pumpAndSettle();

    expect(
      await settingsStore.load(),
      const AppSettingsSnapshot(
        automaticFileDownloads: false,
        maxAutomaticDownloadBytes: 25 * 1024 * 1024,
      ),
    );

    await tester.tap(find.byKey(const Key('storage-download-directory')));
    await tester.pumpAndSettle();

    expect(
      await settingsStore.load(),
      const AppSettingsSnapshot(
        automaticFileDownloads: false,
        maxAutomaticDownloadBytes: 25 * 1024 * 1024,
        downloadDirectory: '/tmp/custom-downloads',
      ),
    );
    expect(find.text('/tmp/custom-downloads'), findsOneWidget);
  });

  testWidgets('settings export status is transient and readable in dark mode', (
    tester,
  ) async {
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        relays: const [
          RelaySummary(
            relayId: 'relay:seed',
            endpointCount: 1,
            endpoints: ['https://relay.seed'],
            capabilities: ['relay-forward', 'rendezvous', 'mailbox'],
            expiresAtMillis: 4000000000000,
          ),
        ],
      );
    final fileService = FakeIdentityFileService();
    final settingsStore = MemoryAppSettingsStore(
      const AppSettingsSnapshot.dark(),
    );

    await tester.pumpWidget(
      buildTestApp(
        api: api,
        fileService: fileService,
        settingsStore: settingsStore,
      ),
    );
    await tester.pumpAndSettle();
    await unlock(tester);

    await tester.tap(find.byKey(const Key('open-main-menu')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('open-settings')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('settings-open-identity')));
    await tester.pumpAndSettle();

    await tester.enterText(
      find.byKey(const Key('settings-export-passphrase')),
      'correct horse battery staple',
    );
    await tester.pump();
    await tester.scrollUntilVisible(
      find.byKey(const Key('settings-export-identity')),
      120,
      scrollable: identitySettingsScrollable(),
    );
    await tester.ensureVisible(
      find.byKey(const Key('settings-export-identity')),
    );
    await tester.pump();
    await tester.tap(find.byKey(const Key('settings-export-identity')));
    await tester.pumpAndSettle();

    await tester.pageBack();
    await tester.pumpAndSettle();
    await tester.pageBack();
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('main-shell-screen')), findsOneWidget);
    expect(find.text('Profile file saved'), findsOneWidget);
    expect(
      tester.widget<Text>(find.text('Profile file saved')).style?.color,
      isNotNull,
    );

    await tester.pump(const Duration(seconds: 3));
    await tester.pump();

    expect(find.text('Profile file saved'), findsNothing);
  });

  testWidgets('settings language page switches app to Russian', (tester) async {
    final settingsStore = MemoryAppSettingsStore();
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        relays: const [
          RelaySummary(
            relayId: 'relay:seed',
            endpointCount: 1,
            endpoints: ['https://relay.seed'],
            capabilities: ['relay-forward', 'rendezvous', 'mailbox'],
            expiresAtMillis: 4000000000000,
          ),
        ],
      );

    await tester.pumpWidget(
      buildTestApp(api: api, settingsStore: settingsStore),
    );
    await tester.pumpAndSettle();
    await unlock(tester);

    await tester.tap(find.byKey(const Key('open-main-menu')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('open-settings')));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('settings-open-language')), findsOneWidget);
    expect(find.text('Language'), findsOneWidget);

    await tester.tap(find.byKey(const Key('settings-open-language')));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('language-settings-screen')), findsOneWidget);
    expect(find.text('English'), findsOneWidget);
    expect(find.text('Русский'), findsOneWidget);

    await tester.tap(find.byKey(const Key('language-ru')));
    await tester.pumpAndSettle();

    expect(
      await settingsStore.load(),
      const AppSettingsSnapshot(languageCode: 'ru'),
    );
    expect(find.text('Язык'), findsWidgets);

    await tester.tap(find.byType(BackButton));
    await tester.pumpAndSettle();

    expect(find.text('Настройки'), findsOneWidget);
    expect(find.text('Профиль'), findsOneWidget);
    expect(
      find.text('Отображаемое имя, публичный ключ, экспорт'),
      findsOneWidget,
    );
    expect(find.text('Узлы сети'), findsOneWidget);
    expect(find.text('Приглашение'), findsOneWidget);
    expect(
      find.text('QR-код, текст приглашения, копирование и отправка'),
      findsOneWidget,
    );

    await tester.tap(find.byKey(const Key('settings-open-network-nodes')));
    await tester.pumpAndSettle();

    expect(
      find.byKey(const Key('network-node-settings-screen')),
      findsOneWidget,
    );
    expect(find.text('Узлы сети'), findsWidgets);
    expect(find.text('Восстановление'), findsOneWidget);
    expect(find.text('Доступен'), findsOneWidget);
    expect(find.textContaining('4000000000000'), findsNothing);
    expect(find.text('Ссылка на узел сети'), findsOneWidget);
    expect(find.text('Добавить узел по ссылке или QR'), findsOneWidget);
  });

  testWidgets('settings logout warns before removing local profile', (
    tester,
  ) async {
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        relays: const [
          RelaySummary(
            relayId: 'relay:seed',
            endpointCount: 1,
            endpoints: ['https://relay.seed'],
            capabilities: ['relay-forward', 'rendezvous', 'mailbox'],
            expiresAtMillis: 4000000000000,
          ),
        ],
      );

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);

    await tester.tap(find.byKey(const Key('open-main-menu')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('open-settings')));
    await tester.pumpAndSettle();

    await tester.scrollUntilVisible(
      find.byKey(const Key('settings-logout')),
      200,
    );
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('settings-logout')));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('logout-warning-dialog')), findsOneWidget);
    expect(find.textContaining('If you have not exported'), findsOneWidget);

    await tester.tap(find.byKey(const Key('cancel-logout')));
    await tester.pumpAndSettle();
    expect(api.resetCount, 0);
    expect(find.byKey(const Key('settings-screen')), findsOneWidget);

    await tester.scrollUntilVisible(
      find.byKey(const Key('settings-logout')),
      200,
    );
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('settings-logout')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('confirm-logout')));
    await tester.pumpAndSettle();

    expect(api.resetCount, 1);
    expect(find.byKey(const Key('settings-screen')), findsNothing);
    expect(find.byKey(const Key('identity-gate-screen')), findsOneWidget);
  });

  testWidgets('logout clears quick unlock secret and settings', (tester) async {
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        relays: const [
          RelaySummary(
            relayId: 'relay:seed',
            endpointCount: 1,
            endpoints: ['https://relay.seed'],
            capabilities: ['relay-forward', 'rendezvous', 'mailbox'],
            expiresAtMillis: 4000000000000,
          ),
        ],
      );
    final quickUnlockService = FakeQuickUnlockService(supported: true)
      ..passphrase = 'correct horse battery staple';
    final settingsStore = MemoryAppSettingsStore(
      const AppSettingsSnapshot(
        quickUnlockEnabled: true,
        quickUnlockPromptDismissed: true,
      ),
    );

    await tester.pumpWidget(
      buildTestApp(
        api: api,
        quickUnlockService: quickUnlockService,
        settingsStore: settingsStore,
      ),
    );
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('main-shell-screen')), findsOneWidget);

    await tester.tap(find.byKey(const Key('open-main-menu')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('open-settings')));
    await tester.pumpAndSettle();

    await tester.scrollUntilVisible(
      find.byKey(const Key('settings-logout')),
      200,
    );
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('settings-logout')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('confirm-logout')));
    await tester.pumpAndSettle();

    expect(api.resetCount, 1);
    expect(quickUnlockService.deleteCount, 1);

    final restored = await settingsStore.load();
    expect(restored.quickUnlockEnabled, isFalse);
    expect(restored.quickUnlockPromptDismissed, isFalse);
    expect(find.byKey(const Key('settings-screen')), findsNothing);
    expect(find.byKey(const Key('identity-gate-screen')), findsOneWidget);
  });

  testWidgets('logout clears background unlock secret', (tester) async {
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        relays: const [
          RelaySummary(
            relayId: 'relay:seed',
            endpointCount: 1,
            endpoints: ['https://relay.seed'],
            capabilities: ['relay-forward', 'rendezvous', 'mailbox'],
            expiresAtMillis: 4000000000000,
          ),
        ],
      );
    final backgroundUnlockService = MemoryBackgroundUnlockService()
      ..passphrase = 'secret';

    await tester.pumpWidget(
      buildTestApp(api: api, backgroundUnlockService: backgroundUnlockService),
    );
    await tester.pumpAndSettle();
    await unlock(tester);

    await tester.tap(find.byKey(const Key('open-main-menu')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('open-settings')));
    await tester.pumpAndSettle();

    await tester.scrollUntilVisible(
      find.byKey(const Key('settings-logout')),
      200,
    );
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('settings-logout')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('confirm-logout')));
    await tester.pumpAndSettle();

    expect(api.resetCount, 1);
    expect(backgroundUnlockService.passphrase, isNull);
    expect(backgroundUnlockService.deleteCount, greaterThanOrEqualTo(1));
  });

  testWidgets(
    'logout still exits to identity gate when quick unlock cleanup delete fails',
    (tester) async {
      final api = FakeHognetApi(hasIdentityVault: true)
        ..seedBootstrap(
          relays: const [
            RelaySummary(
              relayId: 'relay:seed',
              endpointCount: 1,
              endpoints: ['https://relay.seed'],
              capabilities: ['relay-forward', 'rendezvous', 'mailbox'],
              expiresAtMillis: 4000000000000,
            ),
          ],
        );
      final quickUnlockService = FakeQuickUnlockService(
        supported: true,
        deleteShouldFail: true,
      )..passphrase = 'correct horse battery staple';
      final settingsStore = MemoryAppSettingsStore(
        const AppSettingsSnapshot(
          quickUnlockEnabled: true,
          quickUnlockPromptDismissed: true,
        ),
      );

      await tester.pumpWidget(
        buildTestApp(
          api: api,
          quickUnlockService: quickUnlockService,
          settingsStore: settingsStore,
        ),
      );
      await tester.pumpAndSettle();

      expect(find.byKey(const Key('main-shell-screen')), findsOneWidget);

      await tester.tap(find.byKey(const Key('open-main-menu')));
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const Key('open-settings')));
      await tester.pumpAndSettle();

      await tester.scrollUntilVisible(
        find.byKey(const Key('settings-logout')),
        200,
      );
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const Key('settings-logout')));
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const Key('confirm-logout')));
      await tester.pumpAndSettle();

      expect(tester.takeException(), isNull);
      expect(api.resetCount, 1);
      expect(quickUnlockService.deleteCount, 1);
      expect(find.byKey(const Key('settings-screen')), findsNothing);
      expect(find.byKey(const Key('identity-gate-screen')), findsOneWidget);
    },
  );
}
