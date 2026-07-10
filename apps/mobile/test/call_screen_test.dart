import 'package:flutter/material.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/calls/call_controller.dart';
import 'package:hognet_mobile/src/calls/call_models.dart';
import 'package:hognet_mobile/src/calls/call_wake_lock_service.dart';
import 'package:hognet_mobile/src/calls/fake_call_webrtc_adapter.dart';
import 'package:hognet_mobile/src/hognet_api.dart';
import 'package:hognet_mobile/src/i18n/strings.g.dart';
import 'package:hognet_mobile/src/screens/call_screen.dart';
import 'package:hognet_mobile/src/widgets/call_minimized_strip.dart';

import 'support/fake_hognet_api.dart';

void main() {
  Widget buildSubject(CallViewModel call) {
    return TranslationProvider(
      child: MaterialApp(
        home: CallScreen(
          contact: _contact,
          call: call,
          onAccept: () {},
          onDecline: () {},
          onHangUp: () {},
          onToggleMute: () {},
          onToggleSpeaker: () {},
        ),
      ),
    );
  }

  testWidgets('incoming call overlay shows accept and decline controls', (
    tester,
  ) async {
    await tester.pumpWidget(
      buildSubject(
        const CallViewModel(
          callId: 'call:incoming',
          contactUserId: 'user:alice',
          state: CallUiState.incoming,
          mediaKind: CallMediaKind.audio,
        ),
      ),
    );

    expect(find.text('Incoming voice call'), findsOneWidget);
    expect(find.byKey(const Key('call-accept-button')), findsOneWidget);
    expect(find.byKey(const Key('call-decline-button')), findsOneWidget);
  });

  testWidgets('active call screen shows mute speaker and hang up controls', (
    tester,
  ) async {
    await tester.pumpWidget(
      buildSubject(
        const CallViewModel(
          callId: 'call:active',
          contactUserId: 'user:alice',
          state: CallUiState.connected,
          mediaKind: CallMediaKind.audio,
          elapsedMillis: 65000,
        ),
      ),
    );

    expect(find.text('Alice'), findsWidgets);
    expect(find.text('01:05'), findsOneWidget);
    expect(find.text('Connected'), findsOneWidget);
    expect(find.text('Calling'), findsNothing);
    expect(find.byKey(const Key('call-mute-button')), findsOneWidget);
    expect(find.byKey(const Key('call-speaker-button')), findsOneWidget);
    expect(find.byKey(const Key('call-hang-up-button')), findsOneWidget);
  });

  testWidgets('desktop active call controls expose audio device menu', (
    tester,
  ) async {
    debugDefaultTargetPlatformOverride = TargetPlatform.linux;
    addTearDown(() {
      debugDefaultTargetPlatformOverride = null;
    });

    await tester.pumpWidget(
      buildSubject(
        const CallViewModel(
          callId: 'call:desktop-audio',
          contactUserId: 'user:alice',
          state: CallUiState.connected,
          mediaKind: CallMediaKind.audio,
          audioDevices: CallAudioDeviceState(
            inputs: [
              CallAudioDeviceSummary(
                id: 'mic:default',
                label: 'Default microphone',
                selected: true,
              ),
              CallAudioDeviceSummary(id: 'mic:usb', label: 'USB microphone'),
            ],
            outputs: [
              CallAudioDeviceSummary(
                id: 'speaker:default',
                label: 'Default output',
                selected: true,
              ),
            ],
            outputSelectionSupported: true,
          ),
        ),
      ),
    );

    expect(find.byKey(const Key('call-mute-button')), findsOneWidget);
    expect(find.byKey(const Key('call-speaker-button')), findsNothing);
    expect(
      find.byKey(const Key('call-audio-device-menu-button')),
      findsOneWidget,
    );
    expect(
      find.byKey(const Key('call-audio-device-menu-affordance')),
      findsOneWidget,
    );

    final muteRect = tester.getRect(find.byKey(const Key('call-mute-button')));
    final affordanceRect = tester.getRect(
      find.byKey(const Key('call-audio-device-menu-affordance')),
    );
    expect(affordanceRect.width, lessThanOrEqualTo(20));
    expect(affordanceRect.height, lessThanOrEqualTo(20));
    expect(muteRect.contains(affordanceRect.center), isTrue);

    await tester.tap(find.byKey(const Key('call-audio-device-menu-button')));
    await tester.pumpAndSettle();

    expect(find.text('Input devices'), findsOneWidget);
    expect(find.text('Output devices'), findsOneWidget);
    expect(find.text('USB microphone'), findsOneWidget);
    expect(find.text('Default output'), findsOneWidget);
    expect(find.byIcon(Icons.check), findsNWidgets(2));

    debugDefaultTargetPlatformOverride = null;
  });

  testWidgets('active call screen shows quality icon in the top right', (
    tester,
  ) async {
    await tester.pumpWidget(
      buildSubject(
        const CallViewModel(
          callId: 'call:quality',
          contactUserId: 'user:alice',
          state: CallUiState.connected,
          mediaKind: CallMediaKind.audio,
          qualityClass: CallQualityClass.good,
        ),
      ),
    );

    expect(find.byKey(const Key('call-quality-indicator')), findsOneWidget);
    expect(find.text('Good connection'), findsNothing);

    final screenSize = tester.getSize(find.byKey(const Key('call-screen')));
    final indicatorTopRight = tester.getTopRight(
      find.byKey(const Key('call-quality-indicator')),
    );
    expect(indicatorTopRight.dx, greaterThan(screenSize.width - 80));
    expect(indicatorTopRight.dy, lessThan(80));

    await tester.tap(find.byKey(const Key('call-quality-indicator')));
    await tester.pumpAndSettle();

    expect(find.text('Good connection'), findsOneWidget);
  });

  testWidgets('active call screen hides quality label before first class', (
    tester,
  ) async {
    await tester.pumpWidget(
      buildSubject(
        const CallViewModel(
          callId: 'call:no-quality',
          contactUserId: 'user:alice',
          state: CallUiState.connected,
          mediaKind: CallMediaKind.audio,
        ),
      ),
    );

    expect(find.byKey(const Key('call-quality-indicator')), findsNothing);
    expect(find.text('Good connection'), findsNothing);
    expect(find.text('Fair connection'), findsNothing);
    expect(find.text('Poor connection'), findsNothing);
  });

  testWidgets('minimized call strip restores and hangs up active call', (
    tester,
  ) async {
    var restored = false;
    var hungUp = false;

    await tester.pumpWidget(
      TranslationProvider(
        child: MaterialApp(
          home: Scaffold(
            body: CallMinimizedStrip(
              contact: _contact,
              call: const CallViewModel(
                callId: 'call:minimized',
                contactUserId: 'user:alice',
                state: CallUiState.connected,
                mediaKind: CallMediaKind.audio,
                elapsedMillis: 65000,
                qualityClass: CallQualityClass.good,
              ),
              onRestore: () {
                restored = true;
              },
              onHangUp: () {
                hungUp = true;
              },
            ),
          ),
        ),
      ),
    );

    expect(find.byKey(const Key('call-minimized-strip')), findsOneWidget);
    expect(find.text('Alice'), findsOneWidget);
    expect(find.text('01:05'), findsOneWidget);
    expect(find.text('Good connection'), findsNothing);

    await tester.tap(find.byKey(const Key('call-minimized-strip-open')));
    expect(restored, true);

    await tester.tap(find.byKey(const Key('call-quality-indicator')));
    await tester.pumpAndSettle();

    expect(find.text('Good connection'), findsOneWidget);

    await tester.tap(find.byKey(const Key('call-minimized-strip-hang-up')));
    expect(hungUp, true);
  });

  testWidgets('voice call timer starts after peer connection is connected', (
    tester,
  ) async {
    final api = FakeHognetApi(hasIdentityVault: true);
    final adapter = FakeCallWebRtcAdapter();
    final controller = CallController(api: api, webRtc: adapter);

    await tester.pumpWidget(
      TranslationProvider(
        child: MaterialApp(
          home: VoiceCallScreen(
            contact: _contact,
            controller: controller,
            startOutgoing: true,
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('call-screen')), findsOneWidget);
    expect(find.text('00:00'), findsOneWidget);

    await tester.pump(const Duration(seconds: 2));
    expect(find.text('00:00'), findsOneWidget);

    adapter.emitConnectionState(CallConnectionState.connected);
    await tester.pump();
    await tester.pump();
    expect(find.text('00:00'), findsOneWidget);
    expect(find.text('Connected'), findsOneWidget);

    await tester.pump(const Duration(seconds: 1));
    expect(find.text('00:01'), findsOneWidget);

    await tester.pumpWidget(const SizedBox.shrink());
    await tester.pump();
  });

  testWidgets('voice call screen enables wake lock until explicit hang up', (
    tester,
  ) async {
    final api = FakeHognetApi(hasIdentityVault: true);
    final adapter = FakeCallWebRtcAdapter();
    final wakeLock = MemoryCallWakeLockService();
    final controller = CallController(api: api, webRtc: adapter);

    await tester.pumpWidget(
      TranslationProvider(
        child: MaterialApp(
          home: VoiceCallScreen(
            contact: _contact,
            controller: controller,
            startOutgoing: true,
            wakeLockService: wakeLock,
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(wakeLock.requests, contains(true));

    await tester.tap(find.byKey(const Key('call-hang-up-button')));
    await tester.pumpAndSettle();

    expect(wakeLock.requests.last, false);
  });

  testWidgets('busy incoming call shows call ended state', (tester) async {
    await tester.pumpWidget(
      buildSubject(
        const CallViewModel(
          callId: 'call:busy',
          contactUserId: 'user:alice',
          state: CallUiState.ended,
          mediaKind: CallMediaKind.audio,
          endReason: 'busy',
        ),
      ),
    );

    expect(find.text('Call ended'), findsOneWidget);
  });

  testWidgets('phase one call UI has no video controls', (tester) async {
    await tester.pumpWidget(
      buildSubject(
        const CallViewModel(
          callId: 'call:audio-only',
          contactUserId: 'user:alice',
          state: CallUiState.connected,
          mediaKind: CallMediaKind.audio,
        ),
      ),
    );

    expect(find.byIcon(Icons.videocam), findsNothing);
    expect(find.byIcon(Icons.videocam_off), findsNothing);
    expect(find.textContaining('video', findRichText: true), findsNothing);
  });

  testWidgets('voice call route back minimizes active call without hang up', (
    tester,
  ) async {
    final api = FakeHognetApi(hasIdentityVault: true);
    final adapter = FakeCallWebRtcAdapter();
    final controller = CallController(api: api, webRtc: adapter);
    var minimized = false;

    await tester.pumpWidget(
      TranslationProvider(
        child: MaterialApp(
          home: Builder(
            builder: (context) {
              return TextButton(
                onPressed: () {
                  Navigator.of(context).push(
                    MaterialPageRoute<void>(
                      builder: (_) => VoiceCallScreen(
                        contact: _contact,
                        controller: controller,
                        startOutgoing: true,
                        disposeControllerOnClose: false,
                        onMinimize: () {
                          minimized = true;
                        },
                      ),
                    ),
                  );
                },
                child: const Text('Open call'),
              );
            },
          ),
        ),
      ),
    );

    await tester.tap(find.text('Open call'));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('call-screen')), findsOneWidget);
    expect(api.hungUpCallId, isNull);

    await tester.binding.handlePopRoute();
    await tester.pumpAndSettle();

    expect(minimized, true);
    expect(api.hungUpCallId, isNull);
    expect(find.byKey(const Key('call-screen')), findsNothing);
    await controller.hangUp(nowMillis: 1400);
    controller.dispose();
  });

  testWidgets('voice call route back minimizes even when hang up would fail', (
    tester,
  ) async {
    final api = FakeHognetApi(hasIdentityVault: true)
      ..hangUpCallError = StateError('hang up failed');
    final adapter = FakeCallWebRtcAdapter();
    final controller = CallController(api: api, webRtc: adapter);
    var minimized = false;

    await tester.pumpWidget(
      TranslationProvider(
        child: MaterialApp(
          home: Builder(
            builder: (context) {
              return TextButton(
                onPressed: () {
                  Navigator.of(context).push(
                    MaterialPageRoute<void>(
                      builder: (_) => VoiceCallScreen(
                        contact: _contact,
                        controller: controller,
                        startOutgoing: true,
                        disposeControllerOnClose: false,
                        onMinimize: () {
                          minimized = true;
                        },
                      ),
                    ),
                  );
                },
                child: const Text('Open call'),
              );
            },
          ),
        ),
      ),
    );

    await tester.tap(find.text('Open call'));
    await tester.pumpAndSettle();

    await tester.binding.handlePopRoute();
    await tester.pumpAndSettle();

    expect(tester.takeException(), isNull);
    expect(minimized, true);
    expect(api.hungUpCallId, isNull);
    expect(find.byKey(const Key('call-screen')), findsNothing);
    controller.dispose();
  });

  testWidgets('explicit hang up closes route when hang up fails', (
    tester,
  ) async {
    final api = FakeHognetApi(hasIdentityVault: true)
      ..hangUpCallError = StateError('hang up failed');
    final adapter = FakeCallWebRtcAdapter();
    final controller = CallController(api: api, webRtc: adapter);

    await tester.pumpWidget(
      TranslationProvider(
        child: MaterialApp(
          home: Builder(
            builder: (context) {
              return TextButton(
                onPressed: () {
                  Navigator.of(context).push(
                    MaterialPageRoute<void>(
                      builder: (_) => VoiceCallScreen(
                        contact: _contact,
                        controller: controller,
                        startOutgoing: true,
                      ),
                    ),
                  );
                },
                child: const Text('Open call'),
              );
            },
          ),
        ),
      ),
    );

    await tester.tap(find.text('Open call'));
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('call-hang-up-button')));
    await tester.pumpAndSettle();

    expect(tester.takeException(), isNull);
    expect(api.hungUpCallId, 'call:1');
    expect(find.byKey(const Key('call-screen')), findsNothing);
  });

  testWidgets('incoming voice call route back closes when decline fails', (
    tester,
  ) async {
    final api = FakeHognetApi(hasIdentityVault: true)
      ..declineCallError = StateError('decline failed');
    final adapter = FakeCallWebRtcAdapter();
    final controller = CallController(api: api, webRtc: adapter)
      ..handleIncomingInvite(
        const IncomingCallInvite(
          callId: 'call:incoming',
          contactUserId: 'user:alice',
          mediaKind: CallMediaKind.audio,
          startedAtMillis: 1200,
        ),
      );

    await tester.pumpWidget(
      TranslationProvider(
        child: MaterialApp(
          home: Builder(
            builder: (context) {
              return TextButton(
                onPressed: () {
                  Navigator.of(context).push(
                    MaterialPageRoute<void>(
                      builder: (_) => VoiceCallScreen(
                        contact: _contact,
                        controller: controller,
                      ),
                    ),
                  );
                },
                child: const Text('Open incoming call'),
              );
            },
          ),
        ),
      ),
    );

    await tester.tap(find.text('Open incoming call'));
    await tester.pumpAndSettle();

    await tester.binding.handlePopRoute();
    await tester.pumpAndSettle();

    expect(tester.takeException(), isNull);
    expect(api.declinedCallId, 'call:incoming');
    expect(find.byKey(const Key('call-screen')), findsNothing);
  });

  testWidgets('explicit decline closes route when decline fails', (
    tester,
  ) async {
    final api = FakeHognetApi(hasIdentityVault: true)
      ..declineCallError = StateError('decline failed');
    final adapter = FakeCallWebRtcAdapter();
    final controller = CallController(api: api, webRtc: adapter)
      ..handleIncomingInvite(
        const IncomingCallInvite(
          callId: 'call:incoming',
          contactUserId: 'user:alice',
          mediaKind: CallMediaKind.audio,
          startedAtMillis: 1200,
        ),
      );

    await tester.pumpWidget(
      TranslationProvider(
        child: MaterialApp(
          home: Builder(
            builder: (context) {
              return TextButton(
                onPressed: () {
                  Navigator.of(context).push(
                    MaterialPageRoute<void>(
                      builder: (_) => VoiceCallScreen(
                        contact: _contact,
                        controller: controller,
                      ),
                    ),
                  );
                },
                child: const Text('Open incoming call'),
              );
            },
          ),
        ),
      ),
    );

    await tester.tap(find.text('Open incoming call'));
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('call-decline-button')));
    await tester.pumpAndSettle();

    expect(tester.takeException(), isNull);
    expect(api.declinedCallId, 'call:incoming');
    expect(find.byKey(const Key('call-screen')), findsNothing);
  });
}

const _contact = ContactSummary(
  userId: 'user:alice',
  displayName: 'Alice',
  publicKey: [1, 2, 3],
  encryptionPublicKey: [4, 5, 6],
);
