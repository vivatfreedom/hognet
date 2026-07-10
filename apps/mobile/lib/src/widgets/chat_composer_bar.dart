import 'dart:async';
import 'dart:io';
import 'dart:ui';

import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_chat_core/flutter_chat_core.dart' as chat_core;
import 'package:flutter_chat_ui/flutter_chat_ui.dart' as chat_ui;
import 'package:provider/provider.dart';

import '../attachment_file_service.dart';
import '../app_settings.dart';
import '../hognet_api.dart';
import '../i18n/strings.g.dart';
import 'chat_attachment_menu.dart';
import 'message_reply_preview.dart';
import 'voice_recording_composer_widgets.dart';

const double _voiceGestureDeadZone = 24;
const double _voiceCancelThreshold = 96;
const double _voiceLockThreshold = 64;
const Duration _recordModeToggleThreshold = Duration(milliseconds: 180);
const Duration _recordModeHintDuration = Duration(seconds: 2);

class ChatComposerBar extends StatefulWidget {
  const ChatComposerBar({
    super.key,
    required this.onPickAttachment,
    required this.onPasteAttachments,
    required this.onShareContact,
    required this.pendingAttachments,
    required this.onRemovePendingAttachment,
    required this.onOpenPendingAttachment,
    required this.onSubmit,
    this.textController,
    this.focusNode,
    this.sendOnEnter = true,
    this.reply,
    this.replyAuthorLabel,
    this.onCancelReply,
    this.editingMessage,
    this.onCancelEdit,
    this.onRequestEditLastMessage,
    this.preferredRecordMode = ComposerRecordMode.voice,
    this.onPreferredRecordModeChanged,
    this.voiceRecordingAvailable = false,
    this.voiceRecordingInProgress = false,
    this.voiceElapsedMillis = 0,
    this.voiceWaveform = const [],
    this.onStartVoiceRecording,
    this.onStopVoiceRecording,
    this.onCancelVoiceRecording,
    this.videoRecordingAvailable = false,
    this.videoRecordingInProgress = false,
    this.videoElapsedMillis = 0,
    this.onStartVideoRecording,
    this.onStopVideoRecording,
    this.onCancelVideoRecording,
  });

  final AttachmentPickHandler onPickAttachment;
  final FutureOr<void> Function() onPasteAttachments;
  final VoidCallback onShareContact;
  final List<PickedAttachment> pendingAttachments;
  final ValueChanged<PickedAttachment> onRemovePendingAttachment;
  final ValueChanged<PickedAttachment> onOpenPendingAttachment;
  final ValueChanged<String> onSubmit;
  final TextEditingController? textController;
  final FocusNode? focusNode;
  final bool sendOnEnter;
  final ChatReplySummary? reply;
  final String? replyAuthorLabel;
  final VoidCallback? onCancelReply;
  final ChatMessageSummary? editingMessage;
  final VoidCallback? onCancelEdit;
  final Future<void> Function()? onRequestEditLastMessage;
  final ComposerRecordMode preferredRecordMode;
  final Future<void> Function(ComposerRecordMode mode)?
  onPreferredRecordModeChanged;
  final bool voiceRecordingAvailable;
  final bool voiceRecordingInProgress;
  final int voiceElapsedMillis;
  final List<int> voiceWaveform;
  final Future<void> Function()? onStartVoiceRecording;
  final Future<void> Function()? onStopVoiceRecording;
  final Future<void> Function()? onCancelVoiceRecording;
  final bool videoRecordingAvailable;
  final bool videoRecordingInProgress;
  final int videoElapsedMillis;
  final Future<void> Function()? onStartVideoRecording;
  final Future<void> Function()? onStopVideoRecording;
  final Future<void> Function()? onCancelVideoRecording;

  @override
  State<ChatComposerBar> createState() => _ChatComposerBarState();
}

