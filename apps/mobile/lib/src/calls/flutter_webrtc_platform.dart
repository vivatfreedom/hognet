import 'package:flutter/foundation.dart';
import 'package:flutter_webrtc/flutter_webrtc.dart' as rtc;

abstract class FlutterWebRtcPlatform {
  Future<WebRtcPeerConnection> createPeerConnection(
    Map<String, dynamic> configuration,
  );

  Future<WebRtcMediaStream> getUserMedia(Map<String, dynamic> constraints);

  Future<List<WebRtcMediaDevice>> enumerateDevices();

  bool get supportsAudioOutputSelection;

  Future<void> selectAudioOutput(String deviceId);

  Future<void> setSpeakerphoneOn(bool enabled);
}

class PluginFlutterWebRtcPlatform implements FlutterWebRtcPlatform {
  const PluginFlutterWebRtcPlatform();

  @override
  Future<WebRtcPeerConnection> createPeerConnection(
    Map<String, dynamic> configuration,
  ) async {
    final peerConnection = await rtc.createPeerConnection(configuration);
    return PluginWebRtcPeerConnection(peerConnection);
  }

  @override
  Future<WebRtcMediaStream> getUserMedia(
    Map<String, dynamic> constraints,
  ) async {
    final stream = await rtc.navigator.mediaDevices.getUserMedia(constraints);
    return PluginWebRtcMediaStream(stream);
  }

  @override
  Future<List<WebRtcMediaDevice>> enumerateDevices() async {
    final devices = await rtc.navigator.mediaDevices.enumerateDevices();
    return [
      for (final device in devices)
        WebRtcMediaDevice(
          deviceId: device.deviceId,
          label: device.label,
          kind: device.kind,
        ),
    ];
  }

  @override
  bool get supportsAudioOutputSelection {
    if (kIsWeb) {
      return true;
    }

    return switch (defaultTargetPlatform) {
      TargetPlatform.android ||
      TargetPlatform.iOS ||
      TargetPlatform.linux ||
      TargetPlatform.macOS ||
      TargetPlatform.windows => true,
      TargetPlatform.fuchsia => false,
    };
  }

  @override
  Future<void> selectAudioOutput(String deviceId) async {
    if (!supportsAudioOutputSelection) {
      throw UnsupportedError('Audio output selection is not supported.');
    }

    await rtc.navigator.mediaDevices.selectAudioOutput(
      rtc.AudioOutputOptions(deviceId: deviceId),
    );
  }

  @override
  Future<void> setSpeakerphoneOn(bool enabled) async {
    if (kIsWeb) {
      return;
    }

    switch (defaultTargetPlatform) {
      case TargetPlatform.android:
      case TargetPlatform.iOS:
        await rtc.Helper.setSpeakerphoneOn(enabled);
      case TargetPlatform.fuchsia:
      case TargetPlatform.linux:
      case TargetPlatform.macOS:
      case TargetPlatform.windows:
        return;
    }
  }
}

abstract class WebRtcPeerConnection {
  set onIceCandidate(void Function(WebRtcIceCandidate candidate)? callback);
  set onConnectionState(
    void Function(WebRtcPeerConnectionState state)? callback,
  );

  Future<WebRtcSessionDescription> createOffer([
    Map<String, dynamic> constraints = const {},
  ]);

  Future<WebRtcSessionDescription> createAnswer([
    Map<String, dynamic> constraints = const {},
  ]);

  Future<void> setLocalDescription(WebRtcSessionDescription description);

  Future<void> setRemoteDescription(WebRtcSessionDescription description);

  Future<void> addCandidate(WebRtcIceCandidate candidate);

  Future<void> addTrack(WebRtcMediaTrack track, WebRtcMediaStream stream);

  Future<List<WebRtcRtpSender>> getSenders();

  Future<List<WebRtcStatsReport>> getStats();

  Future<void> close();

  Future<void> dispose();
}

class PluginWebRtcPeerConnection implements WebRtcPeerConnection {
  PluginWebRtcPeerConnection(this._peerConnection);

  final rtc.RTCPeerConnection _peerConnection;

  @override
  set onIceCandidate(void Function(WebRtcIceCandidate candidate)? callback) {
    _peerConnection.onIceCandidate = callback == null
        ? null
        : (candidate) {
            callback(
              WebRtcIceCandidate(
                candidate: candidate.candidate,
                sdpMid: candidate.sdpMid,
                sdpMLineIndex: candidate.sdpMLineIndex,
              ),
            );
          };
  }

  @override
  set onConnectionState(
    void Function(WebRtcPeerConnectionState state)? callback,
  ) {
    _peerConnection.onConnectionState = callback == null
        ? null
        : (state) {
            callback(_mapWebRtcConnectionState(state));
          };
  }

  @override
  Future<void> addCandidate(WebRtcIceCandidate candidate) {
    return _peerConnection.addCandidate(
      rtc.RTCIceCandidate(
        candidate.candidate,
        candidate.sdpMid,
        candidate.sdpMLineIndex,
      ),
    );
  }

  @override
  Future<void> addTrack(WebRtcMediaTrack track, WebRtcMediaStream stream) {
    final pluginTrack = track as PluginWebRtcMediaTrack;
    final pluginStream = stream as PluginWebRtcMediaStream;
    return _peerConnection.addTrack(pluginTrack.track, pluginStream.stream);
  }

  @override
  Future<List<WebRtcRtpSender>> getSenders() async {
    final senders = await _peerConnection.getSenders();
    return [for (final sender in senders) PluginWebRtcRtpSender(sender)];
  }

