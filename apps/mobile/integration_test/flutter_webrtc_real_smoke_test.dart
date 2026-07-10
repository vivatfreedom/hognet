import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/calls/call_audio_permissions.dart';
import 'package:hognet_mobile/src/calls/call_models.dart';
import 'package:hognet_mobile/src/calls/flutter_webrtc_call_adapter.dart';
import 'package:hognet_mobile/src/hognet_api.dart';
import 'package:integration_test/integration_test.dart';

const _runWebRtcSmoke = bool.fromEnvironment('HOGNET_WEBRTC_SMOKE');

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  testWidgets(
    'real flutter_webrtc audio peer connection can create an offer',
    (_) async {
      final adapter = FlutterWebRtcCallAdapter(
        permissions: const _AllowMicrophonePermission(),
      );

      try {
        await adapter.initialize(
          iceServers: const [
            IceServerSummary(
              urls: ['stun:stun.l.google.com:19302'],
              username: '',
              credential: '',
            ),
          ],
        );
        final offer = await adapter.createAudioOffer();

        expect(offer, contains('v=0'));
        expect(offer, contains('m=audio'));
      } finally {
        await adapter.close();
      }
    },
    tags: ['webrtc-smoke'],
    skip: !_runWebRtcSmoke,
  );

  testWidgets(
    'real flutter_webrtc audio peer connections can connect',
    (_) async {
      final caller = FlutterWebRtcCallAdapter(
        permissions: const _AllowMicrophonePermission(),
      );
      final receiver = FlutterWebRtcCallAdapter(
        permissions: const _AllowMicrophonePermission(),
      );
      final callerConnected = Completer<void>();
      final receiverConnected = Completer<void>();
      final pendingCallerCandidates = <CallIceCandidate>[];
      final pendingReceiverCandidates = <CallIceCandidate>[];
      var callerRemoteDescriptionReady = false;
      var receiverRemoteDescriptionReady = false;

      caller.connectionStates.listen((state) {
        if (state == CallConnectionState.connected &&
            !callerConnected.isCompleted) {
          callerConnected.complete();
        }
      });
      receiver.connectionStates.listen((state) {
        if (state == CallConnectionState.connected &&
            !receiverConnected.isCompleted) {
          receiverConnected.complete();
        }
      });
      caller.localCandidates.listen((candidate) {
        if (!receiverRemoteDescriptionReady) {
          pendingCallerCandidates.add(candidate);
          return;
        }
        receiver.addRemoteCandidate(candidate);
      });
      receiver.localCandidates.listen((candidate) {
        if (!callerRemoteDescriptionReady) {
          pendingReceiverCandidates.add(candidate);
          return;
        }
        caller.addRemoteCandidate(candidate);
      });

      await caller.initialize(
        iceServers: const [
          IceServerSummary(
            urls: ['stun:stun.l.google.com:19302'],
            username: '',
            credential: '',
          ),
        ],
      );
      await receiver.initialize(
        iceServers: const [
          IceServerSummary(
            urls: ['stun:stun.l.google.com:19302'],
            username: '',
            credential: '',
          ),
        ],
      );

      final offer = await caller.createAudioOffer();
      final answer = await receiver.createAudioAnswer(offer);
      receiverRemoteDescriptionReady = true;
      for (final candidate in pendingCallerCandidates) {
        await receiver.addRemoteCandidate(candidate);
      }
      pendingCallerCandidates.clear();

      await caller.applyRemoteAnswer(answer);
      callerRemoteDescriptionReady = true;
      for (final candidate in pendingReceiverCandidates) {
        await caller.addRemoteCandidate(candidate);
      }
      pendingReceiverCandidates.clear();

      await Future.wait([
        callerConnected.future.timeout(const Duration(seconds: 15)),
        receiverConnected.future.timeout(const Duration(seconds: 15)),
      ]);
    },
    tags: ['webrtc-smoke'],
    skip: !_runWebRtcSmoke,
  );
}

class _AllowMicrophonePermission implements CallAudioPermissions {
  const _AllowMicrophonePermission();

  @override
  Future<bool> ensureMicrophonePermission() async => true;
}