class _ChatComposerBarState extends State<ChatComposerBar> {
  final _key = GlobalKey();
  late TextEditingController _textController;
  late bool _ownsTextController;
  late FocusNode _focusNode;
  late bool _ownsFocusNode;
  final _hasText = ValueNotifier(false);
  int? _voicePointer;
  Offset? _voicePointerStart;
  Timer? _recordHoldTimer;
  ComposerRecordMode? _activeRecordMode;
  bool _recordingStarted = false;
  VoiceRecordGestureMode _voiceMode = VoiceRecordGestureMode.idle;
  double _voiceCancelProgress = 0;
  double _voiceLockProgress = 0;
  String? _recordModeHintText;
  Timer? _recordModeHintTimer;

  @override
  void initState() {
    super.initState();
    _ownsTextController = widget.textController == null;
    _textController = widget.textController ?? TextEditingController();
    _ownsFocusNode = widget.focusNode == null;
    _focusNode = widget.focusNode ?? FocusNode();
    _focusNode.onKeyEvent = _handleKeyEvent;
    _textController.addListener(_handleTextChanged);
    WidgetsBinding.instance.addPostFrameCallback((_) => _measure());
  }

  @override
  void didUpdateWidget(covariant ChatComposerBar oldWidget) {
    super.didUpdateWidget(oldWidget);

    if (oldWidget.textController != widget.textController) {
      _textController.removeListener(_handleTextChanged);
      if (_ownsTextController) {
        _textController.dispose();
      }

      _ownsTextController = widget.textController == null;
      _textController = widget.textController ?? TextEditingController();
      _textController.addListener(_handleTextChanged);
      _handleTextChanged();
    }

    if (oldWidget.focusNode != widget.focusNode) {
      _focusNode.onKeyEvent = null;
      if (_ownsFocusNode) {
        _focusNode.dispose();
      }

      _ownsFocusNode = widget.focusNode == null;
      _focusNode = widget.focusNode ?? FocusNode();
      _focusNode.onKeyEvent = _handleKeyEvent;
    }

    if (oldWidget.reply?.messageId != widget.reply?.messageId ||
        oldWidget.editingMessage?.messageId !=
            widget.editingMessage?.messageId) {
      WidgetsBinding.instance.addPostFrameCallback((_) => _measure());
    }
    if (oldWidget.pendingAttachments.length !=
        widget.pendingAttachments.length) {
      WidgetsBinding.instance.addPostFrameCallback((_) => _measure());
    }
    if (oldWidget.voiceRecordingInProgress &&
        !widget.voiceRecordingInProgress) {
      _clearVoiceGestureState();
    }
    if (oldWidget.videoRecordingInProgress &&
        !widget.videoRecordingInProgress) {
      _clearVoiceGestureState();
    }
    if (oldWidget.voiceRecordingAvailable && !widget.voiceRecordingAvailable) {
      _clearVoiceGestureState();
    }
    if (oldWidget.videoRecordingAvailable && !widget.videoRecordingAvailable) {
      _clearVoiceGestureState();
    }
  }

