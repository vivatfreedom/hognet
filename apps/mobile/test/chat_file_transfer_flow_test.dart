import 'dart:async';

// ignore: depend_on_referenced_packages
import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/app_settings.dart';
import 'package:hognet_mobile/src/hognet_api.dart';
// ignore: depend_on_referenced_packages

import 'support/hognet_test_harness.dart';

void main() {
  testWidgets('chat shows failed file transfer with retry action', (
    tester,
  ) async {
    final uploadGate = Completer<void>();
    final failedTransfer = FileTransferSummary(
      transferId: 'transfer:failed-file',
      messageId: 'message:failed-file',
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
          fileId: 'file:failed',
          fileName: 'failed.png',
          mimeType: 'image/png',
          presentation: 'image',
          size: 2048,
          localPath: '/tmp/failed.png',
          status: 'pending',
        ),
      ],
    );
    final api = FakeHognetApi(hasIdentityVault: true)
      ..uploadGate = uploadGate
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
          ChatMessageSummary(
            messageId: 'message:failed-file',
            senderUserId: 'user:fake',
            recipientUserId: 'user:friend',
            text: 'File: failed.png',
            createdAtMillis: 50,
            isOutgoing: true,
            fileTransfer: failedTransfer,
          ),
        ],
      );

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    expect(
      find.byKey(const Key('chat-file-card-message:failed-file')),
      findsOneWidget,
    );
    expect(
      find.byKey(const Key('retry-file-transfer-transfer:failed-file')),
      findsOneWidget,
    );

    await tester.tap(
      find.byKey(const Key('retry-file-transfer-transfer:failed-file')),
    );
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 100));

    expect(api.uploadedFileTransferId, 'transfer:failed-file');
    expect(api.uploadFileTransferCount, 0);
    expect(api.uploadFileTransferWithProgressCount, 1);
    expect(
      find.byKey(const Key('retry-file-transfer-transfer:failed-file')),
      findsNothing,
    );
    expect(
      find.byKey(const Key('cancel-upload-file-file:failed')),
      findsOneWidget,
    );
    expect(find.text('0 B / 2.0 KB'), findsOneWidget);

    api.emitUploadProgress(
      fileId: 'file:failed',
      fileName: 'failed.png',
      uploadedBytes: 1024,
      totalBytes: 2048,
    );
    await tester.pump();

    expect(find.text('1.0 KB / 2.0 KB'), findsOneWidget);

    uploadGate.complete();
    await tester.pumpAndSettle();

    expect(
      find.byKey(const Key('cancel-upload-file-file:failed')),
      findsNothing,
    );
  });

  testWidgets('chat opens local document transfer item externally', (
    tester,
  ) async {
    final fileOpenService = FakeFileOpenService();
    final transfer = FileTransferSummary(
      transferId: 'transfer:open-file',
      messageId: 'message:open-file',
      contactUserId: 'user:friend',
      direction: 'incoming',
      status: 'stored_local',
      presentation: 'document',
      totalSize: 2048,
      createdAtMillis: 50,
      readyAtMillis: 60,
      expiresAtMillis: 4000000000000,
      files: const [
        FileItemSummary(
          fileId: 'file:open',
          fileName: 'open.pdf',
          mimeType: 'application/pdf',
          presentation: 'document',
          size: 2048,
          localPath: '/tmp/open.pdf',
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
          ChatMessageSummary(
            messageId: 'message:open-file',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'File: open.pdf',
            createdAtMillis: 50,
            isOutgoing: false,
            fileTransfer: transfer,
          ),
        ],
      );

    await tester.pumpWidget(
      buildTestApp(api: api, fileOpenService: fileOpenService),
    );
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    expect(find.text('2.0 KB · stored_local'), findsNothing);
    await tester.tap(find.byKey(const Key('open-file-file:open')));
    await tester.pumpAndSettle();

    expect(fileOpenService.openedPath, '/tmp/open.pdf');
    expect(fileOpenService.openedMimeType, 'application/pdf');
  });

  testWidgets('chat renders local image transfer as a photo thumbnail', (
    tester,
  ) async {
    final imagePath = writeTestPng('photo.png');
    final transfer = FileTransferSummary(
      transferId: 'transfer:photo',
      messageId: 'message:photo',
      contactUserId: 'user:friend',
      direction: 'incoming',
      status: 'stored_local',
      presentation: 'image',
      totalSize: 2048,
      createdAtMillis: 50,
      readyAtMillis: 60,
      expiresAtMillis: 4000000000000,
      files: [
        FileItemSummary(
          fileId: 'file:photo',
          fileName: 'photo.png',
          mimeType: 'image/png',
          presentation: 'image',
          size: 2048,
          localPath: imagePath,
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
          ChatMessageSummary(
            messageId: 'message:photo',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'File: photo.png',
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

    expect(find.byKey(const Key('photo-grid-message:photo')), findsOneWidget);
    expect(find.byKey(const Key('photo-thumbnail-file:photo')), findsOneWidget);
    expect(find.byKey(const Key('open-file-file:photo')), findsNothing);

    await tester.tap(find.byKey(const Key('photo-thumbnail-file:photo')));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('photo-viewer')), findsOneWidget);
    expect(find.text('photo.png'), findsOneWidget);
  });

  testWidgets('mobile tap on photo opens viewer without message menu', (
    tester,
  ) async {
    await withTargetPlatform(TargetPlatform.android, () async {
      final imagePath = writeTestPng('photo-mobile-open.png');
      final transfer = FileTransferSummary(
        transferId: 'transfer:photo-mobile-open',
        messageId: 'message:photo-mobile-open',
        contactUserId: 'user:friend',
        direction: 'incoming',
        status: 'stored_local',
        presentation: 'image',
        totalSize: 2048,
        createdAtMillis: 50,
        readyAtMillis: 60,
        expiresAtMillis: 4000000000000,
        files: [
          FileItemSummary(
            fileId: 'file:photo-mobile-open',
            fileName: 'photo-mobile-open.png',
            mimeType: 'image/png',
            presentation: 'image',
            size: 2048,
            localPath: imagePath,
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
            ChatMessageSummary(
              messageId: 'message:photo-mobile-open',
              senderUserId: 'user:friend',
              recipientUserId: 'user:fake',
              text: 'File: photo-mobile-open.png',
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

      await tester.tap(
        find.byKey(const Key('photo-thumbnail-file:photo-mobile-open')),
      );
      await tester.pump(kDoubleTapTimeout + const Duration(milliseconds: 50));
      await tester.pumpAndSettle();

      expect(find.byKey(const Key('photo-viewer')), findsOneWidget);
      expect(find.text('photo-mobile-open.png'), findsOneWidget);
      expect(find.text('Copy'), findsNothing);
    });
  });

  testWidgets('mobile tap beside file bubble opens message context menu', (
    tester,
  ) async {
    await withTargetPlatform(TargetPlatform.android, () async {
      final imagePath = writeTestPng('photo-mobile-row-menu.png');
      final transfer = FileTransferSummary(
        transferId: 'transfer:photo-mobile-row-menu',
        messageId: 'message:photo-mobile-row-menu',
        contactUserId: 'user:friend',
        direction: 'incoming',
        status: 'stored_local',
        presentation: 'image',
        totalSize: 2048,
        createdAtMillis: 50,
        readyAtMillis: 60,
        expiresAtMillis: 4000000000000,
        files: [
          FileItemSummary(
            fileId: 'file:photo-mobile-row-menu',
            fileName: 'photo-mobile-row-menu.png',
            mimeType: 'image/png',
            presentation: 'image',
            size: 2048,
            localPath: imagePath,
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
            ChatMessageSummary(
              messageId: 'message:photo-mobile-row-menu',
              senderUserId: 'user:friend',
              recipientUserId: 'user:fake',
              text: 'File: photo-mobile-row-menu.png',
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

      final rowRect = tester.getRect(
        find.byKey(const Key('chat-message-message:photo-mobile-row-menu')),
      );
      final thumbnailRect = tester.getRect(
        find.byKey(const Key('photo-thumbnail-file:photo-mobile-row-menu')),
      );
      final tapPosition = Offset(rowRect.right - 12, thumbnailRect.center.dy);
      expect(thumbnailRect.contains(tapPosition), isFalse);

      await tester.tapAt(tapPosition);
      await tester.pump(kDoubleTapTimeout + const Duration(milliseconds: 50));
      await tester.pumpAndSettle();

      expect(find.byKey(const Key('photo-viewer')), findsNothing);
      expect(find.text('Copy'), findsOneWidget);
      expect(
        find.byKey(
          const Key('message-reaction-message:photo-mobile-row-menu-thumbs_up'),
        ),
        findsOneWidget,
      );
    });
  });

  testWidgets(
    'photo viewer navigates through chat photos with wheel and drag',
    (tester) async {
      final firstPath = writeTestPng('first.png');
      final secondPath = writeTestPng('second.png');
      final thirdPath = writeTestPng('third.png');
      final firstTransfer = FileTransferSummary(
        transferId: 'transfer:first-photo',
        messageId: 'message:first-photo',
        contactUserId: 'user:friend',
        direction: 'incoming',
        status: 'stored_local',
        presentation: 'image',
        totalSize: 1024,
        createdAtMillis: 50,
        readyAtMillis: 60,
        expiresAtMillis: 4000000000000,
        files: [
          FileItemSummary(
            fileId: 'file:first-photo',
            fileName: 'first.png',
            mimeType: 'image/png',
            presentation: 'image',
            size: 1024,
            localPath: firstPath,
            status: 'stored_local',
          ),
        ],
      );
      final bundleTransfer = FileTransferSummary(
        transferId: 'transfer:photo-bundle',
        messageId: 'message:photo-bundle',
        contactUserId: 'user:friend',
        direction: 'incoming',
        status: 'stored_local',
        presentation: 'image',
        totalSize: 2048,
        createdAtMillis: 70,
        readyAtMillis: 80,
        expiresAtMillis: 4000000000000,
        files: [
          FileItemSummary(
            fileId: 'file:second-photo',
            fileName: 'second.png',
            mimeType: 'image/png',
            presentation: 'image',
            size: 1024,
            localPath: secondPath,
            status: 'stored_local',
          ),
          FileItemSummary(
            fileId: 'file:third-photo',
            fileName: 'third.png',
            mimeType: 'image/png',
            presentation: 'image',
            size: 1024,
            localPath: thirdPath,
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
            ChatMessageSummary(
              messageId: 'message:first-photo',
              senderUserId: 'user:friend',
              recipientUserId: 'user:fake',
              text: 'File: first.png',
              createdAtMillis: 50,
              isOutgoing: false,
              fileTransfer: firstTransfer,
            ),
            ChatMessageSummary(
              messageId: 'message:photo-bundle',
              senderUserId: 'user:friend',
              recipientUserId: 'user:fake',
              text: 'Files',
              createdAtMillis: 70,
              isOutgoing: false,
              fileTransfer: bundleTransfer,
            ),
          ],
        );

      await tester.pumpWidget(buildTestApp(api: api));
      await tester.pumpAndSettle();
      await unlock(tester);
      await tester.tap(find.text('Friend').first);
      await tester.pumpAndSettle();

      expect(
        find.byKey(const Key('photo-grid-message:photo-bundle')),
        findsOneWidget,
      );
      expect(
        find.byKey(const Key('photo-thumbnail-file:second-photo')),
        findsOneWidget,
      );
      expect(
        find.byKey(const Key('photo-thumbnail-file:third-photo')),
        findsOneWidget,
      );

      await tester.tap(
        find.byKey(const Key('photo-thumbnail-file:first-photo')),
      );
      await tester.pumpAndSettle();

      expect(find.byKey(const Key('photo-viewer')), findsOneWidget);
      expect(find.text('first.png'), findsOneWidget);

      await tester.sendEventToBinding(
        PointerScrollEvent(
          position: tester.getCenter(find.byKey(const Key('photo-viewer'))),
          scrollDelta: const Offset(0, 120),
        ),
      );
      await tester.pumpAndSettle();

      expect(find.text('second.png'), findsOneWidget);

      await tester.drag(
        find.byKey(const Key('photo-viewer-page-view')),
        const Offset(-500, 0),
      );
      await tester.pumpAndSettle();

      expect(find.text('third.png'), findsOneWidget);

      await tester.drag(
        find.byKey(const Key('photo-viewer-page-view')),
        const Offset(500, 0),
      );
      await tester.pumpAndSettle();

      expect(find.text('second.png'), findsOneWidget);

      await tester.sendEventToBinding(
        PointerScrollEvent(
          position: tester.getCenter(find.byKey(const Key('photo-viewer'))),
          scrollDelta: const Offset(0, -120),
        ),
      );
      await tester.pumpAndSettle();

      expect(find.text('first.png'), findsOneWidget);
    },
  );

  testWidgets('photo viewer closes when escape is pressed', (tester) async {
    await openSinglePhotoViewer(tester);

    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('photo-viewer')), findsNothing);
  });

  testWidgets('photo viewer closes when backdrop is clicked', (tester) async {
    await openSinglePhotoViewer(tester);

    await tester.tapAt(const Offset(24, 520));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('photo-viewer')), findsNothing);
  });

  testWidgets('photo viewer closes when dragged down', (tester) async {
    await openSinglePhotoViewer(tester);

    await tester.drag(
      find.byKey(const Key('photo-viewer-page-view')),
      const Offset(0, 240),
    );
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('photo-viewer')), findsNothing);
  });

  testWidgets('photo viewer toggles the header when image is tapped', (
    tester,
  ) async {
    await openSinglePhotoViewer(tester);

    expect(find.byKey(const Key('photo-viewer-title')), findsOneWidget);
    expect(find.byKey(const Key('photo-viewer-close')), findsOneWidget);

    await tester.tap(find.byKey(const Key('photo-viewer-image-file:dismiss')));
    await tester.pump(kDoubleTapTimeout + const Duration(milliseconds: 1));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('photo-viewer')), findsOneWidget);
    expect(find.byKey(const Key('photo-viewer-title')), findsNothing);
    expect(find.byKey(const Key('photo-viewer-close')), findsNothing);

    await tester.tap(find.byKey(const Key('photo-viewer-image-file:dismiss')));
    await tester.pump(kDoubleTapTimeout + const Duration(milliseconds: 1));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('photo-viewer-title')), findsOneWidget);
    expect(find.byKey(const Key('photo-viewer-close')), findsOneWidget);
  });

  testWidgets('photo viewer hides system overlays with the header', (
    tester,
  ) async {
    final systemUiCalls = <MethodCall>[];
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(SystemChannels.platform, (call) async {
          if (call.method == 'SystemChrome.setEnabledSystemUIMode') {
            systemUiCalls.add(call);
          }
          return null;
        });
    addTearDown(() {
      TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
          .setMockMethodCallHandler(SystemChannels.platform, null);
    });

    await openSinglePhotoViewer(tester);

    await tester.tap(find.byKey(const Key('photo-viewer-image-file:dismiss')));
    await tester.pump(kDoubleTapTimeout + const Duration(milliseconds: 1));
    await tester.pumpAndSettle();

    expect(
      systemUiCalls.map((call) => call.arguments),
      contains('SystemUiMode.immersiveSticky'),
    );

    await tester.tap(find.byKey(const Key('photo-viewer-image-file:dismiss')));
    await tester.pump(kDoubleTapTimeout + const Duration(milliseconds: 1));
    await tester.pumpAndSettle();

    expect(
      systemUiCalls.map((call) => call.arguments),
      contains('SystemUiMode.edgeToEdge'),
    );
  });

  testWidgets('photo viewer header scrim covers the status bar area', (
    tester,
  ) async {
    tester.view.padding = const FakeViewPadding(top: 24);
    tester.view.viewPadding = const FakeViewPadding(top: 24);
    addTearDown(() {
      tester.view.resetPadding();
      tester.view.resetViewPadding();
    });

    await openSinglePhotoViewer(tester);

    final titleScrim = find.byWidgetPredicate(
      (widget) =>
          widget is DecoratedBox &&
          widget.decoration is BoxDecoration &&
          (widget.decoration as BoxDecoration).color ==
              Colors.black.withValues(alpha: 0.58),
    );
    final scrimRect = tester.getRect(titleScrim.first);
    final statusBarHeight =
        tester.view.padding.top / tester.view.devicePixelRatio;

    expect(scrimRect.top, 0);
    expect(scrimRect.height, 56 + statusBarHeight);
  });

  testWidgets('photo viewer double tap toggles two times zoom', (tester) async {
    await openSinglePhotoViewer(tester);
    final controller = tester
        .widget<InteractiveViewer>(find.byType(InteractiveViewer))
        .transformationController!;

    expect(controller.value.getMaxScaleOnAxis(), 1);

    await tester.tap(find.byKey(const Key('photo-viewer-image-file:dismiss')));
    await tester.pump(kDoubleTapMinTime);
    await tester.tap(find.byKey(const Key('photo-viewer-image-file:dismiss')));
    await tester.pumpAndSettle();

    expect(controller.value.getMaxScaleOnAxis(), closeTo(2, 0.001));

    await tester.tap(find.byKey(const Key('photo-viewer-image-file:dismiss')));
    await tester.pump(kDoubleTapMinTime);
    await tester.tap(find.byKey(const Key('photo-viewer-image-file:dismiss')));
    await tester.pumpAndSettle();

    expect(controller.value.getMaxScaleOnAxis(), closeTo(1, 0.001));
  });

  testWidgets('photo viewer pinch zooms the image', (tester) async {
    await openSinglePhotoViewer(tester);
    final controller = tester
        .widget<InteractiveViewer>(find.byType(InteractiveViewer))
        .transformationController!;
    final center = tester.getCenter(
      find.byKey(const Key('photo-viewer-image-file:dismiss')),
    );

    final firstFinger = await tester.startGesture(
      center - const Offset(24, 0),
      pointer: 1,
    );
    final secondFinger = await tester.startGesture(
      center + const Offset(24, 0),
      pointer: 2,
    );
    await tester.pump();

    await firstFinger.moveTo(center - const Offset(96, 0));
    await secondFinger.moveTo(center + const Offset(96, 0));
    await tester.pump();
    await firstFinger.up();
    await secondFinger.up();
    await tester.pumpAndSettle();

    expect(controller.value.getMaxScaleOnAxis(), greaterThan(1));
  });

  testWidgets('photo viewer vertical pinch zooms without closing', (
    tester,
  ) async {
    await openSinglePhotoViewer(tester);
    final controller = tester
        .widget<InteractiveViewer>(find.byType(InteractiveViewer))
        .transformationController!;
    final center = tester.getCenter(
      find.byKey(const Key('photo-viewer-image-file:dismiss')),
    );

    final firstFinger = await tester.startGesture(
      center - const Offset(0, 24),
      pointer: 1,
    );
    final secondFinger = await tester.startGesture(
      center + const Offset(0, 24),
      pointer: 2,
    );
    await tester.pump();

    await firstFinger.moveTo(center - const Offset(0, 96));
    await secondFinger.moveTo(center + const Offset(0, 96));
    await tester.pump();
    await firstFinger.up();
    await secondFinger.up();
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('photo-viewer')), findsOneWidget);
    expect(controller.value.getMaxScaleOnAxis(), greaterThan(1));
  });

  testWidgets('photo viewer snaps underscaled pinch back to original size', (
    tester,
  ) async {
    await openSinglePhotoViewer(tester);
    final controller = tester
        .widget<InteractiveViewer>(find.byType(InteractiveViewer))
        .transformationController!;
    final center = tester.getCenter(
      find.byKey(const Key('photo-viewer-image-file:dismiss')),
    );

    final firstFinger = await tester.startGesture(
      center - const Offset(96, 0),
      pointer: 1,
    );
    final secondFinger = await tester.startGesture(
      center + const Offset(96, 0),
      pointer: 2,
    );
    await tester.pump();

    await firstFinger.moveTo(center - const Offset(24, 0));
    await secondFinger.moveTo(center + const Offset(24, 0));
    await tester.pump();

    expect(controller.value.getMaxScaleOnAxis(), lessThan(1));

    await firstFinger.up();
    await secondFinger.up();
    await tester.pumpAndSettle();

    expect(controller.value.getMaxScaleOnAxis(), closeTo(1, 0.001));
  });

  testWidgets('photo viewer image tap target does not own drag gestures', (
    tester,
  ) async {
    await openSinglePhotoViewer(tester);

    final imageGestureDetectors = tester
        .widgetList<GestureDetector>(find.byType(GestureDetector))
        .where((detector) => detector.behavior == HitTestBehavior.deferToChild);

    expect(imageGestureDetectors, isNotEmpty);
    expect(
      imageGestureDetectors.any(
        (detector) =>
            detector.onVerticalDragStart != null ||
            detector.onVerticalDragUpdate != null ||
            detector.onVerticalDragEnd != null ||
            detector.onVerticalDragCancel != null,
      ),
      isFalse,
    );
  });

  testWidgets('photo viewer outer layer does not own drag gestures', (
    tester,
  ) async {
    await openSinglePhotoViewer(tester);

    final outerGestureDetectors = tester
        .widgetList<GestureDetector>(find.byType(GestureDetector))
        .where((detector) => detector.behavior == HitTestBehavior.opaque);

    expect(outerGestureDetectors, isNotEmpty);
    expect(
      outerGestureDetectors.any(
        (detector) =>
            detector.onVerticalDragStart != null ||
            detector.onVerticalDragUpdate != null ||
            detector.onVerticalDragEnd != null ||
            detector.onVerticalDragCancel != null,
      ),
      isFalse,
    );
  });

  testWidgets('photo viewer plain wheel does not zoom at the list edge', (
    tester,
  ) async {
    await openSinglePhotoViewer(tester);

    final viewerBefore = tester.widget<InteractiveViewer>(
      find.byType(InteractiveViewer),
    );
    expect(viewerBefore.scaleFactor, double.infinity);
    final scaleBefore =
        viewerBefore.transformationController?.value.getMaxScaleOnAxis() ?? 1;

    await tester.sendEventToBinding(
      PointerScrollEvent(
        position: tester.getCenter(
          find.byKey(const Key('photo-viewer-image-file:dismiss')),
        ),
        scrollDelta: const Offset(0, -120),
      ),
    );
    await tester.pumpAndSettle();

    final viewerAfter = tester.widget<InteractiveViewer>(
      find.byType(InteractiveViewer),
    );
    expect(
      viewerAfter.transformationController?.value.getMaxScaleOnAxis() ?? 1,
      scaleBefore,
    );
    expect(find.text('dismiss.png'), findsOneWidget);
  });

  testWidgets('photo viewer zooms with control and mouse wheel', (
    tester,
  ) async {
    await openSinglePhotoViewer(tester);

    final viewerBefore = tester.widget<InteractiveViewer>(
      find.byType(InteractiveViewer),
    );
    final scaleBefore =
        viewerBefore.transformationController?.value.getMaxScaleOnAxis() ?? 1;

    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await tester.sendEventToBinding(
      PointerScrollEvent(
        position: tester.getCenter(
          find.byKey(const Key('photo-viewer-image-file:dismiss')),
        ),
        scrollDelta: const Offset(0, -120),
      ),
    );
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await tester.pumpAndSettle();

    final viewerAfter = tester.widget<InteractiveViewer>(
      find.byType(InteractiveViewer),
    );
    expect(viewerAfter.transformationController, isNotNull);
    expect(
      viewerAfter.transformationController!.value.getMaxScaleOnAxis(),
      greaterThan(scaleBefore),
    );
    expect(find.text('dismiss.png'), findsOneWidget);
  });

  testWidgets('photo viewer wheel zoom keeps the cursor point anchored', (
    tester,
  ) async {
    await openSinglePhotoViewer(tester);

    final viewerFinder = find.byType(InteractiveViewer);
    final viewerBefore = tester.widget<InteractiveViewer>(viewerFinder);
    final controller = viewerBefore.transformationController!;
    final viewerBox = tester.renderObject<RenderBox>(viewerFinder);
    final localPoint = Offset(
      viewerBox.size.width * 0.25,
      viewerBox.size.height * 0.7,
    );
    final globalPoint = viewerBox.localToGlobal(localPoint);
    final sceneBefore = controller.toScene(localPoint);
    final scaleBefore = controller.value.getMaxScaleOnAxis();

    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await tester.sendEventToBinding(
      PointerScrollEvent(
        position: globalPoint,
        scrollDelta: const Offset(0, -120),
      ),
    );
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await tester.pumpAndSettle();

    final sceneAfter = controller.toScene(localPoint);
    expect(controller.value.getMaxScaleOnAxis(), greaterThan(scaleBefore));
    expect(sceneAfter.dx, closeTo(sceneBefore.dx, 0.001));
    expect(sceneAfter.dy, closeTo(sceneBefore.dy, 0.001));
  });

  testWidgets('photo viewer pans zoomed image instead of closing', (
    tester,
  ) async {
    await openSinglePhotoViewer(tester);
    final controller = tester
        .widget<InteractiveViewer>(find.byType(InteractiveViewer))
        .transformationController!;

    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await tester.sendEventToBinding(
      PointerScrollEvent(
        position: tester.getCenter(
          find.byKey(const Key('photo-viewer-image-file:dismiss')),
        ),
        scrollDelta: const Offset(0, -120),
      ),
    );
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await tester.pumpAndSettle();

    final before = controller.value.clone();
    await tester.dragFrom(
      tester.getCenter(find.byKey(const Key('photo-viewer'))),
      const Offset(0, 160),
    );
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('photo-viewer')), findsOneWidget);
    expect(
      controller.value.getTranslation().y,
      isNot(before.getTranslation().y),
    );
  });

  testWidgets('photo viewer pans zoomed image instead of changing page', (
    tester,
  ) async {
    await openPhotoViewerWithFiles(tester, ['first.png', 'second.png']);
    final controller = tester
        .widget<InteractiveViewer>(find.byType(InteractiveViewer))
        .transformationController!;

    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await tester.sendEventToBinding(
      PointerScrollEvent(
        position: tester.getCenter(
          find.byKey(const Key('photo-viewer-image-file:first')),
        ),
        scrollDelta: const Offset(0, -120),
      ),
    );
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await tester.pumpAndSettle();

    final before = controller.value.clone();
    await tester.dragFrom(
      tester.getCenter(find.byKey(const Key('photo-viewer'))),
      const Offset(-180, 0),
    );
    await tester.pumpAndSettle();

    expect(find.text('first.png'), findsOneWidget);
    expect(
      controller.value.getTranslation().x,
      isNot(before.getTranslation().x),
    );
  });

  testWidgets('chat file context menu saves and reveals local file', (
    tester,
  ) async {
    final fileDownloadService = FakeFileDownloadService();
    final menuPath = writeTestPng('menu.png');
    final transfer = FileTransferSummary(
      transferId: 'transfer:menu-file',
      messageId: 'message:menu-file',
      contactUserId: 'user:friend',
      direction: 'incoming',
      status: 'stored_local',
      presentation: 'image',
      totalSize: 2048,
      createdAtMillis: 50,
      readyAtMillis: 60,
      expiresAtMillis: 4000000000000,
      files: [
        FileItemSummary(
          fileId: 'file:menu',
          fileName: 'menu.png',
          mimeType: 'image/png',
          presentation: 'image',
          size: 2048,
          localPath: menuPath,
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
          ChatMessageSummary(
            messageId: 'message:menu-file',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'File: menu.png',
            createdAtMillis: 50,
            isOutgoing: false,
            fileTransfer: transfer,
          ),
        ],
      );

    await tester.pumpWidget(
      buildTestApp(api: api, fileDownloadService: fileDownloadService),
    );
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    await tester.longPress(find.byKey(const Key('photo-thumbnail-file:menu')));
    await tester.pumpAndSettle();

    expect(find.text('Save as'), findsOneWidget);
    expect(find.text('Show in folder'), findsOneWidget);

    await tester.tap(find.byKey(const Key('file-context-save-as-file:menu')));
    await tester.pumpAndSettle();

    expect(fileDownloadService.savedSourcePath, menuPath);
    expect(fileDownloadService.savedSuggestedName, 'menu.png');
    expect(fileDownloadService.savedMimeType, 'image/png');
    expect(
      find.text('File saved to /tmp/hognet-downloads/menu.png.'),
      findsOneWidget,
    );

    await tester.longPress(find.byKey(const Key('photo-thumbnail-file:menu')));
    await tester.pumpAndSettle();
    await tester.tap(
      find.byKey(const Key('file-context-show-in-folder-file:menu')),
    );
    await tester.pumpAndSettle();

    expect(fileDownloadService.shownInFolderPath, menuPath);
  });

  testWidgets('chat file context menu targets each local file in a bundle', (
    tester,
  ) async {
    final fileDownloadService = FakeFileDownloadService();
    final firstPath = writeTestPng('first.png');
    final secondPath = writeTestPng('second.png');
    final transfer = FileTransferSummary(
      transferId: 'transfer:menu-files',
      messageId: 'message:menu-files',
      contactUserId: 'user:friend',
      direction: 'incoming',
      status: 'stored_local',
      presentation: 'image',
      totalSize: 4096,
      createdAtMillis: 50,
      readyAtMillis: 60,
      expiresAtMillis: 4000000000000,
      files: [
        FileItemSummary(
          fileId: 'file:first',
          fileName: 'first.png',
          mimeType: 'image/png',
          presentation: 'image',
          size: 2048,
          localPath: firstPath,
          status: 'stored_local',
        ),
        FileItemSummary(
          fileId: 'file:second',
          fileName: 'second.png',
          mimeType: 'image/png',
          presentation: 'image',
          size: 2048,
          localPath: secondPath,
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
          ChatMessageSummary(
            messageId: 'message:menu-files',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'Files',
            createdAtMillis: 50,
            isOutgoing: false,
            fileTransfer: transfer,
          ),
        ],
      );

    await tester.pumpWidget(
      buildTestApp(api: api, fileDownloadService: fileDownloadService),
    );
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    await tester.longPress(
      find.byKey(const Key('photo-thumbnail-file:second')),
    );
    await tester.pumpAndSettle();

    expect(find.text('Save as'), findsOneWidget);
    expect(find.text('Show in folder'), findsOneWidget);

    await tester.tap(find.byKey(const Key('file-context-save-as-file:second')));
    await tester.pumpAndSettle();

    expect(fileDownloadService.savedSourcePath, secondPath);
    expect(fileDownloadService.savedSuggestedName, 'second.png');
    expect(fileDownloadService.savedMimeType, 'image/png');

    await tester.longPress(
      find.byKey(const Key('photo-thumbnail-file:second')),
    );
    await tester.pumpAndSettle();
    await tester.tap(
      find.byKey(const Key('file-context-show-in-folder-file:second')),
    );
    await tester.pumpAndSettle();

    expect(fileDownloadService.shownInFolderPath, secondPath);
  });

  testWidgets('chat downloads incoming ready file before it can be opened', (
    tester,
  ) async {
    final fileOpenService = FakeFileOpenService();
    final fileDownloadService = FakeFileDownloadService();
    final downloadGate = Completer<void>();
    final transfer = FileTransferSummary(
      transferId: 'transfer:ready-file',
      messageId: 'message:ready-file',
      contactUserId: 'user:friend',
      direction: 'incoming',
      status: 'ready',
      presentation: 'image',
      totalSize: 2048,
      createdAtMillis: 50,
      readyAtMillis: 60,
      expiresAtMillis: 4000000000000,
      files: const [
        FileItemSummary(
          fileId: 'file:ready',
          fileName: 'ready.png',
          mimeType: 'image/png',
          presentation: 'image',
          size: 2048,
          localPath: null,
          status: 'ready',
        ),
      ],
    );
    final api = FakeHognetApi(hasIdentityVault: true)
      ..downloadGate = downloadGate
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
          ChatMessageSummary(
            messageId: 'message:ready-file',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'File: ready.png',
            createdAtMillis: 50,
            isOutgoing: false,
            fileTransfer: transfer,
          ),
        ],
      );

    await tester.pumpWidget(
      buildTestApp(
        api: api,
        fileOpenService: fileOpenService,
        fileDownloadService: fileDownloadService,
      ),
    );
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('download-file-file:ready')), findsOneWidget);
    expect(find.byKey(const Key('open-file-file:ready')), findsNothing);
    expect(find.text('2.0 KB'), findsOneWidget);
    expect(find.text('2.0 KB · ready'), findsNothing);

    await tester.tap(find.byKey(const Key('download-file-file:ready')));
    await tester.pump();

    expect(find.byType(CircularProgressIndicator), findsOneWidget);
    expect(find.text('0 B / 2.0 KB'), findsOneWidget);

    api.emitDownloadProgress(
      fileId: 'file:ready',
      fileName: 'ready.png',
      downloadedBytes: 1024,
      totalBytes: 2048,
    );
    await tester.pump();

    expect(find.text('1.0 KB / 2.0 KB'), findsOneWidget);

    downloadGate.complete();
    await tester.pumpAndSettle();

    expect(api.downloadedFileTransferId, 'transfer:ready-file');
    expect(api.downloadOutputDir, '/tmp/hognet-downloads');
    expect(fileOpenService.openedPath, isNull);
    expect(find.byKey(const Key('download-file-file:ready')), findsNothing);
    expect(find.byKey(const Key('photo-thumbnail-file:ready')), findsOneWidget);
    expect(find.text('2.0 KB · stored_local'), findsNothing);
  });

  testWidgets('incoming offered file shows sender upload state', (
    tester,
  ) async {
    final transfer = FileTransferSummary(
      transferId: 'transfer:offered-file',
      messageId: 'message:offered-file',
      contactUserId: 'user:friend',
      direction: 'incoming',
      status: 'offered',
      presentation: 'document',
      totalSize: 4096,
      createdAtMillis: 50,
      readyAtMillis: null,
      expiresAtMillis: 4000000000000,
      files: const [
        FileItemSummary(
          fileId: 'file:offered',
          fileName: 'draft.zip',
          mimeType: 'application/zip',
          presentation: 'document',
          size: 4096,
          localPath: null,
          status: 'offered',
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
        messages: [
          ChatMessageSummary(
            messageId: 'message:offered-file',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'File: draft.zip',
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
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 300));

    expect(find.text('draft.zip'), findsOneWidget);
    expect(find.text('Sender is uploading file'), findsOneWidget);
    expect(
      find.byKey(const Key('waiting-file-dots-file:offered')),
      findsOneWidget,
    );
    expect(find.byKey(const Key('download-file-file:offered')), findsNothing);
    expect(find.byKey(const Key('open-file-file:offered')), findsNothing);

    await tester.pumpWidget(const SizedBox.shrink());
    await tester.pump(const Duration(milliseconds: 300));
  });

  testWidgets(
    'incoming ready file within the auto download limit downloads itself',
    (tester) async {
      final fileDownloadService = FakeFileDownloadService(
        directory: '/tmp/auto-downloads',
      );
      final transfer = FileTransferSummary(
        transferId: 'transfer:auto-file',
        messageId: 'message:auto-file',
        contactUserId: 'user:friend',
        direction: 'incoming',
        status: 'ready',
        presentation: 'image',
        totalSize: 200 * 1024,
        createdAtMillis: 50,
        readyAtMillis: 60,
        expiresAtMillis: 4000000000000,
        files: const [
          FileItemSummary(
            fileId: 'file:auto',
            fileName: 'auto.jpg',
            mimeType: 'image/jpeg',
            presentation: 'image',
            size: 200 * 1024,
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
            ChatMessageSummary(
              messageId: 'message:auto-file',
              senderUserId: 'user:friend',
              recipientUserId: 'user:fake',
              text: 'File: auto.jpg',
              createdAtMillis: 50,
              isOutgoing: false,
              fileTransfer: transfer,
            ),
          ],
        )
        ..autoDownloadFileTransfers = [transfer];

      await tester.pumpWidget(
        buildTestApp(api: api, fileDownloadService: fileDownloadService),
      );
      await tester.pumpAndSettle();
      await unlock(tester);
      await tester.pumpAndSettle();

      expect(api.downloadedFileTransferId, 'transfer:auto-file');
      expect(api.downloadOutputDir, '/tmp/auto-downloads');
      expect(api.listAutoDownloadFileTransfersCount, greaterThan(0));
      expect(api.listChatMessagesCount, 0);

      await tester.tap(find.text('Friend').first);
      await tester.pumpAndSettle();

      expect(find.byKey(const Key('download-file-file:auto')), findsNothing);
      expect(
        find.byKey(const Key('photo-thumbnail-file:auto')),
        findsOneWidget,
      );
    },
  );

  testWidgets(
    'incoming ready voice file under sixteen MiB downloads automatically',
    (tester) async {
      final fileDownloadService = FakeFileDownloadService(
        directory: '/tmp/auto-downloads',
      );
      const transfer = FileTransferSummary(
        transferId: 'transfer:auto-voice',
        messageId: 'message:auto-voice',
        contactUserId: 'user:friend',
        direction: 'incoming',
        status: 'ready',
        presentation: 'voice',
        totalSize: 12 * 1024 * 1024,
        createdAtMillis: 50,
        readyAtMillis: 60,
        expiresAtMillis: 4000000000000,
        files: [
          FileItemSummary(
            fileId: 'file:auto-voice',
            fileName: 'voice-message.m4a',
            mimeType: 'audio/mp4',
            presentation: 'voice',
            size: 12 * 1024 * 1024,
            localPath: null,
            status: 'ready',
            voiceDurationMillis: 4200,
            voiceWaveform: [0, 128, 255],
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
              messageId: 'message:auto-voice',
              senderUserId: 'user:friend',
              recipientUserId: 'user:fake',
              text: 'File: voice-message.m4a',
              createdAtMillis: 50,
              isOutgoing: false,
              fileTransfer: transfer,
            ),
          ],
        )
        ..autoDownloadFileTransfers = const [transfer];

      await tester.pumpWidget(
        buildTestApp(
          api: api,
          fileDownloadService: fileDownloadService,
          settingsStore: MemoryAppSettingsStore(
            const AppSettingsSnapshot(maxAutomaticDownloadBytes: 1024),
          ),
        ),
      );
      await tester.pumpAndSettle();
      await unlock(tester);
      await tester.pumpAndSettle();

      expect(api.downloadedFileTransferId, 'transfer:auto-voice');
      expect(api.downloadOutputDir, '/tmp/auto-downloads');
      expect(api.listAutoDownloadFileTransfersCount, greaterThan(0));
    },
  );

  testWidgets(
    'incoming ready video note under thirty-two MiB downloads automatically',
    (tester) async {
      final fileDownloadService = FakeFileDownloadService(
        directory: '/tmp/auto-downloads',
      );
      const transfer = FileTransferSummary(
        transferId: 'transfer:auto-video-note',
        messageId: 'message:auto-video-note',
        contactUserId: 'user:friend',
        direction: 'incoming',
        status: 'ready',
        presentation: 'video_note',
        totalSize: 24 * 1024 * 1024,
        createdAtMillis: 50,
        readyAtMillis: 60,
        expiresAtMillis: 4000000000000,
        files: [
          FileItemSummary(
            fileId: 'file:auto-video-note',
            fileName: 'video-note.mp4',
            mimeType: 'video/mp4',
            presentation: 'video_note',
            size: 24 * 1024 * 1024,
            localPath: null,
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
          messages: const [],
        )
        ..autoDownloadFileTransfers = const [transfer];

      await tester.pumpWidget(
        buildTestApp(
          api: api,
          fileDownloadService: fileDownloadService,
          settingsStore: MemoryAppSettingsStore(
            const AppSettingsSnapshot(maxAutomaticDownloadBytes: 1024),
          ),
        ),
      );
      await tester.pumpAndSettle();
      await unlock(tester);
      await tester.pumpAndSettle();

      expect(api.downloadedFileTransferId, 'transfer:auto-video-note');
      expect(api.downloadOutputDir, '/tmp/auto-downloads');
      expect(api.listAutoDownloadFileTransfersCount, greaterThan(0));
    },
  );

  testWidgets(
    'incoming ready video note over thirty-two MiB waits for manual download',
    (tester) async {
      final fileDownloadService = FakeFileDownloadService(
        directory: '/tmp/auto-downloads',
      );
      const transfer = FileTransferSummary(
        transferId: 'transfer:large-video-note',
        messageId: 'message:large-video-note',
        contactUserId: 'user:friend',
        direction: 'incoming',
        status: 'ready',
        presentation: 'video_note',
        totalSize: 33 * 1024 * 1024,
        createdAtMillis: 50,
        readyAtMillis: 60,
        expiresAtMillis: 4000000000000,
        files: [
          FileItemSummary(
            fileId: 'file:large-video-note',
            fileName: 'large-video-note.mp4',
            mimeType: 'video/mp4',
            presentation: 'video_note',
            size: 33 * 1024 * 1024,
            localPath: null,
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
          messages: const [],
        )
        ..autoDownloadFileTransfers = const [transfer];

      await tester.pumpWidget(
        buildTestApp(
          api: api,
          fileDownloadService: fileDownloadService,
          settingsStore: MemoryAppSettingsStore(
            const AppSettingsSnapshot(
              maxAutomaticDownloadBytes: 64 * 1024 * 1024,
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();
      await unlock(tester);
      await tester.pumpAndSettle();

      expect(api.downloadedFileTransferId, isNull);
      expect(api.listAutoDownloadFileTransfersCount, greaterThan(0));
    },
  );

  testWidgets(
    'voice auto download is not hidden by oversized generic candidates',
    (tester) async {
      final fileDownloadService = FakeFileDownloadService(
        directory: '/tmp/auto-downloads',
      );
      final oversizedGenericTransfers = List<FileTransferSummary>.generate(
        20,
        (index) => FileTransferSummary(
          transferId: 'transfer:oversized-generic-$index',
          messageId: 'message:oversized-generic-$index',
          contactUserId: 'user:friend',
          direction: 'incoming',
          status: 'ready',
          presentation: 'document',
          totalSize: 2 * 1024 * 1024,
          createdAtMillis: index,
          readyAtMillis: index,
          expiresAtMillis: 4000000000000,
          files: [
            FileItemSummary(
              fileId: 'file:oversized-generic-$index',
              fileName: 'oversized-generic-$index.txt',
              mimeType: 'text/plain',
              presentation: 'document',
              size: 2 * 1024 * 1024,
              localPath: null,
              status: 'ready',
            ),
          ],
        ),
      );
      const voiceTransfer = FileTransferSummary(
        transferId: 'transfer:auto-voice',
        messageId: 'message:auto-voice',
        contactUserId: 'user:friend',
        direction: 'incoming',
        status: 'ready',
        presentation: 'voice',
        totalSize: 12 * 1024 * 1024,
        createdAtMillis: 100,
        readyAtMillis: 100,
        expiresAtMillis: 4000000000000,
        files: [
          FileItemSummary(
            fileId: 'file:auto-voice',
            fileName: 'voice-message.m4a',
            mimeType: 'audio/mp4',
            presentation: 'voice',
            size: 12 * 1024 * 1024,
            localPath: null,
            status: 'ready',
            voiceDurationMillis: 4200,
            voiceWaveform: [0, 128, 255],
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
          messages: const [],
        )
        ..autoDownloadFileTransfers = [
          ...oversizedGenericTransfers,
          voiceTransfer,
        ];

      await tester.pumpWidget(
        buildTestApp(
          api: api,
          fileDownloadService: fileDownloadService,
          settingsStore: MemoryAppSettingsStore(
            const AppSettingsSnapshot(maxAutomaticDownloadBytes: 1024),
          ),
        ),
      );
      await tester.pumpAndSettle();
      await unlock(tester);
      await tester.pumpAndSettle();

      expect(api.downloadedFileTransferId, 'transfer:auto-voice');
      expect(api.downloadOutputDir, '/tmp/auto-downloads');
      expect(api.listAutoDownloadFileTransfersCount, greaterThan(0));
    },
  );

  testWidgets('active chat reloads after background auto download completes', (
    tester,
  ) async {
    final fileDownloadService = FakeFileDownloadService(
      directory: '/tmp/auto-downloads',
    );
    final downloadGate = Completer<void>();
    final transfer = FileTransferSummary(
      transferId: 'transfer:active-auto-file',
      messageId: 'message:active-auto-file',
      contactUserId: 'user:friend',
      direction: 'incoming',
      status: 'ready',
      presentation: 'image',
      totalSize: 200 * 1024,
      createdAtMillis: 50,
      readyAtMillis: 60,
      expiresAtMillis: 4000000000000,
      files: const [
        FileItemSummary(
          fileId: 'file:active-auto',
          fileName: 'active-auto.jpg',
          mimeType: 'image/jpeg',
          presentation: 'image',
          size: 200 * 1024,
          localPath: null,
          status: 'ready',
        ),
      ],
    );
    final api = FakeHognetApi(hasIdentityVault: true)
      ..downloadGate = downloadGate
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
          ChatMessageSummary(
            messageId: 'message:active-auto-file',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'File: active-auto.jpg',
            createdAtMillis: 50,
            isOutgoing: false,
            fileTransfer: transfer,
          ),
        ],
      )
      ..autoDownloadFileTransfers = [transfer];

    await tester.pumpWidget(
      buildTestApp(api: api, fileDownloadService: fileDownloadService),
    );
    await tester.pumpAndSettle();
    await unlock(tester);

    for (
      var pumpCount = 0;
      api.downloadedFileTransferId != 'transfer:active-auto-file' &&
          pumpCount < 20;
      pumpCount += 1
    ) {
      await tester.pump(const Duration(milliseconds: 10));
    }

    expect(api.listAutoDownloadFileTransfersCount, greaterThan(0));
    expect(api.listChatMessagesCount, 0);
    expect(api.downloadedFileTransferId, 'transfer:active-auto-file');

    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    expect(
      find.byKey(const Key('download-file-file:active-auto')),
      findsOneWidget,
    );

    downloadGate.complete();
    await tester.pumpAndSettle();

    expect(
      find.byKey(const Key('download-file-file:active-auto')),
      findsNothing,
    );
    expect(
      find.byKey(const Key('photo-thumbnail-file:active-auto')),
      findsOneWidget,
    );
  });

  testWidgets('older paged file reloads after manual download completes', (
    tester,
  ) async {
    final fileDownloadService = FakeFileDownloadService(
      directory: '/tmp/hognet-downloads',
    );
    final downloadGate = Completer<void>();
    final transfer = FileTransferSummary(
      transferId: 'transfer:old-page-file',
      messageId: 'message:old-page-file',
      contactUserId: 'user:friend',
      direction: 'incoming',
      status: 'ready',
      presentation: 'image',
      totalSize: 2048,
      createdAtMillis: 1,
      readyAtMillis: 2,
      expiresAtMillis: 4000000000000,
      files: const [
        FileItemSummary(
          fileId: 'file:old-page',
          fileName: 'old-page.jpg',
          mimeType: 'image/jpeg',
          presentation: 'image',
          size: 2048,
          localPath: null,
          status: 'ready',
        ),
      ],
    );
    final messages = [
      ChatMessageSummary(
        messageId: 'message:old-page-file',
        senderUserId: 'user:friend',
        recipientUserId: 'user:fake',
        text: 'File: old-page.jpg',
        createdAtMillis: 1,
        isOutgoing: false,
        fileTransfer: transfer,
      ),
      ...List.generate(100, (index) {
        final number = index + 2;
        return ChatMessageSummary(
          messageId: 'message:page-newer-$number',
          senderUserId: number.isEven ? 'user:fake' : 'user:friend',
          recipientUserId: number.isEven ? 'user:friend' : 'user:fake',
          text: 'newer message $number',
          createdAtMillis: number,
          isOutgoing: number.isEven,
        );
      }),
    ];
    final api = FakeHognetApi(hasIdentityVault: true)
      ..downloadGate = downloadGate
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
      );

    await tester.pumpWidget(
      buildTestApp(api: api, fileDownloadService: fileDownloadService),
    );
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    for (
      var pumpCount = 0;
      find.byKey(const Key('download-file-file:old-page')).evaluate().isEmpty &&
          pumpCount < 20;
      pumpCount += 1
    ) {
      await tester.drag(
        find.byKey(const Key('chat-screen')),
        const Offset(0, 600),
      );
      await tester.pumpAndSettle();
    }

    expect(api.listChatMessagePageCount, greaterThan(1));
    expect(
      find.byKey(const Key('download-file-file:old-page')),
      findsOneWidget,
    );
    expect(
      api.listChatMessageWindowMessageIds,
      isNot(contains('message:old-page-file')),
    );

    await tester.tap(find.byKey(const Key('download-file-file:old-page')));
    await tester.pump();

    downloadGate.complete();
    await tester.pumpAndSettle();

    expect(
      api.listChatMessagesByIdsMessageIds,
      anyElement(contains('message:old-page-file')),
    );
    expect(find.byKey(const Key('download-file-file:old-page')), findsNothing);
    expect(
      find.byKey(const Key('photo-thumbnail-file:old-page')),
      findsOneWidget,
    );
  });

  testWidgets(
    'old notification window reloads after background auto download completes',
    (tester) async {
      final notifications = FakeNotificationService();
      final fileDownloadService = FakeFileDownloadService(
        directory: '/tmp/auto-downloads',
      );
      final downloadGate = Completer<void>();
      final transfer = FileTransferSummary(
        transferId: 'transfer:old-auto-file',
        messageId: 'message:old-auto-file',
        contactUserId: 'user:friend',
        direction: 'incoming',
        status: 'ready',
        presentation: 'image',
        totalSize: 200 * 1024,
        createdAtMillis: 1,
        readyAtMillis: 2,
        expiresAtMillis: 4000000000000,
        files: const [
          FileItemSummary(
            fileId: 'file:old-auto',
            fileName: 'old-auto.jpg',
            mimeType: 'image/jpeg',
            presentation: 'image',
            size: 200 * 1024,
            localPath: null,
            status: 'ready',
          ),
        ],
      );
      final messages = [
        ChatMessageSummary(
          messageId: 'message:old-auto-file',
          senderUserId: 'user:friend',
          recipientUserId: 'user:fake',
          text: 'File: old-auto.jpg',
          createdAtMillis: 1,
          isOutgoing: false,
          fileTransfer: transfer,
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
        ..downloadGate = downloadGate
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
        ..autoDownloadFileTransfers = [transfer]
        ..contactsAfterMailboxSync = const [
          ContactSummary(
            userId: 'user:friend',
            displayName: 'Friend',
            publicKey: [1, 2, 3],
            encryptionPublicKey: [4, 5, 6],
            unreadCount: 1,
            lastMessageText: 'File: old-auto.jpg',
            lastMessageAtMillis: 1,
            lastMessageId: 'message:old-auto-file',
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
          fileDownloadService: fileDownloadService,
          notificationService: notifications,
        ),
      );
      await tester.pumpAndSettle();
      await unlock(tester);
      await tester.pumpAndSettle();

      for (
        var pumpCount = 0;
        api.downloadedFileTransferId != 'transfer:old-auto-file' &&
            pumpCount < 20;
        pumpCount += 1
      ) {
        await tester.pump(const Duration(milliseconds: 10));
      }

      if (notifications.shownMessages.isEmpty) {
        await tester.pump(const Duration(seconds: 6));
        await tester.pumpAndSettle();
      }

      expect(api.downloadedFileTransferId, 'transfer:old-auto-file');
      expect(notifications.shownMessages, isNotEmpty);

      notifications.tapLast();
      await tester.pumpAndSettle();

      expect(
        api.listChatMessageWindowMessageIds,
        contains('message:old-auto-file'),
      );
      expect(
        find.byKey(const Key('download-file-file:old-auto')),
        findsOneWidget,
      );

      downloadGate.complete();
      await tester.pumpAndSettle();

      expect(
        find.byKey(const Key('download-file-file:old-auto')),
        findsNothing,
      );
      expect(
        find.byKey(const Key('photo-thumbnail-file:old-auto')),
        findsOneWidget,
      );
    },
  );

  testWidgets('chat cancels active incoming file download', (tester) async {
    final fileOpenService = FakeFileOpenService();
    final fileDownloadService = FakeFileDownloadService();
    final downloadGate = Completer<void>();
    final transfer = FileTransferSummary(
      transferId: 'transfer:cancel-file',
      messageId: 'message:cancel-file',
      contactUserId: 'user:friend',
      direction: 'incoming',
      status: 'ready',
      presentation: 'image',
      totalSize: 2048,
      createdAtMillis: 50,
      readyAtMillis: 60,
      expiresAtMillis: 4000000000000,
      files: const [
        FileItemSummary(
          fileId: 'file:cancel',
          fileName: 'cancel.png',
          mimeType: 'image/png',
          presentation: 'image',
          size: 2048,
          localPath: null,
          status: 'ready',
        ),
      ],
    );
    final api = FakeHognetApi(hasIdentityVault: true)
      ..downloadGate = downloadGate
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
          ChatMessageSummary(
            messageId: 'message:cancel-file',
            senderUserId: 'user:friend',
            recipientUserId: 'user:fake',
            text: 'File: cancel.png',
            createdAtMillis: 50,
            isOutgoing: false,
            fileTransfer: transfer,
          ),
        ],
      );

    await tester.pumpWidget(
      buildTestApp(
        api: api,
        fileOpenService: fileOpenService,
        fileDownloadService: fileDownloadService,
      ),
    );
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('download-file-file:cancel')));
    await tester.pump();

    expect(
      find.byKey(const Key('cancel-download-file-file:cancel')),
      findsOneWidget,
    );

    api.emitDownloadProgress(
      fileId: 'file:cancel',
      fileName: 'cancel.png',
      downloadedBytes: 1024,
      totalBytes: 2048,
    );
    await tester.pump();

    expect(find.text('1.0 KB / 2.0 KB'), findsOneWidget);

    await tester.tap(find.byKey(const Key('cancel-download-file-file:cancel')));
    await tester.pumpAndSettle();

    expect(api.canceledDownloadTransferId, 'transfer:cancel-file');
    expect(find.byKey(const Key('download-file-file:cancel')), findsOneWidget);
    expect(
      find.byKey(const Key('cancel-download-file-file:cancel')),
      findsNothing,
    );
    expect(find.text('2.0 KB'), findsOneWidget);
    expect(find.text('1.0 KB / 2.0 KB'), findsNothing);
  });
}
