import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/calls/call_audio_permissions.dart';
import 'package:hognet_mobile/src/calls/call_models.dart';
import 'package:hognet_mobile/src/calls/flutter_webrtc_call_adapter.dart';
import 'package:hognet_mobile/src/hognet_api.dart';

void main() {
  test('adapter maps ice server summaries to rtc configuration', () async {
    final platform = FakeFlutterWebRtcPlatform();
    final adapter = FlutterWebRtcCallAdapter(
      platform: platform,
      permissions: const AllowCallAudioPermissions(),
    );

    await adapter.initialize(
      iceServers: const [
        IceServerSummary(
          urls: ['turn:relay.example.org:3478?transport=udp'],
          username: 'turn-user',
          credential: 'turn-password',
        ),
      ],
    );

    expect(platform.lastConfiguration, {
      'iceServers': [
        {
          'urls': ['turn:relay.example.org:3478?transport=udp'],
          'username': 'turn-user',
          'credential': 'turn-password',
        },
      ],
    });
    expect(platform.lastMediaConstraints, {'audio': true, 'video': false});
    expect(platform.peerConnection.addedTrackKinds, ['audio']);

    await adapter.close();
  });

  test('adapter rejects video media kind in phase one', () async {
    final platform = FakeFlutterWebRtcPlatform();
    final adapter = FlutterWebRtcCallAdapter(
      mediaKind: CallMediaKind.audioVideo,
      platform: platform,
      permissions: const AllowCallAudioPermissions(),
    );

    await expectLater(
      adapter.initialize(iceServers: const []),
      throwsA(isA<UnsupportedError>()),
    );

    expect(platform.createPeerConnectionCount, 0);
    expect(platform.lastMediaConstraints, isNull);
  });

  test('adapter redacts ice credentials in debug output', () async {
    final platform = FakeFlutterWebRtcPlatform();
    final adapter = FlutterWebRtcCallAdapter(
      platform: platform,
      permissions: const AllowCallAudioPermissions(),
    );

    await adapter.initialize(
      iceServers: const [
        IceServerSummary(
          urls: ['turn:relay.example.org:3478?transport=tcp'],
          username: 'raw-turn-user',
          credential: 'raw-turn-password',
        ),
      ],
    );

    final debugOutput = [
      adapter.toString(),
      describeRtcConfigurationForDebug(platform.lastConfiguration!),
    ].join('\n');

    expect(debugOutput, isNot(contains('raw-turn-user')));
    expect(debugOutput, isNot(contains('raw-turn-password')));
    expect(debugOutput, contains('<redacted>'));

    await adapter.close();
  });

  test('adapter maps selected candidate pair stats', () {
    final summary = selectedCandidatePairSummaryFromStats([
      const WebRtcStatsReport(
        id: 'pair-1',
        type: 'candidate-pair',
        timestamp: 1,
        values: {
          'state': 'succeeded',
          'nominated': true,
          'localCandidateId': 'local-relay',
        },
      ),
      const WebRtcStatsReport(
        id: 'local-relay',
        type: 'local-candidate',
        timestamp: 1,
        values: {
          'candidateType': 'relay',
          'relayProtocol': 'tcp',
          'relayNodeId': 'node:relay-1',
        },
      ),
    ]);

    expect(
      summary,
      const SelectedCandidatePairSummary(
        candidateType: SelectedCandidateType.relay,
        relayNodeId: 'node:relay-1',
        turnTransport: 'tcp',
      ),
    );
  });

  test('adapter ignores unavailable stats while creating offer', () async {
    final platform = FakeFlutterWebRtcPlatform()
      ..peerConnection.statsError = StateError('stats unavailable');
    final adapter = FlutterWebRtcCallAdapter(
      platform: platform,
      permissions: const AllowCallAudioPermissions(),
    );

    await adapter.initialize(iceServers: const []);

    await expectLater(adapter.createAudioOffer(), completion('fake-offer'));
    expect(platform.peerConnection.localDescription?.type, 'offer');

    await adapter.close();
  });

  test('adapter stops setup if closed while permission is in flight', () async {
    final platform = FakeFlutterWebRtcPlatform();
    final permissions = GatedCallAudioPermissions();
    final adapter = FlutterWebRtcCallAdapter(
      platform: platform,
      permissions: permissions,
    );

    final initialize = adapter.initialize(iceServers: const []);
    await pumpEventQueue();
    await adapter.close();

    permissions.complete(true);

    await expectLater(initialize, throwsA(isA<StateError>()));
    expect(platform.createPeerConnectionCount, 0);
    expect(platform.getUserMediaCount, 0);
  });

  test(
    'adapter cleans media if closed while get user media is in flight',
    () async {
      final platform = FakeFlutterWebRtcPlatform()
        ..getUserMediaCompleter = Completer<FakeWebRtcMediaStream>();
      final adapter = FlutterWebRtcCallAdapter(
        platform: platform,
        permissions: const AllowCallAudioPermissions(),
      );

      final initialize = adapter.initialize(iceServers: const []);
      await pumpEventQueue();

      expect(platform.createPeerConnectionCount, 1);
      expect(platform.getUserMediaCount, 1);

      final close = adapter.close();
      final track = FakeWebRtcMediaTrack(kind: 'audio');
      final stream = FakeWebRtcMediaStream([track]);
      platform.getUserMediaCompleter!.complete(stream);

      await expectLater(initialize, throwsA(isA<StateError>()));
      await close;

      expect(track.stopped, isTrue);
      expect(stream.disposed, isTrue);
      expect(platform.peerConnection.isClosed, isTrue);
      expect(platform.peerConnection.isDisposed, isTrue);
      expect(platform.peerConnection.addedTrackKinds, isEmpty);
    },
  );

  test('adapter disposes explicitly owned permissions on close', () async {
    final permissions = DisposableCallAudioPermissionsFake();
    final adapter = FlutterWebRtcCallAdapter(
      platform: FakeFlutterWebRtcPlatform(),
      permissions: permissions,
      ownsPermissions: true,
    );

    await adapter.close();

    expect(permissions.disposeCount, 1);
  });

  test('adapter does not dispose injected permissions by default', () async {
    final permissions = DisposableCallAudioPermissionsFake();
    final adapter = FlutterWebRtcCallAdapter(
      platform: FakeFlutterWebRtcPlatform(),
      permissions: permissions,
    );

    await adapter.close();

    expect(permissions.disposeCount, 0);
  });

  test('adapter lists audio input and output devices', () async {
    final platform = FakeFlutterWebRtcPlatform()
      ..devices = const [
        WebRtcMediaDevice(
          deviceId: 'mic:default',
          label: 'Default microphone',
          kind: 'audioinput',
        ),
        WebRtcMediaDevice(
          deviceId: 'speaker:default',
          label: 'Default output',
          kind: 'audiooutput',
        ),
        WebRtcMediaDevice(
          deviceId: 'camera:ignored',
          label: 'Camera',
          kind: 'videoinput',
        ),
      ];
    final adapter = FlutterWebRtcCallAdapter(
      platform: platform,
      permissions: const AllowCallAudioPermissions(),
    );

    final devices = await adapter.listAudioDevices();

    expect(devices.inputs.map((device) => device.id), ['mic:default']);
    expect(devices.outputs.map((device) => device.id), ['speaker:default']);
    expect(devices.outputSelectionSupported, isTrue);
  });

  test(
    'adapter marks default devices selected before explicit choice',
    () async {
      final platform = FakeFlutterWebRtcPlatform()
        ..devices = const [
          WebRtcMediaDevice(
            deviceId: 'default',
            label: 'default: MAJOR IV',
            kind: 'audioinput',
          ),
          WebRtcMediaDevice(
            deviceId: 'alsa_input.pci.builtin',
            label: 'Built-in audio',
            kind: 'audioinput',
          ),
          WebRtcMediaDevice(
            deviceId: 'default',
            label: 'default: MAJOR IV',
            kind: 'audiooutput',
          ),
          WebRtcMediaDevice(
            deviceId: 'alsa_output.hdmi',
            label: 'HDMI output',
            kind: 'audiooutput',
          ),
        ];
      final adapter = FlutterWebRtcCallAdapter(
        platform: platform,
        permissions: const AllowCallAudioPermissions(),
      );

      final devices = await adapter.listAudioDevices();

      expect(
        devices.inputs
            .where((device) => device.selected)
            .map((device) => device.label),
        ['default: MAJOR IV'],
      );
      expect(
        devices.outputs
            .where((device) => device.selected)
            .map((device) => device.label),
        ['default: MAJOR IV'],
      );
    },
  );

  test('adapter switches input device and preserves mute state', () async {
    final platform = FakeFlutterWebRtcPlatform();
    final adapter = FlutterWebRtcCallAdapter(
      platform: platform,
      permissions: const AllowCallAudioPermissions(),
    );

    await adapter.initialize(iceServers: const []);
    final oldTrack =
        platform.lastStream!.getAudioTracks().single as FakeWebRtcMediaTrack;
    await adapter.setMuted(true);

    final replacementTrack = FakeWebRtcMediaTrack(kind: 'audio');
    platform.nextUserMediaStream = FakeWebRtcMediaStream([replacementTrack]);

    await adapter.selectAudioInput('mic:usb');

    expect(platform.lastMediaConstraints, {
      'audio': {'deviceId': 'mic:usb'},
      'video': false,
    });
    expect(platform.peerConnection.replacedTracks, [replacementTrack]);
    expect(replacementTrack.enabled, isFalse);
    expect(oldTrack.stopped, isTrue);
  });

  test('adapter selects audio output through platform', () async {
    final platform = FakeFlutterWebRtcPlatform();
    final adapter = FlutterWebRtcCallAdapter(
      platform: platform,
      permissions: const AllowCallAudioPermissions(),
    );

    await adapter.selectAudioOutput('speaker:usb');

    expect(platform.selectedAudioOutputDeviceId, 'speaker:usb');
  });

  test('adapter suppresses stats callbacks after close begins', () async {
    final statsCompleter = Completer<List<WebRtcStatsReport>>();
    final platform = FakeFlutterWebRtcPlatform()
      ..peerConnection.statsCompleter = statsCompleter;
    final selectedPairs = <SelectedCandidatePairSummary>[];
    final adapter = FlutterWebRtcCallAdapter(
      platform: platform,
      permissions: const AllowCallAudioPermissions(),
      onSelectedCandidatePair: selectedPairs.add,
    );

    await adapter.initialize(iceServers: const []);

    final offer = adapter.createAudioOffer();
    await pumpEventQueue();
    expect(platform.peerConnection.getStatsCount, 1);

    final close = adapter.close();
    statsCompleter.complete([
      const WebRtcStatsReport(
        id: 'pair-1',
        type: 'candidate-pair',
        timestamp: 1,
        values: {
          'state': 'succeeded',
          'nominated': true,
          'localCandidateId': 'local-relay',
        },
      ),
      const WebRtcStatsReport(
        id: 'local-relay',
        type: 'local-candidate',
        timestamp: 1,
        values: {
          'candidateType': 'relay',
          'relayProtocol': 'udp',
          'relayNodeId': 'node:relay-1',
        },
      ),
    ]);

    await offer;
    await close;

    expect(selectedPairs, isEmpty);
  });

  test('adapter maps selected candidate pair stats by candidate type', () {
    final direct = selectedCandidatePairSummaryFromStats([
      const WebRtcStatsReport(
        id: 'pair-host',
        type: 'candidate-pair',
        timestamp: 1,
        values: {
          'state': 'succeeded',
          'nominated': true,
          'localCandidateId': 'local-host',
        },
      ),
      const WebRtcStatsReport(
        id: 'local-host',
        type: 'local-candidate',
        timestamp: 1,
        values: {'candidateType': 'host'},
      ),
    ]);
    final srflx = selectedCandidatePairSummaryFromStats([
      const WebRtcStatsReport(
        id: 'pair-srflx',
        type: 'candidate-pair',
        timestamp: 1,
        values: {
          'state': 'succeeded',
          'nominated': true,
          'localCandidateId': 'local-srflx',
        },
      ),
      const WebRtcStatsReport(
        id: 'local-srflx',
        type: 'local-candidate',
        timestamp: 1,
        values: {'candidateType': 'srflx'},
      ),
    ]);
    final relay = selectedCandidatePairSummaryFromStats([
      const WebRtcStatsReport(
        id: 'pair-relay',
        type: 'candidate-pair',
        timestamp: 1,
        values: {
          'state': 'succeeded',
          'nominated': true,
          'localCandidateId': 'local-relay-url',
        },
      ),
      const WebRtcStatsReport(
        id: 'local-relay-url',
        type: 'local-candidate',
        timestamp: 1,
        values: {
          'candidateType': 'relay',
          'url':
              'turn:relay.example.org:3478?transport=tcp&node_id=node%3Arelay-2',
        },
      ),
    ]);

    expect(
      direct,
      const SelectedCandidatePairSummary(
        candidateType: SelectedCandidateType.direct,
      ),
    );
    expect(
      srflx,
      const SelectedCandidatePairSummary(
        candidateType: SelectedCandidateType.srflx,
      ),
    );
    expect(
      relay,
      const SelectedCandidatePairSummary(
        candidateType: SelectedCandidateType.relay,
        relayNodeId: 'node:relay-2',
        turnTransport: 'tcp',
      ),
    );
  });

  test('adapter redacts ice url secret query parameters', () {
    final debugOutput = describeRtcConfigurationForDebug({
      'iceServers': [
        {
          'urls': [
            'turn:raw-user@relay.example.org:3478?username=query-user&credential=query-credential&password=query-password&token=query-token&secret=query-secret&transport=tcp',
          ],
          'username': 'raw-turn-user',
          'credential': 'raw-turn-password',
        },
      ],
    });

    expect(debugOutput, isNot(contains('raw-user')));
    expect(debugOutput, isNot(contains('query-user')));
    expect(debugOutput, isNot(contains('query-credential')));
    expect(debugOutput, isNot(contains('query-password')));
    expect(debugOutput, isNot(contains('query-token')));
    expect(debugOutput, isNot(contains('query-secret')));
    expect(debugOutput, contains('transport=tcp'));
  });

  test('adapter debug output tolerates malformed ice url query keys', () {
    final debugOutput = describeRtcConfigurationForDebug({
      'iceServers': [
        {
          'urls': [
            'turn:relay.example.org:3478?cred%ZZential=secret&username=raw-user',
          ],
        },
      ],
    });

    expect(debugOutput, isNot(contains('raw-user')));
    expect(debugOutput, contains('cred%ZZential=secret'));
    expect(debugOutput, contains('username=<redacted>'));
  });
}

