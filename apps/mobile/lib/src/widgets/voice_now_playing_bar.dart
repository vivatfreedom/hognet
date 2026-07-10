import 'dart:async';

import 'package:flutter/material.dart';

import '../voice/voice_playback_controller.dart';

class VoiceNowPlayingHost extends StatelessWidget {
  const VoiceNowPlayingHost({
    super.key,
    required this.controller,
    required this.onOpenTrack,
  });

  final VoicePlaybackController controller;
  final ValueChanged<VoicePlaybackTrack> onOpenTrack;

  @override
  Widget build(BuildContext context) {
    return ValueListenableBuilder<VoicePlaybackState>(
      valueListenable: controller,
      builder: (context, state, _) {
        return VoiceNowPlayingBar(
          state: state,
          onPlayPause: controller.toggleActivePlayback,
          onChangeSpeed: controller.cycleSpeed,
          onClose: controller.stopAndHide,
          onOpenTrack: onOpenTrack,
        );
      },
    );
  }
}

class VoiceNowPlayingBar extends StatelessWidget {
  const VoiceNowPlayingBar({
    super.key,
    required this.state,
    required this.onPlayPause,
    required this.onChangeSpeed,
    required this.onClose,
    required this.onOpenTrack,
  });

  final VoicePlaybackState state;
  final Future<void> Function() onPlayPause;
  final Future<void> Function() onChangeSpeed;
  final Future<void> Function() onClose;
  final ValueChanged<VoicePlaybackTrack> onOpenTrack;

  @override
  Widget build(BuildContext context) {
    final track = state.track;
    if (track == null) {
      return const SizedBox.shrink();
    }

    final colorScheme = Theme.of(context).colorScheme;
    final textTheme = Theme.of(context).textTheme;
    final metadataColor = colorScheme.onSurfaceVariant;

    return Material(
      key: const Key('voice-now-playing-bar'),
      color: colorScheme.surfaceContainerHighest,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          SizedBox(
            height: 44,
            child: Row(
              children: [
                IconButton(
                  key: const Key('voice-now-playing-play-pause'),
                  tooltip: state.playing ? 'Pause voice' : 'Play voice',
                  onPressed: () => _runGuarded(onPlayPause),
                  padding: EdgeInsets.zero,
                  constraints: const BoxConstraints.tightFor(
                    width: 40,
                    height: 44,
                  ),
                  icon: Icon(
                    state.playing ? Icons.pause : Icons.play_arrow,
                    color: colorScheme.primary,
                  ),
                ),
                Expanded(
                  child: InkWell(
                    key: const Key('voice-now-playing-open-track'),
                    onTap: () => onOpenTrack(track),
                    child: Padding(
                      padding: const EdgeInsets.symmetric(vertical: 12),
                      child: Row(
                        children: [
                          Flexible(
                            child: Text(
                              track.contactDisplayName,
                              key: const Key('voice-now-playing-contact'),
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: textTheme.bodyMedium?.copyWith(
                                fontWeight: FontWeight.w700,
                              ),
                            ),
                          ),
                          const SizedBox(width: 8),
                          Flexible(
                            child: Text(
                              _formatMessageTime(
                                context,
                                track.messageCreatedAtMillis,
                              ),
                              key: const Key('voice-now-playing-time'),
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: textTheme.bodySmall?.copyWith(
                                color: metadataColor,
                              ),
                            ),
                          ),
                        ],
                      ),
                    ),
                  ),
                ),
                TextButton(
                  key: const Key('voice-now-playing-speed'),
                  onPressed: () => _runGuarded(onChangeSpeed),
                  style: TextButton.styleFrom(
                    foregroundColor: metadataColor,
                    minimumSize: const Size(44, 36),
                    padding: const EdgeInsets.symmetric(horizontal: 8),
                    tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                    textStyle: textTheme.labelMedium,
                  ),
                  child: Text(_formatSpeed(state.speed)),
                ),
                IconButton(
                  key: const Key('voice-now-playing-close'),
                  tooltip: 'Stop voice',
                  onPressed: () => _runGuarded(onClose),
                  icon: Icon(Icons.close, color: metadataColor),
                ),
              ],
            ),
          ),
          LinearProgressIndicator(
            key: const Key('voice-now-playing-progress'),
            value: state.progress,
            minHeight: 2,
            backgroundColor: colorScheme.outlineVariant,
          ),
        ],
      ),
    );
  }
}

void _runGuarded(Future<void> Function() action) {
  unawaited(action().catchError((_) {}));
}

String _formatMessageTime(BuildContext context, int createdAtMillis) {
  final createdAt = DateTime.fromMillisecondsSinceEpoch(createdAtMillis);
  final localizations = MaterialLocalizations.of(context);
  return '${localizations.formatShortDate(createdAt)} '
      '${localizations.formatTimeOfDay(TimeOfDay.fromDateTime(createdAt))}';
}

String _formatSpeed(double speed) {
  final normalized = speed <= 0 ? 1.0 : speed;
  if ((normalized - normalized.roundToDouble()).abs() < 0.01) {
    return '${normalized.round()}x';
  }
  return '${normalized.toStringAsFixed(1)}x';
}
