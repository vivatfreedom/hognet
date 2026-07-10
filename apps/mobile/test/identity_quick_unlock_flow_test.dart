import 'dart:async';

// ignore: depend_on_referenced_packages
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/app_settings.dart';
import 'package:hognet_mobile/src/hognet_api.dart';
import 'package:hognet_mobile/src/i18n/strings.g.dart';
import 'package:hognet_mobile/src/screens/identity_gate_screen.dart';
import 'package:hognet_mobile/src/security/background_unlock_service.dart';
import 'package:hognet_mobile/src/security/quick_unlock_service.dart';
// ignore: depend_on_referenced_packages

import 'support/hognet_test_harness.dart';

void main() {
  testWidgets('no-vault startup skips quick unlock service', (tester) async {
    final quickUnlockService = FakeQuickUnlockService(supported: false);

    await tester.pumpWidget(
      buildTestApp(
        api: FakeHognetApi(hasIdentityVault: false),
        quickUnlockService: quickUnlockService,
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('HOGNET'), findsOneWidget);
    expect(find.byKey(const Key('create-identity')), findsOneWidget);
    expect(find.text('There is always another way.'), findsOneWidget);
    expect(find.text('Rust SDK 0.1.0-test'), findsOneWidget);
    expect(find.byKey(const Key('hognet-logo')), findsOneWidget);
    expect(quickUnlockService.availabilityCount, 0);
  });

  testWidgets('created profile shows one-time export screen before bootstrap', (
    tester,
  ) async {
    final fileService = FakeIdentityFileService();

    await tester.pumpWidget(
      buildTestApp(
        api: FakeHognetApi(hasIdentityVault: false),
        fileService: fileService,
      ),
    );
    await tester.pumpAndSettle();

    expect(
      tester
          .widget<FilledButton>(find.byKey(const Key('create-identity')))
          .onPressed,
      isNull,
    );

    await tester.enterText(find.byKey(const Key('create-display-name')), 'kit');
    await tester.enterText(
      find.byKey(const Key('create-passphrase')),
      'correct horse battery staple',
    );
    await tester.enterText(
      find.byKey(const Key('create-passphrase-confirm')),
      'correct horse battery staple',
    );
    await tester.pump();

    expect(
      tester
          .widget<FilledButton>(find.byKey(const Key('create-identity')))
          .onPressed,
      isNotNull,
    );

    await tester.tap(find.byKey(const Key('create-identity')));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('post-create-export-screen')), findsOneWidget);
    expect(find.text('Profile created'), findsOneWidget);
    expect(find.text('kit'), findsOneWidget);
    expect(find.text('user:fake'), findsOneWidget);
    expect(fileService.savedBundle, isNull);

    await tester.tap(find.byKey(const Key('save-created-identity-export')));
    await tester.pumpAndSettle();

    expect(find.text('Profile file saved'), findsOneWidget);
    expect(fileService.savedBundle, contains('chacha20poly1305-v1'));
    expect(fileService.savedSuggestedName, 'hognet-identity-user-fake.json');

    await tester.pumpAndSettle();

    expect(find.byKey(const Key('bootstrap-screen')), findsOneWidget);
  });

  testWidgets('create profile explains mismatched passphrases', (tester) async {
    await tester.pumpWidget(
      buildTestApp(api: FakeHognetApi(hasIdentityVault: false)),
    );
    await tester.pumpAndSettle();

    await tester.enterText(find.byKey(const Key('create-display-name')), 'kit');
    await tester.enterText(
      find.byKey(const Key('create-passphrase')),
      'correct horse battery staple',
    );
    await tester.enterText(
      find.byKey(const Key('create-passphrase-confirm')),
      'correct horse battery stapler',
    );
    await tester.pump();

    expect(find.text('Passphrases do not match.'), findsOneWidget);
    expect(
      tester
          .widget<FilledButton>(find.byKey(const Key('create-identity')))
          .onPressed,
      isNull,
    );

    await tester.enterText(
      find.byKey(const Key('create-passphrase-confirm')),
      'correct horse battery staple',
    );
    await tester.pump();

    expect(find.text('Passphrases do not match.'), findsNothing);
    expect(
      tester
          .widget<FilledButton>(find.byKey(const Key('create-identity')))
          .onPressed,
      isNotNull,
    );
  });

  testWidgets('imports full backup from identity gate', (tester) async {
    final api = FakeHognetApi(hasIdentityVault: false)
      ..backupImportSummaryToReturn = const BackupImportSummary(
        userId: 'user:restored',
        displayName: 'Restored',
        contactsCount: 1,
        relaysCount: 1,
        nodesCount: 0,
        messagesCount: 2,
        mediaFilesCount: 1,
      );
    final fileService = FakeIdentityFileService(
      backupBytesToOpen: const [4, 3, 2, 1],
    );
    final backgroundUnlockService = MemoryBackgroundUnlockService(
      supported: true,
    );

    await tester.pumpWidget(
      buildTestApp(
        api: api,
        fileService: fileService,
        foregroundMailboxService: FakeForegroundMailboxService(),
        backgroundUnlockService: backgroundUnlockService,
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('show-import')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('import-backup-button')));
    await tester.pumpAndSettle();
    await tester.enterText(
      find.byKey(const Key('import-passphrase')),
      'correct horse battery staple',
    );
    await tester.pump();
    await tester.tap(find.byKey(const Key('import-identity')));
    await tester.pumpAndSettle();

    expect(api.lastImportedBackupBytes, [4, 3, 2, 1]);
    expect(api.lastImportedBackupPassphrase, 'correct horse battery staple');
    expect(api.unlockCount, 1);
    expect(api.lastUnlockPassphrase, 'correct horse battery staple');
    expect(backgroundUnlockService.passphrase, 'correct horse battery staple');
    expect(find.byKey(const Key('main-shell-screen')), findsOneWidget);
    expect(find.text('Restored contact 1'), findsOneWidget);
  });

  testWidgets('opens existing profile with button or enter', (tester) async {
    final api = FakeHognetApi(hasIdentityVault: true);

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('unlock-identity')), findsOneWidget);
    expect(
      tester
          .widget<FilledButton>(find.byKey(const Key('unlock-identity')))
          .onPressed,
      isNull,
    );

    await tester.enterText(
      find.byKey(const Key('unlock-passphrase')),
      'correct horse battery staple',
    );
    await tester.pump();

    expect(
      tester
          .widget<FilledButton>(find.byKey(const Key('unlock-identity')))
          .onPressed,
      isNotNull,
    );

    await tester.testTextInput.receiveAction(TextInputAction.done);
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('bootstrap-screen')), findsOneWidget);
    expect(api.unlockCount, 1);
  });

  testWidgets('unlock passphrase is focused when quick unlock is not enabled', (
    tester,
  ) async {
    for (final platform in [
      TargetPlatform.android,
      TargetPlatform.iOS,
      TargetPlatform.linux,
      TargetPlatform.macOS,
      TargetPlatform.windows,
    ]) {
      await withTargetPlatform(platform, () async {
        await tester.pumpWidget(
          buildTestApp(api: FakeHognetApi(hasIdentityVault: true)),
        );
        await tester.pumpAndSettle();

        expect(unlockPassphraseHasFocus(tester), isTrue, reason: '$platform');

        await tester.pumpWidget(const SizedBox.shrink());
        await tester.pumpAndSettle();
      });
    }
  });

  testWidgets('unlock passphrase does not autofocus during quick unlock', (
    tester,
  ) async {
    await tester.pumpWidget(
      TranslationProvider(
        child: MaterialApp(
          home: Scaffold(
            body: IdentityGateScreen(
              hasIdentityVault: true,
              hasSelectedImportFile: false,
              quickUnlockAvailable: true,
              quickUnlockEnabled: true,
              onCreateIdentity: (_, _) async {},
              onChooseImportFile: () async {},
              onImportIdentity: (_) async {},
              onUnlockIdentity: (_) async {},
              onQuickUnlock: () async {},
            ),
          ),
        ),
      ),
    );
    await tester.pump();
    await tester.pump();

    expect(unlockPassphraseHasFocus(tester), isFalse);
  });

  testWidgets('passphrase unlock offers quick unlock enrollment once', (
    tester,
  ) async {
    final api = FakeHognetApi(hasIdentityVault: true);
    final quickUnlockService = FakeQuickUnlockService(supported: true);
    final settingsStore = MemoryAppSettingsStore();

    await tester.pumpWidget(
      buildTestApp(
        api: api,
        quickUnlockService: quickUnlockService,
        settingsStore: settingsStore,
      ),
    );
    await tester.pumpAndSettle();

    await unlock(tester);

    expect(
      find.byKey(const Key('quick-unlock-enrollment-dialog')),
      findsOneWidget,
    );

    await tester.tap(find.byKey(const Key('enable-quick-unlock')));
    await tester.pumpAndSettle();

    expect(quickUnlockService.saveCount, 1);
    expect(quickUnlockService.passphrase, 'correct horse battery staple');
    expect(find.text('Quick unlock enabled.'), findsOneWidget);

    final restored = await settingsStore.load();
    expect(restored.quickUnlockEnabled, isTrue);
    expect(restored.quickUnlockPromptDismissed, isTrue);
  });

  testWidgets(
    'quick unlock enrollment deletes saved passphrase when settings save fails',
    (tester) async {
      final quickUnlockService = FakeQuickUnlockService(supported: true);
      final settingsStore = FailingAppSettingsStore();

      await tester.pumpWidget(
        buildTestApp(
          api: FakeHognetApi(hasIdentityVault: true),
          quickUnlockService: quickUnlockService,
          settingsStore: settingsStore,
        ),
      );
      await tester.pumpAndSettle();
      await unlock(tester);

      expect(
        find.byKey(const Key('quick-unlock-enrollment-dialog')),
        findsOneWidget,
      );

      await tester.tap(find.byKey(const Key('enable-quick-unlock')));
      await tester.pumpAndSettle();

      expect(quickUnlockService.saveCount, 1);
      expect(quickUnlockService.deleteCount, 1);
      expect(quickUnlockService.passphrase, isNull);
      expect(find.text('Quick unlock enabled.'), findsNothing);
      expect(
        find.text('Quick unlock is unavailable on this device.'),
        findsOneWidget,
      );
    },
  );

  testWidgets('skipping quick unlock enrollment dismisses future prompts', (
    tester,
  ) async {
    final quickUnlockService = FakeQuickUnlockService(supported: true);
    final settingsStore = MemoryAppSettingsStore();

    await tester.pumpWidget(
      buildTestApp(
        api: FakeHognetApi(hasIdentityVault: true),
        quickUnlockService: quickUnlockService,
        settingsStore: settingsStore,
      ),
    );
    await tester.pumpAndSettle();
    await unlock(tester);

    expect(
      find.byKey(const Key('quick-unlock-enrollment-dialog')),
      findsOneWidget,
    );

    await tester.tap(find.byKey(const Key('skip-quick-unlock')));
    await tester.pumpAndSettle();

    final restored = await settingsStore.load();
    expect(restored.quickUnlockPromptDismissed, isTrue);
    expect(restored.quickUnlockEnabled, isFalse);
    expect(quickUnlockService.saveCount, 0);

    await tester.pumpWidget(const SizedBox.shrink());
    await tester.pumpAndSettle();
    await tester.pumpWidget(
      buildTestApp(
        api: FakeHognetApi(hasIdentityVault: true),
        quickUnlockService: quickUnlockService,
        settingsStore: settingsStore,
      ),
    );
    await tester.pumpAndSettle();
    await unlock(tester);

    expect(
      find.byKey(const Key('quick-unlock-enrollment-dialog')),
      findsNothing,
    );
    expect(quickUnlockService.saveCount, 0);
  });

  testWidgets('enabled quick unlock opens existing profile automatically', (
    tester,
  ) async {
    final api = FakeHognetApi(hasIdentityVault: true);
    final quickUnlockService = FakeQuickUnlockService(supported: true)
      ..passphrase = 'correct horse battery staple';
    final settingsStore = MemoryAppSettingsStore(
      const AppSettingsSnapshot(quickUnlockEnabled: true),
    );

    await tester.pumpWidget(
      buildTestApp(
        api: api,
        quickUnlockService: quickUnlockService,
        settingsStore: settingsStore,
      ),
    );
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('bootstrap-screen')), findsOneWidget);
    expect(api.unlockCount, 1);
    expect(api.lastUnlockPassphrase, 'correct horse battery staple');
    expect(quickUnlockService.readCount, 1);
  });

  testWidgets('failed quick unlock resets setting and keeps passphrase form', (
    tester,
  ) async {
    final quickUnlockService = FakeQuickUnlockService(
      supported: true,
      readResult: const QuickUnlockReadResult.failed(),
    )..passphrase = 'correct horse battery staple';
    final settingsStore = MemoryAppSettingsStore(
      const AppSettingsSnapshot(quickUnlockEnabled: true),
    );

    await tester.pumpWidget(
      buildTestApp(
        api: FakeHognetApi(hasIdentityVault: true),
        quickUnlockService: quickUnlockService,
        settingsStore: settingsStore,
      ),
    );
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('unlock-passphrase')), findsOneWidget);
    expect(
      find.text('Quick unlock was reset. Enter your passphrase.'),
      findsOneWidget,
    );
    expect(quickUnlockService.readCount, 1);
    expect(quickUnlockService.deleteCount, 1);
    expect((await settingsStore.load()).quickUnlockEnabled, isFalse);
  });

  testWidgets('HognetApp accepts a quick unlock service override', (
    tester,
  ) async {
    final quickUnlockService = FakeQuickUnlockService(supported: false);

    await tester.pumpWidget(
      buildTestApp(
        api: FakeHognetApi(hasIdentityVault: true),
        quickUnlockService: quickUnlockService,
      ),
    );
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('unlock-identity')), findsOneWidget);
    expect(quickUnlockService.availabilityCount, greaterThanOrEqualTo(1));
  });

  testWidgets('security settings enables and disables quick unlock', (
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
    final quickUnlockService = FakeQuickUnlockService(supported: true);
    final settingsStore = MemoryAppSettingsStore(
      const AppSettingsSnapshot(quickUnlockPromptDismissed: true),
    );

    await tester.pumpWidget(
      buildTestApp(
        api: api,
        quickUnlockService: quickUnlockService,
        settingsStore: settingsStore,
      ),
    );
    await tester.pumpAndSettle();
    await unlock(tester);

    await tester.tap(find.byKey(const Key('open-main-menu')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('open-settings')));
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('settings-open-security')));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('security-settings-screen')), findsOneWidget);
    expect(find.byKey(const Key('quick-unlock-switch')), findsOneWidget);

    await tester.tap(find.byKey(const Key('quick-unlock-switch')));
    await tester.pumpAndSettle();

    expect(
      find.byKey(const Key('quick-unlock-passphrase-dialog')),
      findsOneWidget,
    );

    await tester.enterText(
      find.byKey(const Key('quick-unlock-passphrase')),
      'correct horse battery staple',
    );
    await tester.tap(find.byKey(const Key('confirm-enable-quick-unlock')));
    await tester.pumpAndSettle();

    expect(quickUnlockService.saveCount, 1);
    expect(quickUnlockService.passphrase, 'correct horse battery staple');
    expect((await settingsStore.load()).quickUnlockEnabled, isTrue);

    await tester.tap(find.byKey(const Key('quick-unlock-switch')));
    await tester.pumpAndSettle();

    expect(quickUnlockService.deleteCount, 1);
    expect(quickUnlockService.passphrase, isNull);
    expect((await settingsStore.load()).quickUnlockEnabled, isFalse);
  });

  testWidgets(
    'security settings reports unavailable when disable delete fails',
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

      await tester.tap(find.byKey(const Key('settings-open-security')));
      await tester.pumpAndSettle();

      await tester.tap(find.byKey(const Key('quick-unlock-switch')));
      await tester.pumpAndSettle();

      expect(quickUnlockService.deleteCount, 1);
      expect(quickUnlockService.passphrase, 'correct horse battery staple');
      expect((await settingsStore.load()).quickUnlockEnabled, isTrue);
      expect(find.text('Quick unlock disabled.'), findsNothing);
      expect(
        find.text('Quick unlock is unavailable on this device.'),
        findsOneWidget,
      );
    },
  );

  testWidgets(
    'security settings treats disable as successful after settings save fails',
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
      final quickUnlockService = FakeQuickUnlockService(supported: true)
        ..passphrase = 'correct horse battery staple';
      final settingsStore = FailingAppSettingsStore(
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

      await tester.tap(find.byKey(const Key('settings-open-security')));
      await tester.pumpAndSettle();

      await tester.tap(find.byKey(const Key('quick-unlock-switch')));
      await tester.pumpAndSettle();

      expect(quickUnlockService.deleteCount, 1);
      expect(quickUnlockService.passphrase, isNull);
      expect(settingsStore.saveCount, greaterThanOrEqualTo(1));
      expect(find.text('Quick unlock disabled.'), findsOneWidget);
      expect(
        find.text('Quick unlock is unavailable on this device.'),
        findsNothing,
      );
      expect(
        tester
            .widget<SwitchListTile>(
              find.byKey(const Key('quick-unlock-switch')),
            )
            .value,
        isFalse,
      );
    },
  );

  testWidgets('security settings live-checks quick unlock availability', (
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
    final quickUnlockService = FakeQuickUnlockService(supported: true);
    final settingsStore = MemoryAppSettingsStore(
      const AppSettingsSnapshot(quickUnlockPromptDismissed: true),
    );

    await tester.pumpWidget(
      buildTestApp(
        api: api,
        quickUnlockService: quickUnlockService,
        settingsStore: settingsStore,
      ),
    );
    await tester.pumpAndSettle();
    await unlock(tester);

    expect(quickUnlockService.availabilityCount, 1);
    quickUnlockService.supported = false;

    await tester.tap(find.byKey(const Key('open-main-menu')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('open-settings')));
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('settings-open-security')));
    await tester.pumpAndSettle();

    expect(quickUnlockService.availabilityCount, 2);
    expect(
      find.text('Quick unlock is unavailable on this device.'),
      findsOneWidget,
    );
    expect(
      tester
          .widget<SwitchListTile>(find.byKey(const Key('quick-unlock-switch')))
          .onChanged,
      isNull,
    );
  });

  testWidgets('security settings rejects invalid passphrase without saving', (
    tester,
  ) async {
    final api =
        FakeHognetApi(
          hasIdentityVault: true,
          validPassphrase: 'correct horse battery staple',
        )..seedBootstrap(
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
    final quickUnlockService = FakeQuickUnlockService(supported: true);
    final settingsStore = MemoryAppSettingsStore(
      const AppSettingsSnapshot(quickUnlockPromptDismissed: true),
    );

    await tester.pumpWidget(
      buildTestApp(
        api: api,
        quickUnlockService: quickUnlockService,
        settingsStore: settingsStore,
      ),
    );
    await tester.pumpAndSettle();
    await unlock(tester);

    await tester.tap(find.byKey(const Key('open-main-menu')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('open-settings')));
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('settings-open-security')));
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('quick-unlock-switch')));
    await tester.pumpAndSettle();
    await tester.enterText(
      find.byKey(const Key('quick-unlock-passphrase')),
      'wrong passphrase',
    );
    await tester.tap(find.byKey(const Key('confirm-enable-quick-unlock')));
    await tester.pumpAndSettle();

    expect(api.unlockCount, 2);
    expect(api.lastUnlockPassphrase, 'wrong passphrase');
    expect(quickUnlockService.saveCount, 0);
    expect(quickUnlockService.passphrase, isNull);
    expect(find.text('Invalid passphrase.'), findsOneWidget);
    expect(
      tester
          .widget<SwitchListTile>(find.byKey(const Key('quick-unlock-switch')))
          .value,
      isFalse,
    );
  });

  testWidgets(
    'quick unlock auto attempt fires once and manual button retries',
    (tester) async {
      int quickUnlockCount = 0;

      await tester.pumpWidget(
        TranslationProvider(
          child: MaterialApp(
            home: Scaffold(
              body: IdentityGateScreen(
                hasIdentityVault: true,
                hasSelectedImportFile: false,
                quickUnlockAvailable: true,
                quickUnlockEnabled: true,
                onCreateIdentity: (_, _) async {},
                onChooseImportFile: () async {},
                onImportIdentity: (_) async {},
                onUnlockIdentity: (_) async {},
                onQuickUnlock: () async {
                  quickUnlockCount += 1;
                },
              ),
            ),
          ),
        ),
      );

      await tester.pump();
      await tester.pump();

      expect(quickUnlockCount, 1);
      expect(find.byKey(const Key('quick-unlock-identity')), findsOneWidget);

      await tester.tap(find.byKey(const Key('quick-unlock-identity')));
      await tester.pump();

      expect(quickUnlockCount, 2);

      await tester.pump();
      await tester.pump();

      expect(quickUnlockCount, 2);
    },
  );

  testWidgets('quick unlock ignores manual tap while auto attempt is running', (
    tester,
  ) async {
    final quickUnlockCompleter = Completer<void>();
    int quickUnlockCount = 0;

    await tester.pumpWidget(
      TranslationProvider(
        child: MaterialApp(
          home: Scaffold(
            body: IdentityGateScreen(
              hasIdentityVault: true,
              hasSelectedImportFile: false,
              quickUnlockAvailable: true,
              quickUnlockEnabled: true,
              onCreateIdentity: (_, _) async {},
              onChooseImportFile: () async {},
              onImportIdentity: (_) async {},
              onUnlockIdentity: (_) async {},
              onQuickUnlock: () async {
                quickUnlockCount += 1;
                await quickUnlockCompleter.future;
              },
            ),
          ),
        ),
      ),
    );

    await tester.pump();
    await tester.pump();

    expect(quickUnlockCount, 1);

    await tester.tap(find.byKey(const Key('quick-unlock-identity')));
    await tester.pump();

    expect(quickUnlockCount, 1);

    quickUnlockCompleter.complete();
    await tester.pump();

    await tester.tap(find.byKey(const Key('quick-unlock-identity')));
    await tester.pump();

    expect(quickUnlockCount, 2);
  });

  testWidgets('quick unlock button stays hidden when disabled', (tester) async {
    await tester.pumpWidget(
      TranslationProvider(
        child: MaterialApp(
          home: Scaffold(
            body: IdentityGateScreen(
              hasIdentityVault: true,
              hasSelectedImportFile: false,
              quickUnlockAvailable: true,
              quickUnlockEnabled: false,
              onCreateIdentity: (_, _) async {},
              onChooseImportFile: () async {},
              onImportIdentity: (_) async {},
              onUnlockIdentity: (_) async {},
              onQuickUnlock: () async {},
            ),
          ),
        ),
      ),
    );

    await tester.pumpAndSettle();

    expect(find.byKey(const Key('quick-unlock-identity')), findsNothing);
  });
}