class AllowCallAudioPermissions implements CallAudioPermissions {
  const AllowCallAudioPermissions();

  @override
  Future<bool> ensureMicrophonePermission() async => true;
}

class GatedCallAudioPermissions implements CallAudioPermissions {
  final _permission = Completer<bool>();

  @override
  Future<bool> ensureMicrophonePermission() => _permission.future;

  void complete(bool granted) {
    _permission.complete(granted);
  }
}

class DisposableCallAudioPermissionsFake
    implements DisposableCallAudioPermissions {
  int disposeCount = 0;

  @override
  Future<bool> ensureMicrophonePermission() async => true;

  @override
  Future<void> dispose() async {
    disposeCount += 1;
  }
}

class FakeFlutterWebRtcPlatform implements FlutterWebRtcPlatform {
  final peerConnection = FakeWebRtcPeerConnection();
  Map<String, dynamic>? lastConfiguration;
  Map<String, dynamic>? lastMediaConstraints;
  Completer<FakeWebRtcMediaStream>? getUserMediaCompleter;
  FakeWebRtcMediaStream? nextUserMediaStream;
  FakeWebRtcMediaStream? lastStream;
  List<WebRtcMediaDevice> devices = const [];
  String? selectedAudioOutputDeviceId;
  int createPeerConnectionCount = 0;
  int getUserMediaCount = 0;
  bool speakerEnabled = false;
  bool outputSelectionSupported = true;

