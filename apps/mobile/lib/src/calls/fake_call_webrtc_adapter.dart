import 'dart:async';

import '../hognet_api.dart';
import 'call_models.dart';
import 'call_webrtc_adapter.dart';

typedef FakeInitializeAction = Future<void> Function();

class FakeCallWebRtcAdapter implements CallWebRtcAdapter {
  FakeCallWebRtcAdapter({
    this.denyMicrophone = false,
    this.audioOfferSdp = 'fake-audio-offer-sdp',
    this.audioAnswerSdp = 'fake-audio-answer-sdp',
  });

  final bool denyMicrophone;
  final String audioOfferSdp;
  final String audioAnswerSdp;
  final List<String> operationLog = [];
  final List<IceServerSummary> initializedIceServers = [];
  final List<CallIceCandidate> remoteCandidates = [];
  final List<String> selectedAudioInputs = [];
  final List<String> selectedAudioOutputs = [];
  final _localCandidates = StreamController<CallIceCandidate>.broadcast();
  final _connectionStates = StreamController<CallConnectionState>.broadcast();
  final _qualitySamples = StreamController<CallQualitySample>.broadcast();

  final List<FakeInitializeAction> initializeActions = [];
  Completer<void>? initializeGate;
  String? lastRemoteOffer;
  String? lastRemoteAnswer;
  int closeCount = 0;
  bool muted = false;
  bool speakerEnabled = false;
  CallAudioDeviceState audioDevices = const CallAudioDeviceState.empty();

  @override
  Future<void> ensureMicrophonePermission() async {
    operationLog.add('ensureMicrophonePermission');
    if (denyMicrophone) {
      throw const CallMicrophoneDeniedException();
    }
  }

  @override
  Future<void> initialize({required List<IceServerSummary> iceServers}) async {
    operationLog.add('initialize');
    initializedIceServers.addAll(iceServers);
    if (initializeActions.isNotEmpty) {
      await initializeActions.removeAt(0)();
      return;
    }

    await initializeGate?.future;
    if (denyMicrophone) {
      throw const CallMicrophoneDeniedException();
    }
  }

  @override
  Future<String> createAudioOffer() async {
    operationLog.add('createAudioOffer');
    return audioOfferSdp;
  }

  @override
  Future<String> createAudioAnswer(String remoteOffer) async {
    operationLog.add('createAudioAnswer');
    lastRemoteOffer = remoteOffer;
    return audioAnswerSdp;
  }

  @override
  Future<void> applyRemoteAnswer(String sdp) async {
    operationLog.add('applyRemoteAnswer');
    lastRemoteAnswer = sdp;
  }

  @override
  Future<void> addRemoteCandidate(CallIceCandidate candidate) async {
    operationLog.add('addRemoteCandidate');
    remoteCandidates.add(candidate);
  }

  @override
  Future<CallAudioDeviceState> listAudioDevices() async {
    operationLog.add('listAudioDevices');
    return audioDevices;
  }

  @override
  Future<void> selectAudioInput(String deviceId) async {
    operationLog.add('selectAudioInput');
    selectedAudioInputs.add(deviceId);
  }

  @override
  Future<void> selectAudioOutput(String deviceId) async {
    operationLog.add('selectAudioOutput');
    selectedAudioOutputs.add(deviceId);
  }

  @override
  Stream<CallIceCandidate> get localCandidates => _localCandidates.stream;

  @override
  Stream<CallConnectionState> get connectionStates => _connectionStates.stream;

  @override
  Stream<CallQualitySample> get qualitySamples => _qualitySamples.stream;

  void emitLocalCandidate(CallIceCandidate candidate) {
    _localCandidates.add(candidate);
  }

  void emitConnectionState(CallConnectionState state) {
    _connectionStates.add(state);
  }

  void emitQualitySample(CallQualitySample sample) {
    _qualitySamples.add(sample);
  }

  @override
  Future<void> setMuted(bool muted) async {
    operationLog.add('setMuted');
    this.muted = muted;
  }

  @override
  Future<void> setSpeakerEnabled(bool enabled) async {
    operationLog.add('setSpeakerEnabled');
    speakerEnabled = enabled;
  }

  @override
  Future<void> close() async {
    operationLog.add('close');
    closeCount += 1;
  }
}
