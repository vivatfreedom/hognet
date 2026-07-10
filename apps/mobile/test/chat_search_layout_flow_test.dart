import 'dart:async';

// ignore: depend_on_referenced_packages
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:flutter_chat_ui/flutter_chat_ui.dart' as chat_ui;
import 'package:hognet_mobile/src/app_settings.dart';
import 'package:hognet_mobile/src/hognet_api.dart';
// ignore: depend_on_referenced_packages

import 'support/hognet_test_harness.dart';

void main() {
  testWidgets('mailbox sync refreshes active chat summaries', (tester) async {
    final foregroundService = FakeForegroundMailboxService();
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
        messages: const [
          ChatMessageSummary(
            messageId: 'message:reacted-remotely',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'react to me',
            createdAtMillis: 50,
            isOutgoing: false,
          ),
        ],
      );

    await tester.pumpWidget(
      buildTestApp(api: api, foregroundMailboxService: foregroundService),
    );
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    expect(
      find.byKey(
        const Key('message-reaction-chip-message:reacted-remotely-thumbs_up'),
      ),
      findsNothing,
    );

    api
      ..syncMailboxSummaryToReturn = const MailboxSyncSummary(
        receivedMessages: 0,
        joinAcks: 0,
        acknowledgedMessages: 1,
      )
      ..seedMessages(const [
        ChatMessageSummary(
          messageId: 'message:reacted-remotely',
          senderUserId: 'user:friend',
          recipientUserId: 'user:fake',
          text: 'react to me',
          createdAtMillis: 50,
          isOutgoing: false,
          reactions: [
            ChatReactionSummary(
              reactionKey: 'thumbs_up',
              emoji: '👍',
              count: 1,
              reactedByMe: false,
              userIds: ['user:friend'],
            ),
          ],
        ),
      ]);

    await foregroundService.triggerSyncRequest();
    await tester.pumpAndSettle();

    expect(
      find.byKey(
        const Key('message-reaction-chip-message:reacted-remotely-thumbs_up'),
      ),
      findsOneWidget,
    );
  });

  testWidgets('chat page load syncs mailbox through session dispatcher', (
    tester,
  ) async {
    final foregroundService = FakeForegroundMailboxService();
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
      buildTestApp(api: api, foregroundMailboxService: foregroundService),
    );
    await tester.pumpAndSettle();
    await unlock(tester);

    api
      ..syncMailboxCount = 0
      ..listChatMessagePageCount = 0
      ..listChatMessagePageSyncMailboxValues.clear();

    await tester.tap(find.text('Friend').first);
    for (
      var pumpCount = 0;
      api.listChatMessagePageCount == 0 && pumpCount < 20;
      pumpCount += 1
    ) {
      await tester.pump(const Duration(milliseconds: 10));
    }

    expect(api.syncMailboxCount, greaterThan(0));
    expect(api.listChatMessagePageSyncMailboxValues, isNotEmpty);
    expect(api.listChatMessagePageSyncMailboxValues, everyElement(isFalse));
  });

  testWidgets('invite created status clears after returning to main shell', (
    tester,
  ) async {
    final api = FakeHognetApi(hasIdentityVault: true);

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await addRelayFromBootstrap(tester);

    await tester.tap(find.byKey(const Key('open-invite-from-empty')));
    await tester.pumpAndSettle();
    await tester.tap(find.byType(BackButton));
    await tester.pumpAndSettle();

    expect(find.text('Invite created.'), findsOneWidget);

    await tester.pump(const Duration(seconds: 4));
    await tester.pump();

    expect(find.text('Invite created.'), findsNothing);
  });

  testWidgets('contact list shows unread count and latest message preview', (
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
            unreadCount: 7,
            lastMessageText: 'read me later',
            lastMessageAtMillis: 42,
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

    expect(find.text('read me later'), findsOneWidget);
    expect(find.byKey(const Key('unread-badge')), findsOneWidget);
    expect(find.text('7'), findsOneWidget);
  });

  testWidgets('chat selecting contact opens chat screen', (tester) async {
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

    expect(find.byKey(const Key('chat-screen')), findsOneWidget);
    expect(find.byKey(const Key('back-to-chat-list')), findsNothing);
    expect(find.byKey(const Key('open-main-menu')), findsOneWidget);
    expect(api.listChatMessagePageCount, greaterThan(0));
    expect(api.listChatMessagesCount, 0);
    expect(api.sendPresenceUpdateCount, 1);
    expect(api.sentPresenceContactUserId, 'user:friend');
    expect(api.sentPresenceLastSeenAtMillis, api.sentPresenceNowMillis);
    expect(
      api.sentPresenceOnlineUntilMillis! - api.sentPresenceNowMillis!,
      30_000,
    );
  });

  testWidgets('opening a contact marks loaded messages read', (tester) async {
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        contacts: const [
          ContactSummary(
            userId: 'user:friend',
            displayName: 'Friend',
            publicKey: [1, 2, 3],
            encryptionPublicKey: [4, 5, 6],
            unreadCount: 2,
            lastMessageText: 'newer',
            lastMessageAtMillis: 70,
            lastMessageId: 'message:newer',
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
            messageId: 'message:older',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'older',
            createdAtMillis: 50,
            isOutgoing: false,
          ),
          ChatMessageSummary(
            messageId: 'message:newer',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'newer',
            createdAtMillis: 70,
            isOutgoing: false,
          ),
        ],
      );

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.pumpAndSettle();

    expect(api.markConversationReadCount, 0);

    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    expect(api.markConversationReadCount, 1);
    expect(api.markedConversationReadLocalUserId, 'user:fake');
    expect(api.markedConversationReadContactUserId, 'user:friend');
    expect(api.markedConversationReadAtMillis, 70);
  });

  testWidgets('desktop chat split resizes persists and resets', (tester) async {
    await withTargetPlatform(TargetPlatform.linux, () async {
      setSurfaceSize(tester, const Size(1200, 800));
      final settingsStore = MemoryAppSettingsStore(
        const AppSettingsSnapshot(chatSidebarWidth: 360),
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
        );

      await tester.pumpWidget(
        buildTestApp(api: api, settingsStore: settingsStore),
      );
      await tester.pumpAndSettle();
      await unlock(tester);

      expect(chatSidebarPaneWidth(tester), 360);
      expect(
        tester.getSize(find.byKey(const Key('chat-split-resizer'))).width,
        16,
      );

      await tester.drag(
        find.byKey(const Key('chat-split-resizer')),
        const Offset(80, 0),
      );
      await tester.pumpAndSettle();

      expect(chatSidebarPaneWidth(tester), 420);
      expect((await settingsStore.load()).chatSidebarWidth, 420);

      await tester.tap(find.byKey(const Key('chat-split-resizer')));
      await tester.pump(const Duration(milliseconds: 100));
      await tester.tap(find.byKey(const Key('chat-split-resizer')));
      await tester.pumpAndSettle();

      expect(chatSidebarPaneWidth(tester), 300);
      expect((await settingsStore.load()).chatSidebarWidth, 300);
    });
  });

  testWidgets('desktop chat split keeps up with continuous drag updates', (
    tester,
  ) async {
    await withTargetPlatform(TargetPlatform.linux, () async {
      setSurfaceSize(tester, const Size(1200, 800));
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

      final gesture = await tester.startGesture(
        tester.getCenter(find.byKey(const Key('chat-split-resizer'))),
      );
      await gesture.moveBy(const Offset(200, 0));
      await gesture.moveBy(const Offset(200, 0));
      await gesture.moveBy(const Offset(200, 0));
      await gesture.moveBy(const Offset(200, 0));
      await gesture.up();
      await tester.pumpAndSettle();

      expect(chatSidebarPaneWidth(tester), 720);
    });
  });

  testWidgets('chat shows skeletons while initial messages load', (
    tester,
  ) async {
    final loadGate = Completer<void>();
    final api = FakeHognetApi(hasIdentityVault: true)
      ..listChatMessagePageGate = loadGate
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
    await tester.pump();

    for (
      var pumpCount = 0;
      api.listChatMessagePageCount == 0 && pumpCount < 20;
      pumpCount += 1
    ) {
      await tester.pump(const Duration(milliseconds: 10));
    }

    expect(api.listChatMessagePageCount, 1);
    expect(find.byKey(const Key('chat-loading-skeleton')), findsOneWidget);
    expect(find.text('No messages yet'), findsNothing);

    loadGate.complete();
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('chat-loading-skeleton')), findsNothing);
    expect(find.text('No messages yet'), findsOneWidget);
  });

  testWidgets(
    'chat search opens sidebar search filtered to the selected chat',
    (tester) async {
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
          messages: const [
            ChatMessageSummary(
              messageId: 'message:older',
              senderUserId: 'user:friend',
              recipientUserId: 'user:fake',
              text: 'older context',
              createdAtMillis: 10,
              isOutgoing: false,
            ),
            ChatMessageSummary(
              messageId: 'message:target',
              senderUserId: 'user:friend',
              recipientUserId: 'user:fake',
              text: 'target relay marker',
              createdAtMillis: 20,
              isOutgoing: false,
            ),
            ChatMessageSummary(
              messageId: 'message:newer',
              senderUserId: 'user:fake',
              recipientUserId: 'user:friend',
              text: 'newer context',
              createdAtMillis: 30,
              isOutgoing: true,
            ),
          ],
        )
        ..searchResults = const [
          ChatMessageSearchResult(
            messageId: 'message:target',
            contactUserId: 'user:friend',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            createdAtMillis: 20,
            previewText: 'target relay marker',
          ),
        ];

      await tester.pumpWidget(buildTestApp(api: api));
      await tester.pumpAndSettle();
      await unlock(tester);
      await tester.tap(find.text('Friend').first);
      await tester.pumpAndSettle();

      await tester.tap(find.byKey(const Key('open-chat-search')));
      await tester.pumpAndSettle();

      expect(find.byKey(const Key('sidebar-chat-search')), findsOneWidget);
      expect(
        find.byKey(const Key('sidebar-chat-search-filter')),
        findsOneWidget,
      );
      expect(find.text('Friend'), findsWidgets);

      await tester.enterText(
        find.byKey(const Key('sidebar-chat-search-field')),
        'relay',
      );
      await tester.pumpAndSettle();
      await tester.tap(
        find.byKey(const Key('sidebar-chat-search-result-message:target')),
      );
      await tester.pumpAndSettle();

      expect(api.searchMessagesInConversationCount, greaterThan(0));
      expect(api.searchMessagesAcrossConversationsCount, 0);
      expect(api.listChatMessageWindowCount, greaterThan(0));
      expect(find.byKey(const Key('sidebar-chat-search')), findsOneWidget);
      expect(
        find.byKey(const Key('chat-message-message:target')),
        findsOneWidget,
      );
    },
  );

  testWidgets('ctrl f opens sidebar search scoped to the selected chat', (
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

    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.keyF);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('sidebar-chat-search')), findsOneWidget);
    expect(find.byKey(const Key('sidebar-chat-search-filter')), findsOneWidget);
    expect(find.byKey(const Key('sidebar-chat-search-field')), findsOneWidget);
  });

  testWidgets(
    'escape closes sidebar search and returns focus to chat composer',
    (tester) async {
      await withTargetPlatform(TargetPlatform.linux, () async {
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
        await tester.tap(find.byKey(const Key('open-chat-search')));
        await tester.pumpAndSettle();

        expect(find.byKey(const Key('sidebar-chat-search')), findsOneWidget);

        await tester.sendKeyEvent(LogicalKeyboardKey.escape);
        await tester.pumpAndSettle();

        expect(find.byKey(const Key('sidebar-chat-search')), findsNothing);
        expect(find.byKey(const Key('chat-screen')), findsOneWidget);

        final composerField = tester.widget<TextField>(
          find.byKey(const Key('chat-composer-field')),
        );
        expect(composerField.focusNode?.hasFocus, isTrue);
      });
    },
  );

  testWidgets(
    'desktop chat composer keeps focus unless sidebar search is active',
    (tester) async {
      await withTargetPlatform(TargetPlatform.linux, () async {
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

        TextField composerField = tester.widget(
          find.byKey(const Key('chat-composer-field')),
        );
        expect(composerField.focusNode?.hasFocus, isTrue);

        await tester.tap(find.byKey(const Key('open-chat-search')));
        await tester.pumpAndSettle();

        final searchField = tester.widget<TextField>(
          find.byKey(const Key('sidebar-chat-search-field')),
        );
        composerField = tester.widget(
          find.byKey(const Key('chat-composer-field')),
        );
        expect(searchField.focusNode?.hasFocus, isTrue);
        expect(composerField.focusNode?.hasFocus, isFalse);

        await tester.tap(find.byKey(const Key('close-sidebar-chat-search')));
        await tester.pumpAndSettle();

        composerField = tester.widget(
          find.byKey(const Key('chat-composer-field')),
        );
        expect(composerField.focusNode?.hasFocus, isTrue);
      });
    },
  );

  testWidgets(
    'mobile hardware keyboard types into chat without composer focus',
    (tester) async {
      await withTargetPlatform(TargetPlatform.android, () async {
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

        TextField composerField = tester.widget(
          find.byKey(const Key('chat-composer-field')),
        );
        expect(composerField.focusNode?.hasFocus, isFalse);

        await tester.sendKeyEvent(LogicalKeyboardKey.keyH, character: 'h');
        await tester.sendKeyEvent(LogicalKeyboardKey.keyI, character: 'i');
        await tester.pump();

        composerField = tester.widget(
          find.byKey(const Key('chat-composer-field')),
        );
        expect(composerField.controller?.text, 'hi');
        expect(composerField.focusNode?.hasFocus, isFalse);
      });
    },
  );

  testWidgets('chat search highlight overrides existing parent highlight', (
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
        messages: const [
          ChatMessageSummary(
            messageId: 'message:notification',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'notification marker',
            createdAtMillis: 10,
            isOutgoing: false,
          ),
          ChatMessageSummary(
            messageId: 'message:search-target',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'local search marker',
            createdAtMillis: 20,
            isOutgoing: false,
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
          lastMessageText: 'notification marker',
          lastMessageAtMillis: 10,
          lastMessageId: 'message:notification',
        ),
      ]
      ..syncMailboxSummaryToReturn = const MailboxSyncSummary(
        receivedMessages: 1,
        joinAcks: 0,
        acknowledgedMessages: 0,
      )
      ..searchResults = const [
        ChatMessageSearchResult(
          messageId: 'message:search-target',
          contactUserId: 'user:friend',
          senderUserId: 'user:friend',
          recipientUserId: 'user:fake',
          createdAtMillis: 20,
          previewText: 'local search marker',
        ),
      ];

    await tester.pumpWidget(
      buildTestApp(api: api, notificationService: notifications),
    );
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.pumpAndSettle();

    notifications.tapLast();
    await tester.pumpAndSettle();

    dynamic notificationMessage = tester.widget(
      find.byKey(const Key('chat-message-message:notification')),
    );
    expect(notificationMessage.highlighted, isTrue);

    await tester.tap(find.byKey(const Key('open-chat-search')));
    await tester.pumpAndSettle();
    await tester.enterText(
      find.byKey(const Key('sidebar-chat-search-field')),
      'local',
    );
    await tester.pumpAndSettle();
    await tester.tap(
      find.byKey(const Key('sidebar-chat-search-result-message:search-target')),
    );
    await tester.pumpAndSettle();

    final dynamic searchTargetMessage = tester.widget(
      find.byKey(const Key('chat-message-message:search-target')),
    );
    notificationMessage = tester.widget(
      find.byKey(const Key('chat-message-message:notification')),
    );
    expect(searchTargetMessage.highlighted, isTrue);
    expect(notificationMessage.highlighted, isFalse);
    await tester.pump(const Duration(milliseconds: 300));
  });

  testWidgets('chat search result in same chat loads the next message window', (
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
        messages: List.generate(200, (index) {
          final number = index + 1;
          final padded = number.toString().padLeft(3, '0');
          return ChatMessageSummary(
            messageId: 'message:$padded',
            senderUserId: number.isEven ? 'user:fake' : 'user:friend',
            recipientUserId: number.isEven ? 'user:friend' : 'user:fake',
            text: switch (number) {
              10 => 'first same chat marker',
              90 => 'second same chat marker',
              _ => 'message $number',
            },
            createdAtMillis: number,
            isOutgoing: number.isEven,
          );
        }),
      )
      ..searchResults = const [
        ChatMessageSearchResult(
          messageId: 'message:010',
          contactUserId: 'user:friend',
          senderUserId: 'user:fake',
          recipientUserId: 'user:friend',
          createdAtMillis: 10,
          previewText: 'first same chat marker',
        ),
        ChatMessageSearchResult(
          messageId: 'message:090',
          contactUserId: 'user:friend',
          senderUserId: 'user:fake',
          recipientUserId: 'user:friend',
          createdAtMillis: 90,
          previewText: 'second same chat marker',
        ),
      ];

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('open-chat-search')));
    await tester.pumpAndSettle();
    await tester.enterText(
      find.byKey(const Key('sidebar-chat-search-field')),
      'same chat',
    );
    await tester.pumpAndSettle();

    await tester.tap(
      find.byKey(const Key('sidebar-chat-search-result-message:010')),
    );
    await tester.pumpAndSettle();

    expect(api.listChatMessageWindowMessageIds, contains('message:010'));
    expect(find.byKey(const Key('chat-message-message:010')), findsOneWidget);

    await tester.tap(
      find.byKey(const Key('sidebar-chat-search-result-message:090')),
    );
    await tester.pumpAndSettle();

    expect(api.listChatMessageWindowMessageIds, contains('message:090'));
    expect(find.byKey(const Key('chat-message-message:090')), findsOneWidget);
  });

  testWidgets('chat search result can restart highlight on the same message', (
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
        messages: const [
          ChatMessageSummary(
            messageId: 'message:target',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'repeat highlight marker',
            createdAtMillis: 20,
            isOutgoing: false,
          ),
        ],
      )
      ..searchResults = const [
        ChatMessageSearchResult(
          messageId: 'message:target',
          contactUserId: 'user:friend',
          senderUserId: 'user:friend',
          recipientUserId: 'user:fake',
          createdAtMillis: 20,
          previewText: 'repeat highlight marker',
        ),
      ];

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('open-chat-search')));
    await tester.pumpAndSettle();
    await tester.enterText(
      find.byKey(const Key('sidebar-chat-search-field')),
      'repeat',
    );
    await tester.pumpAndSettle();

    await tester.tap(
      find.byKey(const Key('sidebar-chat-search-result-message:target')),
    );
    await tester.pumpAndSettle();

    final dynamic firstHighlight = tester.widget(
      find.byKey(const Key('chat-message-message:target')),
    );

    await tester.tap(
      find.byKey(const Key('sidebar-chat-search-result-message:target')),
    );
    await tester.pumpAndSettle();

    final dynamic secondHighlight = tester.widget(
      find.byKey(const Key('chat-message-message:target')),
    );
    expect(
      secondHighlight.highlightRevision,
      greaterThan(firstHighlight.highlightRevision),
    );
  });

  testWidgets('global chat search stays open after selecting a result', (
    tester,
  ) async {
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        contacts: const [
          ContactSummary(
            userId: 'user:alpha',
            displayName: 'Alpha',
            publicKey: [1, 2, 3],
            encryptionPublicKey: [4, 5, 6],
          ),
          ContactSummary(
            userId: 'user:bravo',
            displayName: 'Bravo',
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
        messages: const [
          ChatMessageSummary(
            messageId: 'message:alpha',
            senderUserId: 'user:alpha',
            recipientUserId: 'user:fake',
            text: 'alpha message',
            createdAtMillis: 10,
            isOutgoing: false,
          ),
          ChatMessageSummary(
            messageId: 'message:bravo-target',
            senderUserId: 'user:bravo',
            recipientUserId: 'user:fake',
            text: 'bravo relay marker',
            createdAtMillis: 20,
            isOutgoing: false,
          ),
        ],
      )
      ..searchResults = const [
        ChatMessageSearchResult(
          messageId: 'message:bravo-target',
          contactUserId: 'user:bravo',
          senderUserId: 'user:bravo',
          recipientUserId: 'user:fake',
          createdAtMillis: 20,
          previewText: 'bravo relay marker',
        ),
      ];

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);

    await tester.tap(find.byKey(const Key('open-global-chat-search')));
    await tester.pumpAndSettle();
    await tester.enterText(
      find.byKey(const Key('sidebar-chat-search-field')),
      'relay',
    );
    await tester.pumpAndSettle();
    await tester.tap(
      find.byKey(const Key('sidebar-chat-search-result-message:bravo-target')),
    );
    await tester.pumpAndSettle();

    expect(api.searchMessagesAcrossConversationsCount, greaterThan(0));
    expect(api.listChatMessageWindowCount, greaterThan(0));
    expect(find.byKey(const Key('chat-screen')), findsOneWidget);
    expect(find.text('Bravo'), findsWidgets);
    expect(
      find.byKey(const Key('chat-message-message:bravo-target')),
      findsOneWidget,
    );
    expect(find.byKey(const Key('sidebar-chat-search')), findsOneWidget);
    expect(find.byKey(const Key('sidebar-chat-search-field')), findsOneWidget);

    final selected = tester.widget<ListTile>(
      find.byKey(const Key('sidebar-chat-search-result-message:bravo-target')),
    );
    expect(selected.selected, isTrue);

    await tester.tap(find.byKey(const Key('close-sidebar-chat-search')));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('sidebar-chat-search')), findsNothing);
    expect(find.byKey(const Key('open-global-chat-search')), findsOneWidget);
  });

  testWidgets('global chat search ignores stale highlighted window loads', (
    tester,
  ) async {
    final firstWindowGate = Completer<void>();
    final api = FakeHognetApi(hasIdentityVault: true)
      ..listChatMessageWindowGatesByMessageId['message:first-global'] =
          firstWindowGate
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
        messages: const [
          ChatMessageSummary(
            messageId: 'message:first-global',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'first global marker',
            createdAtMillis: 10,
            isOutgoing: false,
          ),
          ChatMessageSummary(
            messageId: 'message:second-global',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'second global marker',
            createdAtMillis: 20,
            isOutgoing: false,
          ),
        ],
      )
      ..searchResults = const [
        ChatMessageSearchResult(
          messageId: 'message:first-global',
          contactUserId: 'user:friend',
          senderUserId: 'user:friend',
          recipientUserId: 'user:fake',
          createdAtMillis: 10,
          previewText: 'first global marker',
        ),
        ChatMessageSearchResult(
          messageId: 'message:second-global',
          contactUserId: 'user:friend',
          senderUserId: 'user:friend',
          recipientUserId: 'user:fake',
          createdAtMillis: 20,
          previewText: 'second global marker',
        ),
      ];

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);

    await tester.tap(find.byKey(const Key('open-global-chat-search')));
    await tester.pumpAndSettle();
    await tester.enterText(
      find.byKey(const Key('sidebar-chat-search-field')),
      'global',
    );
    await tester.pumpAndSettle();
    await tester.tap(
      find.byKey(const Key('sidebar-chat-search-result-message:first-global')),
    );

    for (
      var pumpCount = 0;
      !api.listChatMessageWindowMessageIds.contains('message:first-global') &&
          pumpCount < 20;
      pumpCount += 1
    ) {
      await tester.pump(const Duration(milliseconds: 10));
    }
    expect(
      api.listChatMessageWindowMessageIds,
      contains('message:first-global'),
    );

    await tester.tap(
      find.byKey(const Key('sidebar-chat-search-result-message:second-global')),
    );
    await tester.pumpAndSettle();

    dynamic firstMessage = tester.widget(
      find.byKey(const Key('chat-message-message:first-global')),
    );
    dynamic secondMessage = tester.widget(
      find.byKey(const Key('chat-message-message:second-global')),
    );
    expect(firstMessage.highlighted, isFalse);
    expect(secondMessage.highlighted, isTrue);

    firstWindowGate.complete();
    await tester.pumpAndSettle();

    firstMessage = tester.widget(
      find.byKey(const Key('chat-message-message:first-global')),
    );
    secondMessage = tester.widget(
      find.byKey(const Key('chat-message-message:second-global')),
    );
    expect(firstMessage.highlighted, isFalse);
    expect(secondMessage.highlighted, isTrue);
    await tester.pump(const Duration(milliseconds: 300));
  });

  testWidgets(
    'highlighted search window disables automatic scroll to chat end',
    (tester) async {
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
          messages: List.generate(120, (index) {
            final number = index + 1;
            return ChatMessageSummary(
              messageId: 'message:${number.toString().padLeft(3, '0')}',
              senderUserId: number.isEven ? 'user:fake' : 'user:friend',
              recipientUserId: number.isEven ? 'user:friend' : 'user:fake',
              text: number == 10 ? 'old relay marker' : 'message $number',
              createdAtMillis: number,
              isOutgoing: number.isEven,
            );
          }),
        )
        ..searchResults = const [
          ChatMessageSearchResult(
            messageId: 'message:010',
            contactUserId: 'user:friend',
            senderUserId: 'user:fake',
            recipientUserId: 'user:friend',
            createdAtMillis: 10,
            previewText: 'old relay marker',
          ),
        ];

      await tester.pumpWidget(buildTestApp(api: api));
      await tester.pumpAndSettle();
      await unlock(tester);
      await tester.tap(find.byKey(const Key('open-global-chat-search')));
      await tester.pumpAndSettle();
      await tester.enterText(
        find.byKey(const Key('sidebar-chat-search-field')),
        'relay',
      );
      await tester.pumpAndSettle();
      await tester.tap(
        find.byKey(const Key('sidebar-chat-search-result-message:010')),
      );
      await tester.pumpAndSettle();

      final list = tester.widget<chat_ui.ChatAnimatedList>(
        find.byType(chat_ui.ChatAnimatedList),
      );
      expect(list.initialScrollToEndMode, chat_ui.InitialScrollToEndMode.none);
      expect(list.shouldScrollToEndWhenAtBottom, isFalse);
      expect(list.paginationThreshold, 0.01);
      expect(list.topPadding, greaterThanOrEqualTo(72));
    },
  );

  testWidgets('highlighted search result is padded below the chat header', (
    tester,
  ) async {
    setSurfaceSize(tester, const Size(1280, 720));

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
        messages: List.generate(200, (index) {
          final number = index + 1;
          final padded = number.toString().padLeft(3, '0');
          return ChatMessageSummary(
            messageId: 'message:$padded',
            senderUserId: number.isEven ? 'user:fake' : 'user:friend',
            recipientUserId: number.isEven ? 'user:friend' : 'user:fake',
            text: number == 90 ? 'padded highlight marker' : 'message $number',
            createdAtMillis: number,
            isOutgoing: number.isEven,
          );
        }),
      )
      ..searchResults = const [
        ChatMessageSearchResult(
          messageId: 'message:090',
          contactUserId: 'user:friend',
          senderUserId: 'user:fake',
          recipientUserId: 'user:friend',
          createdAtMillis: 90,
          previewText: 'padded highlight marker',
        ),
      ];

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.byKey(const Key('open-global-chat-search')));
    await tester.pumpAndSettle();
    await tester.enterText(
      find.byKey(const Key('sidebar-chat-search-field')),
      'padded',
    );
    await tester.pumpAndSettle();
    await tester.tap(
      find.byKey(const Key('sidebar-chat-search-result-message:090')),
    );
    await tester.pumpAndSettle();

    final chatTop = tester.getTopLeft(find.byKey(const Key('chat-screen'))).dy;
    final messageTop = tester
        .getTopLeft(find.byKey(const Key('chat-message-message:090')))
        .dy;

    expect(messageTop - chatTop, greaterThanOrEqualTo(220));
  });

  testWidgets('chat opens long history at the newest messages', (tester) async {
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
        messages: List.generate(160, (index) {
          final number = index + 1;
          return ChatMessageSummary(
            messageId: 'message:${number.toString().padLeft(3, '0')}',
            senderUserId: number.isEven ? 'user:fake' : 'user:friend',
            recipientUserId: number.isEven ? 'user:friend' : 'user:fake',
            text: 'history message $number',
            createdAtMillis: number,
            isOutgoing: number.isEven,
          );
        }),
      );

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    final scrollableState = tester.state<ScrollableState>(
      find
          .descendant(
            of: find.byKey(const Key('chat-screen')),
            matching: find.byType(Scrollable),
          )
          .last,
    );
    final position = scrollableState.position;
    expect(position.pixels, closeTo(position.maxScrollExtent, 1));
  });

  testWidgets(
    'reselecting chat after search window returns to newest messages',
    (tester) async {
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
          messages: List.generate(200, (index) {
            final number = index + 1;
            final padded = number.toString().padLeft(3, '0');
            return ChatMessageSummary(
              messageId: 'message:$padded',
              senderUserId: number.isEven ? 'user:fake' : 'user:friend',
              recipientUserId: number.isEven ? 'user:friend' : 'user:fake',
              text: number == 10
                  ? 'old search marker'
                  : 'history message $number',
              createdAtMillis: number,
              isOutgoing: number.isEven,
            );
          }),
        )
        ..searchResults = const [
          ChatMessageSearchResult(
            messageId: 'message:010',
            contactUserId: 'user:friend',
            senderUserId: 'user:fake',
            recipientUserId: 'user:friend',
            createdAtMillis: 10,
            previewText: 'old search marker',
          ),
        ];

      await tester.pumpWidget(buildTestApp(api: api));
      await tester.pumpAndSettle();
      await unlock(tester);
      await tester.tap(find.text('Friend').first);
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const Key('open-chat-search')));
      await tester.pumpAndSettle();
      await tester.enterText(
        find.byKey(const Key('sidebar-chat-search-field')),
        'old search',
      );
      await tester.pumpAndSettle();
      await tester.tap(
        find.byKey(const Key('sidebar-chat-search-result-message:010')),
      );
      await tester.pumpAndSettle();

      expect(find.byKey(const Key('chat-message-message:010')), findsOneWidget);

      await tester.tap(find.byKey(const Key('close-sidebar-chat-search')));
      await tester.pumpAndSettle();
      await tester.tap(find.text('Friend').first);
      await tester.pumpAndSettle();

      expect(find.byKey(const Key('chat-message-message:200')), findsOneWidget);
    },
  );

  testWidgets('compact layout navigates between chat list and chat', (
    tester,
  ) async {
    setSurfaceSize(tester, const Size(420, 900));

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

    expect(find.byKey(const Key('open-main-menu')), findsOneWidget);
    expect(find.byKey(const Key('chat-screen')), findsNothing);
    expect(find.text('Friend'), findsOneWidget);

    await tester.tap(find.text('Friend'));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('chat-screen')), findsOneWidget);
    expect(find.byKey(const Key('back-to-chat-list')), findsOneWidget);
    expect(find.byKey(const Key('open-main-menu')), findsNothing);

    await tester.tap(find.byKey(const Key('back-to-chat-list')));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('open-main-menu')), findsOneWidget);
    expect(find.byKey(const Key('chat-screen')), findsNothing);
    expect(find.text('Friend'), findsOneWidget);
  });

  testWidgets('compact chat search opens immediately and closes back to chat', (
    tester,
  ) async {
    setSurfaceSize(tester, const Size(420, 900));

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

    expect(find.byKey(const Key('chat-screen')), findsOneWidget);
    expect(find.byKey(const Key('sidebar-chat-search')), findsNothing);

    await tester.tap(find.byKey(const Key('open-chat-search')));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('sidebar-chat-search')), findsOneWidget);
    expect(find.byKey(const Key('sidebar-chat-search-filter')), findsOneWidget);
    expect(find.byKey(const Key('chat-screen')), findsNothing);

    await tester.tap(find.byKey(const Key('close-sidebar-chat-search')));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('sidebar-chat-search')), findsNothing);
    expect(find.byKey(const Key('chat-screen')), findsOneWidget);
    expect(find.byKey(const Key('back-to-chat-list')), findsOneWidget);
  });

  testWidgets('compact chat search keeps active voice player visible', (
    tester,
  ) async {
    setSurfaceSize(tester, const Size(420, 900));

    const transfer = FileTransferSummary(
      transferId: 'transfer:local-voice',
      messageId: 'message:local-voice',
      contactUserId: 'user:friend',
      direction: 'incoming',
      status: 'ready',
      presentation: 'voice',
      totalSize: 4096,
      createdAtMillis: 50,
      readyAtMillis: 60,
      expiresAtMillis: 4000000000000,
      files: [
        FileItemSummary(
          fileId: 'file:local-voice',
          fileName: 'voice-message.m4a',
          mimeType: 'audio/mp4',
          presentation: 'voice',
          size: 4096,
          localPath: '/tmp/voice-message.m4a',
          status: 'ready',
          voiceDurationMillis: 4200,
          voiceWaveform: [0, 128, 255],
        ),
      ],
    );
    final playbackService = FakeVoicePlaybackService();
    final settingsStore = MemoryAppSettingsStore();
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
        messages: const [
          ChatMessageSummary(
            messageId: 'message:local-voice',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'File: voice-message.m4a',
            createdAtMillis: 50,
            isOutgoing: false,
            fileTransfer: transfer,
          ),
        ],
      );

    await tester.pumpWidget(
      buildTestApp(
        api: api,
        settingsStore: settingsStore,
        voicePlaybackService: playbackService,
      ),
    );
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('voice-play-file:local-voice')));
    await tester.pump();

    expect(find.byKey(const Key('media-now-playing-bar')), findsOneWidget);

    await tester.tap(find.byKey(const Key('open-chat-search')));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('sidebar-chat-search')), findsOneWidget);
    expect(find.byKey(const Key('media-now-playing-bar')), findsOneWidget);

    await tester.pumpWidget(const SizedBox.shrink());
    await tester.pump(const Duration(milliseconds: 300));
  });

  testWidgets('compact chat search result opens the selected chat', (
    tester,
  ) async {
    setSurfaceSize(tester, const Size(420, 900));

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
        messages: const [
          ChatMessageSummary(
            messageId: 'message:target',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'mobile search marker',
            createdAtMillis: 20,
            isOutgoing: false,
          ),
        ],
      )
      ..searchResults = const [
        ChatMessageSearchResult(
          messageId: 'message:target',
          contactUserId: 'user:friend',
          senderUserId: 'user:friend',
          recipientUserId: 'user:fake',
          createdAtMillis: 20,
          previewText: 'mobile search marker',
        ),
      ];

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('open-chat-search')));
    await tester.pumpAndSettle();
    await tester.enterText(
      find.byKey(const Key('sidebar-chat-search-field')),
      'mobile',
    );
    await tester.pumpAndSettle();
    await tester.tap(
      find.byKey(const Key('sidebar-chat-search-result-message:target')),
    );
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('sidebar-chat-search')), findsNothing);
    expect(find.byKey(const Key('chat-screen')), findsOneWidget);
    expect(
      find.byKey(const Key('chat-message-message:target')),
      findsOneWidget,
    );

    await tester.tap(find.byKey(const Key('back-to-chat-list')));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('sidebar-chat-search')), findsOneWidget);
    final searchField = tester.widget<TextField>(
      find.byKey(const Key('sidebar-chat-search-field')),
    );
    expect(searchField.controller?.text, 'mobile');
    expect(
      find.byKey(const Key('sidebar-chat-search-result-message:target')),
      findsOneWidget,
    );
  });

  testWidgets('compact layout system back returns from chat to chat list', (
    tester,
  ) async {
    setSurfaceSize(tester, const Size(420, 900));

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
    await tester.tap(find.text('Friend'));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('chat-screen')), findsOneWidget);

    await tester.binding.handlePopRoute();
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('open-main-menu')), findsOneWidget);
    expect(find.byKey(const Key('chat-screen')), findsNothing);
    expect(find.text('Friend'), findsOneWidget);
  });
}
