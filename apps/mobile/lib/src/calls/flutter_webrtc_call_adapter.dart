// ignore_for_file: prefer_initializing_formals

import 'dart:async';

import 'package:flutter/foundation.dart';

import '../hognet_api.dart';
import 'call_diagnostics_log.dart';
import 'call_audio_permissions.dart';
import 'call_models.dart';
import 'call_webrtc_adapter.dart';
import 'flutter_webrtc_call_stats.dart';
import 'flutter_webrtc_platform.dart';

export 'flutter_webrtc_call_stats.dart'
    show
        SelectedCandidatePairSummary,
        SelectedCandidateType,
        callQualitySampleFromStats,
        selectedCandidatePairSummaryFromStats;
export 'flutter_webrtc_platform.dart'
    show
        FlutterWebRtcPlatform,
        WebRtcIceCandidate,
        WebRtcMediaDevice,
        WebRtcMediaStream,
        WebRtcMediaTrack,
        WebRtcPeerConnection,
        WebRtcPeerConnectionState,
        WebRtcRtpSender,
        WebRtcSessionDescription,
        WebRtcStatsReport;

class FlutterWebRtcCallAdapter implements CallWebRtcAdapter {
  FlutterWebRtcCallAdapter({
    CallMediaKind mediaKind = CallMediaKind.audio,
    FlutterWebRtcPlatform? platform,
    CallAudioPermissions? permissions,
    bool ownsPermissions = false,
    void Function(SelectedCandidatePairSummary pair)? onSelectedCandidatePair,
    Duration statsPollingInterval = const Duration(seconds: 5),
    CallDiagnosticsLog? diagnosticsLog,
  }) : _mediaKind = mediaKind,
       _platform = platform ?? const PluginFlutterWebRtcPlatform(),
       _permissions = permissions ?? RecordCallAudioPermissions(),
       _ownsPermissions = permissions == null || ownsPermissions,
       _onSelectedCandidatePair = onSelectedCandidatePair,
       _statsPollingInterval = statsPollingInterval,
       _diagnosticsLog = diagnosticsLog;

  final CallMediaKind _mediaKind;
  final FlutterWebRtcPlatform _platform;
  final CallAudioPermissions _permissions;
  final bool _ownsPermissions;
  final void Function(SelectedCandidatePairSummary pair)?
  _onSelectedCandidatePair;
  final Duration _statsPollingInterval;
  final CallDiagnosticsLog? _diagnosticsLog;

  final _localCandidates = StreamController<CallIceCandidate>.broadcast();
  final _connectionStates = StreamController<CallConnectionState>.broadcast();
  final _qualitySamples = StreamController<CallQualitySample>.broadcast();

  WebRtcPeerConnection? _peerConnection;
  WebRtcMediaStream? _localStream;
  Map<String, dynamic>? _rtcConfiguration;
  Timer? _statsTimer;
  bool _closed = false;
  bool _muted = false;
  String? _selectedInputDeviceId;
  String? _selectedOutputDeviceId;
  SelectedCandidatePairSummary? _lastSelectedCandidatePair;
  CallQualitySample? _lastQualitySample;

  @override
  Stream<CallIceCandidate> get localCandidates => _localCandidates.stream;

  @override
  Stream<CallConnectionState> get connectionStates => _connectionStates.stream;

  @override
  Stream<CallQualitySample> get qualitySamples => _qualitySamples.stream;

  @override
  Future<void> ensureMicrophonePermission() async {
    final hasMicrophonePermission = await _permissions
        .ensureMicrophonePermission();
    _throwIfClosed();
    if (!hasMicrophonePermission) {
      throw const CallMicrophoneDeniedException();
    }
  }

  @override
  Future<void> initialize({required List<IceServerSummary> iceServers}) async {
    _ensureAudioOnly();
    _throwIfClosed();
    _log('initialize', {'iceServerCount': iceServers.length});
    await ensureMicrophonePermission();

    final configuration = buildRtcConfiguration(iceServers);
    _rtcConfiguration = configuration;

    final peerConnection = await _platform.createPeerConnection(configuration);
    if (_closed) {
      await _disposePeerConnection(peerConnection);
      throw _closedError();
    }

    _peerConnection = peerConnection;
    _attachPeerConnectionCallbacks(peerConnection);

    WebRtcMediaStream? pendingLocalStream;
    try {
      final localStream = await _platform.getUserMedia(
        buildMediaConstraints(mediaKind: _mediaKind),
      );
      if (_closed) {
        await _disposeMediaStream(localStream);
        throw _closedError();
      }

      pendingLocalStream = localStream;
      _localStream = localStream;
      pendingLocalStream = null;

      for (final track in localStream.getAudioTracks()) {
        await peerConnection.addTrack(track, localStream);
        _throwIfClosed();
      }
      _log('initialized', {
        'iceServerCount': iceServers.length,
        'audioTrackCount': localStream.getAudioTracks().length,
      });
    } catch (_) {
      _log('initialize_failed');
      if (!_closed) {
        await close();
      } else if (!identical(pendingLocalStream, _localStream)) {
        await _disposeMediaStream(pendingLocalStream);
      }
      rethrow;
    }
  }