  @override
  void dispose() {
    _textController.removeListener(_handleTextChanged);
    if (_ownsTextController) {
      _textController.dispose();
    }
    _focusNode.onKeyEvent = null;
    if (_ownsFocusNode) {
      _focusNode.dispose();
    }
    if (_voiceMode != VoiceRecordGestureMode.idle &&
        (widget.voiceRecordingInProgress || widget.videoRecordingInProgress)) {
      final cancel = _cancelRecordCallback(_activeRecordMode);
      if (cancel != null) {
        unawaited(cancel());
      }
    }
    _recordHoldTimer?.cancel();
    _recordModeHintTimer?.cancel();
    _hasText.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final chatTheme = context.watch<chat_core.ChatTheme>();
    final bottomSafeArea = MediaQuery.paddingOf(context).bottom;
    final surface = chatTheme.colors.surfaceContainerLow;
    final composerBackground = surface.withValues(alpha: 0.9);
    final fieldFill = chatTheme.colors.surfaceContainerHigh;
    final effectiveRecordMode = _effectiveRecordMode;
    final showVoiceRecordingStrip =
        widget.voiceRecordingInProgress ||
        widget.videoRecordingInProgress ||
        _voiceMode != VoiceRecordGestureMode.idle;
    final stripRecordMode =
        _activeRecordMode ??
        (widget.videoRecordingInProgress
            ? ComposerRecordMode.video
            : ComposerRecordMode.voice);

    final content = Container(
      key: _key,
      child: Padding(
        padding: EdgeInsets.fromLTRB(0, 8, 8, 8 + bottomSafeArea),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            if (widget.editingMessage case final editingMessage?) ...[
              Padding(
                padding: const EdgeInsets.fromLTRB(56, 0, 56, 8),
                child: _EditModeStrip(
                  key: Key(
                    'chat-composer-edit-strip-${editingMessage.messageId}',
                  ),
                  messageId: editingMessage.messageId,
                  previewText: _editPreviewText(editingMessage),
                  onCancel: widget.onCancelEdit,
                ),
              ),
            ],
            if (widget.reply case final reply?) ...[
              Padding(
                padding: const EdgeInsets.fromLTRB(56, 0, 56, 8),
                child: MessageReplyPreview(
                  key: Key('reply-composer-preview-${reply.messageId}'),
                  reply: reply,
                  authorLabel: widget.replyAuthorLabel ?? reply.authorUserId,
                  onCancel: widget.onCancelReply,
                ),
              ),
            ],
            if (widget.pendingAttachments.isNotEmpty) ...[
              Padding(
                padding: const EdgeInsets.fromLTRB(56, 0, 56, 8),
                child: _PendingAttachmentsPreview(
                  attachments: widget.pendingAttachments,
                  onRemove: widget.onRemovePendingAttachment,
                  onOpen: widget.onOpenPendingAttachment,
                ),
              ),
            ],
            Row(
              children: [
                ChatAttachmentMenu(
                  onPick: widget.onPickAttachment,
                  onShareContact: widget.onShareContact,
                  enabled:
                      widget.editingMessage == null && !showVoiceRecordingStrip,
                ),
                const SizedBox(width: 8),
                Expanded(
                  child: showVoiceRecordingStrip
                      ? VoiceRecordingStrip(
                          elapsedMillis:
                              stripRecordMode == ComposerRecordMode.video
                              ? widget.videoElapsedMillis
                              : widget.voiceElapsedMillis,
                          mode: _voiceMode,
                          cancelProgress: _voiceCancelProgress,
                          lockProgress: _voiceLockProgress,
                          onCancel: _voiceMode == VoiceRecordGestureMode.locked
                              ? _cancelLockedVoiceRecording
                              : null,
                        )
                      : TextField(
                          key: const Key('chat-composer-field'),
                          controller: _textController,
                          focusNode: _focusNode,
                          minLines: 1,
                          maxLines: 3,
                          textInputAction: TextInputAction.newline,
                          textCapitalization: TextCapitalization.sentences,
                          style: chatTheme.typography.bodyMedium.copyWith(
                            color: chatTheme.colors.onSurface,
                          ),
                          decoration: InputDecoration(
                            hintText: context.t.writeMessage,
                            border: const OutlineInputBorder(
                              borderSide: BorderSide.none,
                              borderRadius: BorderRadius.all(
                                Radius.circular(8),
                              ),
                            ),
                            filled: true,
                            fillColor: fieldFill.withValues(alpha: 0.8),
                          ),
                          onTapOutside: (_) {},
                          onSubmitted: _submit,
                        ),
                ),
                const SizedBox(width: 8),
                ValueListenableBuilder<bool>(
                  valueListenable: _hasText,
                  builder: (context, hasText, _) {
                    final voiceLocked =
                        _voiceMode == VoiceRecordGestureMode.locked;
                    final canSend =
                        hasText ||
                        widget.pendingAttachments.isNotEmpty ||
                        widget.editingMessage?.fileTransfer != null ||
                        voiceLocked;
                    if (voiceLocked) {
                      return VoiceLockedSendButton(
                        key: const Key('chat-send-voice-button'),
                        onPressed: _finishLockedVoiceRecording,
                      );
                    }

                    if (!canSend && effectiveRecordMode != null) {
                      final recordButton = VoiceRecordGestureButton(
                        key: Key(
                          effectiveRecordMode == ComposerRecordMode.video
                              ? 'chat-video-button'
                              : 'chat-voice-button',
                        ),
                        icon: effectiveRecordMode == ComposerRecordMode.video
                            ? Icons.videocam
                            : Icons.mic,
                        mode: _voiceMode,
                        lockProgress: _voiceLockProgress,
                        onPointerDown: _handleVoicePointerDown,
                        onPointerMove: _handleVoicePointerMove,
                        onPointerUp: _handleVoicePointerUp,
                        onPointerCancel: _handleVoicePointerCancel,
                      );

                      return KeyedSubtree(
                        key: const Key('chat-record-button'),
                        child: recordButton,
                      );
                    }

                    return IconButton(
                      key: const Key('chat-send-button'),
                      onPressed: canSend
                          ? () => _submit(_textController.text)
                          : null,
                      icon: const Icon(Icons.send),
                    );
                  },
                ),
              ],
            ),
          ],
        ),
      ),
    );

    return Positioned(
      left: 0,
      right: 0,
      bottom: 0,
      child: Stack(
        clipBehavior: Clip.none,
        children: [
          Positioned.fill(
            child: ClipRect(
              child: BackdropFilter(
                filter: ImageFilter.blur(sigmaX: 20, sigmaY: 20),
                child: ColoredBox(color: composerBackground),
              ),
            ),
          ),
          if (_recordModeHintText case final hintText?)
            Positioned(
              right: 8,
              bottom: bottomSafeArea + 66,
              child: _RecordModeHintBubble(text: hintText),
            ),
          content,
        ],
      ),
    );
  }

  KeyEventResult _handleKeyEvent(FocusNode node, KeyEvent event) {
    if (event is KeyDownEvent &&
        event.logicalKey == LogicalKeyboardKey.escape &&
        widget.editingMessage != null) {
      widget.onCancelEdit?.call();
      return KeyEventResult.handled;
    }

    if (event is KeyDownEvent &&
        event.logicalKey == LogicalKeyboardKey.arrowUp &&
        _isDesktopPlatform(defaultTargetPlatform) &&
        _textController.text.trim().isEmpty &&
        widget.reply == null &&
        widget.pendingAttachments.isEmpty &&
        widget.editingMessage == null) {
      final requestEditLastMessage = widget.onRequestEditLastMessage;
      if (requestEditLastMessage != null) {
        unawaited(requestEditLastMessage());
        return KeyEventResult.handled;
      }
    }

    if (event is KeyDownEvent &&
        event.logicalKey == LogicalKeyboardKey.keyV &&
        widget.editingMessage == null &&
        (HardwareKeyboard.instance.isControlPressed ||
            HardwareKeyboard.instance.isMetaPressed)) {
      unawaited(Future<void>.sync(widget.onPasteAttachments));
      return KeyEventResult.ignored;
    }

    if (event is KeyDownEvent &&
        event.logicalKey == LogicalKeyboardKey.enter &&
        (widget.sendOnEnter ^ HardwareKeyboard.instance.isShiftPressed)) {
      _submit(_textController.text);
      return KeyEventResult.handled;
    }

    return KeyEventResult.ignored;
  }

  void _handleTextChanged() {
    _hasText.value = _textController.text.trim().isNotEmpty;
    WidgetsBinding.instance.addPostFrameCallback((_) => _measure());
  }

  void _submit(String text) {
    final trimmed = text.trim();
    final editingFileCaption = widget.editingMessage?.fileTransfer != null;
    if (trimmed.isEmpty &&
        widget.pendingAttachments.isEmpty &&
        !editingFileCaption) {
      return;
    }

    widget.onSubmit(text);
    if (widget.editingMessage != null) {
      return;
    }

    _textController.clear();
    _measure();
  }

  void _measure() {
    if (!mounted) {
      return;
    }

    final renderBox = _key.currentContext?.findRenderObject() as RenderBox?;
    if (renderBox == null) {
      return;
    }

    context.read<chat_ui.ComposerHeightNotifier>().setHeight(
      renderBox.size.height - MediaQuery.paddingOf(context).bottom,
    );
  }

  void _handleVoicePointerDown(PointerDownEvent event) {
    final recordMode = _effectiveRecordMode;
    if (_voicePointer != null || recordMode == null) {
      return;
    }

    _voicePointer = event.pointer;
    _voicePointerStart = event.position;
    _activeRecordMode = recordMode;
    _recordingStarted = false;
    final delayRecordingStart = _bothRecordModesAvailable;
    _voiceMode = delayRecordingStart
        ? VoiceRecordGestureMode.idle
        : VoiceRecordGestureMode.holding;
    _voiceCancelProgress = 0;
    _voiceLockProgress = 0;
    setState(() {});
    if (delayRecordingStart) {
      _recordHoldTimer?.cancel();
      _recordHoldTimer = Timer(_recordModeToggleThreshold, () {
        if (!mounted || _voicePointer != event.pointer || _recordingStarted) {
          return;
        }
        _startActiveRecordGesture();
      });
    } else {
      _startActiveRecordGesture();
    }
  }

  void _handleVoicePointerMove(PointerMoveEvent event) {
    if (event.pointer != _voicePointer ||
        _voiceMode == VoiceRecordGestureMode.locked) {
      return;
    }

    final start = _voicePointerStart;
    if (start == null) {
      return;
    }

    final delta = event.position - start;
    final leftDrag = _positiveDistance(-delta.dx);
    final upDrag = _positiveDistance(-delta.dy);
    final horizontalIntent =
        leftDrag > _voiceGestureDeadZone && leftDrag > upDrag * 1.15;
    final verticalIntent =
        upDrag > _voiceGestureDeadZone && upDrag > leftDrag * 1.15;

    if (!_recordingStarted) {
      if (_bothRecordModesAvailable) {
        if (horizontalIntent || verticalIntent) {
          _startActiveRecordGesture();
        } else {
          return;
        }
      } else {
        _startActiveRecordGesture();
      }
    }

    if (verticalIntent && upDrag >= _voiceLockThreshold) {
      _voicePointer = null;
      _voiceMode = VoiceRecordGestureMode.locked;
      _voiceCancelProgress = 0;
      _voiceLockProgress = 1;
      HapticFeedback.mediumImpact();
      setState(() {});
      return;
    }

    final cancelProgress = horizontalIntent
        ? _unitProgress(leftDrag, _voiceCancelThreshold)
        : 0.0;
    final lockProgress = verticalIntent
        ? _unitProgress(upDrag, _voiceLockThreshold)
        : 0.0;
    final nextMode = horizontalIntent
        ? VoiceRecordGestureMode.cancelling
        : VoiceRecordGestureMode.holding;

    if (_voiceMode != nextMode ||
        _voiceCancelProgress != cancelProgress ||
        _voiceLockProgress != lockProgress) {
      _voiceMode = nextMode;
      _voiceCancelProgress = cancelProgress;
      _voiceLockProgress = lockProgress;
      setState(() {});
    }
  }

  void _handleVoicePointerUp(PointerUpEvent event) {
    if (event.pointer != _voicePointer) {
      return;
    }

    if (!_recordingStarted) {
      final recordMode = _activeRecordMode;
      _clearVoiceGestureState();
      setState(() {});
      unawaited(_togglePreferredRecordMode(recordMode));
      return;
    }

    final shouldCancel =
        _voiceMode == VoiceRecordGestureMode.cancelling &&
        _voiceCancelProgress >= 1;
    final recordMode = _activeRecordMode;
    _clearVoiceGestureState();
    setState(() {});

    if (shouldCancel) {
      HapticFeedback.mediumImpact();
      final cancel = _cancelRecordCallback(recordMode);
      if (cancel != null) {
        unawaited(cancel());
      }
      return;
    }

    final stop = _stopRecordCallback(recordMode);
    if (stop != null) {
      unawaited(stop());
    }
  }

  void _handleVoicePointerCancel(PointerCancelEvent event) {
    if (event.pointer != _voicePointer) {
      return;
    }

    final recordMode = _activeRecordMode;
    final recordingStarted = _recordingStarted;
    _clearVoiceGestureState();
    setState(() {});
    final cancel = _cancelRecordCallback(recordMode);
    if (recordingStarted && cancel != null) {
      unawaited(cancel());
    }
  }

  void _finishLockedVoiceRecording() {
    if (_voiceMode != VoiceRecordGestureMode.locked) {
      return;
    }

    final recordMode = _activeRecordMode;
    _clearVoiceGestureState();
    setState(() {});
    final stop = _stopRecordCallback(recordMode);
    if (stop != null) {
      unawaited(stop());
    }
  }

  void _cancelLockedVoiceRecording() {
    if (_voiceMode != VoiceRecordGestureMode.locked) {
      return;
    }

    final recordMode = _activeRecordMode;
    _clearVoiceGestureState();
    setState(() {});
    final cancel = _cancelRecordCallback(recordMode);
    if (cancel != null) {
      unawaited(cancel());
    }
  }

  void _startActiveRecordGesture() {
    _hideRecordModeHint();
    final recordMode = _activeRecordMode;
    final start = _startRecordCallback(recordMode);
    if (recordMode == null || start == null) {
      return;
    }

    _recordHoldTimer?.cancel();
    _recordHoldTimer = null;
    _recordingStarted = true;
    _voiceMode = VoiceRecordGestureMode.holding;
    HapticFeedback.lightImpact();
    setState(() {});
    unawaited(start());
  }

  Future<void> _togglePreferredRecordMode(
    ComposerRecordMode? recordMode,
  ) async {
    if (!_bothRecordModesAvailable || recordMode == null) {
      return;
    }

    final nextMode = recordMode == ComposerRecordMode.video
        ? ComposerRecordMode.voice
        : ComposerRecordMode.video;
    try {
      await widget.onPreferredRecordModeChanged?.call(nextMode);
      if (mounted) {
        _showRecordModeHint(
          nextMode == ComposerRecordMode.video
              ? context.t.recordVideoHint
              : context.t.recordVoiceHint,
        );
      }
    } catch (_) {
      // Preference writes are best-effort from the composer gesture path.
      // The parent remains the source of truth and can rebuild with old state.
    }
  }

  void _showRecordModeHint(String hint) {
    _recordModeHintTimer?.cancel();
    setState(() => _recordModeHintText = hint);
    _recordModeHintTimer = Timer(_recordModeHintDuration, () {
      if (mounted) {
        setState(() => _recordModeHintText = null);
      }
    });
  }

  void _hideRecordModeHint() {
    _recordModeHintTimer?.cancel();
    _recordModeHintTimer = null;
    if (_recordModeHintText != null && mounted) {
      setState(() => _recordModeHintText = null);
    }
  }

  void _clearVoiceGestureState() {
    _recordHoldTimer?.cancel();
    _recordHoldTimer = null;
    _voicePointer = null;
    _voicePointerStart = null;
    _activeRecordMode = null;
    _recordingStarted = false;
    _voiceMode = VoiceRecordGestureMode.idle;
    _voiceCancelProgress = 0;
    _voiceLockProgress = 0;
  }

  ComposerRecordMode? get _effectiveRecordMode {
    if (widget.preferredRecordMode == ComposerRecordMode.video &&
        widget.videoRecordingAvailable &&
        widget.onStartVideoRecording != null) {
      return ComposerRecordMode.video;
    }
    if (widget.preferredRecordMode == ComposerRecordMode.voice &&
        widget.voiceRecordingAvailable &&
        widget.onStartVoiceRecording != null) {
      return ComposerRecordMode.voice;
    }
    if (widget.voiceRecordingAvailable &&
        widget.onStartVoiceRecording != null) {
      return ComposerRecordMode.voice;
    }
    if (widget.videoRecordingAvailable &&
        widget.onStartVideoRecording != null) {
      return ComposerRecordMode.video;
    }
    return null;
  }

  bool get _bothRecordModesAvailable =>
      widget.voiceRecordingAvailable &&
      widget.videoRecordingAvailable &&
      widget.onStartVoiceRecording != null &&
      widget.onStartVideoRecording != null;

  Future<void> Function()? _startRecordCallback(ComposerRecordMode? mode) {
    return switch (mode) {
      ComposerRecordMode.voice => widget.onStartVoiceRecording,
      ComposerRecordMode.video => widget.onStartVideoRecording,
      null => null,
    };
  }

  Future<void> Function()? _stopRecordCallback(ComposerRecordMode? mode) {
    return switch (mode) {
      ComposerRecordMode.voice => widget.onStopVoiceRecording,
      ComposerRecordMode.video => widget.onStopVideoRecording,
      null => null,
    };
  }

  Future<void> Function()? _cancelRecordCallback(ComposerRecordMode? mode) {
    return switch (mode) {
      ComposerRecordMode.voice => widget.onCancelVoiceRecording,
      ComposerRecordMode.video => widget.onCancelVideoRecording,
      null => null,
    };
  }
}