  @override
  Future<WebRtcPeerConnection> createPeerConnection(
    Map<String, dynamic> configuration,
  ) async {
    createPeerConnectionCount += 1;
    lastConfiguration = configuration;
    return peerConnection;
  }

  @override
  Future<WebRtcMediaStream> getUserMedia(
    Map<String, dynamic> constraints,
  ) async {
    getUserMediaCount += 1;
    lastMediaConstraints = constraints;
    final completer = getUserMediaCompleter;
    if (completer != null) {
      final stream = await completer.future;
      lastStream = stream;
      return stream;
    }

    final stream =
        nextUserMediaStream ??
        FakeWebRtcMediaStream([FakeWebRtcMediaTrack(kind: 'audio')]);
    nextUserMediaStream = null;
    lastStream = stream;
    return stream;
  }

  @override
  Future<List<WebRtcMediaDevice>> enumerateDevices() async {
    return devices;
  }

  @override
  bool get supportsAudioOutputSelection => outputSelectionSupported;

  @override
  Future<void> selectAudioOutput(String deviceId) async {
    selectedAudioOutputDeviceId = deviceId;
  }

  @override
  Future<void> setSpeakerphoneOn(bool enabled) async {
    speakerEnabled = enabled;
  }
}

class FakeWebRtcPeerConnection implements WebRtcPeerConnection {
  final List<String> addedTrackKinds = [];
  final List<WebRtcMediaTrack?> replacedTracks = [];
  final List<FakeWebRtcRtpSender> _senders = [];
  WebRtcSessionDescription? localDescription;
  WebRtcSessionDescription? remoteDescription;
  WebRtcIceCandidate? remoteCandidate;
  Object? statsError;
  Completer<List<WebRtcStatsReport>>? statsCompleter;
  int getStatsCount = 0;
  bool isClosed = false;
  bool isDisposed = false;

