import 'dart:async';

import '../hognet_api.dart';

typedef MailboxStreamOpener = Stream<MailboxStreamEvent> Function(
  String streamId,
);
typedef MailboxStreamCanceller = Future<void> Function(String streamId);
typedef MailboxSyncCallback = Future<void> Function();

class MailboxSyncCoordinator {
  MailboxSyncCoordinator({
    required this._openStream,
    required this._cancelStream,
    required this._onSync,
    this.fallbackPollInterval = const Duration(seconds: 5),
    this.connectedPollInterval = const Duration(seconds: 60),
    this.initialRestartBackoff = const Duration(seconds: 2),
    this.maxRestartBackoff = const Duration(seconds: 15),
  });

  final MailboxStreamOpener _openStream;
  final MailboxStreamCanceller _cancelStream;
  final MailboxSyncCallback _onSync;
  final Duration fallbackPollInterval;
  final Duration connectedPollInterval;
  final Duration initialRestartBackoff;
  final Duration maxRestartBackoff;

  Timer? _pollTimer;
  Timer? _restartTimer;
  StreamSubscription<MailboxStreamEvent>? _streamSubscription;
  String? _activeStreamId;
  int _streamSequence = 0;
  bool _running = false;
  bool _disposed = false;
  bool _isPushActive = false;
  bool _syncInFlight = false;
  bool _pendingSyncAfterCurrent = false;
  Duration? _currentRestartBackoff;

  bool get isPushActive => _isPushActive;

  bool get isRunning => _running;

  void start() {
    if (_disposed || _running) {
      return;
    }

    _running = true;
    _isPushActive = false;
    _currentRestartBackoff = null;
    _rearmPollTimer();
    _startStream();
    unawaited(triggerSync());
  }

  void stop() {
    if (!_running && _streamSubscription == null && _pollTimer == null) {
      return;
    }

    _running = false;
    _isPushActive = false;
    _pendingSyncAfterCurrent = false;
    _pollTimer?.cancel();
    _pollTimer = null;
    _restartTimer?.cancel();
    _restartTimer = null;
    _currentRestartBackoff = null;
    _cancelActiveStream();
  }

  void dispose() {
    _disposed = true;
    stop();
  }

  Future<void> triggerSync() async {
    if (!_running || _disposed) {
      return;
    }

    if (_syncInFlight) {
      _pendingSyncAfterCurrent = true;
      return;
    }

    _syncInFlight = true;
    try {
      do {
        _pendingSyncAfterCurrent = false;
        await _onSync();
      } while (_running && !_disposed && _pendingSyncAfterCurrent);
    } finally {
      _syncInFlight = false;
      _pendingSyncAfterCurrent = false;
    }
  }

  void _startStream() {
    if (!_running || _disposed || _streamSubscription != null) {
      return;
    }

    final streamId = 'mailbox-stream-${_streamSequence += 1}';
    _activeStreamId = streamId;
    try {
      final stream = _openStream(streamId);
      _streamSubscription = stream.listen(
        _handleStreamEvent,
        onError: (_) => _handleStreamClosed(streamId),
        onDone: () => _handleStreamClosed(streamId),
        cancelOnError: true,
      );
    } catch (_) {
      _handleStreamClosed(streamId);
    }
  }

  void _handleStreamEvent(MailboxStreamEvent event) {
    if (!_running || _disposed) {
      return;
    }

    _currentRestartBackoff = null;
    _setPushActive(event.allEndpointsStreaming);

    if (event.kind == 'message') {
      unawaited(triggerSync());
    }
  }

  void _handleStreamClosed(String streamId) {
    if (_activeStreamId != streamId) {
      return;
    }

    _streamSubscription = null;
    _activeStreamId = null;
    _setPushActive(false);

    if (!_running || _disposed) {
      return;
    }

    final delay = _currentRestartBackoff ?? initialRestartBackoff;
    final doubled = delay * 2;
    _currentRestartBackoff = doubled > maxRestartBackoff
        ? maxRestartBackoff
        : doubled;

    _restartTimer?.cancel();
    _restartTimer = Timer(delay, () {
      _restartTimer = null;
      _startStream();
    });
  }

  void _setPushActive(bool value) {
    if (_isPushActive == value) {
      return;
    }

    _isPushActive = value;
    _rearmPollTimer();
  }

  void _rearmPollTimer() {
    _pollTimer?.cancel();
    _pollTimer = null;
    if (!_running || _disposed) {
      return;
    }

    final interval = _isPushActive
        ? connectedPollInterval
        : fallbackPollInterval;
    _pollTimer = Timer.periodic(interval, (_) {
      unawaited(triggerSync());
    });
  }

  void _cancelActiveStream() {
    final subscription = _streamSubscription;
    final streamId = _activeStreamId;
    _streamSubscription = null;
    _activeStreamId = null;

    if (subscription != null) {
      unawaited(subscription.cancel());
    }
    if (streamId != null) {
      unawaited(_cancelStream(streamId).catchError((_) {}));
    }
  }
}