class _RecordModeHintBubble extends StatelessWidget {
  const _RecordModeHintBubble({required this.text});

  final String text;

  @override
  Widget build(BuildContext context) {
    final chatTheme = context.watch<chat_core.ChatTheme>();
    final colors = Theme.of(context).colorScheme;

    return ConstrainedBox(
      constraints: const BoxConstraints(maxWidth: 340),
      child: DecoratedBox(
        decoration: BoxDecoration(
          color: colors.inverseSurface.withValues(alpha: 0.92),
          borderRadius: BorderRadius.circular(8),
          boxShadow: [
            BoxShadow(
              color: Colors.black.withValues(alpha: 0.22),
              blurRadius: 12,
              offset: const Offset(0, 4),
            ),
          ],
        ),
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
          child: Text(
            text,
            maxLines: 2,
            overflow: TextOverflow.ellipsis,
            style: chatTheme.typography.bodyMedium.copyWith(
              color: colors.onInverseSurface,
            ),
          ),
        ),
      ),
    );
  }
}

String _editPreviewText(ChatMessageSummary message) {
  final transfer = message.fileTransfer;
  if (transfer != null) {
    return transfer.caption ?? '';
  }

  return message.text;
}

class _EditModeStrip extends StatelessWidget {
  const _EditModeStrip({
    super.key,
    required this.messageId,
    required this.previewText,
    required this.onCancel,
  });

