import 'package:flutter/material.dart';

import '../hognet_api.dart';
import '../i18n/strings.g.dart';

class CallEventRow extends StatelessWidget {
  const CallEventRow({super.key, required this.session});

  final CallSessionSummary session;

  @override
  Widget build(BuildContext context) {
    final event = _CallEvent.fromSession(session);
    final colorScheme = Theme.of(context).colorScheme;

    return Semantics(
      label: event.label(context),
      child: Center(
        child: DecoratedBox(
          decoration: BoxDecoration(
            color: colorScheme.surfaceContainerHighest,
            borderRadius: BorderRadius.circular(8),
          ),
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                Icon(event.icon, size: 18, color: colorScheme.onSurfaceVariant),
                const SizedBox(width: 8),
                Text(
                  event.label(context),
                  style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                    color: colorScheme.onSurfaceVariant,
                    fontWeight: FontWeight.w600,
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

enum _CallEventKind { missed, declined, noAnswer, failed, ended, completed }

class _CallEvent {
  const _CallEvent({required this.kind, this.durationMillis});

  factory _CallEvent.fromSession(CallSessionSummary session) {
    final reason = session.endReason ?? '';

    if (session.status == 'failed' ||
        reason == 'failed' ||
        reason == 'network_lost' ||
        reason == 'unsupported') {
      return const _CallEvent(kind: _CallEventKind.failed);
    }
    if (reason == 'superseded') {
      return const _CallEvent(kind: _CallEventKind.ended);
    }
    if (session.direction == 'incoming' && reason == 'timeout') {
      return const _CallEvent(kind: _CallEventKind.missed);
    }
    if (reason == 'declined' || reason == 'busy') {
      return const _CallEvent(kind: _CallEventKind.declined);
    }
    if (session.direction == 'outgoing' && reason == 'timeout') {
      return const _CallEvent(kind: _CallEventKind.noAnswer);
    }
    if (reason != 'completed') {
      return const _CallEvent(kind: _CallEventKind.ended);
    }
    return _CallEvent(
      kind: _CallEventKind.completed,
      durationMillis: _callDurationMillis(session),
    );
  }

  final _CallEventKind kind;
  final int? durationMillis;

  IconData get icon {
    return switch (kind) {
      _CallEventKind.missed => Icons.phone_missed,
      _CallEventKind.declined ||
      _CallEventKind.noAnswer ||
      _CallEventKind.failed ||
      _CallEventKind.ended => Icons.phone_disabled,
      _CallEventKind.completed => Icons.call,
    };
  }

  String label(BuildContext context) {
    final l10n = context.t;
    final base = switch (kind) {
      _CallEventKind.missed => l10n.missedVoiceCall,
      _CallEventKind.failed => l10n.couldNotConnectCall,
      _CallEventKind.declined => l10n.declinedVoiceCall,
      _CallEventKind.noAnswer => l10n.outgoingVoiceCallNoAnswer,
      _CallEventKind.completed => l10n.completedVoiceCall,
      _CallEventKind.ended => l10n.callEnded,
    };
    final duration = durationMillis;

    if (kind != _CallEventKind.completed || duration == null) {
      return base;
    }

    return '$base - ${_formatDuration(duration)}';
  }
}

int? _callDurationMillis(CallSessionSummary session) {
  final answeredAt = session.answeredAtMillis;
  final endedAt = session.endedAtMillis;
  if (answeredAt == null || endedAt == null || endedAt < answeredAt) {
    return null;
  }
  return endedAt - answeredAt;
}

String _formatDuration(int millis) {
  final totalSeconds = Duration(milliseconds: millis).inSeconds;
  final minutes = totalSeconds ~/ 60;
  final seconds = totalSeconds % 60;
  return '${minutes.toString().padLeft(2, '0')}:'
      '${seconds.toString().padLeft(2, '0')}';
}
