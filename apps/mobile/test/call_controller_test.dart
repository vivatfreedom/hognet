import 'dart:async';

// ignore: depend_on_referenced_packages
import 'package:fake_async/fake_async.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/calls/call_controller.dart';
import 'package:hognet_mobile/src/calls/call_diagnostics_log.dart';
import 'package:hognet_mobile/src/calls/call_models.dart';
import 'package:hognet_mobile/src/calls/call_sound_service.dart';
import 'package:hognet_mobile/src/calls/fake_call_webrtc_adapter.dart';
import 'package:hognet_mobile/src/calls/call_webrtc_adapter.dart';
import 'package:hognet_mobile/src/hognet_api.dart';

import 'support/fake_hognet_api.dart';

void main() {
  test('start voice call records redacted diagnostics', () async {
    final api = FakeHognetApi(hasIdentityVault: true);
    final adapter = FakeCallWebRtcAdapter();
    final diagnosticsLog = CallDiagnosticsLog(
      store: MemoryCallDiagnosticsStore(),
    );
    final controller = CallController(
      api: api,
      webRtc: adapter,
      diagnosticsLog: diagnosticsLog,
    );

    await controller.startCall(contactUserId: 'user:bob', nowMillis: 1000);

    final diagnostics = await diagnosticsLog.format();
    expect(diagnostics, contains('call.controller'));
    expect(diagnostics, contains('start_call'));
    expect(diagnostics, contains('send_offer'));
    expect(diagnostics, contains('call:1'));
    expect(diagnostics, contains('revision: 1'));
    expect(diagnostics, isNot(contains(adapter.audioOfferSdp)));
  });

  test('start voice call fetches credentials before creating offer', () async {
    final api = FakeHognetApi(hasIdentityVault: true);
    final adapter = FakeCallWebRtcAdapter();
    final controller = CallController(api: api, webRtc: adapter);

    await controller.startCall(contactUserId: 'user:bob', nowMillis: 1000);

    expect(controller.viewModel.state, CallUiState.outgoing);
    expect(controller.viewModel.callId, 'call:1');
    expect(api.callCommandLog, [
      'startVoiceCall:call:1',
      'fetchCallRelayCredentials:call:1',
      'sendCallOffer:call:1',
    ]);
    expect(adapter.operationLog, [
      'ensureMicrophonePermission',
      'initialize',
      'listAudioDevices',
      'createAudioOffer',
    ]);
    expect(api.sentCallOffers.single.sdp, adapter.audioOfferSdp);
  });

  test('start voice call refreshes and selects audio devices', () async {
    final api = FakeHognetApi(hasIdentityVault: true);
    final adapter = FakeCallWebRtcAdapter()
      ..audioDevices = const CallAudioDeviceState(
        inputs: [
          CallAudioDeviceSummary(
            id: 'mic:default',
            label: 'Default microphone',
            selected: true,
          ),
        ],
        outputs: [
          CallAudioDeviceSummary(
            id: 'speaker:default',
            label: 'Default output',
            selected: true,
          ),
        ],
        outputSelectionSupported: true,
      );
    final controller = CallController(api: api, webRtc: adapter);

    await controller.startCall(contactUserId: 'user:bob', nowMillis: 1000);

    expect(controller.viewModel.audioDevices.inputs.single.id, 'mic:default');
    expect(
      controller.viewModel.audioDevices.outputs.single.id,
      'speaker:default',
    );

    adapter.audioDevices = const CallAudioDeviceState(
      inputs: [
        CallAudioDeviceSummary(
          id: 'mic:usb',
          label: 'USB microphone',
          selected: true,
        ),
      ],
      outputs: [
        CallAudioDeviceSummary(
          id: 'speaker:usb',
          label: 'USB headset',
          selected: true,
        ),
      ],
      outputSelectionSupported: true,
    );

    await controller.selectAudioInput('mic:usb');
    await controller.selectAudioOutput('speaker:usb');

    expect(adapter.selectedAudioInputs, ['mic:usb']);
    expect(adapter.selectedAudioOutputs, ['speaker:usb']);
    expect(controller.viewModel.audioDevices.inputs.single.id, 'mic:usb');
    expect(controller.viewModel.audioDevices.outputs.single.id, 'speaker:usb');
  });

  test('outgoing local ICE waits until offer is sent', () async {
    final api = FakeHognetApi(hasIdentityVault: true);
    final adapter = FakeCallWebRtcAdapter();
    final controller = CallController(api: api, webRtc: adapter);
    api.fetchCallRelayCredentialsGate = Completer<void>();

    final start = controller.startCall(
      contactUserId: 'user:bob',
      nowMillis: 1000,
    );
    await pumpEventQueue();
    adapter.emitLocalCandidate(
      const CallIceCandidate(
        callId: 'call:1',
        candidate: 'candidate:early-local',
        sdpMid: 'audio',
        sdpMLineIndex: 0,
      ),
    );
    await pumpEventQueue();

    expect(api.sentCallIceCandidates, isEmpty);

    api.fetchCallRelayCredentialsGate!.complete();
    await start;
    await pumpEventQueue();

    expect(api.callCommandLog, [
      'startVoiceCall:call:1',
      'fetchCallRelayCredentials:call:1',
      'sendCallOffer:call:1',
      'sendCallIceCandidate:call:1',
    ]);
    expect(api.sentCallIceCandidates.single.candidate, 'candidate:early-local');
  });

  test('microphone denial keeps call idle and surfaces denial state', () async {
    final api = FakeHognetApi(hasIdentityVault: true);
    final adapter = FakeCallWebRtcAdapter(denyMicrophone: true);
    final controller = CallController(api: api, webRtc: adapter);

    await controller.startCall(contactUserId: 'user:bob', nowMillis: 1000);

    expect(controller.viewModel.state, CallUiState.idle);
    expect(controller.lastFailureReason, CallFailureReason.microphoneDenied);
    expect(api.callCommandLog, isEmpty);
    expect(api.startVoiceCallCount, 0);
    expect(api.sentCallOffers, isEmpty);
    expect(adapter.closeCount, 1);
  });

  test('incoming invite can be accepted with latest buffered offer', () async {
    final api = FakeHognetApi(hasIdentityVault: true);
    final adapter = FakeCallWebRtcAdapter();
    final controller = CallController(api: api, webRtc: adapter);

    controller.handleIncomingInvite(
      const IncomingCallInvite(
        callId: 'call:incoming',
        contactUserId: 'user:alice',
        mediaKind: CallMediaKind.audio,
        startedAtMillis: 1200,
      ),
    );
    controller.bufferRemoteOffer(
      const BufferedCallOffer(
        callId: 'call:incoming',
        sdp: 'old-offer',
        revision: 1,
      ),
    );
    controller.bufferRemoteOffer(
      const BufferedCallOffer(
        callId: 'call:incoming',
        sdp: 'latest-offer',
        revision: 2,
      ),
    );

    await controller.acceptIncomingCall(nowMillis: 1300);

    expect(controller.viewModel.state, CallUiState.connecting);
    expect(api.callCommandLog, [
      'acceptCall:call:incoming',
      'fetchCallRelayCredentials:call:incoming',
      'sendCallAnswer:call:incoming',
    ]);
    expect(adapter.lastRemoteOffer, 'latest-offer');
    expect(api.sentCallAnswers.single.sdp, adapter.audioAnswerSdp);
  });

  test('incoming accept waits for offer before sending answer', () async {
    final api = FakeHognetApi(hasIdentityVault: true);
    final adapter = FakeCallWebRtcAdapter();
    final controller = CallController(api: api, webRtc: adapter);

    controller.handleIncomingInvite(
      const IncomingCallInvite(
        callId: 'call:incoming',
        contactUserId: 'user:alice',
        mediaKind: CallMediaKind.audio,
        startedAtMillis: 1200,
      ),
    );

    await controller.acceptIncomingCall(nowMillis: 1300);

    expect(controller.viewModel.state, CallUiState.connecting);
    expect(api.callCommandLog, ['acceptCall:call:incoming']);
    expect(api.sentCallAnswers, isEmpty);
    expect(controller.lastFailureReason, isNull);

    controller.bufferRemoteOffer(
      const BufferedCallOffer(
        callId: 'call:incoming',
        sdp: 'late-offer',
        revision: 1,
      ),
    );
    await pumpEventQueue();

    expect(api.callCommandLog, [
      'acceptCall:call:incoming',
      'fetchCallRelayCredentials:call:incoming',
      'sendCallAnswer:call:incoming',
    ]);
    expect(adapter.lastRemoteOffer, 'late-offer');
    expect(api.sentCallAnswers.single.sdp, adapter.audioAnswerSdp);
  });

  test('incoming accept fails if offer never arrives', () {
    fakeAsync((async) {
      final api = FakeHognetApi(hasIdentityVault: true);
      final adapter = FakeCallWebRtcAdapter();
      final controller = CallController(api: api, webRtc: adapter);

      controller.handleIncomingInvite(
        const IncomingCallInvite(
          callId: 'call:incoming',
          contactUserId: 'user:alice',
          mediaKind: CallMediaKind.audio,
          startedAtMillis: 1200,
        ),
      );

      unawaited(controller.acceptIncomingCall(nowMillis: 1300));
      async.flushMicrotasks();

      expect(controller.viewModel.state, CallUiState.connecting);
      expect(api.callCommandLog, ['acceptCall:call:incoming']);

      async.elapse(const Duration(seconds: 16));
      async.flushMicrotasks();

      expect(controller.viewModel.state, CallUiState.failed);
      expect(controller.viewModel.endReason, 'missing_offer');
      expect(controller.lastFailureReason, CallFailureReason.failed);
      expect(api.callCommandLog, [
        'acceptCall:call:incoming',
        'hangUpCall:call:incoming',
      ]);

      controller.dispose();
    });
  });

  test(
    'incoming remote ICE is buffered until remote offer is applied',
    () async {
      final api = FakeHognetApi(hasIdentityVault: true);
      final adapter = FakeCallWebRtcAdapter();
      final controller = CallController(api: api, webRtc: adapter);

      controller.handleIncomingInvite(
        const IncomingCallInvite(
          callId: 'call:incoming',
          contactUserId: 'user:alice',
          mediaKind: CallMediaKind.audio,
          startedAtMillis: 1200,
        ),
      );

      await controller.addRemoteCandidate(
        const CallIceCandidate(
          callId: 'call:incoming',
          candidate: 'candidate:early',
          sdpMid: 'audio',
          sdpMLineIndex: 0,
          revision: 1,
        ),
      );
      expect(adapter.remoteCandidates, isEmpty);

      await controller.acceptIncomingCall(nowMillis: 1300);
      controller.bufferRemoteOffer(
        const BufferedCallOffer(
          callId: 'call:incoming',
          sdp: 'late-offer',
          revision: 1,
        ),
      );
      await pumpEventQueue();

      expect(adapter.lastRemoteOffer, 'late-offer');
      expect(api.sentCallAnswers.single.sdp, adapter.audioAnswerSdp);
      expect(adapter.remoteCandidates.single.candidate, 'candidate:early');
    },
  );

  test('incoming local ICE waits until answer is sent', () async {
    final api = FakeHognetApi(hasIdentityVault: true);
    final adapter = FakeCallWebRtcAdapter();
    final controller = CallController(api: api, webRtc: adapter);
    api.fetchCallRelayCredentialsGate = Completer<void>();

    controller.handleIncomingInvite(
      const IncomingCallInvite(
        callId: 'call:incoming',
        contactUserId: 'user:alice',
        mediaKind: CallMediaKind.audio,
        startedAtMillis: 1200,
      ),
    );
    controller.bufferRemoteOffer(
      const BufferedCallOffer(
        callId: 'call:incoming',
        sdp: 'remote-offer',
        revision: 1,
      ),
    );

    final accept = controller.acceptIncomingCall(nowMillis: 1300);
    await pumpEventQueue();
    adapter.emitLocalCandidate(
      const CallIceCandidate(
        callId: 'call:incoming',
        candidate: 'candidate:early-local',
        sdpMid: 'audio',
        sdpMLineIndex: 0,
      ),
    );
    await pumpEventQueue();

    expect(api.sentCallIceCandidates, isEmpty);

    api.fetchCallRelayCredentialsGate!.complete();
    await accept;
    await pumpEventQueue();

    expect(api.callCommandLog, [
      'acceptCall:call:incoming',
      'fetchCallRelayCredentials:call:incoming',
      'sendCallAnswer:call:incoming',
      'sendCallIceCandidate:call:incoming',
    ]);
    expect(api.sentCallIceCandidates.single.candidate, 'candidate:early-local');
  });

  test('busy incoming call declines with busy reason', () async {
    final api = FakeHognetApi(hasIdentityVault: true);
    final adapter = FakeCallWebRtcAdapter();
    final controller = CallController(api: api, webRtc: adapter);

    await controller.startCall(contactUserId: 'user:bob', nowMillis: 1000);
    controller.handleIncomingInvite(
      const IncomingCallInvite(
        callId: 'call:second',
        contactUserId: 'user:alice',
        mediaKind: CallMediaKind.audio,
        startedAtMillis: 1200,
      ),
      nowMillis: 1201,
    );

    expect(api.declinedCallId, 'call:second');
    expect(api.declinedCallReason, 'busy');
    expect(controller.viewModel.callId, 'call:1');
    expect(controller.viewModel.state, CallUiState.outgoing);
  });

  test('hang up calls sdk and closes peer connection', () async {
    final api = FakeHognetApi(hasIdentityVault: true);
    final adapter = FakeCallWebRtcAdapter();
    final controller = CallController(api: api, webRtc: adapter);

    await controller.startCall(contactUserId: 'user:bob', nowMillis: 1000);
    await controller.hangUp(nowMillis: 1400);

    expect(api.hungUpCallId, 'call:1');
    expect(adapter.closeCount, 1);
    expect(controller.viewModel.state, CallUiState.ended);
    expect(controller.viewModel.endReason, 'local_hangup');
  });

  test(
    'outgoing call plays ringback until connection is established',
    () async {
      final api = FakeHognetApi(hasIdentityVault: true);
      final adapter = FakeCallWebRtcAdapter();
      final soundService = MemoryCallSoundService();
      final controller = CallController(
        api: api,
        webRtc: adapter,
        soundService: soundService,
      );

      await controller.startCall(contactUserId: 'user:bob', nowMillis: 1000);

      expect(soundService.events, ['play:ringback']);

      adapter.emitConnectionState(CallConnectionState.connected);
      await pumpEventQueue();

      expect(soundService.events, ['play:ringback', 'stop']);
    },
  );

  test('incoming call plays ringtone until user accepts', () async {
    final api = FakeHognetApi(hasIdentityVault: true);
    final adapter = FakeCallWebRtcAdapter();
    final soundService = MemoryCallSoundService();
    final controller = CallController(
      api: api,
      webRtc: adapter,
      soundService: soundService,
    );

    controller.handleIncomingInvite(
      const IncomingCallInvite(
        callId: 'call:incoming',
        contactUserId: 'user:alice',
        mediaKind: CallMediaKind.audio,
        startedAtMillis: 1200,
      ),
    );
    await pumpEventQueue();

    expect(soundService.events, ['play:incomingRingtone']);

    controller.bufferRemoteOffer(
      const BufferedCallOffer(
        callId: 'call:incoming',
        sdp: 'remote-offer',
        revision: 1,
      ),
    );
    await controller.acceptIncomingCall(nowMillis: 1300);
    await pumpEventQueue();

    expect(soundService.events, ['play:incomingRingtone', 'stop']);
  });

  test(
    'remote end closes peer connection without sending local hangup',
    () async {
      final api = FakeHognetApi(hasIdentityVault: true);
      final adapter = FakeCallWebRtcAdapter();
      final controller = CallController(api: api, webRtc: adapter);

      await controller.startCall(contactUserId: 'user:bob', nowMillis: 1000);
      api.clearCallCommandLog();

      await controller.endFromRemote(
        callId: 'call:1',
        endedAtMillis: 1500,
        reason: 'declined',
      );

      expect(api.callCommandLog, isEmpty);
      expect(adapter.closeCount, 1);
      expect(controller.viewModel.state, CallUiState.ended);
      expect(controller.viewModel.endReason, 'declined');
    },
  );

  test('explicit hang up handles sdk failure and ends local call', () async {
    final api = FakeHognetApi(hasIdentityVault: true)
      ..hangUpCallError = StateError('hang up failed');
    final adapter = FakeCallWebRtcAdapter();
    final controller = CallController(api: api, webRtc: adapter);

    await controller.startCall(contactUserId: 'user:bob', nowMillis: 1000);
    await controller.hangUp(nowMillis: 1400);

    expect(api.hungUpCallId, 'call:1');
    expect(adapter.closeCount, 1);
    expect(controller.viewModel.state, CallUiState.ended);
    expect(controller.viewModel.endReason, 'local_hangup');
  });

  test(
    'explicit hang up handles web rtc close failure and ends local call',
    () async {
      final api = FakeHognetApi(hasIdentityVault: true);
      final adapter = _CloseFailingCallWebRtcAdapter();
      final controller = CallController(api: api, webRtc: adapter);

      await controller.startCall(contactUserId: 'user:bob', nowMillis: 1000);
      await controller.hangUp(nowMillis: 1400);

      expect(api.hungUpCallId, 'call:1');
      expect(adapter.closeCount, 1);
      expect(controller.viewModel.state, CallUiState.ended);
      expect(controller.viewModel.endReason, 'local_hangup');
    },
  );

  test(
    'explicit decline handles sdk failure and clears incoming call',
    () async {
      final api = FakeHognetApi(hasIdentityVault: true)
        ..declineCallError = StateError('decline failed');
      final adapter = FakeCallWebRtcAdapter();
      final controller = CallController(api: api, webRtc: adapter);

      controller.handleIncomingInvite(
        const IncomingCallInvite(
          callId: 'call:incoming-decline-failure',
          contactUserId: 'user:alice',
          mediaKind: CallMediaKind.audio,
          startedAtMillis: 1200,
        ),
      );

      await controller.declineIncomingCall(nowMillis: 1300);

      expect(api.declinedCallId, 'call:incoming-decline-failure');
      expect(api.declinedCallReason, 'declined');
      expect(controller.viewModel.state, CallUiState.idle);
    },
  );

  test('quality sample updates local diagnostics only', () async {
    final api = FakeHognetApi(hasIdentityVault: true);
    final adapter = FakeCallWebRtcAdapter();
    final diagnosticsLog = CallDiagnosticsLog(
      store: MemoryCallDiagnosticsStore(),
    );
    final controller = CallController(
      api: api,
      webRtc: adapter,
      diagnosticsLog: diagnosticsLog,
    );

    await controller.startCall(contactUserId: 'user:bob', nowMillis: 1000);
    api.clearCallCommandLog();

    const sample = CallQualitySample(
      rttMs: 42,
      jitterMs: 7,
      packetLossPpm: 300,
    );
    adapter.emitQualitySample(sample);
    await pumpEventQueue();

    expect(controller.latestQualitySample, sample);
    expect(controller.viewModel.qualityClass, isNull);
    expect(api.callCommandLog, isEmpty);

    adapter.emitQualitySample(sample);
    await pumpEventQueue();

    expect(controller.viewModel.qualityClass, CallQualityClass.good);
    final diagnostics = await diagnosticsLog.format();
    expect(diagnostics, contains('quality_changed'));
    expect(diagnostics, contains('qualityClass: good'));
  });

  test('fake adapter connection states update call ui state', () async {
    final cases = <CallConnectionState, CallUiState>{
      CallConnectionState.connected: CallUiState.connected,
      CallConnectionState.disconnected: CallUiState.reconnecting,
      CallConnectionState.failed: CallUiState.failed,
      CallConnectionState.closed: CallUiState.ended,
    };

    for (final entry in cases.entries) {
      final api = FakeHognetApi(hasIdentityVault: true);
      final adapter = FakeCallWebRtcAdapter();
      final controller = CallController(api: api, webRtc: adapter);

      await controller.startCall(contactUserId: 'user:bob', nowMillis: 1000);

      adapter.emitConnectionState(entry.key);
      await pumpEventQueue();

      expect(
        controller.viewModel.state,
        entry.value,
        reason: '${entry.key} should map to ${entry.value}',
      );
    }
  });

  test('audio video calls are rejected in phase one', () async {
    final api = FakeHognetApi(hasIdentityVault: true);
    final adapter = FakeCallWebRtcAdapter();
    final controller = CallController(api: api, webRtc: adapter);

    await controller.startCall(
      contactUserId: 'user:bob',
      mediaKind: CallMediaKind.audioVideo,
      nowMillis: 1000,
    );

    expect(controller.viewModel.state, CallUiState.idle);
    expect(
      controller.lastFailureReason,
      CallFailureReason.unsupportedMediaKind,
    );
    expect(api.callCommandLog, isEmpty);
    expect(adapter.operationLog, isEmpty);
  });

  test('concurrent start calls only issue one startVoiceCall', () async {
    final api = FakeHognetApi(hasIdentityVault: true);
    final adapter = FakeCallWebRtcAdapter();
    final controller = CallController(api: api, webRtc: adapter);
    api.startVoiceCallGate = Completer<void>();

    final first = controller.startCall(
      contactUserId: 'user:bob',
      nowMillis: 1000,
    );
    await pumpEventQueue();
    final second = controller.startCall(
      contactUserId: 'user:carol',
      nowMillis: 1001,
    );

    expect(api.startVoiceCallCount, 1);
    expect(controller.lastFailureReason, CallFailureReason.busy);

    api.startVoiceCallGate!.complete();
    await first;
    await second;

    expect(api.startVoiceCallCount, 1);
    expect(api.startedVoiceCallContactUserId, 'user:bob');
    expect(controller.viewModel.callId, 'call:1');
  });

  test('incoming invite while start is awaiting declines busy', () async {
    final api = FakeHognetApi(hasIdentityVault: true);
    final adapter = FakeCallWebRtcAdapter();
    final controller = CallController(api: api, webRtc: adapter);
    api.startVoiceCallGate = Completer<void>();

    final start = controller.startCall(
      contactUserId: 'user:bob',
      nowMillis: 1000,
    );
    await pumpEventQueue();

    controller.handleIncomingInvite(
      const IncomingCallInvite(
        callId: 'call:incoming-during-start',
        contactUserId: 'user:alice',
        mediaKind: CallMediaKind.audio,
        startedAtMillis: 1001,
      ),
      nowMillis: 1002,
    );

    expect(api.declinedCallId, 'call:incoming-during-start');
    expect(api.declinedCallReason, 'busy');

    api.startVoiceCallGate!.complete();
    await start;

    expect(controller.viewModel.callId, 'call:1');
    expect(controller.viewModel.contactUserId, 'user:bob');
  });

  test(
    'microphone denial terminates sdk call and permits later start',
    () async {
      final api = FakeHognetApi(hasIdentityVault: true);
      final adapter = FakeCallWebRtcAdapter()
        ..initializeActions.add(() async {
          throw const CallMicrophoneDeniedException();
        });
      final controller = CallController(api: api, webRtc: adapter);

      await controller.startCall(contactUserId: 'user:bob', nowMillis: 1000);

      expect(controller.viewModel.state, CallUiState.idle);
      expect(api.declinedCallId, 'call:1');
      expect(api.declinedCallReason, 'unsupported_media_kind');
      expect(adapter.closeCount, 1);

      final secondAdapter = FakeCallWebRtcAdapter();
      final secondController = CallController(api: api, webRtc: secondAdapter);
      await secondController.startCall(
        contactUserId: 'user:bob',
        nowMillis: 1100,
      );

      expect(api.startVoiceCallCount, 2);
      expect(secondController.viewModel.callId, 'call:2');
      expect(api.sentCallOffers.single.callId, 'call:2');
    },
  );

  test(
    'hang up during pending start cancels without empty call id or offer',
    () async {
      final api = FakeHognetApi(hasIdentityVault: true);
      final adapter = FakeCallWebRtcAdapter();
      final controller = CallController(api: api, webRtc: adapter);
      api.startVoiceCallGate = Completer<void>();

      final start = controller.startCall(
        contactUserId: 'user:bob',
        nowMillis: 1000,
      );
      await pumpEventQueue();

      await controller.hangUp(nowMillis: 1001);
      expect(api.hungUpCallId, isNull);
      expect(api.declinedCallId, isNull);

      api.startVoiceCallGate!.complete();
      await start;

      expect(api.hungUpCallId, isNull);
      expect(api.sentCallOffers, isEmpty);
      expect(controller.viewModel.state, CallUiState.idle);
    },
  );

  test(
    'route close during pending start terminates sdk session when it appears',
    () async {
      final api = FakeHognetApi(hasIdentityVault: true);
      final adapter = FakeCallWebRtcAdapter();
      final controller = CallController(api: api, webRtc: adapter);
      api.startVoiceCallGate = Completer<void>();

      final start = controller.startCall(
        contactUserId: 'user:bob',
        nowMillis: 1000,
      );
      await pumpEventQueue();

      await controller.endForRouteClose(nowMillis: 1001);
      expect(controller.viewModel.state, CallUiState.idle);

      api.startVoiceCallGate!.complete();
      await start;

      expect(api.declinedCallId, 'call:1');
      expect(api.declinedCallReason, 'failed');
      expect(api.hungUpCallId, isNull);
      expect(api.sentCallOffers, isEmpty);
      expect(adapter.closeCount, 1);
      expect(controller.viewModel.state, CallUiState.idle);
    },
  );

  test(
    'dispose during pending start terminates sdk session when it appears',
    () async {
      final api = FakeHognetApi(hasIdentityVault: true);
      final adapter = FakeCallWebRtcAdapter();
      final controller = CallController(api: api, webRtc: adapter);
      api.startVoiceCallGate = Completer<void>();

      final start = controller.startCall(
        contactUserId: 'user:bob',
        nowMillis: 1000,
      );
      await pumpEventQueue();

      controller.dispose();
      api.startVoiceCallGate!.complete();
      await start;

      expect(api.declinedCallId, 'call:1');
      expect(api.declinedCallReason, 'failed');
      expect(api.hungUpCallId, isNull);
      expect(api.sentCallOffers, isEmpty);
    },
  );

  test('route close hangs up active outgoing call', () async {
    final api = FakeHognetApi(hasIdentityVault: true);
    final adapter = FakeCallWebRtcAdapter();
    final controller = CallController(api: api, webRtc: adapter);

    await controller.startCall(contactUserId: 'user:bob', nowMillis: 1000);
    await controller.endForRouteClose(nowMillis: 1400);
    await controller.endForRouteClose(nowMillis: 1401);

    expect(api.callCommandLog.where((entry) => entry == 'hangUpCall:call:1'), [
      'hangUpCall:call:1',
    ]);
    expect(controller.viewModel.state, CallUiState.ended);
  });

  test('route close hang up failure still ends local call', () async {
    final api = FakeHognetApi(hasIdentityVault: true)
      ..hangUpCallError = StateError('hang up failed');
    final adapter = FakeCallWebRtcAdapter();
    final controller = CallController(api: api, webRtc: adapter);

    await controller.startCall(contactUserId: 'user:bob', nowMillis: 1000);
    await controller.endForRouteClose(nowMillis: 1400);
    await controller.endForRouteClose(nowMillis: 1401);

    expect(api.callCommandLog.where((entry) => entry == 'hangUpCall:call:1'), [
      'hangUpCall:call:1',
    ]);
    expect(adapter.closeCount, 1);
    expect(controller.viewModel.state, CallUiState.ended);
  });

  test('route close declines incoming call', () async {
    final api = FakeHognetApi(hasIdentityVault: true);
    final adapter = FakeCallWebRtcAdapter();
    final controller = CallController(api: api, webRtc: adapter);

    controller.handleIncomingInvite(
      const IncomingCallInvite(
        callId: 'call:incoming-route-close',
        contactUserId: 'user:alice',
        mediaKind: CallMediaKind.audio,
        startedAtMillis: 1200,
      ),
    );

    await controller.endForRouteClose(nowMillis: 1300);

    expect(api.declinedCallId, 'call:incoming-route-close');
    expect(api.declinedCallReason, 'declined');
    expect(controller.viewModel.state, CallUiState.idle);
  });

  test(
    'route close decline failure still clears local incoming call',
    () async {
      final api = FakeHognetApi(hasIdentityVault: true)
        ..declineCallError = StateError('decline failed');
      final adapter = FakeCallWebRtcAdapter();
      final controller = CallController(api: api, webRtc: adapter);

      controller.handleIncomingInvite(
        const IncomingCallInvite(
          callId: 'call:incoming-route-close',
          contactUserId: 'user:alice',
          mediaKind: CallMediaKind.audio,
          startedAtMillis: 1200,
        ),
      );

      await controller.endForRouteClose(nowMillis: 1300);
      await controller.endForRouteClose(nowMillis: 1301);

      expect(
        api.callCommandLog.where((entry) => entry.startsWith('declineCall')),
        ['declineCall:call:incoming-route-close:declined'],
      );
      expect(controller.viewModel.state, CallUiState.idle);
    },
  );

  test(
    'setup failure after session creation terminates sdk call without throwing',
    () async {
      final api = FakeHognetApi(hasIdentityVault: true);
      final adapter = FakeCallWebRtcAdapter()
        ..initializeActions.add(() async {
          throw StateError('setup failed');
        });
      final controller = CallController(api: api, webRtc: adapter);

      await controller.startCall(contactUserId: 'user:bob', nowMillis: 1000);

      expect(api.declinedCallId, 'call:1');
      expect(api.declinedCallReason, 'failed');
      expect(api.sentCallOffers, isEmpty);
      expect(adapter.closeCount, 1);
      expect(controller.lastFailureReason, CallFailureReason.failed);
      expect(controller.viewModel.state, CallUiState.failed);
      expect(controller.viewModel.endReason, 'failed');
    },
  );

  test(
    'outgoing credential failure terminates sdk call without creating offer',
    () async {
      final api = FakeHognetApi(hasIdentityVault: true)
        ..fetchCallRelayCredentialsError = StateError('credentials failed');
      final adapter = FakeCallWebRtcAdapter();
      final controller = CallController(api: api, webRtc: adapter);

      await controller.startCall(contactUserId: 'user:bob', nowMillis: 1000);

      expect(api.callCommandLog, [
        'startVoiceCall:call:1',
        'fetchCallRelayCredentials:call:1',
        'declineCall:call:1:failed',
      ]);
      expect(api.declinedCallId, 'call:1');
      expect(api.declinedCallReason, 'failed');
      expect(api.sentCallOffers, isEmpty);
      expect(adapter.operationLog, isNot(contains('initialize')));
      expect(adapter.operationLog, isNot(contains('createAudioOffer')));
      expect(adapter.closeCount, 1);
      expect(controller.lastFailureReason, CallFailureReason.failed);
      expect(controller.viewModel.state, CallUiState.failed);
      expect(controller.viewModel.endReason, 'failed');
    },
  );

  test(
    'incoming accept credential failure hangs up sdk call without throwing',
    () async {
      final api = FakeHognetApi(hasIdentityVault: true)
        ..fetchCallRelayCredentialsError = StateError('credentials failed');
      final adapter = FakeCallWebRtcAdapter();
      final controller = CallController(api: api, webRtc: adapter);

      controller.handleIncomingInvite(
        const IncomingCallInvite(
          callId: 'call:incoming-pre-accept-failure',
          contactUserId: 'user:alice',
          mediaKind: CallMediaKind.audio,
          startedAtMillis: 1200,
        ),
      );
      controller.bufferRemoteOffer(
        const BufferedCallOffer(
          callId: 'call:incoming-pre-accept-failure',
          sdp: 'offer',
          revision: 1,
        ),
      );

      await controller.acceptIncomingCall(nowMillis: 1300);

      expect(api.acceptedCallId, 'call:incoming-pre-accept-failure');
      expect(api.hungUpCallId, 'call:incoming-pre-accept-failure');
      expect(api.declinedCallId, isNull);
      expect(api.sentCallAnswers, isEmpty);
      expect(adapter.closeCount, 1);
      expect(controller.lastFailureReason, CallFailureReason.failed);
      expect(controller.viewModel.state, CallUiState.failed);
      expect(controller.viewModel.endReason, 'failed');
    },
  );

  test('incoming accept post-accept failure hangs up sdk call', () async {
    final api = FakeHognetApi(hasIdentityVault: true)
      ..sendCallAnswerError = StateError('answer send failed');
    final adapter = FakeCallWebRtcAdapter();
    final controller = CallController(api: api, webRtc: adapter);

    controller.handleIncomingInvite(
      const IncomingCallInvite(
        callId: 'call:incoming-post-accept-failure',
        contactUserId: 'user:alice',
        mediaKind: CallMediaKind.audio,
        startedAtMillis: 1200,
      ),
    );
    controller.bufferRemoteOffer(
      const BufferedCallOffer(
        callId: 'call:incoming-post-accept-failure',
        sdp: 'offer',
        revision: 1,
      ),
    );

    await controller.acceptIncomingCall(nowMillis: 1300);

    expect(api.acceptedCallId, 'call:incoming-post-accept-failure');
    expect(api.hungUpCallId, 'call:incoming-post-accept-failure');
    expect(api.declinedCallId, isNull);
    expect(api.sentCallAnswers, isEmpty);
    expect(adapter.closeCount, 1);
    expect(controller.lastFailureReason, CallFailureReason.failed);
    expect(controller.viewModel.state, CallUiState.failed);
    expect(controller.viewModel.endReason, 'failed');
  });

  test(
    'hang up during startup after call id is visible permits later start',
    () async {
      final api = FakeHognetApi(hasIdentityVault: true);
      final adapter = FakeCallWebRtcAdapter();
      final controller = CallController(api: api, webRtc: adapter);
      api.fetchCallRelayCredentialsGate = Completer<void>();

      final start = controller.startCall(
        contactUserId: 'user:bob',
        nowMillis: 1000,
      );
      await pumpEventQueue();

      expect(controller.viewModel.callId, 'call:1');
      await controller.hangUp(nowMillis: 1001);
      expect(api.hungUpCallId, 'call:1');

      api.fetchCallRelayCredentialsGate!.complete();
      await start;

      api.fetchCallRelayCredentialsGate = null;
      await controller.startCall(contactUserId: 'user:bob', nowMillis: 1100);

      expect(api.startVoiceCallCount, 2);
      expect(controller.viewModel.callId, 'call:2');
      expect(api.sentCallOffers.single.callId, 'call:2');
    },
  );

  test(
    'canceled pre-call-id start does not close newer call adapter',
    () async {
      final api = FakeHognetApi(hasIdentityVault: true);
      final adapter = FakeCallWebRtcAdapter();
      final controller = CallController(api: api, webRtc: adapter);
      final firstStartGate = Completer<void>();
      api.startVoiceCallGate = firstStartGate;

      final firstStart = controller.startCall(
        contactUserId: 'user:bob',
        nowMillis: 1000,
      );
      await pumpEventQueue();

      await controller.hangUp(nowMillis: 1001);
      expect(adapter.closeCount, 0);
      expect(controller.viewModel.state, CallUiState.idle);

      api.startVoiceCallGate = null;
      await controller.startCall(contactUserId: 'user:carol', nowMillis: 1002);
      expect(controller.viewModel.callId, 'call:2');
      expect(controller.viewModel.state, CallUiState.outgoing);
      expect(adapter.closeCount, 0);

      firstStartGate.complete();
      await firstStart;

      expect(api.declinedCallId, 'call:1');
      expect(api.declinedCallReason, 'failed');
      expect(adapter.closeCount, 0);
      expect(controller.viewModel.callId, 'call:2');
      expect(controller.viewModel.state, CallUiState.outgoing);
      expect(api.sentCallOffers.map((offer) => offer.callId), ['call:2']);
    },
  );

  test(
    'stale outgoing microphone denial after hang up does not clobber ended call',
    () async {
      final api = FakeHognetApi(hasIdentityVault: true);
      final initializeGate = Completer<void>();
      final adapter = FakeCallWebRtcAdapter()
        ..initializeActions.add(() async {
          await initializeGate.future;
          throw const CallMicrophoneDeniedException();
        });
      final controller = CallController(api: api, webRtc: adapter);

      final start = controller.startCall(
        contactUserId: 'user:bob',
        nowMillis: 1000,
      );
      await pumpEventQueue();

      expect(controller.viewModel.callId, 'call:1');
      expect(adapter.operationLog, [
        'ensureMicrophonePermission',
        'initialize',
      ]);

      await controller.hangUp(nowMillis: 1001);
      expect(api.hungUpCallId, 'call:1');
      expect(controller.viewModel.state, CallUiState.ended);

      initializeGate.complete();
      await start;

      expect(api.declinedCallId, isNull);
      expect(controller.lastFailureReason, isNull);
      expect(controller.viewModel.callId, 'call:1');
      expect(controller.viewModel.state, CallUiState.ended);
      expect(api.sentCallOffers, isEmpty);
    },
  );

  test(
    'stale outgoing microphone denial does not close newer call adapter',
    () async {
      final api = FakeHognetApi(hasIdentityVault: true);
      final firstInitializeGate = Completer<void>();
      final adapter = FakeCallWebRtcAdapter()
        ..initializeActions.add(() async {
          await firstInitializeGate.future;
          throw const CallMicrophoneDeniedException();
        })
        ..initializeActions.add(() async {});
      final controller = CallController(api: api, webRtc: adapter);

      final firstStart = controller.startCall(
        contactUserId: 'user:bob',
        nowMillis: 1000,
      );
      await pumpEventQueue();

      expect(controller.viewModel.callId, 'call:1');
      await controller.hangUp(nowMillis: 1001);
      expect(adapter.closeCount, 1);

      await controller.startCall(contactUserId: 'user:carol', nowMillis: 1002);
      expect(controller.viewModel.callId, 'call:2');
      expect(controller.viewModel.state, CallUiState.outgoing);
      expect(adapter.closeCount, 1);

      firstInitializeGate.complete();
      await firstStart;

      expect(adapter.closeCount, 1);
      expect(api.declinedCallId, isNull);
      expect(controller.lastFailureReason, isNull);
      expect(controller.viewModel.callId, 'call:2');
      expect(controller.viewModel.state, CallUiState.outgoing);
      expect(api.sentCallOffers.map((offer) => offer.callId), ['call:2']);
    },
  );

  test(
    'outgoing call applies remote answer and candidate through adapter',
    () async {
      final api = FakeHognetApi(hasIdentityVault: true);
      final adapter = FakeCallWebRtcAdapter();
      final controller = CallController(api: api, webRtc: adapter);

      await controller.startCall(contactUserId: 'user:bob', nowMillis: 1000);
      await controller.applyRemoteAnswer(
        callId: 'call:1',
        sdp: 'remote-answer',
      );
      await controller.addRemoteCandidate(
        const CallIceCandidate(
          callId: 'call:1',
          candidate: 'candidate:remote',
          sdpMid: 'audio',
          sdpMLineIndex: 0,
          revision: 1,
        ),
      );

      expect(adapter.lastRemoteAnswer, 'remote-answer');
      expect(adapter.remoteCandidates.single.candidate, 'candidate:remote');
      expect(adapter.remoteCandidates.single.sdpMid, 'audio');
      expect(adapter.remoteCandidates.single.sdpMLineIndex, 0);
    },
  );

  test('stale local ICE candidate for another call is dropped', () async {
    final api = FakeHognetApi(hasIdentityVault: true);
    final adapter = FakeCallWebRtcAdapter();
    final controller = CallController(api: api, webRtc: adapter);

    await controller.startCall(contactUserId: 'user:bob', nowMillis: 1000);
    adapter.emitLocalCandidate(
      const CallIceCandidate(
        callId: 'call:stale',
        candidate: 'candidate:stale',
        sdpMid: 'audio',
        sdpMLineIndex: 0,
      ),
    );
    await pumpEventQueue();

    expect(api.sentCallIceCandidates, isEmpty);
  });

  test(
    'local ICE candidates preserve metadata and current sdp revision',
    () async {
      final api = FakeHognetApi(hasIdentityVault: true);
      final adapter = FakeCallWebRtcAdapter();
      final controller = CallController(api: api, webRtc: adapter);

      await controller.startCall(contactUserId: 'user:bob', nowMillis: 1000);
      adapter.emitLocalCandidate(
        const CallIceCandidate(
          callId: 'call:1',
          candidate: 'candidate:1',
          sdpMid: 'audio',
          sdpMLineIndex: 0,
        ),
      );
      adapter.emitLocalCandidate(
        const CallIceCandidate(
          callId: 'call:1',
          candidate: 'candidate:2',
          sdpMid: 'audio',
          sdpMLineIndex: 0,
        ),
      );
      await pumpEventQueue();

      expect(api.sentCallOffers.single.revision, 1);
      expect(api.sentCallIceCandidates.map((candidate) => candidate.revision), [
        1,
        1,
      ]);
      expect(api.sentCallIceCandidates.first.sdpMid, 'audio');
      expect(api.sentCallIceCandidates.first.sdpMLineIndex, 0);
    },
  );

  test(
    'local ICE candidates emitted while creating offer use offer revision',
    () async {
      final api = FakeHognetApi(hasIdentityVault: true);
      final adapter = _ImmediateCandidateCallWebRtcAdapter();
      final controller = CallController(api: api, webRtc: adapter);

      await controller.startCall(contactUserId: 'user:bob', nowMillis: 1000);

      expect(api.sentCallOffers.single.revision, 1);
      expect(api.sentCallIceCandidates.single.revision, 1);
      expect(api.sentCallIceCandidates.single.candidate, 'candidate:offer');
    },
  );

  test(
    'local ICE candidates emitted while creating answer use answer revision',
    () async {
      final api = FakeHognetApi(hasIdentityVault: true);
      final adapter = _ImmediateCandidateCallWebRtcAdapter();
      final controller = CallController(api: api, webRtc: adapter);

      controller.handleIncomingInvite(
        const IncomingCallInvite(
          callId: 'call:incoming',
          contactUserId: 'user:alice',
          mediaKind: CallMediaKind.audio,
          startedAtMillis: 1200,
        ),
      );
      controller.bufferRemoteOffer(
        const BufferedCallOffer(
          callId: 'call:incoming',
          sdp: 'offer',
          revision: 1,
        ),
      );

      await controller.acceptIncomingCall(nowMillis: 1300);

      expect(api.sentCallAnswers.single.revision, 1);
      expect(api.sentCallIceCandidates.single.revision, 1);
      expect(api.sentCallIceCandidates.single.candidate, 'candidate:answer');
    },
  );

  test('stale buffered offer does not replace newer offer', () async {
    final api = FakeHognetApi(hasIdentityVault: true);
    final adapter = FakeCallWebRtcAdapter();
    final controller = CallController(api: api, webRtc: adapter);

    controller.handleIncomingInvite(
      const IncomingCallInvite(
        callId: 'call:incoming',
        contactUserId: 'user:alice',
        mediaKind: CallMediaKind.audio,
        startedAtMillis: 1200,
      ),
    );
    controller.bufferRemoteOffer(
      const BufferedCallOffer(
        callId: 'call:incoming',
        sdp: 'newer-offer',
        revision: 3,
      ),
    );
    controller.bufferRemoteOffer(
      const BufferedCallOffer(
        callId: 'call:incoming',
        sdp: 'stale-offer',
        revision: 2,
      ),
    );

    await controller.acceptIncomingCall(nowMillis: 1300);

    expect(adapter.lastRemoteOffer, 'newer-offer');
  });

  test('decline while accept awaits credentials cancels answer send', () async {
    final api = FakeHognetApi(hasIdentityVault: true);
    final adapter = FakeCallWebRtcAdapter();
    final controller = CallController(api: api, webRtc: adapter);
    api.fetchCallRelayCredentialsGate = Completer<void>();

    controller.handleIncomingInvite(
      const IncomingCallInvite(
        callId: 'call:incoming',
        contactUserId: 'user:alice',
        mediaKind: CallMediaKind.audio,
        startedAtMillis: 1200,
      ),
    );
    controller.bufferRemoteOffer(
      const BufferedCallOffer(
        callId: 'call:incoming',
        sdp: 'offer',
        revision: 1,
      ),
    );

    final accept = controller.acceptIncomingCall(nowMillis: 1300);
    await pumpEventQueue();
    await controller.declineIncomingCall(nowMillis: 1301);
    api.fetchCallRelayCredentialsGate!.complete();
    await accept;

    expect(api.acceptedCallId, 'call:incoming');
    expect(api.sentCallAnswers, isEmpty);
    expect(controller.viewModel.state, CallUiState.idle);
  });

  test(
    'stale incoming microphone denial after decline does not send extra decline',
    () async {
      final api = FakeHognetApi(hasIdentityVault: true);
      final initializeGate = Completer<void>();
      final adapter = FakeCallWebRtcAdapter()
        ..initializeActions.add(() async {
          await initializeGate.future;
          throw const CallMicrophoneDeniedException();
        });
      final controller = CallController(api: api, webRtc: adapter);

      controller.handleIncomingInvite(
        const IncomingCallInvite(
          callId: 'call:incoming-stale-denial',
          contactUserId: 'user:alice',
          mediaKind: CallMediaKind.audio,
          startedAtMillis: 1200,
        ),
      );
      controller.bufferRemoteOffer(
        const BufferedCallOffer(
          callId: 'call:incoming-stale-denial',
          sdp: 'offer',
          revision: 1,
        ),
      );

      final accept = controller.acceptIncomingCall(nowMillis: 1300);
      await pumpEventQueue();
      expect(adapter.operationLog, [
        'ensureMicrophonePermission',
        'initialize',
      ]);

      await controller.declineIncomingCall(nowMillis: 1301);
      expect(api.declinedCallId, 'call:incoming-stale-denial');
      expect(api.declinedCallReason, 'declined');

      initializeGate.complete();
      await accept;

      expect(
        api.callCommandLog.where(
          (entry) => entry.startsWith('declineCall:call:incoming-stale-denial'),
        ),
        ['declineCall:call:incoming-stale-denial:declined'],
      );
      expect(api.declinedCallReason, 'declined');
      expect(controller.lastFailureReason, isNull);
      expect(controller.viewModel.state, CallUiState.idle);
      expect(api.acceptedCallId, 'call:incoming-stale-denial');
      expect(api.sentCallAnswers, isEmpty);
    },
  );

  test(
    'stale incoming microphone denial does not close newer call adapter',
    () async {
      final api = FakeHognetApi(hasIdentityVault: true);
      final firstInitializeGate = Completer<void>();
      final adapter = FakeCallWebRtcAdapter()
        ..initializeActions.add(() async {
          await firstInitializeGate.future;
          throw const CallMicrophoneDeniedException();
        })
        ..initializeActions.add(() async {});
      final controller = CallController(api: api, webRtc: adapter);

      controller.handleIncomingInvite(
        const IncomingCallInvite(
          callId: 'call:incoming-stale-close',
          contactUserId: 'user:alice',
          mediaKind: CallMediaKind.audio,
          startedAtMillis: 1200,
        ),
      );
      controller.bufferRemoteOffer(
        const BufferedCallOffer(
          callId: 'call:incoming-stale-close',
          sdp: 'offer',
          revision: 1,
        ),
      );

      final accept = controller.acceptIncomingCall(nowMillis: 1300);
      await pumpEventQueue();
      expect(adapter.operationLog, [
        'ensureMicrophonePermission',
        'initialize',
      ]);

      await controller.declineIncomingCall(nowMillis: 1301);
      expect(api.declinedCallId, 'call:incoming-stale-close');
      expect(api.declinedCallReason, 'declined');

      await controller.startCall(contactUserId: 'user:bob', nowMillis: 1400);
      expect(controller.viewModel.callId, 'call:1');
      expect(controller.viewModel.state, CallUiState.outgoing);
      expect(adapter.closeCount, 0);

      firstInitializeGate.complete();
      await accept;

      expect(adapter.closeCount, 0);
      expect(
        api.callCommandLog.where(
          (entry) => entry.startsWith('declineCall:call:incoming-stale-close'),
        ),
        ['declineCall:call:incoming-stale-close:declined'],
      );
      expect(api.declinedCallReason, 'declined');
      expect(controller.lastFailureReason, isNull);
      expect(controller.viewModel.callId, 'call:1');
      expect(controller.viewModel.state, CallUiState.outgoing);
      expect(api.sentCallAnswers, isEmpty);
    },
  );

  test(
    'incoming microphone denial declines sdk call and returns idle',
    () async {
      final api = FakeHognetApi(hasIdentityVault: true);
      final adapter = FakeCallWebRtcAdapter(denyMicrophone: true);
      final controller = CallController(api: api, webRtc: adapter);

      controller.handleIncomingInvite(
        const IncomingCallInvite(
          callId: 'call:incoming-denied',
          contactUserId: 'user:alice',
          mediaKind: CallMediaKind.audio,
          startedAtMillis: 1200,
        ),
      );
      controller.bufferRemoteOffer(
        const BufferedCallOffer(
          callId: 'call:incoming-denied',
          sdp: 'offer',
          revision: 1,
        ),
      );

      await controller.acceptIncomingCall(nowMillis: 1300);

      expect(api.declinedCallId, 'call:incoming-denied');
      expect(api.declinedCallReason, 'unsupported_media_kind');
      expect(api.acceptedCallId, isNull);
      expect(api.sentCallAnswers, isEmpty);
      expect(adapter.closeCount, 1);
      expect(controller.lastFailureReason, CallFailureReason.microphoneDenied);
      expect(controller.viewModel.state, CallUiState.idle);
    },
  );
}

