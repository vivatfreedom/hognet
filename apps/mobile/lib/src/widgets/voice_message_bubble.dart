import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_chat_core/flutter_chat_core.dart' as chat_core;

import '../hognet_api.dart';
import 'voice_waveform.dart';

class VoiceMessageBubble extends StatelessWidget {
  const VoiceMessageBubble({
    super.key,
    required this.file,
    required this.isSentByMe,
    required this.timeAndStatus,
    this.onDownload,
    this.onPlay,
    this.onSeek,
    this.active = false,
    this.playing = false,
    this.progress = 0,
  });

  final FileItemSummary file;
  final bool isSentByMe;
  final Widget timeAndStatus;
  final Future<void> Function()? onDownload;
  final Future<void> Function()? onPlay;
  final Future<void> Function(double progress)? onSeek;
  final bool active;
  final bool playing;
  final double progress;

  @override
  Widget build(BuildContext context) {
    final chatTheme = chat_core.ChatTheme.fromThemeData(Theme.of(context));
    final colors = chatTheme.colors;
    final foreground = isSentByMe ? colors.onPrimary : colors.onSurface;
    final duration = _formatDurationLabel(
      durationMillis: file.voiceDurationMillis ?? 0,
      active: active || playing,
      progress: progress,
    );
    final waveform = file.voiceWaveform ?? const <int>[];
    final hasLocalFile = file.localPath != null && file.localPath!.isNotEmpty;
    final VoidCallback? onPressed;
    if (hasLocalFile) {
      onPressed = onPlay == null ? null : () => unawaited(onPlay!());
    } else {
      onPressed = onDownload == null ? null : () => unawaited(onDownload!());
    }

    return ConstrainedBox(
      key: Key('voice-message-bubble-${file.fileId}'),
      constraints: const BoxConstraints(maxWidth: 300),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          IconButton(
            key: hasLocalFile
                ? Key('voice-play-${file.fileId}')
                : Key('voice-download-${file.fileId}'),
            onPressed: onPressed,
            icon: Icon(
              hasLocalFile
                  ? (playing ? Icons.pause : Icons.play_arrow)
                  : Icons.file_download_outlined,
              color: foreground,
            ),
            iconSize: 24,
            padding: EdgeInsets.zero,
            constraints: const BoxConstraints.tightFor(width: 40, height: 40),
          ),
          const SizedBox(width: 4),
          Expanded(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                VoiceWaveform(
                  key: Key('voice-waveform-${file.fileId}'),
                  samples: waveform,
                  color: foreground,
                  progress: progress,
                  onSeek: hasLocalFile ? onSeek : null,
                ),
                const SizedBox(height: 2),
                Row(
                  children: [
                    Text(
                      duration,
                      key: Key('voice-duration-${file.fileId}'),
                      maxLines: 1,
                      style: Theme.of(context).textTheme.labelMedium?.copyWith(
                        color: foreground.withValues(alpha: 0.78),
                      ),
                    ),
                    const SizedBox(width: 8),
                    Expanded(
                      child: Align(
                        alignment: Alignment.centerRight,
                        child: FittedBox(
                          fit: BoxFit.scaleDown,
                          alignment: Alignment.centerRight,
                          child: timeAndStatus,
                        ),
                      ),
                    ),
                  ],
                ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}

String _formatDurationLabel({
  required int durationMillis,
  required bool active,
  required double progress,
}) {
  if (!active) {
    return _formatDuration(durationMillis);
  }
  final safeDurationMillis = durationMillis < 0 ? 0 : durationMillis;
  final elapsedMillis = (safeDurationMillis * progress.clamp(0.0, 1.0)).floor();
  return '${_formatElapsedDuration(elapsedMillis)} / '
      '${_formatDuration(safeDurationMillis)}';
}

String _formatDuration(int durationMillis) {
  final safeDurationMillis = durationMillis < 0 ? 0 : durationMillis;
  final seconds = (safeDurationMillis + 999) ~/ 1000;
  final minutes = seconds ~/ 60;
  final rest = seconds % 60;
  return '$minutes:${rest.toString().padLeft(2, '0')}';
}

String _formatElapsedDuration(int durationMillis) {
  final safeDurationMillis = durationMillis < 0 ? 0 : durationMillis;
  final seconds = safeDurationMillis ~/ 1000;
  final minutes = seconds ~/ 60;
  final rest = seconds % 60;
  return '$minutes:${rest.toString().padLeft(2, '0')}';
}