  @override
  Future<String> createAudioOffer() async {
    _log('create_offer');
    final peerConnection = _requirePeerConnection();
    final offer = await peerConnection.createOffer(_audioOnlySdpConstraints);
    await peerConnection.setLocalDescription(offer);
    await _emitStatsSnapshot();
    final sdp = _requireSdp(offer, 'offer');
    _log('created_offer', {'descriptionLength': sdp.length});
    return sdp;
  }

  @override
  Future<String> createAudioAnswer(String remoteOffer) async {
    _log('create_answer', {'remoteDescriptionLength': remoteOffer.length});
    final peerConnection = _requirePeerConnection();
    await peerConnection.setRemoteDescription(
      WebRtcSessionDescription(sdp: remoteOffer, type: 'offer'),
    );
    final answer = await peerConnection.createAnswer(_audioOnlySdpConstraints);
    await peerConnection.setLocalDescription(answer);
    await _emitStatsSnapshot();
    final sdp = _requireSdp(answer, 'answer');
    _log('created_answer', {'descriptionLength': sdp.length});
    return sdp;
  }

  @override
  Future<void> applyRemoteAnswer(String sdp) async {
    _log('apply_remote_answer', {'descriptionLength': sdp.length});
    final peerConnection = _requirePeerConnection();
    await peerConnection.setRemoteDescription(
      WebRtcSessionDescription(sdp: sdp, type: 'answer'),
    );
    await _emitStatsSnapshot();
    _log('applied_remote_answer', {'descriptionLength': sdp.length});
  }

  @override
  Future<void> addRemoteCandidate(CallIceCandidate candidate) async {
    _log('add_remote_ice', {
      'callId': candidate.callId,
      'revision': candidate.revision,
      'iceLength': candidate.candidate.length,
      'mLineIndex': candidate.sdpMLineIndex,
    });
    await _requirePeerConnection().addCandidate(
      WebRtcIceCandidate(
        candidate: candidate.candidate,
        sdpMid: candidate.sdpMid,
        sdpMLineIndex: candidate.sdpMLineIndex,
      ),
    );
    await _emitStatsSnapshot();
    _log('added_remote_ice', {
      'callId': candidate.callId,
      'revision': candidate.revision,
    });
  }

  @override
  Future<void> setMuted(bool muted) async {
    _muted = muted;
    final stream = _localStream;
    if (stream == null) {
      return;
    }

    for (final track in stream.getAudioTracks()) {
      track.enabled = !muted;
    }
  }

  @override
  Future<CallAudioDeviceState> listAudioDevices() async {
    _throwIfClosed();
    final devices = await _platform.enumerateDevices();
    return CallAudioDeviceState(
      inputs: [
        for (final device in devices)
          if (device.kind == 'audioinput')
            CallAudioDeviceSummary(
              id: device.deviceId,
              label: _audioDeviceLabel(device),
              selected: _isSelectedAudioDevice(
                device,
                selectedDeviceId: _selectedInputDeviceId,
              ),
            ),
      ],
      outputs: [
        for (final device in devices)
          if (device.kind == 'audiooutput')
            CallAudioDeviceSummary(
              id: device.deviceId,
              label: _audioDeviceLabel(device),
              selected: _isSelectedAudioDevice(
                device,
                selectedDeviceId: _selectedOutputDeviceId,
              ),
            ),
      ],
      outputSelectionSupported: _platform.supportsAudioOutputSelection,
    );
  }