  final String messageId;
  final String previewText;
  final VoidCallback? onCancel;

  @override
  Widget build(BuildContext context) {
    final chatTheme = context.watch<chat_core.ChatTheme>();
    final materialColors = Theme.of(context).colorScheme;
    final normalizedPreview = previewText
        .split(RegExp(r'\s+'))
        .join(' ')
        .trim();

    return DecoratedBox(
      decoration: BoxDecoration(
        color: chatTheme.colors.surfaceContainerHigh.withValues(alpha: 0.9),
        border: Border.all(color: materialColors.outlineVariant),
        borderRadius: BorderRadius.circular(8),
      ),
      child: Padding(
        padding: const EdgeInsets.fromLTRB(10, 6, 4, 6),
        child: Row(
          children: [
            Icon(
              Icons.edit_outlined,
              size: 18,
              color: chatTheme.colors.primary,
            ),
            const SizedBox(width: 8),
            Expanded(
              child: Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    context.t.editingMessage,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: chatTheme.typography.bodyMedium.copyWith(
                      color: chatTheme.colors.primary,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                  if (normalizedPreview.isNotEmpty) ...[
                    const SizedBox(height: 2),
                    Text(
                      key: Key('chat-composer-edit-preview-$messageId'),
                      normalizedPreview,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: chatTheme.typography.bodySmall.copyWith(
                        color: materialColors.onSurfaceVariant,
                      ),
                    ),
                  ],
                ],
              ),
            ),
            IconButton(
              key: Key('chat-composer-cancel-edit-$messageId'),
              tooltip: MaterialLocalizations.of(context).closeButtonTooltip,
              onPressed: onCancel,
              icon: const Icon(Icons.close, size: 18),
              visualDensity: VisualDensity.compact,
            ),
          ],
        ),
      ),
    );
  }
}

