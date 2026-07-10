import '../hognet_api.dart';
import 'call_models.dart';

abstract class CallWebRtcAdapter {
  Future<void> ensureMicrophonePermission();
  Future<void> initialize({required List<IceServerSummary> iceServers});
  Future<String> createAudioOffer();
  Future<String> createAudioAnswer(String remoteOffer);
  Future<void> applyRemoteAnswer(String sdp);
  Future<void> addRemoteCandidate(CallIceCandidate candidate);
  Stream<CallIceCandidate> get localCandidates;
  Stream<CallConnectionState> get connectionStates;
  Stream<CallQualitySample> get qualitySamples;
  Future<CallAudioDeviceState> listAudioDevices();
  Future<void> selectAudioInput(String deviceId);
  Future<void> selectAudioOutput(String deviceId);
  Future<void> setMuted(bool muted);
  Future<void> setSpeakerEnabled(bool enabled);
  Future<void> close();
}

typedef CallWebRtcAdapterFactory = CallWebRtcAdapter Function();

class CallMicrophoneDeniedException implements Exception {
  const CallMicrophoneDeniedException();
}
