enum CallUiState {
  idle,
  outgoing,
  incoming,
  connecting,
  connected,
  reconnecting,
  ended,
  failed,
}

enum CallMediaKind { audio, audioVideo }

enum CallConnectionState {
  newState,
  checking,
  connected,
  disconnected,
  failed,
  closed,
}

enum CallFailureReason { microphoneDenied, unsupportedMediaKind, busy, failed }

enum CallQualityClass { good, fair, poor }

class CallAudioDeviceSummary {
  const CallAudioDeviceSummary({
    required this.id,
    required this.label,
    this.selected = false,
  });

  final String id;
  final String label;
  final bool selected;
}

class CallAudioDeviceState {
  const CallAudioDeviceState({
    this.inputs = const [],
    this.outputs = const [],
    this.outputSelectionSupported = false,
  });

  const CallAudioDeviceState.empty()
    : inputs = const [],
      outputs = const [],
      outputSelectionSupported = false;

  final List<CallAudioDeviceSummary> inputs;
  final List<CallAudioDeviceSummary> outputs;
  final bool outputSelectionSupported;
}

class CallViewModel {
  const CallViewModel({
    required this.callId,
    required this.contactUserId,
    required this.state,
    required this.mediaKind,
    this.startedAtMillis,
    this.answeredAtMillis,
    this.endedAtMillis,
    this.endReason,
    this.elapsedMillis = 0,
    this.isMuted = false,
    this.isSpeakerEnabled = false,
    this.qualityClass,
    this.audioDevices = const CallAudioDeviceState.empty(),
  });

  const CallViewModel.idle()
    : callId = '',
      contactUserId = '',
      state = CallUiState.idle,
      mediaKind = CallMediaKind.audio,
      startedAtMillis = null,
      answeredAtMillis = null,
      endedAtMillis = null,
      endReason = null,
      elapsedMillis = 0,
      isMuted = false,
      isSpeakerEnabled = false,
      qualityClass = null,
      audioDevices = const CallAudioDeviceState.empty();

  final String callId;
  final String contactUserId;
  final CallUiState state;
  final CallMediaKind mediaKind;
  final int? startedAtMillis;
  final int? answeredAtMillis;
  final int? endedAtMillis;
  final String? endReason;
  final int elapsedMillis;
  final bool isMuted;
  final bool isSpeakerEnabled;
  final CallQualityClass? qualityClass;
  final CallAudioDeviceState audioDevices;

  CallViewModel copyWith({
    String? callId,
    String? contactUserId,
    CallUiState? state,
    CallMediaKind? mediaKind,
    int? startedAtMillis,
    int? answeredAtMillis,
    int? endedAtMillis,
    String? endReason,
    int? elapsedMillis,
    bool? isMuted,
    bool? isSpeakerEnabled,
    CallQualityClass? qualityClass,
    CallAudioDeviceState? audioDevices,
  }) {
    return CallViewModel(
      callId: callId ?? this.callId,
      contactUserId: contactUserId ?? this.contactUserId,
      state: state ?? this.state,
      mediaKind: mediaKind ?? this.mediaKind,
      startedAtMillis: startedAtMillis ?? this.startedAtMillis,
      answeredAtMillis: answeredAtMillis ?? this.answeredAtMillis,
      endedAtMillis: endedAtMillis ?? this.endedAtMillis,
      endReason: endReason ?? this.endReason,
      elapsedMillis: elapsedMillis ?? this.elapsedMillis,
      isMuted: isMuted ?? this.isMuted,
      isSpeakerEnabled: isSpeakerEnabled ?? this.isSpeakerEnabled,
      qualityClass: qualityClass ?? this.qualityClass,
      audioDevices: audioDevices ?? this.audioDevices,
    );
  }

  @override
  String toString() {
    return 'CallViewModel('
        'callId: $callId, '
        'contactUserId: $contactUserId, '
        'state: $state, '
        'mediaKind: $mediaKind, '
        'startedAtMillis: $startedAtMillis, '
        'answeredAtMillis: $answeredAtMillis, '
        'endedAtMillis: $endedAtMillis, '
        'endReason: $endReason, '
        'elapsedMillis: $elapsedMillis, '
        'isMuted: $isMuted, '
        'isSpeakerEnabled: $isSpeakerEnabled, '
        'qualityClass: $qualityClass, '
        'audioInputCount: ${audioDevices.inputs.length}, '
        'audioOutputCount: ${audioDevices.outputs.length}'
        ')';
  }
}

class IncomingCallInvite {
  const IncomingCallInvite({
    required this.callId,
    required this.contactUserId,
    required this.mediaKind,
    required this.startedAtMillis,
  });

  final String callId;
  final String contactUserId;
  final CallMediaKind mediaKind;
  final int startedAtMillis;
}

class BufferedCallOffer {
  const BufferedCallOffer({
    required this.callId,
    required this.sdp,
    required this.revision,
  });

  final String callId;
  final String sdp;
  final int revision;
}

class CallIceCandidate {
  const CallIceCandidate({
    this.callId,
    required this.candidate,
    this.sdpMid,
    this.sdpMLineIndex,
    this.revision,
  });

  final String? callId;
  final String candidate;
  final String? sdpMid;
  final int? sdpMLineIndex;
  final int? revision;
}

class CallQualitySample {
  const CallQualitySample({this.rttMs, this.jitterMs, this.packetLossPpm});

  final int? rttMs;
  final int? jitterMs;
  final int? packetLossPpm;

  @override
  bool operator ==(Object other) {
    return other is CallQualitySample &&
        other.rttMs == rttMs &&
        other.jitterMs == jitterMs &&
        other.packetLossPpm == packetLossPpm;
  }

  @override
  int get hashCode => Object.hash(rttMs, jitterMs, packetLossPpm);
}
