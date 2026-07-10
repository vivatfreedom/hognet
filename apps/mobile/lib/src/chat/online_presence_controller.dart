import 'dart:async';

import '../hognet_api.dart';

const onlinePresenceLeaseDuration = Duration(seconds: 30);
const onlinePresenceRenewInterval = Duration(seconds: 15);

typedef OnlinePresenceClock = int Function();

typedef OnlinePresenceSender =
    Future<void> Function({
      required String contactUserId,
      required int lastSeenAtMillis,
      required int onlineUntilMillis,
      required int nowMillis,
    });

class OnlinePresenceController {
  OnlinePresenceController({
    required OnlinePresenceSender sendPresence,
    OnlinePresenceClock? nowMillis,
  }) : this._(
         sendPresence: sendPresence,
         nowMillis: nowMillis ?? (() => DateTime.now().millisecondsSinceEpoch),
       );

  OnlinePresenceController.forApi({
    required HognetApi api,
    OnlinePresenceClock? nowMillis,
  }) : this._(
         nowMillis: nowMillis ?? (() => DateTime.now().millisecondsSinceEpoch),
         sendPresence:
             ({
               required contactUserId,
               required lastSeenAtMillis,
               required onlineUntilMillis,
               required nowMillis,
             }) {
               return api.sendPresenceUpdate(
                 contactUserId: contactUserId,
                 lastSeenAtMillis: lastSeenAtMillis,
                 onlineUntilMillis: onlineUntilMillis,
                 nowMillis: nowMillis,
               );
             },
       );

  OnlinePresenceController._({
    required this._sendPresence,
    required this._nowMillis,
  });

  final OnlinePresenceSender _sendPresence;
  final OnlinePresenceClock _nowMillis;

  Timer? _timer;
  String? _activeContactUserId;
  bool _isForeground = true;
  bool _isSending = false;
  bool _disposed = false;

  void setActiveContact(String? contactUserId) {
    if (_activeContactUserId == contactUserId) {
      return;
    }

    _activeContactUserId = contactUserId;
    _restart();
  }

  void setForeground(bool isForeground) {
    if (_isForeground == isForeground) {
      return;
    }

    _isForeground = isForeground;
    _restart();
  }

  void dispose() {
    _disposed = true;
    _timer?.cancel();
    _timer = null;
  }

  void _restart() {
    _timer?.cancel();
    _timer = null;

    if (_disposed || !_isForeground || _activeContactUserId == null) {
      return;
    }

    unawaited(_sendOnlineLease());
    _timer = Timer.periodic(onlinePresenceRenewInterval, (_) {
      unawaited(_sendOnlineLease());
    });
  }

  Future<void> _sendOnlineLease() async {
    final contactUserId = _activeContactUserId;
    if (_disposed || !_isForeground || contactUserId == null || _isSending) {
      return;
    }

    final nowMillis = _nowMillis();
    _isSending = true;
    try {
      await _sendPresence(
        contactUserId: contactUserId,
        lastSeenAtMillis: nowMillis,
        onlineUntilMillis:
            nowMillis + onlinePresenceLeaseDuration.inMilliseconds,
        nowMillis: nowMillis,
      );
    } catch (_) {
      // Presence is best-effort soft state and must not interrupt the chat UI.
    } finally {
      _isSending = false;
    }
  }
}