  @override
  Future<void> close() {
    return _peerConnection.close();
  }

  @override
  Future<WebRtcSessionDescription> createAnswer([
    Map<String, dynamic> constraints = const {},
  ]) async {
    final description = await _peerConnection.createAnswer(constraints);
    return WebRtcSessionDescription(
      sdp: description.sdp,
      type: description.type,
    );
  }

  @override
  Future<WebRtcSessionDescription> createOffer([
    Map<String, dynamic> constraints = const {},
  ]) async {
    final description = await _peerConnection.createOffer(constraints);
    return WebRtcSessionDescription(
      sdp: description.sdp,
      type: description.type,
    );
  }

  @override
  Future<void> dispose() {
    return _peerConnection.dispose();
  }

  @override
  Future<List<WebRtcStatsReport>> getStats() async {
    final reports = await _peerConnection.getStats();
    return [
      for (final report in reports)
        WebRtcStatsReport(
          id: report.id,
          type: report.type,
          timestamp: report.timestamp,
          values: Map<dynamic, dynamic>.of(report.values),
        ),
    ];
  }

  @override
  Future<void> setLocalDescription(WebRtcSessionDescription description) {
    return _peerConnection.setLocalDescription(
      rtc.RTCSessionDescription(description.sdp, description.type),
    );
  }

  @override
  Future<void> setRemoteDescription(WebRtcSessionDescription description) {
    return _peerConnection.setRemoteDescription(
      rtc.RTCSessionDescription(description.sdp, description.type),
    );
  }
}

abstract class WebRtcMediaStream {
  List<WebRtcMediaTrack> getAudioTracks();

  List<WebRtcMediaTrack> getTracks();

  Future<void> dispose();
}

class PluginWebRtcMediaStream implements WebRtcMediaStream {
  PluginWebRtcMediaStream(this.stream);

  final rtc.MediaStream stream;

  @override
  Future<void> dispose() {
    return stream.dispose();
  }

  @override
  List<WebRtcMediaTrack> getAudioTracks() {
    return [
      for (final track in stream.getAudioTracks())
        PluginWebRtcMediaTrack(track),
    ];
  }

  @override
  List<WebRtcMediaTrack> getTracks() {
    return [
      for (final track in stream.getTracks()) PluginWebRtcMediaTrack(track),
    ];
  }
}

abstract class WebRtcMediaTrack {
  String? get kind;

  bool get enabled;

  set enabled(bool enabled);

  Future<void> stop();
}

class PluginWebRtcMediaTrack implements WebRtcMediaTrack {
  PluginWebRtcMediaTrack(this.track);

  final rtc.MediaStreamTrack track;

  @override
  String? get kind => track.kind;

  @override
  bool get enabled => track.enabled;

  @override
  set enabled(bool enabled) {
    track.enabled = enabled;
  }

  @override
  Future<void> stop() {
    return track.stop();
  }
}

abstract class WebRtcRtpSender {
  WebRtcMediaTrack? get track;

  Future<void> replaceTrack(WebRtcMediaTrack? track);
}

class PluginWebRtcRtpSender implements WebRtcRtpSender {
  PluginWebRtcRtpSender(this._sender);

  final rtc.RTCRtpSender _sender;

  @override
  WebRtcMediaTrack? get track {
    final track = _sender.track;
    return track == null ? null : PluginWebRtcMediaTrack(track);
  }

  @override
  Future<void> replaceTrack(WebRtcMediaTrack? track) {
    final pluginTrack = track as PluginWebRtcMediaTrack?;
    return _sender.replaceTrack(pluginTrack?.track);
  }
}

class WebRtcMediaDevice {
  const WebRtcMediaDevice({
    required this.deviceId,
    required this.label,
    required this.kind,
  });

  final String deviceId;
  final String label;
  final String? kind;
}

class WebRtcSessionDescription {
  const WebRtcSessionDescription({required this.sdp, required this.type});

  final String? sdp;
  final String? type;
}

class WebRtcIceCandidate {
  const WebRtcIceCandidate({
    required this.candidate,
    required this.sdpMid,
    required this.sdpMLineIndex,
  });

  final String? candidate;
  final String? sdpMid;
  final int? sdpMLineIndex;
}

class WebRtcStatsReport {
  const WebRtcStatsReport({
    required this.id,
    required this.type,
    required this.timestamp,
    required this.values,
  });

  final String id;
  final String type;
  final double timestamp;
  final Map<dynamic, dynamic> values;
}

enum WebRtcPeerConnectionState {
  newState,
  connecting,
  connected,
  disconnected,
  failed,
  closed,
}

WebRtcPeerConnectionState _mapWebRtcConnectionState(
  rtc.RTCPeerConnectionState state,
) {
  return switch (state) {
    rtc.RTCPeerConnectionState.RTCPeerConnectionStateNew =>
      WebRtcPeerConnectionState.newState,
    rtc.RTCPeerConnectionState.RTCPeerConnectionStateConnecting =>
      WebRtcPeerConnectionState.connecting,
    rtc.RTCPeerConnectionState.RTCPeerConnectionStateConnected =>
      WebRtcPeerConnectionState.connected,
    rtc.RTCPeerConnectionState.RTCPeerConnectionStateDisconnected =>
      WebRtcPeerConnectionState.disconnected,
    rtc.RTCPeerConnectionState.RTCPeerConnectionStateFailed =>
      WebRtcPeerConnectionState.failed,
    rtc.RTCPeerConnectionState.RTCPeerConnectionStateClosed =>
      WebRtcPeerConnectionState.closed,
  };
}