class _PendingAttachmentsPreview extends StatelessWidget {
  const _PendingAttachmentsPreview({
    required this.attachments,
    required this.onRemove,
    required this.onOpen,
  });

  final List<PickedAttachment> attachments;
  final ValueChanged<PickedAttachment> onRemove;
  final ValueChanged<PickedAttachment> onOpen;

  @override
  Widget build(BuildContext context) {
    return SingleChildScrollView(
      scrollDirection: Axis.horizontal,
      child: Row(
        children: [
          for (final entry in attachments.indexed) ...[
            _PendingAttachmentChip(
              key: Key('pending-attachment-${entry.$1}'),
              attachment: entry.$2,
              onRemove: () => onRemove(entry.$2),
              onOpen: () => onOpen(entry.$2),
            ),
            if (entry.$1 != attachments.length - 1) const SizedBox(width: 8),
          ],
        ],
      ),
    );
  }
}

double _positiveDistance(double value) {
  return value > 0 ? value : 0;
}

double _unitProgress(double value, double threshold) {
  if (threshold <= 0) {
    return 1;
  }

  final progress = value / threshold;
  if (progress <= 0) {
    return 0;
  }
  if (progress >= 1) {
    return 1;
  }
  return progress;
}

bool _isDesktopPlatform(TargetPlatform platform) {
  return switch (platform) {
    TargetPlatform.linux ||
    TargetPlatform.macOS ||
    TargetPlatform.windows => true,
    TargetPlatform.android ||
    TargetPlatform.fuchsia ||
    TargetPlatform.iOS => false,
  };
}