class _CloseFailingCallWebRtcAdapter extends FakeCallWebRtcAdapter {
  @override
  Future<void> close() async {
    operationLog.add('close');
    closeCount += 1;
    throw StateError('close failed');
  }
}

class _ImmediateCandidateCallWebRtcAdapter implements CallWebRtcAdapter {
  final _localCandidates = StreamController<CallIceCandidate>.broadcast(
    sync: true,
  );
  final _connectionStates = StreamController<CallConnectionState>.broadcast();
  final _qualitySamples = StreamController<CallQualitySample>.broadcast();

  @override
  Stream<CallIceCandidate> get localCandidates => _localCandidates.stream;

  @override
  Stream<CallConnectionState> get connectionStates => _connectionStates.stream;

  @override
  Stream<CallQualitySample> get qualitySamples => _qualitySamples.stream;

  @override
  Future<void> ensureMicrophonePermission() async {}

  @override
  Future<void> initialize({required List<IceServerSummary> iceServers}) async {}

  @override
  Future<String> createAudioOffer() async {
    _localCandidates.add(
      const CallIceCandidate(candidate: 'candidate:offer', sdpMid: 'audio'),
    );
    return 'offer-sdp';
  }

  @override
  Future<String> createAudioAnswer(String remoteOffer) async {
    _localCandidates.add(
      const CallIceCandidate(candidate: 'candidate:answer', sdpMid: 'audio'),
    );
    return 'answer-sdp';
  }

  @override
  Future<void> applyRemoteAnswer(String sdp) async {}

  @override
  Future<void> addRemoteCandidate(CallIceCandidate candidate) async {}

  @override
  Future<CallAudioDeviceState> listAudioDevices() async {
    return const CallAudioDeviceState.empty();
  }

  @override
  Future<void> selectAudioInput(String deviceId) async {}

  @override
  Future<void> selectAudioOutput(String deviceId) async {}

  @override
  Future<void> setMuted(bool muted) async {}

  @override
  Future<void> setSpeakerEnabled(bool enabled) async {}

  @override
  Future<void> close() async {}
}
