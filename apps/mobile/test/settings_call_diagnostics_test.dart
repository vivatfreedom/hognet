import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/app_settings.dart';
import 'package:hognet_mobile/src/calls/call_diagnostics_log.dart';
import 'package:hognet_mobile/src/hognet_api.dart';
import 'package:hognet_mobile/src/i18n/strings.g.dart';
import 'package:hognet_mobile/src/security/quick_unlock_service.dart';
import 'package:hognet_mobile/src/screens/settings_screen.dart';

import 'support/hognet_test_harness.dart';

void main() {
  testWidgets('long pressing version opens call diagnostics and copies log', (
    tester,
  ) async {
    final settings = AppSettingsController(store: MemoryAppSettingsStore());
    addTearDown(settings.dispose);

    final diagnosticsLog = CallDiagnosticsLog(
      store: MemoryCallDiagnosticsStore(),
    );
    await diagnosticsLog.record(
      category: 'webrtc',
      message: 'created offer',
      timestampMillis: 1000,
      details: const {
        'callId': 'call:1',
        'revision': 2,
        'sdp': 'v=0 secret-sdp',
      },
    );

    final clipboard = ClipboardSpy()..install();
    await tester.pumpWidget(
      TranslationProvider(
        child: AppSettingsScope(
          controller: settings,
          child: MaterialApp(
            home: SettingsScreen(
              identity: const ClientIdentitySummary(
                userId: 'user:alice',
                displayName: 'Alice',
                publicKey: [1, 2, 3],
                deviceCount: 1,
              ),
              nodes: const [],
              networkState: const NetworkStateSummary(
                state: 'no_available_path',
              ),
              sdkVersion: '0.1.0-test',
              callDiagnosticsLog: diagnosticsLog,
              onExportIdentity: (_) async {},
              onExportBackup:
                  (
                    String _, {
                    required bool includeMessages,
                    required bool includeMedia,
                  }) async {},
              onRenameIdentity: (displayName, _) async => ClientIdentitySummary(
                userId: 'user:alice',
                displayName: displayName,
                publicKey: const [1, 2, 3],
                deviceCount: 1,
              ),
              onSetAvatar: () async => throw UnimplementedError(),
              onRemoveAvatar: () async => throw UnimplementedError(),
              quickUnlockAvailable: false,
              quickUnlockEnabled: false,
              onEnableQuickUnlock: (_) async => QuickUnlockSaveResult.saved,
              onDisableQuickUnlock: () async {},
              onAddNode: (_) async => const NetworkNodeSettingsSnapshot(
                nodes: [],
                networkState: NetworkStateSummary(state: 'no_available_path'),
              ),
              onRemoveNode: (_) async => const NetworkNodeSettingsSnapshot(
                nodes: [],
                networkState: NetworkStateSummary(state: 'no_available_path'),
              ),
              onCheckNodeStatus: (_) async =>
                  const NodeStatusSummary(status: 'unknown'),
              onRefreshNodes: () async => const NetworkNodeSettingsSnapshot(
                nodes: [],
                networkState: NetworkStateSummary(state: 'no_available_path'),
              ),
              onOpenInvite: () {},
              fileDownloadService: FakeFileDownloadService(),
              backgroundConnectionSupported: false,
              onBackgroundConnectionChanged: (_) async {},
              onLogout: () async {},
            ),
          ),
        ),
      ),
    );

    expect(
      find.byKey(const Key('settings-open-call-diagnostics')),
      findsNothing,
    );

    await tester.drag(find.byType(ListView), const Offset(0, -900));
    await tester.pumpAndSettle();
    await tester.longPress(find.byKey(const Key('settings-version')));
    await tester.pumpAndSettle();

    await tester.ensureVisible(
      find.byKey(const Key('settings-open-call-diagnostics')),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('settings-open-call-diagnostics')));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('call-diagnostics-screen')), findsOneWidget);

    await tester.tap(find.byKey(const Key('call-diagnostics-copy')));
    await tester.pumpAndSettle();

    expect(clipboard.text, contains('webrtc'));
    expect(clipboard.text, contains('created offer'));
    expect(clipboard.text, contains('revision: 2'));
    expect(clipboard.text, isNot(contains('secret-sdp')));
  });
}
