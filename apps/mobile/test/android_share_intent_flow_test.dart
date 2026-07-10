import 'dart:async';

// ignore: depend_on_referenced_packages
import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/android_share_intent_service.dart';
import 'package:hognet_mobile/src/app_settings.dart';
import 'package:hognet_mobile/src/hognet_api.dart';
import 'package:hognet_mobile/src/widgets/chat_picker_sheet.dart';
// ignore: depend_on_referenced_packages

import 'support/hognet_test_harness.dart';

void main() {
  test('android share intent service decodes pending share map', () {
    final share = PendingSystemShare.fromMap({
      'text': 'https://example.com',
      'uris': [
        {
          'uri': 'content://media/1',
          'displayName': 'photo.jpg',
          'mimeType': 'image/jpeg',
          'sizeBytes': 42,
        },
      ],
    });

    expect(share.text, 'https://example.com');
    expect(share.uris.single.displayName, 'photo.jpg');
    expect(share.uris.single.mimeType, 'image/jpeg');
    expect(share.uris.single.sizeBytes, 42);
  });

  test('android share intent service filters non-content stream URIs', () {
    final share = PendingSystemShare.fromMap({
      'text': null,
      'uris': [
        {
          'uri': 'file:///sdcard/leak.txt',
          'displayName': 'leak.txt',
          'mimeType': 'text/plain',
          'sizeBytes': 42,
        },
        {
          'uri': 'content://media/document/1',
          'displayName': 'report.txt',
          'mimeType': 'text/plain',
          'sizeBytes': 42,
        },
      ],
    });

    expect(share.uris, hasLength(1));
    expect(share.uris.single.uri, 'content://media/document/1');
  });

  test(
    'disabled android share intent service does not use platform channel',
    () async {
      final service = AndroidShareIntentService.disabled();
      addTearDown(service.dispose);

      expect(await service.takeInitialShare(), isNull);
    },
  );

  testWidgets(
    'android share intent service takeInitialShare decodes channel map once',
    (tester) async {
      final channel = shareIntentTestChannel('initial');
      var callCount = 0;
      TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
          .setMockMethodCallHandler(channel, (call) async {
            expect(call.method, 'takeInitialShare');
            callCount += 1;
            if (callCount > 1) {
              return null;
            }
            return {
              'text': 'https://example.com',
              'uris': [
                {
                  'uri': 'content://media/1',
                  'displayName': 'photo.jpg',
                  'mimeType': 'image/jpeg',
                  'sizeBytes': 42,
                },
              ],
            };
          });
      addTearDown(() {
        TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
            .setMockMethodCallHandler(channel, null);
      });
      final service = AndroidShareIntentService(channel: channel);
      addTearDown(service.dispose);

      final firstShare = await service.takeInitialShare();
      final secondShare = await service.takeInitialShare();

      expect(firstShare, isNotNull);
      expect(firstShare!.text, 'https://example.com');
      expect(firstShare.uris.single.uri, 'content://media/1');
      expect(firstShare.uris.single.displayName, 'photo.jpg');
      expect(firstShare.uris.single.mimeType, 'image/jpeg');
      expect(firstShare.uris.single.sizeBytes, 42);
      expect(secondShare, isNull);
      expect(callCount, 2);
    },
  );

  testWidgets(
    'android share intent service incomingShares emits non-empty shareReceived maps and filters empty maps',
    (tester) async {
      final channel = shareIntentTestChannel('incoming');
      final service = AndroidShareIntentService(channel: channel);
      addTearDown(service.dispose);
      final shares = <PendingSystemShare>[];
      final subscription = service.incomingShares.listen(shares.add);
      addTearDown(subscription.cancel);

      await sendShareReceived(tester, channel, {
        'text': '   ',
        'uris': <Object?>[],
      });

      expect(shares, isEmpty);

      await sendShareReceived(tester, channel, {
        'text': 'hello',
        'uris': [
          {
            'uri': 'content://media/2',
            'displayName': 'clip.mp4',
            'mimeType': 'video/mp4',
            'sizeBytes': 1024,
          },
        ],
      });
      await tester.pump();

      expect(shares, hasLength(1));
      expect(shares.single.text, 'hello');
      expect(shares.single.uris.single.uri, 'content://media/2');
      expect(shares.single.uris.single.displayName, 'clip.mp4');
      expect(shares.single.uris.single.mimeType, 'video/mp4');
      expect(shares.single.uris.single.sizeBytes, 1024);
    },
  );

  testWidgets(
    'android share intent service dispose prevents later shareReceived from adding',
    (tester) async {
      final channel = shareIntentTestChannel('disposed');
      final service = AndroidShareIntentService(channel: channel);

      final disposeFuture = service.dispose();
      await tester.pump();
      await disposeFuture;
      await sendShareReceived(tester, channel, {
        'text': 'late',
        'uris': <Object?>[],
      });

      expect(tester.takeException(), isNull);
    },
  );

  testWidgets(
    'android share intent service copySharedUriToAttachment passes maxBytes through channel',
    (tester) async {
      final channel = shareIntentTestChannel('copy-max-bytes');
      TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
          .setMockMethodCallHandler(channel, (call) async {
            expect(call.method, 'copySharedUriToCache');
            expect(call.arguments, {
              'uri': 'content://media/document/1',
              'displayName': 'report.txt',
              'mimeType': 'text/plain',
              'maxBytes': 4096,
            });
            return {
              'path': '/tmp/report.txt',
              'displayName': 'report.txt',
              'mimeType': 'text/plain',
              'sizeBytes': 123,
            };
          });
      addTearDown(() {
        TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
            .setMockMethodCallHandler(channel, null);
      });
      final service = AndroidShareIntentService(channel: channel);
      addTearDown(service.dispose);

      final attachment = await service.copySharedUriToAttachment(
        const SharedContentUri(
          uri: 'content://media/document/1',
          displayName: 'report.txt',
          mimeType: 'text/plain',
        ),
        maxBytes: 4096,
      );

      expect(attachment.path, '/tmp/report.txt');
      expect(attachment.fileName, 'report.txt');
      expect(attachment.mimeType, 'text/plain');
      expect(attachment.sizeBytes, 123);
    },
  );

  testWidgets('desktop app does not call Android share intent channel', (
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
      );

    await withTargetPlatform(TargetPlatform.linux, () async {
      await tester.pumpWidget(buildTestApp(api: api));
      await tester.pumpAndSettle();
      await unlock(tester);
      await tester.pumpAndSettle();
    });

    expect(tester.takeException(), isNull);
  });

  testWidgets(
    'Android pending text share opens picker after unlock and sends normally',
    (tester) async {
      final api = FakeHognetApi(hasIdentityVault: true)
        ..seedBootstrap(
          contacts: const [
            ContactSummary(
              userId: 'user:friend',
              displayName: 'Friend',
              publicKey: [1],
              encryptionPublicKey: [2],
              lastMessageText: 'hi',
              lastMessageAtMillis: 10,
            ),
          ],
        );
      final shareService = FakeAndroidShareIntentService(
        initialShare: const PendingSystemShare(text: 'https://example.com'),
      );

      await tester.pumpWidget(
        buildTestApp(
          api: api,
          settingsStore: MemoryAppSettingsStore(
            const AppSettingsSnapshot(languageCode: 'ru'),
          ),
          androidShareIntentService: shareService,
        ),
      );
      await tester.pumpAndSettle();
      await unlock(tester);
      await tester.pumpAndSettle();

      expect(find.text('Отправить в...'), findsOneWidget);
      await tester.tap(
        find.byKey(const ValueKey('chat-picker-contact-row-user:friend')),
      );
      await tester.pumpAndSettle();

      expect(api.savedChatText, 'https://example.com');
      expect(api.savedChatReplyToMessageId, isNull);
    },
  );

  testWidgets(
    'Android pending runtime text shares drain in FIFO order while picker is active',
    (tester) async {
      final api = FakeHognetApi(hasIdentityVault: true)
        ..seedBootstrap(
          contacts: const [
            ContactSummary(
              userId: 'user:friend',
              displayName: 'Friend',
              publicKey: [1],
              encryptionPublicKey: [2],
              lastMessageText: 'hi',
              lastMessageAtMillis: 10,
            ),
          ],
        );
      final shareService = FakeAndroidShareIntentService();

      await tester.pumpWidget(
        buildTestApp(api: api, androidShareIntentService: shareService),
      );
      await tester.pumpAndSettle();
      await unlock(tester);
      await tester.pumpAndSettle();

      shareService.emit(const PendingSystemShare(text: 'runtime one'));
      await tester.pumpAndSettle();
      expect(find.byType(ChatPickerSheet), findsOneWidget);

      shareService.emit(const PendingSystemShare(text: 'runtime two'));
      shareService.emit(const PendingSystemShare(text: 'runtime three'));
      await tester.pump();

      await tester.tap(
        find.byKey(const ValueKey('chat-picker-contact-row-user:friend')),
      );
      await tester.pumpAndSettle();

      expect(api.savedChatTexts, ['runtime one']);
      expect(find.byType(ChatPickerSheet), findsOneWidget);

      await tester.tap(
        find.byKey(const ValueKey('chat-picker-contact-row-user:friend')),
      );
      await tester.pumpAndSettle();

      expect(api.savedChatTexts, ['runtime one', 'runtime two']);
      expect(find.byType(ChatPickerSheet), findsOneWidget);

      await tester.tap(
        find.byKey(const ValueKey('chat-picker-contact-row-user:friend')),
      );
      await tester.pumpAndSettle();

      expect(api.savedChatTexts, [
        'runtime one',
        'runtime two',
        'runtime three',
      ]);
      expect(find.byType(ChatPickerSheet), findsNothing);
    },
  );

  testWidgets(
    'Android pending file share copies URI and sends a normal file offer',
    (tester) async {
      final api = FakeHognetApi(hasIdentityVault: true)
        ..seedBootstrap(
          contacts: const [
            ContactSummary(
              userId: 'user:friend',
              displayName: 'Friend',
              publicKey: [1],
              encryptionPublicKey: [2],
              lastMessageText: 'hi',
              lastMessageAtMillis: 10,
            ),
          ],
        );
      final shareService = FakeAndroidShareIntentService(
        initialShare: const PendingSystemShare(
          uris: [
            SharedContentUri(
              uri: 'content://media/document/1',
              displayName: 'report.txt',
              mimeType: 'text/plain',
              sizeBytes: 42,
            ),
          ],
        ),
      );

      await tester.pumpWidget(
        buildTestApp(api: api, androidShareIntentService: shareService),
      );
      await tester.pumpAndSettle();
      await unlock(tester);
      await tester.pumpAndSettle();

      expect(find.byType(ChatPickerSheet), findsOneWidget);
      await tester.tap(
        find.byKey(const ValueKey('chat-picker-contact-row-user:friend')),
      );
      await tester.pumpAndSettle();

      expect(shareService.copiedSharedUris, hasLength(1));
      expect(
        shareService.copiedSharedUris.single.uri,
        'content://media/document/1',
      );
      expect(shareService.copiedMaxBytes.single, 100 * 1024 * 1024);
      expect(api.createdFileOfferRecipientUserId, 'user:friend');
      expect(api.createdFileOfferReplyToMessageId, isNull);
      expect(api.createdFileOfferFiles, hasLength(1));
      expect(api.createdFileOfferFiles.single.path, '/tmp/report.txt');
      expect(api.createdFileOfferFiles.single.fileName, 'report.txt');
      expect(api.createdFileOfferFiles.single.mimeType, 'text/plain');
      expect(api.createdFileOfferFiles.single.presentation, 'file');
      expect(api.uploadFileTransferWithProgressCount, 1);
      expect(api.uploadedFileTransferId, 'transfer:1');
    },
  );

  testWidgets(
    'Android pending file share listens to upload progress and refreshes on completion',
    (tester) async {
      final uploadGate = Completer<void>();
      final api = FakeHognetApi(hasIdentityVault: true)
        ..uploadGate = uploadGate
        ..seedBootstrap(
          contacts: const [
            ContactSummary(
              userId: 'user:friend',
              displayName: 'Friend',
              publicKey: [1],
              encryptionPublicKey: [2],
              lastMessageText: 'hi',
              lastMessageAtMillis: 10,
            ),
          ],
        );
      final shareService = FakeAndroidShareIntentService(
        initialShare: const PendingSystemShare(
          uris: [
            SharedContentUri(
              uri: 'content://media/document/1',
              displayName: 'report.txt',
              mimeType: 'text/plain',
              sizeBytes: 42,
            ),
          ],
        ),
      );

      await tester.pumpWidget(
        buildTestApp(api: api, androidShareIntentService: shareService),
      );
      await tester.pumpAndSettle();
      await unlock(tester);
      await tester.pumpAndSettle();

      final bootstrapStateCountBeforeSend = api.bootstrapStateCount;
      await tester.tap(
        find.byKey(const ValueKey('chat-picker-contact-row-user:friend')),
      );
      await tester.pump();

      expect(api.uploadFileTransferWithProgressCount, 1);
      expect(api.uploadedFileTransferId, 'transfer:1');

      uploadGate.complete();
      await tester.pumpAndSettle();

      expect(
        api.bootstrapStateCount,
        greaterThan(bootstrapStateCountBeforeSend),
      );
    },
  );

  testWidgets(
    'Android pending combined text and file share does not send text if URI copy fails',
    (tester) async {
      final api = FakeHognetApi(hasIdentityVault: true)
        ..seedBootstrap(
          contacts: const [
            ContactSummary(
              userId: 'user:friend',
              displayName: 'Friend',
              publicKey: [1],
              encryptionPublicKey: [2],
              lastMessageText: 'hi',
              lastMessageAtMillis: 10,
            ),
          ],
        );
      final shareService = FakeAndroidShareIntentService(
        copyError: StateError('copy failed'),
        initialShare: const PendingSystemShare(
          text: 'file caption',
          uris: [
            SharedContentUri(
              uri: 'content://media/document/1',
              displayName: 'report.txt',
              mimeType: 'text/plain',
              sizeBytes: 42,
            ),
          ],
        ),
      );

      await tester.pumpWidget(
        buildTestApp(api: api, androidShareIntentService: shareService),
      );
      await tester.pumpAndSettle();
      await unlock(tester);
      await tester.pumpAndSettle();

      await tester.tap(
        find.byKey(const ValueKey('chat-picker-contact-row-user:friend')),
      );
      await tester.pumpAndSettle();

      expect(api.savedChatTexts, isEmpty);
      expect(api.createdFileOfferRecipientUserId, isNull);
      expect(find.textContaining('copy failed'), findsOneWidget);
    },
  );

  testWidgets(
    'Android pending file share rejects more than ten files before copying',
    (tester) async {
      final api = FakeHognetApi(hasIdentityVault: true)
        ..seedBootstrap(
          contacts: const [
            ContactSummary(
              userId: 'user:friend',
              displayName: 'Friend',
              publicKey: [1],
              encryptionPublicKey: [2],
              lastMessageText: 'hi',
              lastMessageAtMillis: 10,
            ),
          ],
        );
      final shareService = FakeAndroidShareIntentService(
        initialShare: PendingSystemShare(
          uris: [
            for (var index = 0; index < 11; index += 1)
              SharedContentUri(
                uri: 'content://media/document/$index',
                displayName: 'file-$index.txt',
                mimeType: 'text/plain',
                sizeBytes: 1,
              ),
          ],
        ),
      );

      await tester.pumpWidget(
        buildTestApp(api: api, androidShareIntentService: shareService),
      );
      await tester.pumpAndSettle();
      await unlock(tester);
      await tester.pumpAndSettle();

      await tester.tap(
        find.byKey(const ValueKey('chat-picker-contact-row-user:friend')),
      );
      await tester.pumpAndSettle();

      expect(shareService.copiedSharedUris, isEmpty);
      expect(api.createdFileOfferRecipientUserId, isNull);
      expect(find.textContaining('10 files'), findsOneWidget);
    },
  );
}