  @override
  void Function(WebRtcPeerConnectionState state)? onConnectionState;

  @override
  void Function(WebRtcIceCandidate candidate)? onIceCandidate;

  @override
  Future<void> addCandidate(WebRtcIceCandidate candidate) async {
    remoteCandidate = candidate;
  }

  @override
  Future<void> addTrack(
    WebRtcMediaTrack track,
    WebRtcMediaStream stream,
  ) async {
    addedTrackKinds.add(track.kind ?? '');
    _senders.add(FakeWebRtcRtpSender(this, track));
  }

  @override
  Future<List<WebRtcRtpSender>> getSenders() async {
    return List<WebRtcRtpSender>.of(_senders);
  }

  @override
  Future<void> close() async {
    isClosed = true;
  }

  @override
  Future<WebRtcSessionDescription> createAnswer([
    Map<String, dynamic> constraints = const {},
  ]) async {
    return const WebRtcSessionDescription(sdp: 'fake-answer', type: 'answer');
  }

  @override
  Future<WebRtcSessionDescription> createOffer([
    Map<String, dynamic> constraints = const {},
  ]) async {
    return const WebRtcSessionDescription(sdp: 'fake-offer', type: 'offer');
  }

  @override
  Future<void> dispose() async {
    isDisposed = true;
  }

