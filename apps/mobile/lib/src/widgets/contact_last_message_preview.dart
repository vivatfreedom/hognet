import 'package:flutter/material.dart';

import '../hognet_api.dart';
import '../i18n/strings.g.dart';

class ContactLastMessagePreview extends StatelessWidget {
  const ContactLastMessagePreview({super.key, required this.contact});

  final ContactSummary contact;

  static bool hasPreview(ContactSummary contact) {
    return contact.lastMessageText?.isNotEmpty == true ||
        contact.displayName.isEmpty;
  }

  @override
  Widget build(BuildContext context) {
    final l10n = context.t;
    final rawMessage = contact.lastMessageText;
    final hasLastMessage = rawMessage != null && rawMessage.isNotEmpty;
    final preview = hasLastMessage
        ? localizedContactLastMessagePreview(l10n, rawMessage)
        : contact.userId;
    final isCallPreview =
        rawMessage != null && rawMessage.startsWith(_callPreviewPrefix);

    if (!hasLastMessage || !contact.lastMessageIsOutgoing || isCallPreview) {
      return Text(preview, maxLines: 1, overflow: TextOverflow.ellipsis);
    }

    final defaultStyle = DefaultTextStyle.of(context).style;
    return Text.rich(
      TextSpan(
        style: defaultStyle,
        children: [
          TextSpan(
            text: '${l10n.you}: ',
            style: defaultStyle.copyWith(
              color: Theme.of(context).colorScheme.primary,
              fontWeight: FontWeight.w600,
            ),
          ),
          TextSpan(text: preview),
        ],
      ),
      maxLines: 1,
      overflow: TextOverflow.ellipsis,
    );
  }
}

final _voiceMessagePreviewPattern = RegExp(r'^Voice message \(([^)]+)\)$');
final _offeredVoiceMessagePreviewPattern = RegExp(
  r'^(.+) offered voice message \(([^)]+)\)$',
);
final _videoMessagePreviewPattern = RegExp(r'^Video message \(([^)]+)\)$');
final _offeredVideoMessagePreviewPattern = RegExp(
  r'^(.+) offered video message \(([^)]+)\)$',
);
const _callPreviewPrefix = 'HOGNET_CALL_PREVIEW|';

String localizedContactLastMessagePreview(
  Translations l10n,
  String rawPreview,
) {
  final callPreview = _localizedCallPreview(l10n, rawPreview);
  if (callPreview != null) {
    return callPreview;
  }

  final voiceMessage = _voiceMessagePreviewPattern.firstMatch(rawPreview);
  if (voiceMessage != null) {
    return l10n.voiceMessagePreview(duration: voiceMessage.group(1)!);
  }

  final offeredVoiceMessage = _offeredVoiceMessagePreviewPattern.firstMatch(
    rawPreview,
  );
  if (offeredVoiceMessage != null) {
    return l10n.offeredVoiceMessagePreview(
      name: offeredVoiceMessage.group(1)!,
      duration: offeredVoiceMessage.group(2)!,
    );
  }

  final videoMessage = _videoMessagePreviewPattern.firstMatch(rawPreview);
  if (videoMessage != null) {
    return l10n.videoMessagePreview(duration: videoMessage.group(1)!);
  }

  final offeredVideoMessage = _offeredVideoMessagePreviewPattern.firstMatch(
    rawPreview,
  );
  if (offeredVideoMessage != null) {
    return l10n.offeredVideoMessagePreview(
      name: offeredVideoMessage.group(1)!,
      duration: offeredVideoMessage.group(2)!,
    );
  }

  return rawPreview;
}

String? _localizedCallPreview(Translations l10n, String rawPreview) {
  if (!rawPreview.startsWith(_callPreviewPrefix)) {
    return null;
  }

  final fields = <String, String>{};
  for (final part
      in rawPreview.substring(_callPreviewPrefix.length).split('|')) {
    final separator = part.indexOf('=');
    if (separator <= 0) {
      continue;
    }
    fields[part.substring(0, separator)] = part.substring(separator + 1);
  }

  final direction = fields['direction'] ?? '';
  final status = fields['status'] ?? '';
  final reason = fields['reason'] ?? '';
  final base = _callPreviewBase(l10n, direction, status, reason);
  final durationMillis = int.tryParse(fields['duration_ms'] ?? '');
  if (reason != 'completed' || durationMillis == null) {
    return base;
  }

  return '$base - ${_formatDuration(durationMillis)}';
}

String _callPreviewBase(
  Translations l10n,
  String direction,
  String status,
  String reason,
) {
  if (status == 'failed' ||
      reason == 'failed' ||
      reason == 'network_lost' ||
      reason == 'unsupported') {
    return l10n.couldNotConnectCall;
  }
  if (reason == 'superseded') {
    return l10n.callEnded;
  }
  if (direction == 'incoming' && reason == 'timeout') {
    return l10n.missedVoiceCall;
  }
  if (reason == 'declined' || reason == 'busy') {
    return l10n.declinedVoiceCall;
  }
  if (direction == 'outgoing' && reason == 'timeout') {
    return l10n.outgoingVoiceCallNoAnswer;
  }
  if (reason != 'completed') {
    return l10n.callEnded;
  }
  return l10n.completedVoiceCall;
}

String _formatDuration(int millis) {
  final totalSeconds = Duration(milliseconds: millis).inSeconds;
  final minutes = totalSeconds ~/ 60;
  final seconds = totalSeconds % 60;
  return '${minutes.toString().padLeft(2, '0')}:'
      '${seconds.toString().padLeft(2, '0')}';
}
