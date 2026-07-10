import 'package:flutter/material.dart';
import 'package:flutter_chat_core/flutter_chat_core.dart' as chat_core;
import 'package:provider/provider.dart';

import '../i18n/strings.g.dart';

enum VoiceRecordGestureMode { idle, holding, cancelling, locked }

const double _voiceActionSize = 56;
const double _voiceActionCircleSize = 54;
const double _voiceLockHintSize = 40;
const double _voiceStripHeight = 48;

class VoiceRecordingStrip extends StatelessWidget {
  const VoiceRecordingStrip({
    super.key,
    required this.elapsedMillis,
    required this.mode,
    required this.cancelProgress,
    required this.lockProgress,
    required this.onCancel,
  });

  final int elapsedMillis;
  final VoiceRecordGestureMode mode;
  final double cancelProgress;
  final double lockProgress;
  final VoidCallback? onCancel;

  @override
  Widget build(BuildContext context) {
    final chatTheme = context.watch<chat_core.ChatTheme>();
    final colors = Theme.of(context).colorScheme;
    final locked = mode == VoiceRecordGestureMode.locked;
    final cancelling = mode == VoiceRecordGestureMode.cancelling;
    final cancelArmed = cancelling && cancelProgress >= 1;
    final hint = locked
        ? context.t.cancel
        : cancelArmed
        ? context.t.voiceReleaseToCancel
        : lockProgress > 0
        ? context.t.voiceSwipeUpToLock
        : context.t.voiceSlideToCancel;
    final foreground = cancelArmed
        ? colors.error
        : locked
        ? colors.error
        : colors.onSurfaceVariant;
    final hintText = Text(
      hint,
      key: const Key('voice-recording-gesture-hint'),
      maxLines: 1,
      overflow: TextOverflow.ellipsis,
      style: chatTheme.typography.labelMedium.copyWith(
        color: foreground,
        fontWeight: cancelArmed || locked ? FontWeight.w700 : FontWeight.w500,
      ),
    );

    return SizedBox(
      key: const Key('voice-recording-strip'),
      height: _voiceStripHeight,
      child: DecoratedBox(
        decoration: BoxDecoration(
          color: chatTheme.colors.surfaceContainerHigh.withValues(alpha: 0.92),
          borderRadius: BorderRadius.circular(8),
        ),
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
          child: Row(
            children: [
              _RecordingPulseDot(color: colors.error),
              const SizedBox(width: 10),
              Text(
                _formatVoiceElapsed(elapsedMillis),
                style: chatTheme.typography.labelMedium.copyWith(
                  color: chatTheme.colors.onSurface,
                  fontFeatures: const [FontFeature.tabularFigures()],
                ),
              ),
              const SizedBox(width: 10),
              Expanded(
                child: locked && onCancel != null
                    ? GestureDetector(
                        key: const Key('voice-recording-cancel-locked'),
                        behavior: HitTestBehavior.opaque,
                        onTap: onCancel,
                        child: Align(
                          alignment: Alignment.centerLeft,
                          child: hintText,
                        ),
                      )
                    : hintText,
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _RecordingPulseDot extends StatefulWidget {
  const _RecordingPulseDot({required this.color});

  final Color color;

  @override
  State<_RecordingPulseDot> createState() => _RecordingPulseDotState();
}

class _RecordingPulseDotState extends State<_RecordingPulseDot>
    with SingleTickerProviderStateMixin {
  late final AnimationController _controller;
  late final Animation<double> _opacity;

  @override
  void initState() {
    super.initState();
    _controller = AnimationController(
      vsync: this,
      duration: const Duration(milliseconds: 780),
    )..repeat(reverse: true);
    _opacity = CurvedAnimation(parent: _controller, curve: Curves.easeInOut);
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return FadeTransition(
      key: const Key('voice-recording-pulse-dot'),
      opacity: Tween<double>(begin: 0.35, end: 1).animate(_opacity),
      child: DecoratedBox(
        decoration: BoxDecoration(color: widget.color, shape: BoxShape.circle),
        child: const SizedBox.square(dimension: 10),
      ),
    );
  }
}

class VoiceRecordGestureButton extends StatelessWidget {
  const VoiceRecordGestureButton({
    super.key,
    this.icon = Icons.mic,
    required this.mode,
    required this.lockProgress,
    required this.onPointerDown,
    required this.onPointerMove,
    required this.onPointerUp,
    required this.onPointerCancel,
  });

  final IconData icon;
  final VoiceRecordGestureMode mode;
  final double lockProgress;
  final PointerDownEventListener onPointerDown;
  final PointerMoveEventListener onPointerMove;
  final PointerUpEventListener onPointerUp;
  final PointerCancelEventListener onPointerCancel;

  @override
  Widget build(BuildContext context) {
    final chatTheme = context.watch<chat_core.ChatTheme>();
    final active = mode != VoiceRecordGestureMode.idle;

    return Listener(
      behavior: HitTestBehavior.opaque,
      onPointerDown: onPointerDown,
      onPointerMove: onPointerMove,
      onPointerUp: onPointerUp,
      onPointerCancel: onPointerCancel,
      child: SizedBox.square(
        dimension: _voiceActionSize,
        child: Stack(
          clipBehavior: Clip.none,
          alignment: Alignment.center,
          children: [
            if (active)
              Positioned(
                bottom: 58,
                child: VoiceLockGestureHint(progress: lockProgress),
              ),
            AnimatedContainer(
              duration: const Duration(milliseconds: 120),
              curve: Curves.easeOut,
              width: active ? _voiceActionCircleSize : 48,
              height: active ? _voiceActionCircleSize : 48,
              decoration: BoxDecoration(
                shape: BoxShape.circle,
                color: active ? chatTheme.colors.primary : Colors.transparent,
              ),
              child: Center(
                child: Icon(
                  icon,
                  color: active
                      ? chatTheme.colors.onPrimary
                      : chatTheme.colors.primary,
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class VoiceLockedSendButton extends StatelessWidget {
  const VoiceLockedSendButton({super.key, required this.onPressed});

  final VoidCallback onPressed;

  @override
  Widget build(BuildContext context) {
    return SizedBox.square(
      dimension: _voiceActionSize,
      child: Stack(
        clipBehavior: Clip.none,
        alignment: Alignment.center,
        children: [
          const Positioned(
            bottom: 58,
            child: VoiceLockGestureHint(progress: 1, locked: true),
          ),
          _VoiceRoundActionButton(icon: Icons.send, onPressed: onPressed),
        ],
      ),
    );
  }
}

class VoiceLockGestureHint extends StatelessWidget {
  const VoiceLockGestureHint({
    super.key,
    required this.progress,
    this.locked = false,
  });

  final double progress;
  final bool locked;

  @override
  Widget build(BuildContext context) {
    final chatTheme = context.watch<chat_core.ChatTheme>();
    final colors = Theme.of(context).colorScheme;
    final normalizedProgress = progress.clamp(0.0, 1.0);
    final emphasized = locked || normalizedProgress >= 1;

    final background = Color.lerp(
      colors.surfaceContainerHighest.withValues(alpha: 0.95),
      chatTheme.colors.primary,
      normalizedProgress,
    );

    return SizedBox.square(
      dimension: _voiceLockHintSize,
      child: AnimatedContainer(
        duration: const Duration(milliseconds: 120),
        curve: Curves.easeOut,
        key: const Key('voice-recording-lock-hint'),
        decoration: BoxDecoration(
          color: emphasized ? chatTheme.colors.primary : background,
          borderRadius: BorderRadius.circular(999),
          border: Border.all(
            color:
                Color.lerp(
                  colors.outlineVariant,
                  chatTheme.colors.primary,
                  normalizedProgress,
                ) ??
                colors.outlineVariant,
          ),
        ),
        child: Icon(
          emphasized ? Icons.lock : Icons.lock_open,
          size: 20,
          color: emphasized
              ? chatTheme.colors.onPrimary
              : Color.lerp(
                  colors.onSurfaceVariant,
                  chatTheme.colors.onPrimary,
                  normalizedProgress,
                ),
        ),
      ),
    );
  }
}

class _VoiceRoundActionButton extends StatelessWidget {
  const _VoiceRoundActionButton({required this.icon, required this.onPressed});

  final IconData icon;
  final VoidCallback onPressed;

  @override
  Widget build(BuildContext context) {
    final chatTheme = context.watch<chat_core.ChatTheme>();

    return SizedBox.square(
      dimension: _voiceActionCircleSize,
      child: DecoratedBox(
        decoration: BoxDecoration(
          shape: BoxShape.circle,
          color: chatTheme.colors.primary,
        ),
        child: IconButton(
          onPressed: onPressed,
          icon: Icon(icon, color: chatTheme.colors.onPrimary),
        ),
      ),
    );
  }
}

String _formatVoiceElapsed(int elapsedMillis) {
  final safeElapsedMillis = elapsedMillis < 0 ? 0 : elapsedMillis;
  final seconds = safeElapsedMillis ~/ 1000;
  final minutes = seconds ~/ 60;
  final rest = seconds % 60;
  return '$minutes:${rest.toString().padLeft(2, '0')}';
}