  @override
  Future<List<WebRtcStatsReport>> getStats() async {
    getStatsCount += 1;
    final completer = statsCompleter;
    if (completer != null) {
      return completer.future;
    }

    final error = statsError;
    if (error != null) {
      throw error;
    }

    return const [];
  }

  @override
  Future<void> setLocalDescription(WebRtcSessionDescription description) async {
    localDescription = description;
  }

  @override
  Future<void> setRemoteDescription(
    WebRtcSessionDescription description,
  ) async {
    remoteDescription = description;
  }
}

class FakeWebRtcRtpSender implements WebRtcRtpSender {
  FakeWebRtcRtpSender(this._peerConnection, this.track);

  final FakeWebRtcPeerConnection _peerConnection;

  @override
  WebRtcMediaTrack? track;

  @override
  Future<void> replaceTrack(WebRtcMediaTrack? track) async {
    this.track = track;
    _peerConnection.replacedTracks.add(track);
  }
}

class FakeWebRtcMediaStream implements WebRtcMediaStream {
  FakeWebRtcMediaStream(this._tracks);

  final List<FakeWebRtcMediaTrack> _tracks;
  bool disposed = false;

  @override
  Future<void> dispose() async {
    disposed = true;
  }

  @override
  List<WebRtcMediaTrack> getAudioTracks() {
    return _tracks.where((track) => track.kind == 'audio').toList();
  }

  @override
  List<WebRtcMediaTrack> getTracks() => List.of(_tracks);
}

class FakeWebRtcMediaTrack implements WebRtcMediaTrack {
  FakeWebRtcMediaTrack({required this.kind});

  @override
  final String? kind;

  @override
  bool enabled = true;

  bool stopped = false;

  @override
  Future<void> stop() async {
    stopped = true;
  }
}
