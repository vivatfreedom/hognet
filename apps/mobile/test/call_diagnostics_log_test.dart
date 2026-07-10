import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/calls/call_diagnostics_log.dart';

void main() {
  test('keeps newest events and persists them through the store', () async {
    final store = MemoryCallDiagnosticsStore();
    final log = CallDiagnosticsLog(store: store, maxEvents: 2);

    await log.record(
      category: 'call.controller',
      message: 'first',
      timestampMillis: 1000,
    );
    await log.record(
      category: 'call.controller',
      message: 'second',
      timestampMillis: 2000,
    );
    await log.record(
      category: 'call.controller',
      message: 'third',
      timestampMillis: 3000,
    );

    final reloaded = CallDiagnosticsLog(store: store, maxEvents: 2);
    final events = await reloaded.read();

    expect(events.map((event) => event.message), ['second', 'third']);
    expect(events.map((event) => event.timestampMillis), [2000, 3000]);
  });

  test('formatted diagnostics redact sensitive details', () async {
    final log = CallDiagnosticsLog(
      store: MemoryCallDiagnosticsStore(),
      maxEvents: 10,
    );

    await log.record(
      category: 'webrtc',
      message: 'created offer',
      timestampMillis: 1000,
      details: const {
        'callId': 'call:1',
        'revision': 2,
        'sdp': 'v=0 secret-session-description',
        'candidate': 'candidate:secret-ice-candidate',
        'credential': 'turn-secret',
        'nested': {'token': 'nested-secret', 'safe': 'kept'},
      },
    );

    final formatted = await log.format();

    expect(formatted, contains('webrtc'));
    expect(formatted, contains('created offer'));
    expect(formatted, contains('call:1'));
    expect(formatted, contains('revision: 2'));
    expect(formatted, contains('safe: kept'));
    expect(formatted, contains('<redacted>'));
    expect(formatted, isNot(contains('secret-session-description')));
    expect(formatted, isNot(contains('secret-ice-candidate')));
    expect(formatted, isNot(contains('turn-secret')));
    expect(formatted, isNot(contains('nested-secret')));
  });
}
