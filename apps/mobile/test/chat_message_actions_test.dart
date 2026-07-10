// ignore: depend_on_referenced_packages
import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:flutter_chat_ui/flutter_chat_ui.dart' as chat_ui;
import 'package:hognet_mobile/src/app_settings.dart';
import 'package:hognet_mobile/src/attachment_file_service.dart';
import 'package:hognet_mobile/src/hognet_api.dart';
import 'package:hognet_mobile/src/widgets/delete_snap_effect.dart';
// ignore: depend_on_referenced_packages

import 'support/hognet_test_harness.dart';

void main() {
  testWidgets('chat message context menu copies message text', (tester) async {
    final clipboard = ClipboardSpy()..install();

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
            messageId: 'message:copy',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'copy this message',
            createdAtMillis: 50,
            isOutgoing: false,
          ),
        ],
      );

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    await tester.longPress(find.byKey(const Key('chat-message-message:copy')));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Copy'));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 300));

    expect(clipboard.text, 'copy this message');
    expect(find.text('Message copied.'), findsOneWidget);
  });

  testWidgets('mobile tap on text message opens context menu', (tester) async {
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
          messages: const [
            ChatMessageSummary(
              messageId: 'message:mobile-tap-menu',
              senderUserId: 'user:friend',
              recipientUserId: 'user:fake',
              text: 'tap me for menu',
              createdAtMillis: 50,
              isOutgoing: false,
            ),
          ],
        );

      await tester.pumpWidget(buildTestApp(api: api));
      await tester.pumpAndSettle();
      await unlock(tester);
      await tester.tap(find.text('Friend').first);
      await tester.pumpAndSettle();

      await tester.tap(
        find.byKey(const Key('chat-message-message:mobile-tap-menu')),
      );
      await tester.pump(kDoubleTapTimeout + const Duration(milliseconds: 50));
      await tester.pumpAndSettle();

      expect(find.text('Copy'), findsOneWidget);
      expect(
        find.byKey(
          const Key('message-reaction-message:mobile-tap-menu-thumbs_up'),
        ),
        findsOneWidget,
      );
    });
  });

  testWidgets('context menu exposes Forward for chat message', (tester) async {
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        contacts: const [
          ContactSummary(
            userId: 'user:friend',
            displayName: 'Friend',
            publicKey: [1],
            encryptionPublicKey: [2],
          ),
        ],
        messages: const [
          ChatMessageSummary(
            messageId: 'message:forward-source',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'forward me',
            createdAtMillis: 1,
            isOutgoing: false,
          ),
        ],
      );

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    await tester.longPress(
      find.byKey(const Key('chat-message-message:forward-source')),
    );
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('message-action-forward')), findsOneWidget);
  });

  testWidgets('context_menu_exposes_edit_for_own_text_and_caption', (
    tester,
  ) async {
    final transfer = FileTransferSummary(
      transferId: 'transfer:edit-caption-menu',
      messageId: 'message:edit-caption-menu',
      contactUserId: 'user:friend',
      direction: 'outgoing',
      status: 'ready',
      presentation: 'document',
      caption: 'caption menu',
      totalSize: 128,
      createdAtMillis: 2,
      readyAtMillis: 3,
      expiresAtMillis: 4000000000000,
      files: const [
        FileItemSummary(
          fileId: 'file:caption-menu',
          fileName: 'caption.txt',
          mimeType: 'text/plain',
          presentation: 'document',
          size: 128,
          localPath: '/tmp/caption.txt',
          status: 'stored_local',
        ),
      ],
    );
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        contacts: const [
          ContactSummary(
            userId: 'user:friend',
            displayName: 'Friend',
            publicKey: [1],
            encryptionPublicKey: [2],
          ),
        ],
        messages: [
          const ChatMessageSummary(
            messageId: 'message:edit-text-menu',
            senderUserId: 'user:fake',
            recipientUserId: 'user:friend',
            text: 'editable text',
            createdAtMillis: 1,
            isOutgoing: true,
          ),
          ChatMessageSummary(
            messageId: 'message:edit-caption-menu',
            senderUserId: 'user:fake',
            recipientUserId: 'user:friend',
            text: 'caption menu',
            createdAtMillis: 2,
            isOutgoing: true,
            fileTransfer: transfer,
          ),
        ],
      );

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    await tester.longPress(
      find.byKey(const Key('chat-message-message:edit-text-menu')),
    );
    await tester.pumpAndSettle();

    expect(
      find.byKey(const Key('message-edit-action-message:edit-text-menu')),
      findsOneWidget,
    );

    await tester.tapAt(const Offset(4, 4));
    await tester.pumpAndSettle();

    await tester.longPress(
      find.byKey(const Key('chat-file-card-message:edit-caption-menu')),
    );
    await tester.pumpAndSettle();

    expect(
      find.byKey(const Key('message-edit-action-message:edit-caption-menu')),
      findsOneWidget,
    );
  });

  testWidgets('context_menu_omits_edit_for_remote_message', (tester) async {
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        contacts: const [
          ContactSummary(
            userId: 'user:friend',
            displayName: 'Friend',
            publicKey: [1],
            encryptionPublicKey: [2],
          ),
        ],
        messages: const [
          ChatMessageSummary(
            messageId: 'message:remote-edit-menu',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'remote text',
            createdAtMillis: 1,
            isOutgoing: false,
          ),
        ],
      );

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    await tester.longPress(
      find.byKey(const Key('chat-message-message:remote-edit-menu')),
    );
    await tester.pumpAndSettle();

    expect(
      find.byKey(const Key('message-edit-action-message:remote-edit-menu')),
      findsNothing,
    );
    expect(find.text('Edit'), findsNothing);
  });

  testWidgets('context_menu_omits_edit_for_failed_outgoing_message', (
    tester,
  ) async {
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        contacts: const [
          ContactSummary(
            userId: 'user:friend',
            displayName: 'Friend',
            publicKey: [1],
            encryptionPublicKey: [2],
          ),
        ],
        messages: const [
          ChatMessageSummary(
            messageId: 'message:failed-edit-menu',
            senderUserId: 'user:fake',
            recipientUserId: 'user:friend',
            text: 'failed text',
            createdAtMillis: 1,
            isOutgoing: true,
            deliveryStatus: 'failed',
          ),
        ],
      );

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    await tester.longPress(
      find.byKey(const Key('chat-message-message:failed-edit-menu')),
    );
    await tester.pumpAndSettle();

    expect(
      find.byKey(const Key('message-edit-action-message:failed-edit-menu')),
      findsNothing,
    );
    expect(find.text('Edit'), findsNothing);
  });

  testWidgets('context_menu_omits_edit_for_pending_delete_message', (
    tester,
  ) async {
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        contacts: const [
          ContactSummary(
            userId: 'user:friend',
            displayName: 'Friend',
            publicKey: [1],
            encryptionPublicKey: [2],
          ),
        ],
        messages: const [
          ChatMessageSummary(
            messageId: 'message:pending-delete-edit-menu',
            senderUserId: 'user:fake',
            recipientUserId: 'user:friend',
            text: 'pending delete text',
            createdAtMillis: 1,
            isOutgoing: true,
            isPendingDelete: true,
          ),
        ],
      );

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    await tester.longPress(
      find.byKey(const Key('chat-message-message:pending-delete-edit-menu')),
    );
    await tester.pumpAndSettle();

    expect(
      find.byKey(
        const Key('message-edit-action-message:pending-delete-edit-menu'),
      ),
      findsNothing,
    );
    expect(find.text('Edit'), findsNothing);
  });

  testWidgets('context_menu_omits_edit_for_contact_code_message', (
    tester,
  ) async {
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        contacts: const [
          ContactSummary(
            userId: 'user:friend',
            displayName: 'Friend',
            publicKey: [1],
            encryptionPublicKey: [2],
          ),
        ],
        messages: const [
          ChatMessageSummary(
            messageId: 'message:contact-code-edit-menu',
            senderUserId: 'user:fake',
            recipientUserId: 'user:friend',
            text: 'hognet-contact-v1:fake-contact-code',
            createdAtMillis: 1,
            isOutgoing: true,
          ),
        ],
      );

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    await tester.longPress(
      find.byKey(const Key('chat-message-message:contact-code-edit-menu')),
    );
    await tester.pumpAndSettle();

    expect(
      find.byKey(
        const Key('message-edit-action-message:contact-code-edit-menu'),
      ),
      findsNothing,
    );
    expect(find.text('Edit'), findsNothing);
  });

  testWidgets('edit_mode_renders_and_can_be_cancelled', (tester) async {
    const editText =
        'Привет Тёмыч, не обижался, но и не похеру, было обидно что не встретились, я правда хотел встретиться';
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        contacts: const [
          ContactSummary(
            userId: 'user:friend',
            displayName: 'Friend',
            publicKey: [1],
            encryptionPublicKey: [2],
          ),
        ],
        messages: const [
          ChatMessageSummary(
            messageId: 'message:edit-cancel',
            senderUserId: 'user:fake',
            recipientUserId: 'user:friend',
            text: editText,
            createdAtMillis: 1,
            isOutgoing: true,
          ),
        ],
      );

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    await tester.longPress(
      find.byKey(const Key('chat-message-message:edit-cancel')),
    );
    await tester.pumpAndSettle();
    await tester.tap(
      find.byKey(const Key('message-edit-action-message:edit-cancel')),
    );
    await tester.pumpAndSettle();

    expect(
      find.byKey(const Key('chat-composer-edit-strip-message:edit-cancel')),
      findsOneWidget,
    );
    expect(find.text('Editing message'), findsOneWidget);
    final preview = tester.widget<Text>(
      find.byKey(const Key('chat-composer-edit-preview-message:edit-cancel')),
    );
    expect(preview.data, editText);
    expect(preview.maxLines, 1);
    expect(preview.overflow, TextOverflow.ellipsis);

    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pumpAndSettle();

    expect(
      find.byKey(const Key('chat-composer-edit-strip-message:edit-cancel')),
      findsNothing,
    );
    expect(
      tester
          .widget<EditableText>(
            find.descendant(
              of: find.byKey(const Key('chat-composer-field')),
              matching: find.byType(EditableText),
            ),
          )
          .controller
          .text,
      isEmpty,
    );
  });

  testWidgets('reply_mode_cancels_active_edit_mode', (tester) async {
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        contacts: const [
          ContactSummary(
            userId: 'user:friend',
            displayName: 'Friend',
            publicKey: [1],
            encryptionPublicKey: [2],
          ),
        ],
        messages: const [
          ChatMessageSummary(
            messageId: 'message:edit-before-reply',
            senderUserId: 'user:fake',
            recipientUserId: 'user:friend',
            text: 'edit draft source',
            createdAtMillis: 1,
            isOutgoing: true,
          ),
          ChatMessageSummary(
            messageId: 'message:reply-target-after-edit',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'reply target',
            createdAtMillis: 2,
            isOutgoing: false,
          ),
        ],
      );

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    await tester.longPress(
      find.byKey(const Key('chat-message-message:edit-before-reply')),
    );
    await tester.pumpAndSettle();
    await tester.tap(
      find.byKey(const Key('message-edit-action-message:edit-before-reply')),
    );
    await tester.pumpAndSettle();

    expect(
      find.byKey(
        const Key('chat-composer-edit-strip-message:edit-before-reply'),
      ),
      findsOneWidget,
    );

    await tester.longPress(
      find.byKey(const Key('chat-message-message:reply-target-after-edit')),
    );
    await tester.pumpAndSettle();
    await tester.tap(
      find.byKey(
        const Key('message-reply-action-message:reply-target-after-edit'),
      ),
    );
    await tester.pumpAndSettle();

    expect(
      find.byKey(
        const Key('chat-composer-edit-strip-message:edit-before-reply'),
      ),
      findsNothing,
    );
    expect(
      find.byKey(
        const Key('reply-composer-preview-message:reply-target-after-edit'),
      ),
      findsOneWidget,
    );

    await tester.enterText(
      find.byKey(const Key('chat-composer-field')),
      'reply after edit',
    );
    await tester.pump();
    await tester.tap(find.byKey(const Key('chat-send-button')));
    await tester.pumpAndSettle();

    expect(api.savedChatText, 'reply after edit');
    expect(api.savedChatReplyToMessageId, 'message:reply-target-after-edit');
    expect(api.editedChatMessageTargetMessageId, isNull);
  });

  testWidgets('editing_blocks_clipboard_attachment_entry', (tester) async {
    final clipboard = FakeClipboardAttachmentService(
      files: const [
        PickedAttachment(
          path: '/tmp/edit-blocked-clip.png',
          fileName: 'edit-blocked-clip.png',
          mimeType: 'image/png',
          presentation: 'image',
        ),
      ],
    );
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        contacts: const [
          ContactSummary(
            userId: 'user:friend',
            displayName: 'Friend',
            publicKey: [1],
            encryptionPublicKey: [2],
          ),
        ],
        messages: const [
          ChatMessageSummary(
            messageId: 'message:edit-blocks-attachments',
            senderUserId: 'user:fake',
            recipientUserId: 'user:friend',
            text: 'edit without attachments',
            createdAtMillis: 1,
            isOutgoing: true,
          ),
        ],
      );

    await tester.pumpWidget(
      buildTestApp(api: api, clipboardAttachmentService: clipboard),
    );
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    await tester.longPress(
      find.byKey(const Key('chat-message-message:edit-blocks-attachments')),
    );
    await tester.pumpAndSettle();
    await tester.tap(
      find.byKey(
        const Key('message-edit-action-message:edit-blocks-attachments'),
      ),
    );
    await tester.pumpAndSettle();

    final attachmentButton = tester.widget<IconButton>(
      find.byKey(const Key('chat-attachment-button')),
    );
    expect(attachmentButton.onPressed, isNull);

    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await tester.sendKeyDownEvent(LogicalKeyboardKey.keyV);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.keyV);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await tester.pumpAndSettle();

    expect(clipboard.pasteCount, 0);
    expect(find.byKey(const Key('pending-attachment-0')), findsNothing);
    expect(
      find.byKey(
        const Key('chat-composer-edit-strip-message:edit-blocks-attachments'),
      ),
      findsOneWidget,
    );
  });

  testWidgets('sending_text_edit_updates_bubble', (tester) async {
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        contacts: const [
          ContactSummary(
            userId: 'user:friend',
            displayName: 'Friend',
            publicKey: [1],
            encryptionPublicKey: [2],
          ),
        ],
        messages: const [
          ChatMessageSummary(
            messageId: 'message:edit-text-flow',
            senderUserId: 'user:fake',
            recipientUserId: 'user:friend',
            text: 'old text',
            createdAtMillis: 1,
            isOutgoing: true,
          ),
        ],
      );

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    await tester.longPress(
      find.byKey(const Key('chat-message-message:edit-text-flow')),
    );
    await tester.pumpAndSettle();
    await tester.tap(
      find.byKey(const Key('message-edit-action-message:edit-text-flow')),
    );
    await tester.pumpAndSettle();
    await tester.enterText(
      find.byKey(const Key('chat-composer-field')),
      'new text',
    );
    await tester.pump();
    await tester.tap(find.byKey(const Key('chat-send-button')));
    await tester.pumpAndSettle();

    expect(api.editedChatMessageContactUserId, 'user:friend');
    expect(api.editedChatMessageTargetMessageId, 'message:edit-text-flow');
    expect(api.editedChatMessageText, 'new text');
    expect(find.text('new text', findRichText: true), findsOneWidget);
    expect(find.text('old text', findRichText: true), findsNothing);
    expect(find.text('edited'), findsWidgets);
    expect(
      find.byKey(const Key('chat-composer-edit-strip-message:edit-text-flow')),
      findsNothing,
    );
  });

  testWidgets('sending_caption_edit_updates_file_bubble', (tester) async {
    final transfer = FileTransferSummary(
      transferId: 'transfer:edit-caption-flow',
      messageId: 'message:edit-caption-flow',
      contactUserId: 'user:friend',
      direction: 'outgoing',
      status: 'ready',
      presentation: 'document',
      caption: 'old caption',
      totalSize: 128,
      createdAtMillis: 1,
      readyAtMillis: 2,
      expiresAtMillis: 4000000000000,
      files: const [
        FileItemSummary(
          fileId: 'file:caption-flow',
          fileName: 'caption.txt',
          mimeType: 'text/plain',
          presentation: 'document',
          size: 128,
          localPath: '/tmp/caption.txt',
          status: 'stored_local',
        ),
      ],
    );
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        contacts: const [
          ContactSummary(
            userId: 'user:friend',
            displayName: 'Friend',
            publicKey: [1],
            encryptionPublicKey: [2],
          ),
        ],
        messages: [
          ChatMessageSummary(
            messageId: 'message:edit-caption-flow',
            senderUserId: 'user:fake',
            recipientUserId: 'user:friend',
            text: 'old caption',
            createdAtMillis: 1,
            isOutgoing: true,
            fileTransfer: transfer,
          ),
        ],
      );

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    await tester.longPress(
      find.byKey(const Key('chat-file-card-message:edit-caption-flow')),
    );
    await tester.pumpAndSettle();
    await tester.tap(
      find.byKey(const Key('message-edit-action-message:edit-caption-flow')),
    );
    await tester.pumpAndSettle();
    await tester.enterText(
      find.byKey(const Key('chat-composer-field')),
      'new caption',
    );
    await tester.pump();
    await tester.tap(find.byKey(const Key('chat-send-button')));
    await tester.pumpAndSettle();

    expect(api.editedFileOfferContactUserId, 'user:friend');
    expect(api.editedFileOfferTargetMessageId, 'message:edit-caption-flow');
    expect(api.editedFileOfferCaption, 'new caption');
    expect(
      find.byKey(const Key('file-caption-message:edit-caption-flow')),
      findsOneWidget,
    );
    expect(find.text('new caption'), findsOneWidget);
    expect(find.text('old caption'), findsNothing);
    expect(find.text('edited'), findsWidgets);
  });

  testWidgets('desktop_arrow_up_starts_last_editable_message', (tester) async {
    await withTargetPlatform(TargetPlatform.linux, () async {
      final api = FakeHognetApi(hasIdentityVault: true)
        ..seedBootstrap(
          contacts: const [
            ContactSummary(
              userId: 'user:friend',
              displayName: 'Friend',
              publicKey: [1],
              encryptionPublicKey: [2],
            ),
          ],
          messages: const [
            ChatMessageSummary(
              messageId: 'message:older-editable',
              senderUserId: 'user:fake',
              recipientUserId: 'user:friend',
              text: 'older text',
              createdAtMillis: 1,
              isOutgoing: true,
            ),
            ChatMessageSummary(
              messageId: 'message:last-editable',
              senderUserId: 'user:fake',
              recipientUserId: 'user:friend',
              text: 'last text',
              createdAtMillis: 2,
              isOutgoing: true,
            ),
          ],
        );

      await tester.pumpWidget(buildTestApp(api: api));
      await tester.pumpAndSettle();
      await unlock(tester);
      await tester.tap(find.text('Friend').first);
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const Key('chat-composer-field')));
      await tester.pumpAndSettle();

      await tester.sendKeyEvent(LogicalKeyboardKey.arrowUp);
      await tester.pumpAndSettle();

      expect(api.lastEditableSentMessageLocalUserId, 'user:fake');
      expect(api.lastEditableSentMessageContactUserId, 'user:friend');
      expect(
        find.byKey(const Key('chat-composer-edit-strip-message:last-editable')),
        findsOneWidget,
      );
      expect(
        tester
            .widget<EditableText>(
              find.descendant(
                of: find.byKey(const Key('chat-composer-field')),
                matching: find.byType(EditableText),
              ),
            )
            .controller
            .text,
        'last text',
      );
    });
  });

  testWidgets('desktop_arrow_up_starts_captionless_file_message', (
    tester,
  ) async {
    await withTargetPlatform(TargetPlatform.linux, () async {
      final transfer = FileTransferSummary(
        transferId: 'transfer:arrow-captionless',
        messageId: 'message:arrow-captionless',
        contactUserId: 'user:friend',
        direction: 'outgoing',
        status: 'ready',
        presentation: 'document',
        totalSize: 128,
        createdAtMillis: 2,
        readyAtMillis: 3,
        expiresAtMillis: 4000000000000,
        files: const [
          FileItemSummary(
            fileId: 'file:arrow-captionless',
            fileName: 'captionless.txt',
            mimeType: 'text/plain',
            presentation: 'document',
            size: 128,
            localPath: '/tmp/captionless.txt',
            status: 'stored_local',
          ),
        ],
      );
      final api = FakeHognetApi(hasIdentityVault: true)
        ..seedBootstrap(
          contacts: const [
            ContactSummary(
              userId: 'user:friend',
              displayName: 'Friend',
              publicKey: [1],
              encryptionPublicKey: [2],
            ),
          ],
          messages: [
            const ChatMessageSummary(
              messageId: 'message:older-editable',
              senderUserId: 'user:fake',
              recipientUserId: 'user:friend',
              text: 'older text',
              createdAtMillis: 1,
              isOutgoing: true,
            ),
            ChatMessageSummary(
              messageId: 'message:arrow-captionless',
              senderUserId: 'user:fake',
              recipientUserId: 'user:friend',
              text: '',
              createdAtMillis: 2,
              isOutgoing: true,
              fileTransfer: transfer,
            ),
          ],
        );

      await tester.pumpWidget(buildTestApp(api: api));
      await tester.pumpAndSettle();
      await unlock(tester);
      await tester.tap(find.text('Friend').first);
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const Key('chat-composer-field')));
      await tester.pumpAndSettle();

      await tester.sendKeyEvent(LogicalKeyboardKey.arrowUp);
      await tester.pumpAndSettle();

      expect(
        find.byKey(
          const Key('chat-composer-edit-strip-message:arrow-captionless'),
        ),
        findsOneWidget,
      );
      expect(
        tester
            .widget<EditableText>(
              find.descendant(
                of: find.byKey(const Key('chat-composer-field')),
                matching: find.byType(EditableText),
              ),
            )
            .controller
            .text,
        isEmpty,
      );
    });
  });

  testWidgets(
    'desktop_arrow_up_skips_latest_contact_code_for_last_editable_message',
    (tester) async {
      await withTargetPlatform(TargetPlatform.linux, () async {
        final api = FakeHognetApi(hasIdentityVault: true)
          ..seedBootstrap(
            contacts: const [
              ContactSummary(
                userId: 'user:friend',
                displayName: 'Friend',
                publicKey: [1],
                encryptionPublicKey: [2],
              ),
            ],
            messages: const [
              ChatMessageSummary(
                messageId: 'message:older-arrow-editable',
                senderUserId: 'user:fake',
                recipientUserId: 'user:friend',
                text: 'older editable text',
                createdAtMillis: 1,
                isOutgoing: true,
              ),
              ChatMessageSummary(
                messageId: 'message:latest-arrow-contact-code',
                senderUserId: 'user:fake',
                recipientUserId: 'user:friend',
                text: 'hognet-contact-v1:latest-contact-code',
                createdAtMillis: 2,
                isOutgoing: true,
              ),
            ],
          );

        await tester.pumpWidget(buildTestApp(api: api));
        await tester.pumpAndSettle();
        await unlock(tester);
        await tester.tap(find.text('Friend').first);
        await tester.pumpAndSettle();
        await tester.tap(find.byKey(const Key('chat-composer-field')));
        await tester.pumpAndSettle();

        await tester.sendKeyEvent(LogicalKeyboardKey.arrowUp);
        await tester.pumpAndSettle();

        expect(
          find.byKey(
            const Key('chat-composer-edit-strip-message:older-arrow-editable'),
          ),
          findsOneWidget,
        );
        expect(
          tester
              .widget<EditableText>(
                find.descendant(
                  of: find.byKey(const Key('chat-composer-field')),
                  matching: find.byType(EditableText),
                ),
              )
              .controller
              .text,
          'older editable text',
        );
      });
    },
  );

  testWidgets('Forwarded bubble renders forward header', (tester) async {
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        contacts: const [
          ContactSummary(
            userId: 'user:friend',
            displayName: 'Friend',
            publicKey: [1],
            encryptionPublicKey: [2],
          ),
        ],
        messages: const [
          ChatMessageSummary(
            messageId: 'message:forwarded',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'hello',
            createdAtMillis: 1,
            isOutgoing: false,
            forwarded: ChatForwardSummary(
              sourceMessageId: 'message:source',
              sourceAuthorUserId: 'user:alice',
              sourceAuthorName: 'Alice',
              originalSentAtMillis: 1,
            ),
          ),
        ],
      );

    await tester.pumpWidget(
      buildTestApp(
        api: api,
        settingsStore: MemoryAppSettingsStore(
          const AppSettingsSnapshot(languageCode: 'ru'),
        ),
      ),
    );
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    expect(find.text('Переслано от Alice'), findsOneWidget);
  });

  testWidgets('selecting Forward opens picker and forwards text message', (
    tester,
  ) async {
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        contacts: const [
          ContactSummary(
            userId: 'user:friend',
            displayName: 'Friend',
            publicKey: [1],
            encryptionPublicKey: [2],
          ),
          ContactSummary(
            userId: 'user:bob',
            displayName: 'Bob',
            publicKey: [3],
            encryptionPublicKey: [4],
          ),
        ],
        messages: const [
          ChatMessageSummary(
            messageId: 'message:forward-flow',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'send this on',
            createdAtMillis: 1,
            isOutgoing: false,
          ),
        ],
      );

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    await tester.longPress(
      find.byKey(const Key('chat-message-message:forward-flow')),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('message-action-forward')));
    await tester.pumpAndSettle();

    expect(find.text('Forward to...'), findsOneWidget);

    await tester.tap(
      find.byKey(const ValueKey('chat-picker-contact-row-user:bob')),
    );
    await tester.pumpAndSettle();

    expect(api.forwardedSourceContactUserId, 'user:friend');
    expect(api.forwardedTargetContactUserId, 'user:bob');
    expect(api.forwardedSourceMessageId, 'message:forward-flow');
    expect(api.forwardedCreatedAtMillis, isNotNull);
  });

  testWidgets(
    'Forwarding a saved local message sends stored source message id',
    (tester) async {
      final api = FakeHognetApi(hasIdentityVault: true)
        ..seedBootstrap(
          contacts: const [
            ContactSummary(
              userId: 'user:friend',
              displayName: 'Friend',
              publicKey: [1],
              encryptionPublicKey: [2],
            ),
            ContactSummary(
              userId: 'user:bob',
              displayName: 'Bob',
              publicKey: [3],
              encryptionPublicKey: [4],
            ),
          ],
        );

      await tester.pumpWidget(buildTestApp(api: api));
      await tester.pumpAndSettle();
      await unlock(tester);
      await tester.tap(find.text('Friend').first);
      await tester.pumpAndSettle();

      await tester.enterText(
        find.byKey(const Key('chat-composer-field')),
        'send then forward',
      );
      await tester.pump();
      await tester.tap(find.byKey(const Key('chat-send-button')));
      await tester.pumpAndSettle();

      expect(api.savedChatText, 'send then forward');
      final localMessage = find.byWidgetPredicate((widget) {
        final key = widget.key;
        return key is ValueKey<String> &&
            key.value.startsWith('chat-message-local:');
      });
      expect(localMessage, findsOneWidget);

      await tester.longPress(localMessage);
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const Key('message-action-forward')));
      await tester.pumpAndSettle();

      expect(find.text('Forward to...'), findsOneWidget);

      await tester.tap(
        find.byKey(const ValueKey('chat-picker-contact-row-user:bob')),
      );
      await tester.pumpAndSettle();

      expect(api.forwardedSourceContactUserId, 'user:friend');
      expect(api.forwardedTargetContactUserId, 'user:bob');
      expect(api.forwardedSourceMessageId, 'message:1');
    },
  );

  testWidgets('forwarding unavailable file shows friendly message', (
    tester,
  ) async {
    final transfer = FileTransferSummary(
      transferId: 'transfer:forward-file',
      messageId: 'message:forward-file',
      contactUserId: 'user:friend',
      direction: 'incoming',
      status: 'ready',
      presentation: 'document',
      totalSize: 2048,
      createdAtMillis: 1,
      readyAtMillis: 2,
      expiresAtMillis: 4000000000000,
      files: const [
        FileItemSummary(
          fileId: 'file:forward-file',
          fileName: 'report.pdf',
          mimeType: 'application/pdf',
          presentation: 'document',
          size: 2048,
          localPath: null,
          status: 'ready',
        ),
      ],
    );
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        contacts: const [
          ContactSummary(
            userId: 'user:friend',
            displayName: 'Friend',
            publicKey: [1],
            encryptionPublicKey: [2],
          ),
          ContactSummary(
            userId: 'user:bob',
            displayName: 'Bob',
            publicKey: [3],
            encryptionPublicKey: [4],
          ),
        ],
        messages: [
          ChatMessageSummary(
            messageId: 'message:forward-file',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'File: report.pdf',
            createdAtMillis: 1,
            isOutgoing: false,
            fileTransfer: transfer,
          ),
        ],
      );

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    await tester.longPress(
      find.byKey(const Key('chat-file-card-message:forward-file')),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('message-action-forward')));
    await tester.pumpAndSettle();

    expect(find.text('Download the file before forwarding.'), findsOneWidget);
    expect(find.text('Forward to...'), findsNothing);
    expect(find.textContaining('invalid file transfer'), findsNothing);
    expect(api.forwardedFileSourceMessageId, isNull);
  });

  testWidgets('chat reply action sends next text with reply reference', (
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
            messageId: 'message:original',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'original text',
            createdAtMillis: 50,
            isOutgoing: false,
          ),
        ],
      );

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    await tester.longPress(
      find.byKey(const Key('chat-message-message:original')),
    );
    await tester.pumpAndSettle();
    await tester.tap(
      find.byKey(const Key('message-reply-action-message:original')),
    );
    await tester.pumpAndSettle();

    expect(
      find.byKey(const Key('reply-composer-preview-message:original')),
      findsOneWidget,
    );
    expect(find.text('original text'), findsWidgets);
    final replyPreviewRect = tester.getRect(
      find.byKey(const Key('reply-composer-preview-message:original')),
    );
    final composerFieldRect = tester.getRect(
      find.byKey(const Key('chat-composer-field')),
    );
    expect(
      replyPreviewRect.width,
      greaterThanOrEqualTo(composerFieldRect.width - 1),
    );
    expect((replyPreviewRect.left - composerFieldRect.left).abs(), lessThan(1));

    await tester.enterText(
      find.byKey(const Key('chat-composer-field')),
      'reply text',
    );
    await tester.pump();
    await tester.tap(find.byKey(const Key('chat-send-button')));
    await tester.pumpAndSettle();

    expect(api.savedChatReplyToMessageId, 'message:original');
    expect(
      find.byKey(const Key('reply-composer-preview-message:original')),
      findsNothing,
    );
  });

  testWidgets('desktop double click starts reply mode for message', (
    tester,
  ) async {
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
          messages: const [
            ChatMessageSummary(
              messageId: 'message:double-click',
              senderUserId: 'user:friend',
              recipientUserId: 'user:fake',
              text: 'double click target',
              createdAtMillis: 50,
              isOutgoing: false,
            ),
          ],
        );

      await tester.pumpWidget(buildTestApp(api: api));
      await tester.pumpAndSettle();
      await unlock(tester);
      await tester.tap(find.text('Friend').first);
      await tester.pumpAndSettle();

      await tester.enterText(
        find.byKey(const Key('chat-composer-field')),
        'desktop draft before reply',
      );
      await tester.pump();

      final target = find.byKey(const Key('chat-message-message:double-click'));
      await tester.tap(target);
      await tester.pump(const Duration(milliseconds: 50));
      await tester.tap(target);
      await tester.pumpAndSettle();

      expect(
        find.byKey(const Key('reply-composer-preview-message:double-click')),
        findsOneWidget,
      );
      expect(
        tester
            .widget<TextField>(find.byKey(const Key('chat-composer-field')))
            .controller
            ?.text,
        'desktop draft before reply',
      );

      await tester.tap(find.byKey(const Key('chat-send-button')));
      await tester.pumpAndSettle();

      expect(api.savedChatReplyToMessageId, 'message:double-click');
      expect(api.savedChatText, 'desktop draft before reply');
    });
  });

  testWidgets('mobile swipe left starts reply mode for message', (
    tester,
  ) async {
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
          messages: const [
            ChatMessageSummary(
              messageId: 'message:swipe-reply',
              senderUserId: 'user:friend',
              recipientUserId: 'user:fake',
              text: 'swipe target',
              createdAtMillis: 50,
              isOutgoing: false,
            ),
          ],
        );

      await tester.pumpWidget(buildTestApp(api: api));
      await tester.pumpAndSettle();
      await unlock(tester);
      await tester.tap(find.text('Friend').first);
      await tester.pumpAndSettle();

      await tester.enterText(
        find.byKey(const Key('chat-composer-field')),
        'mobile draft before reply',
      );
      await tester.pump();

      final rowRect = tester.getRect(
        find.byKey(const Key('chat-message-message:swipe-reply')),
      );
      final gesture = await tester.startGesture(
        rowRect.center,
        kind: PointerDeviceKind.touch,
      );
      await gesture.moveBy(const Offset(-24, 0));
      await tester.pump();
      await gesture.moveBy(const Offset(-72, 0));
      await tester.pump();

      expect(
        find.byKey(const Key('reply-swipe-indicator-message:swipe-reply')),
        findsOneWidget,
      );

      await gesture.up();
      await tester.pumpAndSettle();

      expect(
        find.byKey(const Key('reply-composer-preview-message:swipe-reply')),
        findsOneWidget,
      );
      expect(
        tester
            .widget<TextField>(find.byKey(const Key('chat-composer-field')))
            .controller
            ?.text,
        'mobile draft before reply',
      );

      await tester.tap(find.byKey(const Key('chat-send-button')));
      await tester.pumpAndSettle();

      expect(api.savedChatReplyToMessageId, 'message:swipe-reply');
      expect(api.savedChatText, 'mobile draft before reply');
    });
  });

  testWidgets('mobile swipe left on inactive video note starts reply mode', (
    tester,
  ) async {
    await withTargetPlatform(TargetPlatform.android, () async {
      const transfer = FileTransferSummary(
        transferId: 'transfer:swipe-video-note',
        messageId: 'message:swipe-video-note',
        contactUserId: 'user:friend',
        direction: 'incoming',
        status: 'ready',
        presentation: 'video_note',
        totalSize: 8192,
        createdAtMillis: 50,
        readyAtMillis: 60,
        expiresAtMillis: null,
        files: [
          FileItemSummary(
            fileId: 'file:swipe-video-note',
            fileName: 'video-note.mp4',
            mimeType: 'video/mp4',
            presentation: 'video_note',
            size: 8192,
            localPath: '/tmp/video-note.mp4',
            status: 'ready',
            videoNoteDurationMillis: 4200,
            videoNoteWidth: 480,
            videoNoteHeight: 480,
          ),
        ],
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
          messages: const [
            ChatMessageSummary(
              messageId: 'message:swipe-video-note',
              senderUserId: 'user:friend',
              recipientUserId: 'user:fake',
              text: 'File: video-note.mp4',
              createdAtMillis: 50,
              isOutgoing: false,
              fileTransfer: transfer,
            ),
          ],
        );

      await tester.pumpWidget(buildTestApp(api: api));
      await tester.pumpAndSettle();
      await unlock(tester);
      await tester.tap(find.text('Friend').first);
      await tester.pumpAndSettle();

      await tester.enterText(
        find.byKey(const Key('chat-composer-field')),
        'mobile draft before video reply',
      );
      await tester.pump();

      final circleRect = tester.getRect(
        find.byKey(const Key('video-note-circle-file:swipe-video-note')),
      );
      final gesture = await tester.startGesture(
        circleRect.center,
        kind: PointerDeviceKind.touch,
      );
      await gesture.moveBy(const Offset(-24, 0));
      await tester.pump();
      await gesture.moveBy(const Offset(-72, 0));
      await tester.pump();

      expect(
        find.byKey(const Key('reply-swipe-indicator-message:swipe-video-note')),
        findsOneWidget,
      );

      await gesture.up();
      await tester.pumpAndSettle();

      expect(
        find.byKey(
          const Key('reply-composer-preview-message:swipe-video-note'),
        ),
        findsOneWidget,
      );
      expect(
        tester
            .widget<TextField>(find.byKey(const Key('chat-composer-field')))
            .controller
            ?.text,
        'mobile draft before video reply',
      );
    });
  });

  testWidgets('mobile swipe reply does not restart the open keyboard', (
    tester,
  ) async {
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
          messages: [
            for (var index = 0; index < 24; index += 1)
              ChatMessageSummary(
                messageId: 'message:swipe-reply-keyboard-filler-$index',
                senderUserId: index.isEven ? 'user:friend' : 'user:fake',
                recipientUserId: index.isEven ? 'user:fake' : 'user:friend',
                text: 'filler message $index',
                createdAtMillis: index,
                isOutgoing: index.isOdd,
              ),
            const ChatMessageSummary(
              messageId: 'message:swipe-reply-keyboard',
              senderUserId: 'user:friend',
              recipientUserId: 'user:fake',
              text: 'swipe target',
              createdAtMillis: 50,
              isOutgoing: false,
            ),
          ],
        );

      await tester.pumpWidget(buildTestApp(api: api));
      await tester.pumpAndSettle();
      await unlock(tester);
      await tester.tap(find.text('Friend').first);
      await tester.pumpAndSettle();

      final chatList = tester.widget<chat_ui.ChatAnimatedList>(
        find.byType(chat_ui.ChatAnimatedList),
      );
      expect(
        chatList.keyboardDismissBehavior,
        ScrollViewKeyboardDismissBehavior.onDrag,
      );

      await tester.tap(find.byKey(const Key('chat-composer-field')));
      await tester.pumpAndSettle();

      expect(chatComposerHasFocus(tester), isTrue);

      tester.testTextInput.log.clear();

      final rowRect = tester.getRect(
        find.byKey(const Key('chat-message-message:swipe-reply-keyboard')),
      );
      final gesture = await tester.startGesture(
        rowRect.center,
        kind: PointerDeviceKind.touch,
      );
      await gesture.moveBy(const Offset(-32, 4));
      await tester.pump();
      await gesture.moveBy(const Offset(-78, 8));
      await tester.pump();
      await gesture.up();
      await tester.pumpAndSettle();

      expect(
        find.byKey(
          const Key('reply-composer-preview-message:swipe-reply-keyboard'),
        ),
        findsOneWidget,
      );
      expect(chatComposerHasFocus(tester), isTrue);

      final textInputMethods = tester.testTextInput.log
          .map((call) => call.method)
          .toList();
      expect(textInputMethods, isNot(contains('TextInput.hide')));
      expect(textInputMethods, isNot(contains('TextInput.show')));
    });
  });

  testWidgets('mobile vertical chat scroll dismisses the open keyboard', (
    tester,
  ) async {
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
          messages: [
            for (var index = 0; index < 32; index += 1)
              ChatMessageSummary(
                messageId: 'message:scroll-keyboard-$index',
                senderUserId: index.isEven ? 'user:friend' : 'user:fake',
                recipientUserId: index.isEven ? 'user:fake' : 'user:friend',
                text: 'scroll message $index',
                createdAtMillis: index,
                isOutgoing: index.isOdd,
              ),
          ],
        );

      await tester.pumpWidget(buildTestApp(api: api));
      await tester.pumpAndSettle();
      await unlock(tester);
      await tester.tap(find.text('Friend').first);
      await tester.pumpAndSettle();

      final chatList = tester.widget<chat_ui.ChatAnimatedList>(
        find.byType(chat_ui.ChatAnimatedList),
      );
      expect(
        chatList.keyboardDismissBehavior,
        ScrollViewKeyboardDismissBehavior.onDrag,
      );

      await tester.tap(find.byKey(const Key('chat-composer-field')));
      await tester.pumpAndSettle();

      expect(chatComposerHasFocus(tester), isTrue);

      tester.testTextInput.log.clear();

      await tester.drag(
        find.byType(chat_ui.ChatAnimatedList),
        const Offset(0, 180),
        kind: PointerDeviceKind.touch,
      );
      await tester.pumpAndSettle();

      final textInputMethods = tester.testTextInput.log
          .map((call) => call.method)
          .toList();
      expect(
        textInputMethods,
        anyOf(contains('TextInput.hide'), contains('TextInput.clearClient')),
      );
      expect(chatComposerHasFocus(tester), isFalse);
    });
  });

  testWidgets('mobile double tap toggles thumbs up reaction', (tester) async {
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
          messages: const [
            ChatMessageSummary(
              messageId: 'message:double-react',
              senderUserId: 'user:friend',
              recipientUserId: 'user:fake',
              text: 'double tap target',
              createdAtMillis: 50,
              isOutgoing: false,
            ),
          ],
        );

      await tester.pumpWidget(buildTestApp(api: api));
      await tester.pumpAndSettle();
      await unlock(tester);
      await tester.tap(find.text('Friend').first);
      await tester.pumpAndSettle();

      final target = find.byKey(const Key('chat-message-message:double-react'));
      await tester.tap(target);
      await tester.pump(const Duration(milliseconds: 50));
      await tester.tap(target);
      await tester.pumpAndSettle();

      expect(api.setReactionTargetMessageId, 'message:double-react');
      expect(api.setReactionKey, 'thumbs_up');
      expect(
        find.byKey(
          const Key('message-reaction-chip-message:double-react-thumbs_up'),
        ),
        findsOneWidget,
      );

      await tester.tap(target);
      await tester.pump(const Duration(milliseconds: 50));
      await tester.tap(target);
      await tester.pumpAndSettle();

      expect(api.clearReactionTargetMessageId, 'message:double-react');
      expect(
        find.byKey(
          const Key('message-reaction-chip-message:double-react-thumbs_up'),
        ),
        findsNothing,
      );
    });
  });

  testWidgets('chat reaction picker sets and clears own reaction', (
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
            messageId: 'message:react',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'react here',
            createdAtMillis: 50,
            isOutgoing: false,
          ),
        ],
      );

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    await tester.longPress(find.byKey(const Key('chat-message-message:react')));
    await tester.pumpAndSettle();
    await tester.tap(
      find.byKey(const Key('message-reaction-message:react-thumbs_up')),
    );
    await tester.pumpAndSettle();

    expect(api.setReactionTargetMessageId, 'message:react');
    expect(api.setReactionKey, 'thumbs_up');
    expect(
      find.byKey(const Key('message-reaction-chip-message:react-thumbs_up')),
      findsOneWidget,
    );

    await tester.tap(
      find.byKey(const Key('message-reaction-chip-message:react-thumbs_up')),
    );
    await tester.pumpAndSettle();

    expect(api.clearReactionTargetMessageId, 'message:react');
    expect(
      find.byKey(const Key('message-reaction-chip-message:react-thumbs_up')),
      findsNothing,
    );
  });

  testWidgets('chat reply preview loads missing target message window by id', (
    tester,
  ) async {
    final seededMessages = List.generate(100, (index) {
      final number = index + 1;
      final id = 'message:${number.toString().padLeft(3, '0')}';
      return ChatMessageSummary(
        messageId: id,
        senderUserId: number.isEven ? 'user:fake' : 'user:friend',
        recipientUserId: number.isEven ? 'user:friend' : 'user:fake',
        text: 'message $number',
        createdAtMillis: number,
        isOutgoing: number.isEven,
        reply: number == 100
            ? const ChatReplySummary(
                messageId: 'message:001',
                authorUserId: 'user:friend',
                previewText: 'message 1',
              )
            : null,
      );
    });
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
        messages: seededMessages,
      );

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    await tester.tap(
      find.byKey(const Key('message-reply-preview-message:100')),
    );
    await tester.pumpAndSettle();

    expect(api.listChatMessageWindowByIdMessageIds, ['message:001']);
    expect(find.byKey(const Key('chat-message-message:001')), findsOneWidget);
  });

  testWidgets('reply jump window can scroll forward to latest messages', (
    tester,
  ) async {
    final seededMessages = List.generate(100, (index) {
      final number = index + 1;
      final id = 'message:${number.toString().padLeft(3, '0')}';
      return ChatMessageSummary(
        messageId: id,
        senderUserId: number.isEven ? 'user:fake' : 'user:friend',
        recipientUserId: number.isEven ? 'user:friend' : 'user:fake',
        text: 'message $number',
        createdAtMillis: number,
        isOutgoing: number.isEven,
        reply: number == 100
            ? const ChatReplySummary(
                messageId: 'message:001',
                authorUserId: 'user:friend',
                previewText: 'message 1',
              )
            : null,
      );
    });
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
        messages: seededMessages,
      );

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    await tester.tap(
      find.byKey(const Key('message-reply-preview-message:100')),
    );
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('chat-message-message:001')), findsOneWidget);
    expect(find.byKey(const Key('chat-message-message:100')), findsNothing);

    for (
      var pumpCount = 0;
      find.byKey(const Key('chat-message-message:100')).evaluate().isEmpty &&
          pumpCount < 20;
      pumpCount += 1
    ) {
      await tester.drag(
        find.byKey(const Key('chat-screen')),
        const Offset(0, -600),
      );
      await tester.pumpAndSettle();
    }

    expect(find.byKey(const Key('chat-message-message:100')), findsOneWidget);
  });

  testWidgets('chat message context menu covers the message row width', (
    tester,
  ) async {
    final clipboard = ClipboardSpy()..install();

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
            messageId: 'message:row-copy',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'copy from row',
            createdAtMillis: 50,
            isOutgoing: false,
          ),
        ],
      );

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    final chatRect = tester.getRect(find.byKey(const Key('chat-screen')));
    final messageCenter = tester.getCenter(
      find.byKey(const Key('chat-message-message:row-copy')),
    );

    await tester.longPressAt(Offset(chatRect.right - 32, messageCenter.dy));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Copy'));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 300));

    expect(clipboard.text, 'copy from row');
  });

  testWidgets('context_menu_exposes_delete_for_all_visible_messages', (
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
        messages: const [
          ChatMessageSummary(
            messageId: 'message:delete-visible-own',
            senderUserId: 'user:fake',
            recipientUserId: 'user:friend',
            text: 'own visible',
            createdAtMillis: 1,
            isOutgoing: true,
          ),
          ChatMessageSummary(
            messageId: 'message:delete-visible-remote',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'remote visible',
            createdAtMillis: 2,
            isOutgoing: false,
          ),
          ChatMessageSummary(
            messageId: 'message:delete-failed',
            senderUserId: 'user:fake',
            recipientUserId: 'user:friend',
            text: 'failed outgoing',
            createdAtMillis: 3,
            isOutgoing: true,
            deliveryStatus: 'failed',
          ),
        ],
      );

    await openFriendChat(tester, api);

    await tester.longPress(
      find.byKey(const Key('chat-message-message:delete-visible-own')),
    );
    await tester.pumpAndSettle();
    expect(
      find.byKey(const Key('message-delete-action-message:delete-visible-own')),
      findsOneWidget,
    );
    await tester.tapAt(Offset.zero);
    await tester.pumpAndSettle();

    await tester.longPress(
      find.byKey(const Key('chat-message-message:delete-visible-remote')),
    );
    await tester.pumpAndSettle();
    expect(
      find.byKey(
        const Key('message-delete-action-message:delete-visible-remote'),
      ),
      findsOneWidget,
    );
    await tester.tapAt(Offset.zero);
    await tester.pumpAndSettle();

    await tester.longPress(
      find.byKey(const Key('chat-message-message:delete-failed')),
    );
    await tester.pumpAndSettle();
    expect(
      find.byKey(const Key('message-delete-action-message:delete-failed')),
      findsOneWidget,
    );
  });

  testWidgets('failed_outgoing_delete_is_local_only', (tester) async {
    final settingsStore = MemoryAppSettingsStore(
      const AppSettingsSnapshot(alsoDeleteForContactByDefault: true),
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
        messages: const [
          ChatMessageSummary(
            messageId: 'message:failed-local-delete',
            senderUserId: 'user:fake',
            recipientUserId: 'user:friend',
            text: 'failed local only',
            createdAtMillis: 1,
            isOutgoing: true,
            deliveryStatus: 'failed',
          ),
        ],
      );

    await openFriendChat(tester, api, settingsStore: settingsStore);

    await tester.longPress(
      find.byKey(const Key('chat-message-message:failed-local-delete')),
    );
    await tester.pumpAndSettle();
    await tester.tap(
      find.byKey(
        const Key('message-delete-action-message:failed-local-delete'),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('delete-message-dialog')), findsOneWidget);
    expect(
      find.byKey(const Key('also-delete-for-contact-checkbox')),
      findsNothing,
    );

    await tester.tap(find.byKey(const Key('delete-message-confirm')));
    await tester.pump();

    expect(api.hiddenChatMessageTargetMessageId, 'message:failed-local-delete');
    expect(api.deletedChatMessageTargetMessageId, isNull);
    expect(
      find.byKey(const Key('delete-snap-effect-message:failed-local-delete')),
      findsOneWidget,
    );

    await tester.pump(const Duration(milliseconds: 300));
    await tester.pumpAndSettle();

    expect(find.textRange.ofSubstring('failed local only'), findsNothing);
  });

  testWidgets('failed_outgoing_file_transfer_delete_is_local_only', (
    tester,
  ) async {
    final settingsStore = MemoryAppSettingsStore(
      const AppSettingsSnapshot(alsoDeleteForContactByDefault: true),
    );
    final failedTransfer = FileTransferSummary(
      transferId: 'transfer:failed-file-delete',
      messageId: 'message:failed-file-delete',
      contactUserId: 'user:friend',
      direction: 'outgoing',
      status: 'failed',
      presentation: 'image',
      totalSize: 2048,
      createdAtMillis: 50,
      readyAtMillis: null,
      expiresAtMillis: 4000000000000,
      files: const [
        FileItemSummary(
          fileId: 'file:failed-file-delete',
          fileName: 'failed-delete.png',
          mimeType: 'image/png',
          presentation: 'image',
          size: 2048,
          localPath: '/tmp/failed-delete.png',
          status: 'pending',
        ),
      ],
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
        messages: [
          ChatMessageSummary(
            messageId: 'message:failed-file-delete',
            senderUserId: 'user:fake',
            recipientUserId: 'user:friend',
            text: 'File: failed-delete.png',
            createdAtMillis: 50,
            isOutgoing: true,
            fileTransfer: failedTransfer,
          ),
        ],
      );

    await openFriendChat(tester, api, settingsStore: settingsStore);

    final messageRow = tester.getRect(
      find.byKey(const Key('chat-message-message:failed-file-delete')),
    );
    await tester.longPressAt(
      Offset(messageRow.left + 24, messageRow.center.dy),
    );
    await tester.pumpAndSettle();
    await tester.tap(
      find.byKey(const Key('message-delete-action-message:failed-file-delete')),
    );
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('delete-message-dialog')), findsOneWidget);
    expect(
      find.byKey(const Key('also-delete-for-contact-checkbox')),
      findsNothing,
    );

    await tester.tap(find.byKey(const Key('delete-message-confirm')));
    await tester.pump();

    expect(api.hiddenChatMessageTargetMessageId, 'message:failed-file-delete');
    expect(api.deletedChatMessageTargetMessageId, isNull);
    expect(
      find.byKey(const Key('delete-snap-effect-message:failed-file-delete')),
      findsOneWidget,
    );

    await tester.pump(const Duration(milliseconds: 300));
    await tester.pumpAndSettle();

    expect(find.text('failed-delete.png'), findsNothing);
  });

  testWidgets('delete_dialog_remembers_checkbox_state', (tester) async {
    final settingsStore = MemoryAppSettingsStore(
      const AppSettingsSnapshot(alsoDeleteForContactByDefault: true),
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
        messages: const [
          ChatMessageSummary(
            messageId: 'message:remember-first',
            senderUserId: 'user:fake',
            recipientUserId: 'user:friend',
            text: 'first delete',
            createdAtMillis: 1,
            isOutgoing: true,
          ),
          ChatMessageSummary(
            messageId: 'message:remember-second',
            senderUserId: 'user:fake',
            recipientUserId: 'user:friend',
            text: 'second delete',
            createdAtMillis: 2,
            isOutgoing: true,
          ),
        ],
      );

    await openFriendChat(tester, api, settingsStore: settingsStore);

    await tester.longPress(
      find.byKey(const Key('chat-message-message:remember-first')),
    );
    await tester.pumpAndSettle();
    await tester.tap(
      find.byKey(const Key('message-delete-action-message:remember-first')),
    );
    await tester.pumpAndSettle();

    final checkbox = find.byKey(const Key('also-delete-for-contact-checkbox'));
    expect(checkbox, findsOneWidget);
    expect(tester.widget<CheckboxListTile>(checkbox).value, isTrue);

    await tester.tap(checkbox);
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('delete-message-confirm')));
    await tester.pumpAndSettle();

    expect((await settingsStore.load()).alsoDeleteForContactByDefault, isFalse);
    expect(api.hiddenChatMessageTargetMessageId, 'message:remember-first');

    await tester.longPress(
      find.byKey(const Key('chat-message-message:remember-second')),
    );
    await tester.pumpAndSettle();
    await tester.tap(
      find.byKey(const Key('message-delete-action-message:remember-second')),
    );
    await tester.pumpAndSettle();

    expect(tester.widget<CheckboxListTile>(checkbox).value, isFalse);
  });

  testWidgets('delete_dialog_omits_checkbox_for_remote_message', (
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
        messages: const [
          ChatMessageSummary(
            messageId: 'message:remote-delete-dialog',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'remote delete',
            createdAtMillis: 1,
            isOutgoing: false,
          ),
        ],
      );

    await openFriendChat(tester, api);

    await tester.longPress(
      find.byKey(const Key('chat-message-message:remote-delete-dialog')),
    );
    await tester.pumpAndSettle();
    await tester.tap(
      find.byKey(
        const Key('message-delete-action-message:remote-delete-dialog'),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('delete-message-dialog')), findsOneWidget);
    expect(
      find.byKey(const Key('also-delete-for-contact-checkbox')),
      findsNothing,
    );
  });

  testWidgets('delete_snap_effect_calls_completion_after_animation', (
    tester,
  ) async {
    var completed = 0;

    await tester.pumpWidget(
      MaterialApp(
        home: DeleteSnapEffect(
          shaderFree: true,
          duration: const Duration(milliseconds: 120),
          onCompleted: () => completed += 1,
          child: const SizedBox(key: Key('snap-child'), width: 48, height: 24),
        ),
      ),
    );

    expect(completed, 0);
    await tester.pump(const Duration(milliseconds: 60));
    expect(completed, 0);
    await tester.pump(const Duration(milliseconds: 80));
    expect(completed, 1);
  });

  testWidgets('delete_snap_effect_default_duration_is_not_too_fast', (
    tester,
  ) async {
    var completed = 0;

    await tester.pumpWidget(
      MaterialApp(
        home: DeleteSnapEffect(
          shaderFree: true,
          onCompleted: () => completed += 1,
          child: const SizedBox(key: Key('snap-child'), width: 48, height: 24),
        ),
      ),
    );

    await tester.pump(const Duration(milliseconds: 400));
    expect(completed, 0);
    await tester.pump(DeleteSnapEffect.defaultDuration);
    expect(completed, 1);
  });

  testWidgets('delete_snap_effect_uses_dust_sized_default_particles', (
    tester,
  ) async {
    expect(DeleteSnapEffect.defaultParticleRelativeWidth, 0.01);
  });

  testWidgets(
    'delete_for_me_plays_snap_animation_then_removes_bubble_locally',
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
          messages: const [
            ChatMessageSummary(
              messageId: 'message:delete-me',
              senderUserId: 'user:friend',
              recipientUserId: 'user:fake',
              text: 'hide only',
              createdAtMillis: 1,
              isOutgoing: false,
            ),
          ],
        );

      await openFriendChat(tester, api);

      await tester.longPress(
        find.byKey(const Key('chat-message-message:delete-me')),
      );
      await tester.pumpAndSettle();
      await tester.tap(
        find.byKey(const Key('message-delete-action-message:delete-me')),
      );
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const Key('delete-message-confirm')));
      await tester.pump();

      expect(api.hiddenChatMessageTargetMessageId, 'message:delete-me');
      expect(
        find.byKey(const Key('delete-snap-effect-message:delete-me')),
        findsOneWidget,
      );

      await tester.pump(const Duration(milliseconds: 300));
      await tester.pumpAndSettle();

      expect(find.textRange.ofSubstring('hide only'), findsNothing);
      expect(
        find.byKey(const Key('delete-snap-effect-message:delete-me')),
        findsNothing,
      );
    },
  );

  testWidgets('delete_for_everyone_keeps_bubble_hidden_after_snap_on_success', (
    tester,
  ) async {
    final settingsStore = MemoryAppSettingsStore(
      const AppSettingsSnapshot(alsoDeleteForContactByDefault: true),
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
        messages: const [
          ChatMessageSummary(
            messageId: 'message:delete-everyone',
            senderUserId: 'user:fake',
            recipientUserId: 'user:friend',
            text: 'remove remote too',
            createdAtMillis: 1,
            isOutgoing: true,
          ),
        ],
      );

    await openFriendChat(tester, api, settingsStore: settingsStore);

    await tester.longPress(
      find.byKey(const Key('chat-message-message:delete-everyone')),
    );
    await tester.pumpAndSettle();
    await tester.tap(
      find.byKey(const Key('message-delete-action-message:delete-everyone')),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('delete-message-confirm')));
    await tester.pump();

    expect(api.deletedChatMessageTargetMessageId, 'message:delete-everyone');
    expect(
      find.byKey(const Key('delete-snap-effect-message:delete-everyone')),
      findsOneWidget,
    );

    await tester.pump(const Duration(milliseconds: 300));
    await tester.pumpAndSettle();

    expect(find.textRange.ofSubstring('remove remote too'), findsNothing);
    expect(
      find.byKey(const Key('delete-snap-effect-message:delete-everyone')),
      findsNothing,
    );
  });

  testWidgets(
    'incoming_valid_delete_event_plays_snap_animation_for_loaded_bubble',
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
          messages: const [
            ChatMessageSummary(
              messageId: 'message:incoming-delete',
              senderUserId: 'user:friend',
              recipientUserId: 'user:fake',
              text: 'deleted elsewhere',
              createdAtMillis: 1,
              isOutgoing: false,
            ),
          ],
        );

      await openFriendChat(tester, api);

      api.seedMessages(const []);
      await tester.pump(const Duration(seconds: 6));
      await tester.pump();

      expect(
        find.byKey(const Key('delete-snap-effect-message:incoming-delete')),
        findsOneWidget,
      );

      await tester.pump(const Duration(milliseconds: 300));
      await tester.pumpAndSettle();

      expect(find.textRange.ofSubstring('deleted elsewhere'), findsNothing);
      expect(
        find.byKey(const Key('delete-snap-effect-message:incoming-delete')),
        findsNothing,
      );
    },
  );

  testWidgets('failed_remote_delete_restores_bubble_and_shows_error', (
    tester,
  ) async {
    final settingsStore = MemoryAppSettingsStore(
      const AppSettingsSnapshot(alsoDeleteForContactByDefault: true),
    );
    final api = FakeHognetApi(hasIdentityVault: true)
      ..deleteChatMessageForEveryoneShouldFail = true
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
            messageId: 'message:delete-fails',
            senderUserId: 'user:fake',
            recipientUserId: 'user:friend',
            text: 'restore me',
            createdAtMillis: 1,
            isOutgoing: true,
          ),
        ],
      );

    await openFriendChat(tester, api, settingsStore: settingsStore);

    await tester.longPress(
      find.byKey(const Key('chat-message-message:delete-fails')),
    );
    await tester.pumpAndSettle();
    await tester.tap(
      find.byKey(const Key('message-delete-action-message:delete-fails')),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('delete-message-confirm')));
    await tester.pumpAndSettle();

    expect(api.deletedChatMessageTargetMessageId, 'message:delete-fails');
    expect(find.textRange.ofSubstring('restore me'), findsOneWidget);
    expect(find.text('Could not delete message'), findsOneWidget);
    expect(
      find.byKey(const Key('delete-snap-effect-message:delete-fails')),
      findsNothing,
    );
  });

  testWidgets('failed_local_delete_restores_bubble_and_shows_error', (
    tester,
  ) async {
    final api = FakeHognetApi(hasIdentityVault: true)
      ..hideChatMessageShouldFail = true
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
            messageId: 'message:hide-fails',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'restore local hide',
            createdAtMillis: 1,
            isOutgoing: false,
          ),
        ],
      );

    await openFriendChat(tester, api);

    await tester.longPress(
      find.byKey(const Key('chat-message-message:hide-fails')),
    );
    await tester.pumpAndSettle();
    await tester.tap(
      find.byKey(const Key('message-delete-action-message:hide-fails')),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('delete-message-confirm')));
    await tester.pumpAndSettle();

    expect(api.hiddenChatMessageTargetMessageId, 'message:hide-fails');
    expect(api.deletedChatMessageTargetMessageId, isNull);
    expect(find.textRange.ofSubstring('restore local hide'), findsOneWidget);
    expect(find.text('Could not delete message'), findsOneWidget);
    expect(
      find.byKey(const Key('delete-snap-effect-message:hide-fails')),
      findsNothing,
    );
  });

  testWidgets('chat shows failed outgoing message with retry action', (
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
            messageId: 'message:failed',
            senderUserId: 'user:fake',
            recipientUserId: 'user:friend',
            text: 'offline message',
            createdAtMillis: 50,
            isOutgoing: true,
            deliveryStatus: 'failed',
          ),
        ],
      );

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    expect(find.textRange.ofSubstring('offline message'), findsOneWidget);
    expect(
      find.byKey(const Key('retry-message-message:failed')),
      findsOneWidget,
    );

    await tester.tap(find.byKey(const Key('retry-message-message:failed')));
    await tester.pumpAndSettle();

    expect(api.retriedMessageId, 'message:failed');
    expect(find.byKey(const Key('retry-message-message:failed')), findsNothing);
  });
}