  @override
  Future<void> selectAudioInput(String deviceId) async {
    _ensureAudioOnly();
    _throwIfClosed();
    final peerConnection = _requirePeerConnection();
    _log('select_audio_input', {'deviceId': deviceId});

    WebRtcMediaStream? replacementStream;
    final previousStream = _localStream;
    try {
      replacementStream = await _platform.getUserMedia(
        buildMediaConstraints(mediaKind: _mediaKind, audioDeviceId: deviceId),
      );
      _throwIfClosed();

      final replacementTrack = _firstAudioTrack(replacementStream);
      if (replacementTrack == null) {
        throw StateError('Selected audio input did not provide audio track.');
      }
      replacementTrack.enabled = !_muted;

      final audioSender = await _audioSender(peerConnection);
      if (audioSender == null) {
        await peerConnection.addTrack(replacementTrack, replacementStream);
      } else {
        await audioSender.replaceTrack(replacementTrack);
      }
      _throwIfClosed();

      _localStream = replacementStream;
      replacementStream = null;
      _selectedInputDeviceId = deviceId;
      _log('selected_audio_input', {'deviceId': deviceId});
      if (!identical(previousStream, _localStream)) {
        await _disposeMediaStream(previousStream);
      }
    } catch (_) {
      _log('select_audio_input_failed', {'deviceId': deviceId});
      await _disposeMediaStream(replacementStream);
      rethrow;
    }
  }

  @override
  Future<void> selectAudioOutput(String deviceId) async {
    _throwIfClosed();
    if (!_platform.supportsAudioOutputSelection) {
      _log('select_audio_output_unsupported', {'deviceId': deviceId});
      throw UnsupportedError('Audio output selection is not supported.');
    }

    _log('select_audio_output', {'deviceId': deviceId});
    await _platform.selectAudioOutput(deviceId);
    _selectedOutputDeviceId = deviceId;
    _log('selected_audio_output', {'deviceId': deviceId});
  }

  @override
  Future<void> setSpeakerEnabled(bool enabled) {
    return _platform.setSpeakerphoneOn(enabled);
  }

  @override
  Future<void> close() async {
    if (_closed) {
      return;
    }
    _log('close');
    _closed = true;
    _statsTimer?.cancel();
    _statsTimer = null;

    final localStream = _localStream;
    _localStream = null;
    if (localStream != null) {
      await _disposeMediaStream(localStream);
    }

    final peerConnection = _peerConnection;
    _peerConnection = null;
    if (peerConnection != null) {
      await _disposePeerConnection(peerConnection);
    }

    final permissions = _permissions;
    if (_ownsPermissions && permissions is DisposableCallAudioPermissions) {
      await _ignoreCloseError(permissions.dispose);
    }

    await _localCandidates.close();
    await _connectionStates.close();
    await _qualitySamples.close();
    _log('closed');
  }

  void _log(String message, [Map<String, Object?> details = const {}]) {
    final diagnosticsLog = _diagnosticsLog;
    if (diagnosticsLog == null) {
      return;
    }

    unawaited(
      diagnosticsLog.record(
        category: 'webrtc',
        message: message,
        details: details,
      ),
    );
  }

  void _ensureAudioOnly() {
    if (_mediaKind != CallMediaKind.audio) {
      throw UnsupportedError('Phase one supports audio calls only.');
    }
  }

  void _throwIfClosed() {
    if (_closed) {
      throw _closedError();
    }
  }

  StateError _closedError() {
    return StateError('WebRTC call adapter is closed.');
  }

  void _attachPeerConnectionCallbacks(WebRtcPeerConnection peerConnection) {
    peerConnection.onIceCandidate = (candidate) {
      if (_closed || _localCandidates.isClosed) {
        return;
      }

      final rawCandidate = candidate.candidate;
      if (rawCandidate == null || rawCandidate.isEmpty) {
        return;
      }

      _log('local_ice', {'iceLength': rawCandidate.length});
      _localCandidates.add(
        CallIceCandidate(
          candidate: rawCandidate,
          sdpMid: candidate.sdpMid,
          sdpMLineIndex: candidate.sdpMLineIndex,
        ),
      );
    };

    peerConnection.onConnectionState = (state) {
      if (_closed || _connectionStates.isClosed) {
        return;
      }

      final callState = _mapCallConnectionState(state);
      _log('peer_connection_state', {'state': callState.name});
      _connectionStates.add(callState);
      if (callState == CallConnectionState.connected) {
        _startStatsPolling();
      }
      if (callState == CallConnectionState.failed ||
          callState == CallConnectionState.closed) {
        _statsTimer?.cancel();
        _statsTimer = null;
      }
    };
  }

