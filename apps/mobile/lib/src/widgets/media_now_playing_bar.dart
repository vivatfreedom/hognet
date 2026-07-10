import 'dart:async';

import 'package:flutter/material.dart';

import '../media/media_playback_coordinator.dart';

class MediaNowPlayingHost extends StatelessWidget {
  const MediaNowPlayingHost({
    super.key,
    required this.controller,
    required this.onOpenItem,
  });

  final ChatMediaPlaybackCoordinator controller;
  final ValueChanged<MediaPlaybackItem> onOpenItem;

  @override
  Widget build(BuildContext context) {
    return ValueListenableBuilder<MediaPlaybackState>(
      valueListenable: controller,
      builder: (context, state, _) {
        return MediaNowPlayingBar(
          state: state,
          onPlayPause: controller.toggleActivePlayback,
          onChangeSpeed: controller.cycleSpeed,
          onClose: controller.stopAndHide,
          onOpenItem: onOpenItem,
        );
      },
    );
  }
}

class MediaNowPlayingBar extends StatelessWidget {
  const MediaNowPlayingBar({
    super.key,
    required this.state,
    required this.onPlayPause,
    required this.onChangeSpeed,
    required this.onClose,
    required this.onOpenItem,
  });

  final MediaPlaybackState state;
  final Future<void> Function() onPlayPause;
  final Future<void> Function() onChangeSpeed;
  final Future<void> Function() onClose;
  final ValueChanged<MediaPlaybackItem> onOpenItem;

  @override
  Widget build(BuildContext context) {
    final item = state.item;
    if (item == null) {
      return const SizedBox.shrink();
    }

    final colorScheme = Theme.of(context).colorScheme;
    final textTheme = Theme.of(context).textTheme;
    final metadataColor = colorScheme.onSurfaceVariant;

    return Material(
      key: const Key('media-now-playing-bar'),
      color: colorScheme.surfaceContainerHighest,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          SizedBox(
            height: 44,
            child: Row(
              children: [
                IconButton(
                  key: const Key('media-now-playing-play-pause'),
                  tooltip: state.playing ? 'Pause media' : 'Play media',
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
                    key: const Key('media-now-playing-open-item'),
                    onTap: () => onOpenItem(item),
                    child: Padding(
                      padding: const EdgeInsets.symmetric(vertical: 12),
                      child: Row(
                        children: [
                          Flexible(
                            child: Text(
                              item.contactDisplayName,
                              key: const Key('media-now-playing-contact'),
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
                                item.messageCreatedAtMillis,
                              ),
                              key: const Key('media-now-playing-time'),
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
                  key: const Key('media-now-playing-speed'),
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
                  key: const Key('media-now-playing-close'),
                  tooltip: 'Stop media',
                  onPressed: () => _runGuarded(onClose),
                  icon: Icon(Icons.close, color: metadataColor),
                ),
              ],
            ),
          ),
          LinearProgressIndicator(
            key: const Key('media-now-playing-progress'),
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