class _PendingAttachmentChip extends StatelessWidget {
  const _PendingAttachmentChip({
    super.key,
    required this.attachment,
    required this.onRemove,
    required this.onOpen,
  });

  final PickedAttachment attachment;
  final VoidCallback onRemove;
  final VoidCallback onOpen;

  @override
  Widget build(BuildContext context) {
    final chatTheme = context.watch<chat_core.ChatTheme>();
    final materialColors = Theme.of(context).colorScheme;
    final canPreview = _canPreview;
    final thumbnail = _thumbnail(chatTheme, canPreview: canPreview);

    return ConstrainedBox(
      constraints: const BoxConstraints(maxWidth: 260),
      child: DecoratedBox(
        decoration: BoxDecoration(
          color: chatTheme.colors.surfaceContainerHigh.withValues(alpha: 0.9),
          border: Border.all(color: materialColors.outlineVariant),
          borderRadius: BorderRadius.circular(8),
        ),
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 6),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              if (canPreview)
                InkWell(
                  key: Key('pending-attachment-preview-${attachment.fileName}'),
                  onTap: onOpen,
                  borderRadius: BorderRadius.circular(6),
                  child: thumbnail,
                )
              else
                thumbnail,
              const SizedBox(width: 8),
              Flexible(
                child: Text(
                  attachment.fileName,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: chatTheme.typography.bodyMedium.copyWith(
                    color: chatTheme.colors.onSurface,
                  ),
                ),
              ),
              const SizedBox(width: 4),
              IconButton(
                key: Key('remove-pending-attachment-${attachment.fileName}'),
                tooltip: MaterialLocalizations.of(context).closeButtonTooltip,
                onPressed: onRemove,
                icon: const Icon(Icons.close, size: 18),
                visualDensity: VisualDensity.compact,
              ),
            ],
          ),
        ),
      ),
    );
  }

  bool get _canPreview =>
      attachment.presentation == 'image' && File(attachment.path).existsSync();

  Widget _thumbnail(chat_core.ChatTheme chatTheme, {required bool canPreview}) {
    if (canPreview) {
      return ClipRRect(
        borderRadius: BorderRadius.circular(6),
        child: Image.file(
          File(attachment.path),
          width: 36,
          height: 36,
          fit: BoxFit.cover,
          errorBuilder: (_, _, _) => _fileIcon(chatTheme),
        ),
      );
    }

    return _fileIcon(chatTheme);
  }

  Widget _fileIcon(chat_core.ChatTheme chatTheme) {
    return Icon(
      Icons.insert_drive_file_outlined,
      color: chatTheme.colors.primary,
    );
  }
}