  WebRtcPeerConnection _requirePeerConnection() {
    final peerConnection = _peerConnection;
    if (peerConnection == null || _closed) {
      throw StateError('WebRTC peer connection is not initialized.');
    }

    return peerConnection;
  }

  String _requireSdp(WebRtcSessionDescription description, String label) {
    final sdp = description.sdp;
    if (sdp == null || sdp.isEmpty) {
      throw StateError('WebRTC $label did not return SDP.');
    }

    return sdp;
  }

  void _startStatsPolling() {
    if (_statsTimer != null) {
      return;
    }

    unawaited(_emitStatsSnapshot());
    _statsTimer = Timer.periodic(_statsPollingInterval, (_) {
      unawaited(_emitStatsSnapshot());
    });
  }

  Future<void> _emitStatsSnapshot() async {
    final peerConnection = _peerConnection;
    if (_closed || peerConnection == null) {
      return;
    }

    final List<WebRtcStatsReport> reports;
    try {
      reports = await peerConnection.getStats();
    } catch (_) {
      return;
    }
    if (_closed) {
      return;
    }

    final selectedPair = selectedCandidatePairSummaryFromStats(reports);
    if (selectedPair != null && selectedPair != _lastSelectedCandidatePair) {
      _lastSelectedCandidatePair = selectedPair;
      _onSelectedCandidatePair?.call(selectedPair);
    }

    final qualitySample = callQualitySampleFromStats(reports);
    if (qualitySample != null &&
        qualitySample != _lastQualitySample &&
        !_qualitySamples.isClosed) {
      _lastQualitySample = qualitySample;
      _qualitySamples.add(qualitySample);
    }
  }

  @override
  String toString() {
    final configuration = _rtcConfiguration;
    final configurationDescription = configuration == null
        ? '<uninitialized>'
        : describeRtcConfigurationForDebug(configuration);
    return 'FlutterWebRtcCallAdapter('
        'mediaKind: $_mediaKind, '
        'rtcConfiguration: $configurationDescription'
        ')';
  }
}

@visibleForTesting
Map<String, dynamic> buildRtcConfiguration(List<IceServerSummary> iceServers) {
  return {
    'iceServers': [
      for (final iceServer in iceServers)
        {
          'urls': List<String>.of(iceServer.urls),
          'username': iceServer.username,
          'credential': iceServer.credential,
        },
    ],
  };
}

@visibleForTesting
Map<String, dynamic> buildMediaConstraints({
  CallMediaKind mediaKind = CallMediaKind.audio,
  String? audioDeviceId,
}) {
  if (mediaKind != CallMediaKind.audio) {
    throw UnsupportedError('Phase one supports audio calls only.');
  }

  return {
    'audio': audioDeviceId == null
        ? true
        : <String, dynamic>{'deviceId': audioDeviceId},
    'video': false,
  };
}

@visibleForTesting
String describeRtcConfigurationForDebug(Map<String, dynamic> configuration) {
  return _redactRtcConfiguration(configuration).toString();
}

const _audioOnlySdpConstraints = <String, dynamic>{
  'mandatory': <String, dynamic>{
    'OfferToReceiveAudio': true,
    'OfferToReceiveVideo': false,
  },
  'optional': <dynamic>[],
};

CallConnectionState _mapCallConnectionState(WebRtcPeerConnectionState state) {
  return switch (state) {
    WebRtcPeerConnectionState.newState => CallConnectionState.newState,
    WebRtcPeerConnectionState.connecting => CallConnectionState.checking,
    WebRtcPeerConnectionState.connected => CallConnectionState.connected,
    WebRtcPeerConnectionState.disconnected => CallConnectionState.disconnected,
    WebRtcPeerConnectionState.failed => CallConnectionState.failed,
    WebRtcPeerConnectionState.closed => CallConnectionState.closed,
  };
}

Map<String, dynamic> _redactRtcConfiguration(
  Map<String, dynamic> configuration,
) {
  final redacted = Map<String, dynamic>.of(configuration);
  final iceServers = configuration['iceServers'];
  if (iceServers is Iterable) {
    redacted['iceServers'] = [
      for (final server in iceServers)
        if (server is Map)
          _redactIceServer(Map<dynamic, dynamic>.of(server))
        else
          server,
    ];
  }

  return redacted;
}

Map<String, dynamic> _redactIceServer(Map<dynamic, dynamic> server) {
  final redacted = <String, dynamic>{};
  for (final entry in server.entries) {
    final key = entry.key.toString();
    if (key == 'username' || key == 'credential') {
      redacted[key] = '<redacted>';
    } else if (key == 'urls') {
      redacted[key] = _redactIceUrls(entry.value);
    } else {
      redacted[key] = entry.value;
    }
  }

  return redacted;
}

