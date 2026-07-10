// ignore: depend_on_referenced_packages
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/app_settings.dart';
import 'package:hognet_mobile/src/hognet_api.dart';
import 'package:hognet_mobile/src/security/background_unlock_service.dart';
import 'package:hognet_mobile/src/security/quick_unlock_service.dart';
import 'package:local_auth/local_auth.dart';
// ignore: depend_on_referenced_packages

import 'support/hognet_test_harness.dart';

void main() {
  testWidgets('opening profile with empty network opens bootstrap screen', (
    tester,
  ) async {
    final api = FakeHognetApi(hasIdentityVault: true);

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);

    expect(find.byKey(const Key('bootstrap-screen')), findsOneWidget);
    expect(find.byKey(const Key('bootstrap-invite-code')), findsOneWidget);
    expect(find.byKey(const Key('bootstrap-node-endpoint')), findsOneWidget);
    expect(find.byKey(const Key('export-identity')), findsNothing);
    expect(api.bootstrapStateCount, 1);
  });

  testWidgets('adding network node on bootstrap transitions to main shell', (
    tester,
  ) async {
    final api = FakeHognetApi(hasIdentityVault: true);

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);

    await tester.enterText(
      find.byKey(const Key('bootstrap-node-endpoint')),
      'https://node.example.com',
    );
    await tester.pump();
    await tester.tap(find.byKey(const Key('bootstrap-add-own-node')));
    await tester.pumpAndSettle();

    expect(api.addedNodeEndpoint, 'https://node.example.com');
    expect(find.byKey(const Key('main-shell-screen')), findsOneWidget);
    expect(find.text('No contacts yet'), findsOneWidget);
  });

  testWidgets(
    'accepting invite on bootstrap transitions to main shell with contact',
    (tester) async {
      final api = FakeHognetApi(hasIdentityVault: true);

      await tester.pumpWidget(buildTestApp(api: api));
      await tester.pumpAndSettle();
      await unlock(tester);

      await tester.enterText(
        find.byKey(const Key('bootstrap-invite-code')),
        'hognet-invite-v1:fake-code',
      );
      await tester.pump();
      await tester.tap(find.byKey(const Key('bootstrap-accept-invite')));
      await tester.pumpAndSettle();

      expect(api.acceptedInviteCode, 'hognet-invite-v1:fake-code');
      expect(find.byKey(const Key('main-shell-screen')), findsOneWidget);
      expect(find.text('user:inviter'), findsAtLeastNWidgets(1));
    },
  );

  testWidgets('empty contacts pane opens invite share without passphrase', (
    tester,
  ) async {
    final api = FakeHognetApi(hasIdentityVault: true);

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await addRelayFromBootstrap(tester);

    expect(find.byKey(const Key('main-shell-screen')), findsOneWidget);
    expect(find.byKey(const Key('create-invite-passphrase')), findsNothing);

    await tester.tap(find.byKey(const Key('open-invite-from-empty')));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('invite-share-screen')), findsOneWidget);
    expect(find.byKey(const Key('invite-share-passphrase')), findsNothing);
    expect(find.text('hognet-invite-v1:fake-code'), findsOneWidget);
    expect(find.byKey(const Key('invite-share-qr')), findsOneWidget);
    expect(find.byKey(const Key('copy-invite')), findsOneWidget);
    expect(find.byKey(const Key('share-invite')), findsOneWidget);
    expect(api.createInviteCreatedAtMillis, isNotNull);
    expect(
      api.createInviteExpiresAtMillis! - api.createInviteCreatedAtMillis!,
      const Duration(days: 7).inMilliseconds,
    );

    await tester.ensureVisible(find.byKey(const Key('copy-invite')));
    await tester.pump();
    await tester.tap(find.byKey(const Key('copy-invite')));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 100));
    expect(find.text('Invite copied.'), findsOneWidget);

    await tester.pump(const Duration(seconds: 10));
    await tester.pumpAndSettle();
    expect(find.text('Invite copied.'), findsNothing);
  });

  testWidgets('drawer opens invite share screen', (tester) async {
    final api = FakeHognetApi(hasIdentityVault: true);

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await addRelayFromBootstrap(tester);

    await tester.tap(find.byKey(const Key('open-main-menu')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('open-invite-from-menu')));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('invite-share-screen')), findsOneWidget);
    expect(find.text('hognet-invite-v1:fake-code'), findsOneWidget);
    expect(find.byKey(const Key('invite-share-qr')), findsOneWidget);
  });

  testWidgets('drawer profile header opens profile settings', (tester) async {
    final api = FakeHognetApi(hasIdentityVault: true);
    api.identity = const ClientIdentitySummary(
      userId: 'user:fake',
      displayName: 'Nikita PC',
      publicKey: [1, 2, 3],
      deviceCount: 1,
      avatarBytes: testAvatarPngBytes,
    );

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();
    await unlock(tester);
    await addRelayFromBootstrap(tester);

    await tester.tap(find.byKey(const Key('open-main-menu')));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('drawer-profile-avatar')), findsOneWidget);

    await tester.tap(find.byKey(const Key('drawer-profile-header')));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('identity-settings-screen')), findsOneWidget);
    expect(find.byKey(const Key('settings-screen')), findsNothing);
  });

  testWidgets('drawer opens add contact flow with preview and add', (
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
    await tester.tap(find.byKey(const Key('open-add-contact')));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('add-contact-screen')), findsOneWidget);

    await tester.enterText(
      find.byKey(const Key('add-contact-code')),
      'hognet-contact-v1:from-drawer',
    );
    await tester.pump();
    await tester.tap(find.byKey(const Key('preview-contact-code')));
    await tester.pumpAndSettle();

    expect(api.previewedContactCode, 'hognet-contact-v1:from-drawer');
    expect(find.text('Shared'), findsOneWidget);
    expect(find.text('Shared by Alice'), findsOneWidget);

    await tester.tap(find.byKey(const Key('contact-card-add')));
    await tester.pumpAndSettle();

    expect(api.addedContactCode, 'hognet-contact-v1:from-drawer');
    expect(find.byKey(const Key('main-shell-screen')), findsOneWidget);
    expect(find.text('Shared'), findsOneWidget);
  });

  testWidgets('drawer toggles night mode', (tester) async {
    final settingsStore = MemoryAppSettingsStore();
    final api = FakeHognetApi(hasIdentityVault: true);

    await tester.pumpWidget(
      buildTestApp(api: api, settingsStore: settingsStore),
    );
    await tester.pumpAndSettle();
    await unlock(tester);
    await addRelayFromBootstrap(tester);

    expect(
      Theme.of(
        tester.element(find.byKey(const Key('main-shell-screen'))),
      ).brightness,
      Brightness.light,
    );

    await tester.tap(find.byKey(const Key('open-main-menu')));
    await tester.pumpAndSettle();

    expect(find.text('Night Mode'), findsOneWidget);

    await tester.tap(find.byKey(const Key('drawer-night-mode')));
    await tester.pumpAndSettle();

    expect(await settingsStore.load(), const AppSettingsSnapshot.dark());
    expect(
      Theme.of(
        tester.element(find.byKey(const Key('main-shell-screen'))),
      ).brightness,
      Brightness.dark,
    );
  });

  testWidgets('settings toggles background connection service', (tester) async {
    final settingsStore = MemoryAppSettingsStore();
    final foregroundService = FakeForegroundMailboxService();
    final backgroundUnlockService = MemoryBackgroundUnlockService();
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
        foregroundMailboxService: foregroundService,
        backgroundUnlockService: backgroundUnlockService,
      ),
    );
    await tester.pumpAndSettle();
    await unlock(tester);

    expect(foregroundService.startCount, 1);
    expect(backgroundUnlockService.passphrase, 'correct horse battery staple');
    expect(
      foregroundService.configuredDatabasePath,
      '/tmp/hognet-test.sqlite3',
    );

    await tester.tap(find.byKey(const Key('open-main-menu')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('open-settings')));
    await tester.pumpAndSettle();

    await tester.scrollUntilVisible(
      find.byKey(const Key('settings-background-connection')),
      120,
      scrollable: find.byType(Scrollable).last,
    );
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('settings-background-connection')));
    await tester.pumpAndSettle();

    expect(
      await settingsStore.load(),
      const AppSettingsSnapshot(backgroundConnectionEnabled: false),
    );
    expect(foregroundService.stopCount, 1);
    expect(backgroundUnlockService.passphrase, isNull);
    expect(backgroundUnlockService.deleteCount, greaterThanOrEqualTo(1));

    await tester.scrollUntilVisible(
      find.byKey(const Key('settings-background-connection')),
      120,
      scrollable: find.byType(Scrollable).last,
    );
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('settings-background-connection')));
    await tester.pumpAndSettle();

    expect(await settingsStore.load(), const AppSettingsSnapshot());
    expect(foregroundService.startCount, 2);
  });

  testWidgets('settings opens network node management', (tester) async {
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        nodes: const [
          NodeSummary(
            nodeId: 'node:seed',
            endpointCount: 1,
            endpoints: [
              NodeEndpointSummary(
                endpointId: 'endpoint:seed',
                transport: 'https',
                address: 'https://node.seed',
                priority: 0,
                declaredCost: 20,
                score: NodeStatusSummary(status: 'unknown'),
                lastEffectiveCost: null,
              ),
            ],
            capabilities: ['mailbox'],
            issuedAtMillis: 1000,
            expiresAtMillis: 4000000000000,
            sources: ['manual'],
            status: NodeStatusSummary(status: 'unknown'),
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

    expect(
      find.byKey(const Key('settings-open-network-nodes')),
      findsOneWidget,
    );
    expect(find.text('Connected'), findsOneWidget);

    await tester.tap(find.byKey(const Key('settings-open-network-nodes')));
    await tester.pumpAndSettle();

    expect(
      find.byKey(const Key('network-node-settings-screen')),
      findsOneWidget,
    );
    expect(find.text('Network nodes'), findsWidgets);
    expect(find.text('https://node.seed'), findsOneWidget);
    expect(find.byKey(const Key('relay-settings-screen')), findsNothing);
    expect(api.refreshNodesCount, 1);
  });

  test('app settings persist minimize-to-tray preference', () {
    expect(
      const AppSettingsSnapshot().toJson()['minimizeToTrayOnClose'],
      isTrue,
    );
    expect(
      AppSettingsSnapshot.fromJson({
        'minimizeToTrayOnClose': false,
      }).toJson()['minimizeToTrayOnClose'],
      isFalse,
    );
  });

  test('app settings persist desktop chat sidebar width', () async {
    expect(const AppSettingsSnapshot().chatSidebarWidth, 300);
    expect(
      AppSettingsSnapshot.fromJson({'chatSidebarWidth': 700}).chatSidebarWidth,
      700,
    );
    expect(
      AppSettingsSnapshot.fromJson({'chatSidebarWidth': 200}).chatSidebarWidth,
      300,
    );

    final store = MemoryAppSettingsStore();
    final controller = AppSettingsController(store: store);

    await controller.setChatSidebarWidth(700);

    final restored = AppSettingsController(store: store);
    await restored.load();

    expect(restored.chatSidebarWidth, 700);
  });

  test('app settings persist voice playback speed', () async {
    expect(const AppSettingsSnapshot().voicePlaybackSpeed, 1.0);
    expect(
      AppSettingsSnapshot.fromJson({
        'voicePlaybackSpeed': 1.5,
      }).voicePlaybackSpeed,
      1.5,
    );
    expect(
      AppSettingsSnapshot.fromJson({
        'voicePlaybackSpeed': 1.7,
      }).voicePlaybackSpeed,
      1.0,
    );

    final store = MemoryAppSettingsStore();
    final controller = AppSettingsController(store: store);

    await controller.setVoicePlaybackSpeed(2.0);

    final restored = AppSettingsController(store: store);
    await restored.load();

    expect(restored.voicePlaybackSpeed, 2.0);
  });

  testWidgets('settings shows minimize-to-tray toggle on desktop only', (
    tester,
  ) async {
    Future<void> openSettings() async {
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
    }

    await withTargetPlatform(TargetPlatform.linux, () async {
      await openSettings();

      await tester.scrollUntilVisible(
        find.byKey(const Key('settings-minimize-to-tray')),
        120,
        scrollable: find.byType(Scrollable).last,
      );
      await tester.pumpAndSettle();

      expect(
        find.byKey(const Key('settings-minimize-to-tray')),
        findsOneWidget,
      );
    });

    await tester.pumpWidget(const SizedBox.shrink());
    await tester.pumpAndSettle();

    await withTargetPlatform(TargetPlatform.android, () async {
      await openSettings();

      expect(find.byKey(const Key('settings-minimize-to-tray')), findsNothing);
    });
  });

  test('app settings persist quick unlock preferences', () async {
    final store = MemoryAppSettingsStore();
    final controller = AppSettingsController(store: store);

    await controller.setQuickUnlockEnabled(true);
    await controller.setQuickUnlockPromptDismissed(true);

    final restored = AppSettingsController(store: store);
    await restored.load();

    expect(restored.quickUnlockEnabled, isTrue);
    expect(restored.quickUnlockPromptDismissed, isTrue);

    await restored.resetQuickUnlock();

    expect(restored.quickUnlockEnabled, isFalse);
    expect(restored.quickUnlockPromptDismissed, isFalse);
  });

  testWidgets('app wires desktop window lifecycle to settings', (tester) async {
    final lifecycleService = FakeDesktopWindowLifecycleService();
    final settingsStore = MemoryAppSettingsStore();
    final api = FakeHognetApi(hasIdentityVault: true);

    await tester.pumpWidget(
      buildTestApp(
        api: api,
        settingsStore: settingsStore,
        desktopWindowLifecycleService: lifecycleService,
      ),
    );
    await tester.pumpAndSettle();

    expect(lifecycleService.initializeCount, 1);
    expect(lifecycleService.settings, isNotNull);
    expect(lifecycleService.settings!.minimizeToTrayOnClose, isTrue);

    await lifecycleService.settings!.setMinimizeToTrayOnClose(false);

    expect(
      await settingsStore.load(),
      const AppSettingsSnapshot(minimizeToTrayOnClose: false),
    );

    await tester.pumpWidget(const SizedBox.shrink());
    await tester.pumpAndSettle();

    expect(lifecycleService.disposeCount, 1);
  });

  test('memory quick unlock fake stores and clears passphrase', () async {
    final service = FakeQuickUnlockService(supported: true);

    expect(
      await service.availability(),
      const QuickUnlockAvailability.supported(),
    );
    expect(await service.hasPassphrase(), isFalse);

    final save = await service.savePassphrase(
      'correct horse battery staple',
      const QuickUnlockPromptMessages(
        reason: 'Enable quick unlock',
        title: 'Quick unlock',
        subtitle: 'Use this device',
        cancel: 'Cancel',
      ),
    );

    expect(save, QuickUnlockSaveResult.saved);
    expect(await service.hasPassphrase(), isTrue);

    final read = await service.readPassphrase(
      const QuickUnlockPromptMessages(
        reason: 'Open HOGNET',
        title: 'Quick unlock',
        subtitle: 'Use this device',
        cancel: 'Cancel',
      ),
    );

    expect(read.outcome, QuickUnlockReadOutcome.success);
    expect(read.passphrase, 'correct horse battery staple');

    await service.deletePassphrase();

    expect(await service.hasPassphrase(), isFalse);
  });

  test('platform quick unlock treats auth cancellation as canceled', () async {
    final service = PlatformQuickUnlockService(
      storage: FakeSecureStorage(),
      localAuthentication: FakeLocalAuthentication(
        authenticateError: const LocalAuthException(
          code: LocalAuthExceptionCode.userCanceled,
        ),
      ),
      targetPlatform: TargetPlatform.android,
    );

    final save = await service.savePassphrase(
      'correct horse battery staple',
      quickUnlockPromptMessages,
    );

    expect(save, QuickUnlockSaveResult.canceled);
  });

  test(
    'platform quick unlock treats storage read cancellation as canceled',
    () async {
      final service = PlatformQuickUnlockService(
        storage: FakeSecureStorage(
          readError: PlatformException(code: 'UserCanceled'),
        ),
        localAuthentication: FakeLocalAuthentication(),
        targetPlatform: TargetPlatform.android,
      );

      final read = await service.readPassphrase(quickUnlockPromptMessages);

      expect(read.outcome, QuickUnlockReadOutcome.canceled);
    },
  );

  test(
    'platform quick unlock cleans up passphrase when marker write fails',
    () async {
      final storage = FakeSecureStorage(failConfiguredWrite: true);
      final service = PlatformQuickUnlockService(
        storage: storage,
        localAuthentication: FakeLocalAuthentication(),
        targetPlatform: TargetPlatform.android,
      );

      final save = await service.savePassphrase(
        'correct horse battery staple',
        quickUnlockPromptMessages,
      );

      expect(save, QuickUnlockSaveResult.failed);
      expect(storage.values.containsKey(quickUnlockPassphraseKey), isFalse);
      expect(storage.values.containsKey(quickUnlockConfiguredKey), isFalse);
    },
  );

  test(
    'platform quick unlock treats unavailable storage write as unavailable',
    () async {
      final storage = FakeSecureStorage(
        writeError: PlatformException(
          code: 'no_biometric_hardware',
          message: 'No biometric hardware available for secure storage',
        ),
      );
      final service = PlatformQuickUnlockService(
        storage: storage,
        localAuthentication: FakeLocalAuthentication(),
        targetPlatform: TargetPlatform.android,
      );

      final save = await service.savePassphrase(
        'correct horse battery staple',
        quickUnlockPromptMessages,
      );

      expect(save, QuickUnlockSaveResult.unavailable);
      expect(storage.values.containsKey(quickUnlockPassphraseKey), isFalse);
      expect(storage.values.containsKey(quickUnlockConfiguredKey), isFalse);
    },
  );

  test(
    'platform quick unlock treats unavailable storage read as unavailable',
    () async {
      final service = PlatformQuickUnlockService(
        storage: FakeSecureStorage(
          readError: PlatformException(
            code: 'key_permanently_invalidated',
            message: 'Keystore key permanently invalidated',
          ),
        ),
        localAuthentication: FakeLocalAuthentication(),
        targetPlatform: TargetPlatform.android,
      );

      final read = await service.readPassphrase(quickUnlockPromptMessages);

      expect(read.outcome, QuickUnlockReadOutcome.unavailable);
    },
  );

  test(
    'platform quick unlock rejects unsupported biometric storage state',
    () async {
      final service = PlatformQuickUnlockService(
        storage: FakeSecureStorage(),
        localAuthentication: FakeLocalAuthentication(
          isDeviceSupportedResult: false,
          canCheckBiometricsResult: true,
          availableBiometricsResult: const [BiometricType.fingerprint],
        ),
        targetPlatform: TargetPlatform.android,
      );

      expect(
        await service.availability(),
        const QuickUnlockAvailability.unsupported(
          'Device authentication unavailable',
        ),
      );
    },
  );

  testWidgets('settings hides background connection outside Android', (
    tester,
  ) async {
    final foregroundService = FakeForegroundMailboxService(supported: false);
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
      buildTestApp(api: api, foregroundMailboxService: foregroundService),
    );
    await tester.pumpAndSettle();
    await unlock(tester);

    await tester.tap(find.byKey(const Key('open-main-menu')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('open-settings')));
    await tester.pumpAndSettle();

    expect(
      find.byKey(const Key('settings-background-connection')),
      findsNothing,
    );
  });

  testWidgets('foreground service sync request runs mailbox sync', (
    tester,
  ) async {
    final foregroundService = FakeForegroundMailboxService();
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
      buildTestApp(api: api, foregroundMailboxService: foregroundService),
    );
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.pumpAndSettle();

    final syncCountBefore = api.syncMailboxCount;
    await foregroundService.triggerSyncRequest();
    await tester.pump();

    expect(api.syncMailboxCount, syncCountBefore + 1);
    expect(api.markConversationReadCount, 0);
  });
}