Object? _redactIceUrls(Object? urls) {
  if (urls is String) {
    return _redactUrlSecrets(urls);
  }
  if (urls is Iterable) {
    return [
      for (final url in urls)
        if (url is String) _redactUrlSecrets(url) else url,
    ];
  }

  return urls;
}

String _redactUrlSecrets(String url) {
  final userInfoRedacted = _redactUrlUserInfo(url);
  final queryIndex = userInfoRedacted.indexOf('?');
  if (queryIndex == -1 || queryIndex == userInfoRedacted.length - 1) {
    return userInfoRedacted;
  }

  final fragmentIndex = userInfoRedacted.indexOf('#', queryIndex + 1);
  final queryEnd = fragmentIndex == -1
      ? userInfoRedacted.length
      : fragmentIndex;
  final redactedQuery = userInfoRedacted
      .substring(queryIndex + 1, queryEnd)
      .split('&')
      .map(_redactUrlQueryParameter)
      .join('&');

  return '${userInfoRedacted.substring(0, queryIndex + 1)}'
      '$redactedQuery${userInfoRedacted.substring(queryEnd)}';
}

String _redactUrlUserInfo(String url) {
  final schemeIndex = url.indexOf(':');
  final atIndex = url.indexOf('@');
  if (schemeIndex == -1 || atIndex <= schemeIndex) {
    return url;
  }

  return '${url.substring(0, schemeIndex + 1)}'
      '<redacted>@${url.substring(atIndex + 1)}';
}

String _redactUrlQueryParameter(String parameter) {
  final equalsIndex = parameter.indexOf('=');
  final rawKey = equalsIndex == -1
      ? parameter
      : parameter.substring(0, equalsIndex);
  final key = _safeLowercaseQueryKey(rawKey);
  const secretKeys = {'username', 'credential', 'password', 'token', 'secret'};
  if (!secretKeys.contains(key) || equalsIndex == -1) {
    return parameter;
  }

  return '${parameter.substring(0, equalsIndex + 1)}<redacted>';
}

String _safeLowercaseQueryKey(String rawKey) {
  try {
    return Uri.decodeQueryComponent(rawKey).toLowerCase();
  } on FormatException {
    return rawKey.toLowerCase();
  } on ArgumentError {
    return rawKey.toLowerCase();
  }
}

Future<void> _ignoreCloseError(Future<void> Function() closeAction) async {
  try {
    await closeAction();
  } catch (_) {
    // Best-effort shutdown should continue closing the remaining media objects.
  }
}

Future<void> _disposeMediaStream(WebRtcMediaStream? localStream) async {
  if (localStream == null) {
    return;
  }

  for (final track in localStream.getTracks()) {
    await _ignoreCloseError(track.stop);
  }
  await _ignoreCloseError(localStream.dispose);
}

Future<void> _disposePeerConnection(WebRtcPeerConnection peerConnection) async {
  await _ignoreCloseError(peerConnection.dispose);
  await _ignoreCloseError(peerConnection.close);
}

String _audioDeviceLabel(WebRtcMediaDevice device) {
  if (device.label.isNotEmpty) {
    return device.label;
  }
  if (device.deviceId.isNotEmpty) {
    return device.deviceId;
  }
  return 'Unknown audio device';
}

bool _isSelectedAudioDevice(
  WebRtcMediaDevice device, {
  required String? selectedDeviceId,
}) {
  if (selectedDeviceId != null) {
    return device.deviceId == selectedDeviceId;
  }

  return _isDefaultAudioDevice(device);
}

bool _isDefaultAudioDevice(WebRtcMediaDevice device) {
  if (device.deviceId == 'default') {
    return true;
  }

  return device.label.toLowerCase().startsWith('default:');
}

Future<WebRtcRtpSender?> _audioSender(
  WebRtcPeerConnection peerConnection,
) async {
  final senders = await peerConnection.getSenders();
  for (final sender in senders) {
    if (sender.track?.kind == 'audio') {
      return sender;
    }
  }

  return null;
}

WebRtcMediaTrack? _firstAudioTrack(WebRtcMediaStream stream) {
  final tracks = stream.getAudioTracks();
  if (tracks.isEmpty) {
    return null;
  }

  return tracks.first;
}
