import 'dart:async';
import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_chat_core/flutter_chat_core.dart' as chat_core;
import 'package:flutter_chat_ui/flutter_chat_ui.dart' as chat_ui;
import 'package:url_launcher/url_launcher.dart';

import '../app_settings.dart';
import '../attachment_file_service.dart';
import '../chat/chat_polling_controller.dart';
import '../hognet_api.dart';
import '../i18n/strings.g.dart';
import '../media/media_playback_coordinator.dart';
import '../video_note/video_note_playback_service.dart';
import '../video_note/video_note_recording_service.dart';
import '../voice/voice_playback_controller.dart';
import '../voice/voice_recording_service.dart';
import '../widgets/call_event_row.dart';
import '../widgets/chat_composer_bar.dart';
import '../widgets/contact_avatar.dart';
import '../widgets/contact_code_card.dart';
import '../widgets/contact_presence_label.dart';
import '../widgets/chat_drop_region.dart';
import '../widgets/delete_snap_effect.dart';
import '../widgets/file_transfer_card.dart';
import '../widgets/linkified_text_message.dart';
import '../widgets/message_context_menu.dart';
import '../widgets/message_forward_header.dart';
import '../widgets/message_box.dart';
import '../widgets/message_reaction_chips.dart';
import '../widgets/message_reply_preview.dart';
import '../widgets/media_viewport_visibility.dart';
import '../widgets/photo_viewer_screen.dart';
import '../widgets/video_note_inline_preview.dart';
import '../widgets/video_note_preview_policy.dart';
import '../widgets/video_note_preview_visibility.dart';
import '../widgets/video_note_recording_overlay.dart';

const double _highlightedMessageViewportOffset = 160;
typedef ChatMessageForwarder =
    Future<FileUploadTask?> Function(
      ContactSummary sourceContact,
      ChatMessageSummary sourceMessage,
    );
typedef ChatMessageTextEditor =
    Future<ChatMessageSummary> Function(
      ContactSummary contact,
      String targetMessageId,
      String text,
    );
typedef FileOfferCaptionEditor =
    Future<ChatMessageSummary> Function(
      ContactSummary contact,
      String targetMessageId,
      String? caption,
    );
typedef LastEditableMessageFinder =
    Future<ChatMessageSummary?> Function(ContactSummary contact);
typedef ChatMessageHider =
    Future<void> Function(ContactSummary contact, String targetMessageId);
typedef ChatMessageRemoteDeleter =
    Future<void> Function(ContactSummary contact, String targetMessageId);
typedef VoiceMessageSender =
    Future<FileUploadTask?> Function(
      ContactSummary contact,
      RecordedVoiceMessage voice, {
      String? replyToMessageId,
    });
typedef VideoNoteMessageSender =
    Future<FileUploadTask?> Function(
      ContactSummary contact,
      RecordedVideoNoteMessage videoNote, {
      String? replyToMessageId,
    });
typedef CallHistoryLoader =
    Future<List<CallSessionSummary>> Function(ContactSummary contact);

enum _PendingVoiceRecordingAction { stop, cancel }

const _callEventSessionMetadataKey = 'callSession';

class ChatScreen extends StatefulWidget {
  const ChatScreen({
    super.key,
    required this.identity,
    required this.contact,
    required this.onLoadMessages,
    required this.onLoadMessagesByIds,
    required this.onMarkConversationRead,
    required this.canMarkConversationRead,
    required this.onLoadMessageWindow,
    required this.onLoadMessageWindowById,
    required this.onLoadCallHistory,
    required this.onSendMessage,
    required this.onForwardMessage,
    required this.onEditMessageText,
    required this.onEditFileOfferCaption,
    required this.onFindLastEditableSentMessage,
    required this.onHideMessage,
    required this.onDeleteMessageForEveryone,
    required this.onPickAttachments,
    required this.onPasteAttachments,
    required this.onSendDroppedAttachments,
    required this.onSendVoiceMessage,
    required this.onSendVideoNoteMessage,
    required this.voiceRecordingService,
    required this.videoNoteRecordingService,
    required this.voicePlaybackController,
    required this.videoNotePlaybackController,
    required this.mediaPlaybackCoordinator,
    required this.onActiveVideoNoteVisibilityChanged,
    required this.onSetMessageReaction,
    required this.onClearMessageReaction,
    required this.onRetryFileTransfer,
    required this.onDownloadFileTransfer,
    required this.onSaveFile,
    required this.onShowFileInFolder,
    required this.onOpenFile,
    required this.onRetryMessage,
    required this.onOpenContactDetails,
    required this.onStartVoiceCall,
    required this.onShareContact,
    required this.onOpenSearchMessages,
    required this.focusComposer,
    required this.captureComposerKeyboard,
    this.onBack,
    required this.reloadRevision,
    this.isMailboxPushActive,
    required this.onPreviewContactCode,
    required this.onAddContactCode,
    this.highlightedMessageId,
    this.highlightedMessageCursor,
    this.highlightedMessageRevision = 0,
    required this.canShowFileInFolder,
  });

  final ClientIdentitySummary identity;
  final ContactSummary contact;
  final ChatMessagesLoader onLoadMessages;
  final ChatMessagesByIdsLoader onLoadMessagesByIds;
  final ConversationReadMarker onMarkConversationRead;
  final bool canMarkConversationRead;
  final Future<List<ChatMessageSummary>> Function(
    ContactSummary contact,
    ChatMessageCursor around,
  )
  onLoadMessageWindow;
  final Future<List<ChatMessageSummary>> Function(
    ContactSummary contact,
    String messageId,
  )
  onLoadMessageWindowById;
  final CallHistoryLoader onLoadCallHistory;
  final LocalChatMessageSender onSendMessage;
  final ChatMessageForwarder onForwardMessage;
  final ChatMessageTextEditor onEditMessageText;
  final FileOfferCaptionEditor onEditFileOfferCaption;
  final LastEditableMessageFinder onFindLastEditableSentMessage;
  final ChatMessageHider onHideMessage;
  final ChatMessageRemoteDeleter onDeleteMessageForEveryone;
  final Future<List<PickedAttachment>> Function(AttachmentPickKind kind)
  onPickAttachments;
  final Future<List<PickedAttachment>> Function() onPasteAttachments;
  final Future<FileUploadTask?> Function(
    List<PickedAttachment> files, {
    String? caption,
    String? replyToMessageId,
  })
  onSendDroppedAttachments;
  final VoiceMessageSender onSendVoiceMessage;
  final VideoNoteMessageSender onSendVideoNoteMessage;
  final VoiceRecordingService voiceRecordingService;
  final VideoNoteRecordingService videoNoteRecordingService;
  final VoicePlaybackController voicePlaybackController;
  final VideoNotePlaybackController videoNotePlaybackController;
  final ChatMediaPlaybackCoordinator mediaPlaybackCoordinator;
  final ValueChanged<bool> onActiveVideoNoteVisibilityChanged;
  final Future<ChatMessageSummary> Function(
    ContactSummary contact,
    String targetMessageId,
    String reactionKey,
  )
  onSetMessageReaction;
  final Future<ChatMessageSummary> Function(
    ContactSummary contact,
    String targetMessageId,
  )
  onClearMessageReaction;
  final Future<FileUploadTask> Function(String transferId) onRetryFileTransfer;
  final Future<FileDownloadTask> Function(String transferId)
  onDownloadFileTransfer;
  final Future<String?> Function(FileItemSummary file) onSaveFile;
  final Future<void> Function(FileItemSummary file) onShowFileInFolder;
  final Future<void> Function(FileItemSummary file) onOpenFile;
  final ChatMessageRetrier onRetryMessage;
  final VoidCallback onOpenContactDetails;
  final VoidCallback? onStartVoiceCall;
  final VoidCallback onShareContact;
  final VoidCallback onOpenSearchMessages;
  final bool focusComposer;
  final bool captureComposerKeyboard;
  final VoidCallback? onBack;
  final int reloadRevision;
  final bool Function()? isMailboxPushActive;
  final Future<ContactCodePreview> Function(String code) onPreviewContactCode;
  final Future<void> Function(String code) onAddContactCode;
  final String? highlightedMessageId;
  final ChatMessageCursor? highlightedMessageCursor;
  final int highlightedMessageRevision;
  final bool canShowFileInFolder;

  @override
  State<ChatScreen> createState() => _ChatScreenState();
}

class _ChatScreenState extends State<ChatScreen> {
  late chat_core.InMemoryChatController _chatController;
  late ChatPollingController _pollingController;
  late final TextEditingController _composerTextController;
  late final FocusNode _composerFocusNode;
  late final FocusNode _keyboardFocusNode;
  StreamSubscription<void>? _pollingSubscription;
  final Map<String, FileDownloadTask> _downloadTasks = {};
  final Map<String, StreamSubscription<FileDownloadProgress>>
  _downloadSubscriptions = {};
  final Map<String, Map<String, FileDownloadProgress>> _downloadProgress = {};
  final Map<String, FileUploadTask> _uploadTasks = {};
  final Map<String, StreamSubscription<FileUploadProgress>>
  _uploadSubscriptions = {};
  final Map<String, Map<String, FileUploadProgress>> _uploadProgress = {};
  final Map<String, ChatReplySummary> _uploadReplies = {};
  List<PickedAttachment> _pendingAttachments = const [];
  String? _attachmentError;
  String? _loadedHighlightedCursorKey;
  int _highlightedWindowRequest = 0;
  ChatReplySummary? _replyingTo;
  String? _replyingToStoredMessageId;
  bool _voiceRecordingAvailable = false;
  VoiceRecordingSession? _voiceSession;
  StreamSubscription<int>? _voiceElapsedSubscription;
  StreamSubscription<List<int>>? _voiceWaveformSubscription;
  int _voiceElapsedMillis = 0;
  List<int> _voiceWaveform = const [];
  int _voiceCapabilityRequestId = 0;
  int _voiceRecordingRequestId = 0;
  bool _voiceStartInFlight = false;
  _PendingVoiceRecordingAction? _pendingVoiceRecordingAction;
  bool _voicePlaybackAvailable = false;
  int _voicePlaybackCapabilityRequestId = 0;
  bool _videoNotePlaybackAvailable = false;
  int _videoNotePlaybackCapabilityRequestId = 0;
  bool _videoRecordingAvailable = false;
  VideoNoteRecordingSession? _videoSession;
  StreamSubscription<int>? _videoElapsedSubscription;
  int _videoElapsedMillis = 0;
  int _videoCapabilityRequestId = 0;
  int _videoRecordingRequestId = 0;
  VideoNoteRecordingSession? _videoStoppingSession;
  bool _videoStartInFlight = false;
  _PendingVoiceRecordingAction? _pendingVideoRecordingAction;
  ChatMessageSummary? _editingMessage;
  String? _replyHighlightedMessageId;
  int _replyHighlightRevision = 0;
  final GlobalKey _activeVideoNoteBubbleKey = GlobalKey();
  bool? _lastReportedActiveVideoNoteBubbleVisible;
  bool _activeVideoNoteVisibilityCheckScheduled = false;
  List<CallSessionSummary> _callSessions = const [];
  int _callHistoryRequestId = 0;
  final ValueNotifier<int> _videoNotePreviewVisibilityRevision =
      ValueNotifier<int>(0);
  final ValueNotifier<bool> _videoNotePreviewScrolling = ValueNotifier<bool>(
    false,
  );
  bool _videoNotePreviewVisibilityCheckScheduled = false;
  Timer? _videoNotePreviewScrollSettleTimer;

  @override
  void initState() {
    super.initState();
    _composerTextController = TextEditingController();
    _composerFocusNode = FocusNode(debugLabel: 'ChatComposer');
    _keyboardFocusNode = FocusNode(debugLabel: 'ChatKeyboard');
    _startControllers();
    unawaited(_refreshVoiceCapability());
    unawaited(_refreshVideoCapability());
    unawaited(_refreshVoicePlaybackCapability());
    unawaited(_refreshVideoNotePlaybackCapability());
    _requestChatInputFocusIfNeeded();
    widget.mediaPlaybackCoordinator.addListener(_handleMediaPlaybackChanged);
  }

  @override
  void didUpdateWidget(covariant ChatScreen oldWidget) {
    super.didUpdateWidget(oldWidget);

    final identityOrContactChanged =
        oldWidget.contact.userId != widget.contact.userId ||
        oldWidget.identity.userId != widget.identity.userId;

    if (identityOrContactChanged) {
      _reportActiveVideoNoteBubbleVisibility(false);
      _invalidateHighlightedWindowLoad();
      _clearReplyMode();
      _cancelEditMessage();
      _replyHighlightedMessageId = null;
      _voiceRecordingAvailable = false;
      unawaited(_cancelVoiceRecording());
      unawaited(_refreshVoiceCapability());
      _videoRecordingAvailable = false;
      unawaited(_cancelVideoRecording());
      unawaited(_refreshVideoCapability());
      _voicePlaybackAvailable = false;
      unawaited(_refreshVoicePlaybackCapability());
      _videoNotePlaybackAvailable = false;
      unawaited(_refreshVideoNotePlaybackCapability());
      _disposeControllers();
      _loadedHighlightedCursorKey = null;
      _startControllers();
      _requestChatInputFocusIfNeeded();
      return;
    }

    if (oldWidget.reloadRevision != widget.reloadRevision) {
      unawaited(_reloadVisibleMessages());
      unawaited(_refreshCallHistory());
    }

    if (!oldWidget.canMarkConversationRead && widget.canMarkConversationRead) {
      unawaited(_pollingController.markLoadedIncomingMessagesRead());
    }

    final oldHighlightedCursorKey = oldWidget.highlightedMessageCursor == null
        ? null
        : _highlightedCursorKey(
            oldWidget.contact,
            oldWidget.highlightedMessageCursor!,
          );
    final highlightedCursorKey = widget.highlightedMessageCursor == null
        ? null
        : _highlightedCursorKey(
            widget.contact,
            widget.highlightedMessageCursor!,
          );
    final highlightedSelectionChanged =
        oldHighlightedCursorKey != highlightedCursorKey ||
        oldWidget.highlightedMessageRevision !=
            widget.highlightedMessageRevision;

    if (widget.highlightedMessageCursor == null) {
      _invalidateHighlightedWindowLoad();
      _loadedHighlightedCursorKey = null;
      if (oldWidget.highlightedMessageCursor != null) {
        unawaited(_pollingController.reload());
      }
    } else if (highlightedSelectionChanged) {
      unawaited(
        _loadHighlightedMessageWindowIfNeeded(
          forceScroll:
              oldWidget.highlightedMessageRevision !=
              widget.highlightedMessageRevision,
        ),
      );
    }

    if (oldWidget.focusComposer != widget.focusComposer ||
        oldWidget.captureComposerKeyboard != widget.captureComposerKeyboard) {
      _requestChatInputFocusIfNeeded();
    }

    if (oldWidget.voiceRecordingService != widget.voiceRecordingService) {
      _voiceRecordingAvailable = false;
      unawaited(_cancelVoiceRecording());
      unawaited(_refreshVoiceCapability());
    }
    if (oldWidget.videoNoteRecordingService !=
        widget.videoNoteRecordingService) {
      _videoRecordingAvailable = false;
      unawaited(_cancelVideoRecording());
      unawaited(_refreshVideoCapability());
    }
    if (oldWidget.voicePlaybackController != widget.voicePlaybackController) {
      _voicePlaybackAvailable = false;
      unawaited(_refreshVoicePlaybackCapability());
    }
    if (oldWidget.videoNotePlaybackController !=
        widget.videoNotePlaybackController) {
      _videoNotePlaybackAvailable = false;
      unawaited(_refreshVideoNotePlaybackCapability());
    }
    if (oldWidget.mediaPlaybackCoordinator != widget.mediaPlaybackCoordinator) {
      oldWidget.mediaPlaybackCoordinator.removeListener(
        _handleMediaPlaybackChanged,
      );
      widget.mediaPlaybackCoordinator.addListener(_handleMediaPlaybackChanged);
      _handleMediaPlaybackChanged();
    }
  }

  @override
  void dispose() {
    _voiceRecordingRequestId += 1;
    _voiceStartInFlight = false;
    _pendingVoiceRecordingAction = _PendingVoiceRecordingAction.cancel;
    final session = _voiceSession;
    _clearVoiceSessionState();
    if (session != null) {
      unawaited(_cancelVoiceSession(session, reportError: false));
    }
    _videoRecordingRequestId += 1;
    _videoStartInFlight = false;
    _pendingVideoRecordingAction = _PendingVoiceRecordingAction.cancel;
    _videoStoppingSession = null;
    final videoSession = _videoSession;
    _clearVideoSessionState();
    if (videoSession != null) {
      unawaited(_cancelVideoSession(videoSession, reportError: false));
    }
    widget.mediaPlaybackCoordinator.removeListener(_handleMediaPlaybackChanged);
    _videoNotePreviewScrollSettleTimer?.cancel();
    _videoNotePreviewScrolling.dispose();
    _videoNotePreviewVisibilityRevision.dispose();
    _disposeControllers();
    _keyboardFocusNode.dispose();
    _composerFocusNode.dispose();
    _composerTextController.dispose();
    super.dispose();
  }

  void _requestChatInputFocusIfNeeded() {
    if (!widget.captureComposerKeyboard) {
      return;
    }

    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted || !widget.captureComposerKeyboard) {
        return;
      }

      if (widget.focusComposer) {
        _composerFocusNode.requestFocus();
      } else {
        _keyboardFocusNode.requestFocus();
      }
    });
  }

  void _handleMediaPlaybackChanged() {
    final state = widget.mediaPlaybackCoordinator.value;
    if (state.kind != MediaPlaybackKind.videoNote ||
        state.item?.contactUserId != widget.contact.userId) {
      _reportActiveVideoNoteBubbleVisibility(false);
      return;
    }
    _scheduleActiveVideoNoteVisibilityCheck();
  }

  void _scheduleActiveVideoNoteVisibilityCheck() {
    if (_activeVideoNoteVisibilityCheckScheduled) {
      return;
    }
    _activeVideoNoteVisibilityCheckScheduled = true;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _activeVideoNoteVisibilityCheckScheduled = false;
      if (!mounted) {
        return;
      }
      _reportActiveVideoNoteBubbleVisibility(_isActiveVideoNoteBubbleVisible());
    });
  }

  void _scheduleVideoNotePreviewVisibilityCheck() {
    if (_videoNotePreviewVisibilityCheckScheduled) {
      return;
    }
    _videoNotePreviewVisibilityCheckScheduled = true;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _videoNotePreviewVisibilityCheckScheduled = false;
      if (!mounted) {
        return;
      }
      _videoNotePreviewVisibilityRevision.value += 1;
    });
  }

  bool _handleChatScrollNotification(ScrollNotification notification) {
    _scheduleActiveVideoNoteVisibilityCheck();
    _scheduleVideoNotePreviewVisibilityCheck();
    if (notification is ScrollStartNotification ||
        notification is ScrollUpdateNotification ||
        notification is OverscrollNotification ||
        (notification is UserScrollNotification &&
            notification.direction != ScrollDirection.idle)) {
      _beginVideoNotePreviewScroll();
    } else if (notification is ScrollEndNotification ||
        (notification is UserScrollNotification &&
            notification.direction == ScrollDirection.idle)) {
      _scheduleVideoNotePreviewScrollSettled();
    }
    return false;
  }

  void _beginVideoNotePreviewScroll() {
    _videoNotePreviewScrollSettleTimer?.cancel();
    _videoNotePreviewScrollSettleTimer = null;
    if (!_videoNotePreviewScrolling.value) {
      _videoNotePreviewScrolling.value = true;
    }
  }

  void _scheduleVideoNotePreviewScrollSettled() {
    _videoNotePreviewScrollSettleTimer?.cancel();
    _videoNotePreviewScrollSettleTimer = Timer(
      const Duration(milliseconds: 180),
      () {
        if (!mounted) {
          return;
        }
        if (_videoNotePreviewScrolling.value) {
          _videoNotePreviewScrolling.value = false;
        }
        _scheduleVideoNotePreviewVisibilityCheck();
      },
    );
  }

  bool _isActiveVideoNoteBubbleVisible() {
    final state = widget.mediaPlaybackCoordinator.value;
    if (state.kind != MediaPlaybackKind.videoNote ||
        state.item?.contactUserId != widget.contact.userId) {
      return false;
    }

    final bubbleContext = _activeVideoNoteBubbleKey.currentContext;
    if (bubbleContext == null) {
      return false;
    }

    final renderObject = bubbleContext.findRenderObject();
    if (renderObject is! RenderBox || !renderObject.attached) {
      return false;
    }

    final topLeft = renderObject.localToGlobal(Offset.zero);
    final bubbleRect = topLeft & renderObject.size;
    final viewportRect = Offset.zero & MediaQuery.sizeOf(context);
    return isMediaRectVisibleInViewport(bubbleRect, viewportRect);
  }

  void _reportActiveVideoNoteBubbleVisibility(bool visible) {
    if (_lastReportedActiveVideoNoteBubbleVisible == visible) {
      return;
    }
    _lastReportedActiveVideoNoteBubbleVisible = visible;
    widget.onActiveVideoNoteVisibilityChanged(visible);
  }

  KeyEventResult _handleComposerKeyboardEvent(FocusNode node, KeyEvent event) {
    if (widget.captureComposerKeyboard &&
        !widget.focusComposer &&
        event is KeyDownEvent &&
        !_composerFocusNode.hasFocus &&
        _editingMessage == null &&
        _isPasteShortcut(event)) {
      unawaited(_pastePendingAttachments());
      return KeyEventResult.ignored;
    }

    if (!widget.captureComposerKeyboard ||
        widget.focusComposer ||
        event is! KeyDownEvent ||
        HardwareKeyboard.instance.isControlPressed ||
        HardwareKeyboard.instance.isMetaPressed ||
        HardwareKeyboard.instance.isAltPressed) {
      return KeyEventResult.ignored;
    }

    if (event.logicalKey == LogicalKeyboardKey.enter) {
      if (HardwareKeyboard.instance.isShiftPressed) {
        _insertComposerText('\n');
      } else {
        _submitComposerText();
      }
      return KeyEventResult.handled;
    }

    if (event.logicalKey == LogicalKeyboardKey.backspace) {
      _deleteComposerTextBeforeSelection();
      return KeyEventResult.handled;
    }

    final character = event.character;
    if (character == null ||
        character.isEmpty ||
        character.codeUnits.any((unit) => unit < 0x20)) {
      return KeyEventResult.ignored;
    }

    _insertComposerText(character);
    return KeyEventResult.handled;
  }

  bool _isPasteShortcut(KeyEvent event) {
    return event.logicalKey == LogicalKeyboardKey.keyV &&
        (HardwareKeyboard.instance.isControlPressed ||
            HardwareKeyboard.instance.isMetaPressed);
  }

  void _insertComposerText(String text) {
    final value = _composerTextController.value;
    final selection = value.selection;
    final start = selection.isValid ? selection.start : value.text.length;
    final end = selection.isValid ? selection.end : value.text.length;
    final normalizedStart = start.clamp(0, value.text.length);
    final normalizedEnd = end.clamp(0, value.text.length);
    final replaceStart = normalizedStart < normalizedEnd
        ? normalizedStart
        : normalizedEnd;
    final replaceEnd = normalizedStart < normalizedEnd
        ? normalizedEnd
        : normalizedStart;
    final nextText = value.text.replaceRange(replaceStart, replaceEnd, text);
    final nextOffset = replaceStart + text.length;

    _composerTextController.value = value.copyWith(
      text: nextText,
      selection: TextSelection.collapsed(offset: nextOffset),
      composing: TextRange.empty,
    );
  }

  void _deleteComposerTextBeforeSelection() {
    final value = _composerTextController.value;
    final selection = value.selection;
    final start = selection.isValid ? selection.start : value.text.length;
    final end = selection.isValid ? selection.end : value.text.length;
    final normalizedStart = start.clamp(0, value.text.length);
    final normalizedEnd = end.clamp(0, value.text.length);

    if (normalizedStart != normalizedEnd) {
      final replaceStart = normalizedStart < normalizedEnd
          ? normalizedStart
          : normalizedEnd;
      final replaceEnd = normalizedStart < normalizedEnd
          ? normalizedEnd
          : normalizedStart;
      final nextText = value.text.replaceRange(replaceStart, replaceEnd, '');
      _composerTextController.value = value.copyWith(
        text: nextText,
        selection: TextSelection.collapsed(offset: replaceStart),
        composing: TextRange.empty,
      );
      return;
    }

    if (normalizedStart <= 0) {
      return;
    }

    final nextText = value.text.replaceRange(
      normalizedStart - 1,
      normalizedStart,
      '',
    );
    _composerTextController.value = value.copyWith(
      text: nextText,
      selection: TextSelection.collapsed(offset: normalizedStart - 1),
      composing: TextRange.empty,
    );
  }

  void _submitComposerText() {
    _submitComposerInput(_composerTextController.text);
  }

  void _submitComposerInput(String text) {
    if (_editingMessage != null) {
      unawaited(_sendEditInput(text));
      return;
    }

    final trimmed = text.trim();
    if (trimmed.isEmpty && _pendingAttachments.isEmpty) {
      return;
    }

    _composerTextController.clear();
    if (_pendingAttachments.isNotEmpty) {
      unawaited(_sendPendingAttachments(caption: trimmed));
      return;
    }

    unawaited(_sendComposerText(trimmed));
  }

  Future<void> _sendEditInput(String text) async {
    final editingMessage = _editingMessage;
    if (editingMessage == null) {
      return;
    }

    final trimmed = text.trim();
    final isFileCaption = editingMessage.fileTransfer != null;
    if (!isFileCaption && trimmed.isEmpty) {
      return;
    }

    final currentText = _editableTextForSummary(editingMessage);
    if (trimmed == currentText.trim()) {
      if (!mounted) {
        return;
      }

      setState(() {
        _cancelEditMessage();
        _composerTextController.clear();
      });
      return;
    }

    try {
      final updated = isFileCaption
          ? await widget.onEditFileOfferCaption(
              widget.contact,
              editingMessage.messageId,
              trimmed.isEmpty ? null : trimmed,
            )
          : await widget.onEditMessageText(
              widget.contact,
              editingMessage.messageId,
              trimmed,
            );
      _pollingController.applyMessageUpdate(updated);
      if (!mounted) {
        return;
      }

      setState(() {
        _attachmentError = null;
        _cancelEditMessage();
        _composerTextController.clear();
      });
    } catch (_) {
      if (!mounted) {
        return;
      }

      setState(() => _attachmentError = context.t.messageEditFailed);
    }
  }

  Future<void> _sendComposerText(String text) async {
    final reply = _replyingTo;
    final replyToMessageId = _replyingToStoredMessageId;
    final sent = await _pollingController.send(
      text,
      replyToMessageId: replyToMessageId,
      reply: reply,
    );

    if (!mounted || !sent) {
      return;
    }

    if (_replyingTo?.messageId == reply?.messageId) {
      setState(_clearReplyMode);
    }
  }

  void _startControllers() {
    _chatController = chat_core.InMemoryChatController();
    _clearDownloadState(cancelActive: false);
    _clearUploadState(cancelActive: false);
    _attachmentError = null;
    _pollingController = ChatPollingController(
      localUserId: widget.identity.userId,
      contact: widget.contact,
      loadMessages: widget.onLoadMessages,
      loadMessagesByIds: widget.onLoadMessagesByIds,
      canMarkConversationRead: () => widget.canMarkConversationRead,
      markConversationRead: widget.onMarkConversationRead,
      sendMessage: widget.onSendMessage,
      retryMessage: widget.onRetryMessage,
      isPushActive: widget.isMailboxPushActive,
    );
    _pollingSubscription = _pollingController.changes.listen((_) {
      unawaited(_applyPolledMessages());
    });
    unawaited(_refreshCallHistory());
    unawaited(() async {
      await _pollingController.start();
      await _loadHighlightedMessageWindowIfNeeded();
    }());
  }

  Future<void> _applyPolledMessages() async {
    if (!mounted) {
      return;
    }

    final nextMessages = _nextVisibleMessages();
    final currentMessages = List<chat_core.Message>.of(
      _chatController.messages,
    );
    final shouldScrollToNewestAfterInitialLoad =
        currentMessages.isEmpty &&
        nextMessages.isNotEmpty &&
        widget.highlightedMessageCursor == null;

    if (currentMessages.isEmpty) {
      await _chatController.setMessages(nextMessages, animated: false);
    } else {
      final nextById = {
        for (final message in nextMessages) message.id: message,
      };
      final currentById = {
        for (final message in currentMessages) message.id: message,
      };

      for (final current in currentMessages) {
        if (!nextById.containsKey(current.id)) {
          await _chatController.removeMessage(current);
        }
      }

      for (var index = 0; index < nextMessages.length; index += 1) {
        final next = nextMessages[index];
        final current = currentById[next.id];

        if (current == null) {
          await _chatController.insertMessage(next, index: index);
        } else if (current != next) {
          await _chatController.updateMessage(current, next);
        }
      }

      if (!_sameMessageOrder(_chatController.messages, nextMessages)) {
        await _chatController.setMessages(nextMessages, animated: false);
      }
    }

    if (!mounted) {
      return;
    }

    setState(() {});

    if (shouldScrollToNewestAfterInitialLoad) {
      await _scrollNewestMessageIntoView();
    }
  }

  void _disposeControllers() {
    _callHistoryRequestId += 1;
    _clearDownloadState(cancelActive: true);
    _clearUploadState(cancelActive: true);
    unawaited(_pollingSubscription?.cancel());
    _pollingController.dispose();
    _chatController.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final l10n = context.t;
    final settings = AppSettingsScope.of(context);
    final highlightedMessageId =
        _replyHighlightedMessageId ?? widget.highlightedMessageId;
    final highlightedMessageRevision = _replyHighlightedMessageId == null
        ? widget.highlightedMessageRevision
        : _replyHighlightRevision;
    final hasHighlightedWindow = widget.highlightedMessageCursor != null;

    return Focus(
      focusNode: _keyboardFocusNode,
      canRequestFocus: widget.captureComposerKeyboard && !widget.focusComposer,
      onKeyEvent: _handleComposerKeyboardEvent,
      child: Stack(
        key: const Key('chat-screen'),
        children: [
          Column(
            children: [
              _ChatHeader(
                contact: widget.contact,
                onOpenContactDetails: widget.onOpenContactDetails,
                onStartVoiceCall: widget.onStartVoiceCall,
                onSearchMessages: widget.onOpenSearchMessages,
                onBack: widget.onBack,
              ),
              if (_pollingController.error ?? _attachmentError
                  case final error?) ...[
                Padding(
                  padding: const EdgeInsets.fromLTRB(16, 10, 16, 0),
                  child: ErrorMessage(message: error),
                ),
              ],
              Expanded(
                child: ChatDropRegion(
                  onDropAttachments: _addPendingAttachments,
                  child: chat_ui.Chat(
                    currentUserId: widget.identity.userId,
                    resolveUser: _resolveUser,
                    chatController: _chatController,
                    onMessageSend: (text) => unawaited(_sendComposerText(text)),
                    theme: chat_core.ChatTheme.fromThemeData(Theme.of(context)),
                    backgroundColor: Theme.of(context).scaffoldBackgroundColor,
                    builders: chat_core.Builders(
                      composerBuilder: (context) => ChatComposerBar(
                        key: const Key('chat-composer'),
                        textController: _composerTextController,
                        focusNode: _composerFocusNode,
                        onPickAttachment: _pickPendingAttachments,
                        onPasteAttachments: _pastePendingAttachments,
                        onShareContact: widget.onShareContact,
                        pendingAttachments: _pendingAttachments,
                        onRemovePendingAttachment: _removePendingAttachment,
                        onOpenPendingAttachment: _openPendingAttachment,
                        onSubmit: _submitComposerInput,
                        reply: _replyingTo,
                        replyAuthorLabel: _replyingTo == null
                            ? null
                            : _displayNameForUser(_replyingTo!.authorUserId),
                        onCancelReply: () => setState(_clearReplyMode),
                        editingMessage: _editingMessage,
                        onCancelEdit: () => setState(() {
                          _cancelEditMessage();
                          _composerTextController.clear();
                        }),
                        onRequestEditLastMessage: _requestEditLastMessage,
                        preferredRecordMode: settings.composerRecordMode,
                        onPreferredRecordModeChanged:
                            settings.setComposerRecordMode,
                        voiceRecordingAvailable: _voiceRecordingAvailable,
                        voiceRecordingInProgress: _voiceSession != null,
                        voiceElapsedMillis: _voiceElapsedMillis,
                        voiceWaveform: _voiceWaveform,
                        onStartVoiceRecording: _startVoiceRecording,
                        onStopVoiceRecording: _stopVoiceRecording,
                        onCancelVoiceRecording: _cancelVoiceRecording,
                        videoRecordingAvailable: _videoRecordingAvailable,
                        videoRecordingInProgress: _videoSession != null,
                        videoElapsedMillis: _videoElapsedMillis,
                        onStartVideoRecording: _startVideoRecording,
                        onStopVideoRecording: _stopVideoRecording,
                        onCancelVideoRecording: _cancelVideoRecording,
                      ),
                      textMessageBuilder:
                          (
                            context,
                            message,
                            index, {
                            required isSentByMe,
                            groupStatus,
                          }) {
                            if (_isContactCodeMessage(message.text)) {
                              if (_isDeletingSnapshot(message)) {
                                return _HighlightedMessage(
                                  key: Key('chat-message-${message.id}'),
                                  highlighted:
                                      message.id == highlightedMessageId,
                                  highlightRevision: highlightedMessageRevision,
                                  child: _deletingSnapshot(
                                    message: message,
                                    child: ContactCodeCard(
                                      key: Key('contact-card-${message.id}'),
                                      code: message.text,
                                      onPreview: widget.onPreviewContactCode,
                                      onAdd: widget.onAddContactCode,
                                    ),
                                  ),
                                );
                              }

                              return _HighlightedMessage(
                                key: Key('chat-message-${message.id}'),
                                highlighted: message.id == highlightedMessageId,
                                highlightRevision: highlightedMessageRevision,
                                child: MessageContextMenuRow(
                                  messageText: message.text,
                                  copyLabel: l10n.copy,
                                  copiedLabel: l10n.messageCopied,
                                  isSentByMe: isSentByMe,
                                  actions: _messageContextActions(
                                    message,
                                    l10n,
                                  ),
                                  reactions: _messageContextReactions(message),
                                  onDoubleTap: () =>
                                      _handleMessageDoubleTap(message),
                                  onSwipeReply: _messageSwipeReplyCallback(
                                    message,
                                  ),
                                  swipeReplyIndicatorKey: Key(
                                    'reply-swipe-indicator-${message.id}',
                                  ),
                                  child: MessageContextTapShield(
                                    child: ContactCodeCard(
                                      key: Key('contact-card-${message.id}'),
                                      code: message.text,
                                      onPreview: widget.onPreviewContactCode,
                                      onAdd: widget.onAddContactCode,
                                    ),
                                  ),
                                ),
                              );
                            }

                            final bubble = LinkifiedTextMessage(
                              message: message,
                              isSentByMe: isSentByMe,
                              onOpenLink: _openExternalLink,
                              header: _messageHeader(message, isSentByMe),
                              editedLabel: _isEditedMessage(message)
                                  ? l10n.editedMessageMarker
                                  : null,
                            );

                            if (_isDeletingSnapshot(message)) {
                              return _HighlightedMessage(
                                key: Key('chat-message-${message.id}'),
                                highlighted: message.id == highlightedMessageId,
                                highlightRevision: highlightedMessageRevision,
                                child: _deletingSnapshot(
                                  message: message,
                                  child: bubble,
                                ),
                              );
                            }

                            if (message.resolvedStatus !=
                                chat_core.MessageStatus.error) {
                              return _HighlightedMessage(
                                key: Key('chat-message-${message.id}'),
                                highlighted: message.id == highlightedMessageId,
                                highlightRevision: highlightedMessageRevision,
                                child: MessageContextMenuRow(
                                  messageText: message.text,
                                  copyLabel: l10n.copy,
                                  copiedLabel: l10n.messageCopied,
                                  isSentByMe: isSentByMe,
                                  actions: _messageContextActions(
                                    message,
                                    l10n,
                                  ),
                                  reactions: _messageContextReactions(message),
                                  onDoubleTap: () =>
                                      _handleMessageDoubleTap(message),
                                  onSwipeReply: _messageSwipeReplyCallback(
                                    message,
                                  ),
                                  swipeReplyIndicatorKey: Key(
                                    'reply-swipe-indicator-${message.id}',
                                  ),
                                  child: _messageWithReactionChips(
                                    message: message,
                                    isSentByMe: isSentByMe,
                                    child: bubble,
                                  ),
                                ),
                              );
                            }

                            return _HighlightedMessage(
                              key: Key('chat-message-${message.id}'),
                              highlighted: message.id == highlightedMessageId,
                              highlightRevision: highlightedMessageRevision,
                              child: MessageContextMenuRow(
                                messageText: message.text,
                                copyLabel: l10n.copy,
                                copiedLabel: l10n.messageCopied,
                                isSentByMe: isSentByMe,
                                actions: _messageContextActions(message, l10n),
                                reactions: _messageContextReactions(message),
                                onDoubleTap: () =>
                                    _handleMessageDoubleTap(message),
                                onSwipeReply: _messageSwipeReplyCallback(
                                  message,
                                ),
                                swipeReplyIndicatorKey: Key(
                                  'reply-swipe-indicator-${message.id}',
                                ),
                                child: Column(
                                  mainAxisSize: MainAxisSize.min,
                                  crossAxisAlignment: isSentByMe
                                      ? CrossAxisAlignment.end
                                      : CrossAxisAlignment.start,
                                  children: [
                                    bubble,
                                    Padding(
                                      padding: const EdgeInsets.only(top: 4),
                                      child: TextButton.icon(
                                        key: Key('retry-message-${message.id}'),
                                        onPressed: () => _pollingController
                                            .retry(message.id),
                                        icon: const Icon(
                                          Icons.refresh,
                                          size: 16,
                                        ),
                                        label: Text(l10n.retry),
                                      ),
                                    ),
                                    _reactionChipsPadding(
                                      message: message,
                                      isSentByMe: isSentByMe,
                                    ),
                                  ],
                                ),
                              ),
                            );
                          },
                      fileMessageBuilder:
                          (
                            context,
                            message,
                            index, {
                            required isSentByMe,
                            groupStatus,
                          }) {
                            final transfer =
                                message.metadata?['fileTransfer']
                                    as FileTransferSummary?;
                            final isVideoNoteTransfer =
                                transfer?.presentation == 'video_note' &&
                                transfer?.files.length == 1;
                            final timeStyle =
                                chat_core.ChatTheme.fromThemeData(
                                  Theme.of(context),
                                ).typography.labelSmall.copyWith(
                                  color: isVideoNoteTransfer
                                      ? Colors.white
                                      : isSentByMe
                                      ? chat_core.ChatTheme.fromThemeData(
                                          Theme.of(context),
                                        ).colors.onPrimary
                                      : chat_core.ChatTheme.fromThemeData(
                                          Theme.of(context),
                                        ).colors.onSurface,
                                );
                            final timeAndStatus = chat_ui.TimeAndStatus(
                              time: message.resolvedTime,
                              status: message.resolvedStatus,
                              showStatus: isSentByMe,
                              textStyle: timeStyle,
                            );
                            final footer = _isEditedMessage(message)
                                ? _EditedMessageFooter(
                                    label: l10n.editedMessageMarker,
                                    textStyle: timeStyle,
                                    timeAndStatus: timeAndStatus,
                                  )
                                : timeAndStatus;
                            final isUploadingTransfer =
                                transfer != null &&
                                _isUploading(transfer.transferId);
                            final isDownloadingTransfer =
                                transfer != null &&
                                _isDownloading(transfer.transferId);
                            final child = transfer == null
                                ? Text(message.name)
                                : MessageContextTapShield(
                                    child: ValueListenableBuilder<MediaPlaybackState>(
                                      valueListenable:
                                          widget.mediaPlaybackCoordinator,
                                      builder: (context, mediaState, _) {
                                        final activeVoiceFileId =
                                            mediaState.kind ==
                                                MediaPlaybackKind.voice
                                            ? mediaState.activeFileId
                                            : null;
                                        final activeVideoNoteFileId =
                                            mediaState.kind ==
                                                MediaPlaybackKind.videoNote
                                            ? mediaState.activeFileId
                                            : null;
                                        final card = FileTransferCard(
                                          key: Key(
                                            'chat-file-card-${message.id}',
                                          ),
                                          transfer: transfer,
                                          isSentByMe: isSentByMe,
                                          timeAndStatus: footer,
                                          retryLabel: l10n.retry,
                                          waitingLabel:
                                              l10n.senderUploadingFile,
                                          onRetry:
                                              !isUploadingTransfer &&
                                                  _canRetryTransfer(transfer)
                                              ? () => _retryFileTransfer(
                                                  transfer.transferId,
                                                )
                                              : null,
                                          downloading: isDownloadingTransfer,
                                          downloadProgress:
                                              _downloadProgress[transfer
                                                  .transferId] ??
                                              const {},
                                          uploading: isUploadingTransfer,
                                          uploadProgress:
                                              _uploadProgress[transfer
                                                  .transferId] ??
                                              const {},
                                          copyLabel: l10n.copy,
                                          copiedLabel: l10n.messageCopied,
                                          fileContextActionsBuilder: (file) =>
                                              _fileContextActions(file, l10n),
                                          onCancelDownload: () =>
                                              _cancelFileTransferDownload(
                                                transfer.transferId,
                                              ),
                                          onCancelUpload: () =>
                                              _cancelFileTransferUpload(
                                                transfer.transferId,
                                              ),
                                          onDownloadFile:
                                              _canDownloadTransfer(transfer)
                                              ? (_) => _downloadFileTransfer(
                                                  transfer.transferId,
                                                )
                                              : null,
                                          onPlayVoice: _voicePlaybackAvailable
                                              ? _toggleVoicePlayback
                                              : null,
                                          activeVoiceFileId: activeVoiceFileId,
                                          playingVoiceFileId:
                                              mediaState.kind ==
                                                      MediaPlaybackKind.voice &&
                                                  mediaState.playing
                                              ? activeVoiceFileId
                                              : null,
                                          voicePlaybackProgress:
                                              mediaState.kind ==
                                                  MediaPlaybackKind.voice
                                              ? mediaState.progress
                                              : 0,
                                          onSeekVoice: _voicePlaybackAvailable
                                              ? _seekVoicePlayback
                                              : null,
                                          onPlayVideoNote:
                                              _videoNotePlaybackAvailable
                                              ? _toggleVideoNotePlayback
                                              : null,
                                          onSeekVideoNote:
                                              _videoNotePlaybackAvailable
                                              ? _seekVideoNotePlayback
                                              : null,
                                          activeVideoNoteFileId:
                                              activeVideoNoteFileId,
                                          playingVideoNoteFileId:
                                              mediaState.kind ==
                                                      MediaPlaybackKind
                                                          .videoNote &&
                                                  mediaState.playing
                                              ? activeVideoNoteFileId
                                              : null,
                                          videoNotePlaybackProgress:
                                              mediaState.kind ==
                                                  MediaPlaybackKind.videoNote
                                              ? mediaState.progress
                                              : 0,
                                          activeVideoNotePlaybackView:
                                              mediaState.kind ==
                                                  MediaPlaybackKind.videoNote
                                              ? mediaState.videoView
                                              : null,
                                          videoNotePreviewPlaybackBuilder:
                                              shouldAutoplayVideoNotePreviews(
                                                playbackAvailable:
                                                    _videoNotePlaybackAvailable,
                                                platform: defaultTargetPlatform,
                                              )
                                              ? _buildVideoNotePreview
                                              : null,
                                          pauseVideoNotePreviews:
                                              activeVideoNoteFileId != null,
                                          onOpenFile: _openFile,
                                          onOpenPhoto: _openPhotoViewer,
                                          header: _messageHeader(
                                            message,
                                            isSentByMe,
                                          ),
                                        );
                                        if (_transferContainsFile(
                                              transfer,
                                              activeVideoNoteFileId,
                                            ) &&
                                            mediaState.item?.contactUserId ==
                                                widget.contact.userId) {
                                          _scheduleActiveVideoNoteVisibilityCheck();
                                          return KeyedSubtree(
                                            key: _activeVideoNoteBubbleKey,
                                            child: card,
                                          );
                                        }
                                        return card;
                                      },
                                    ),
                                  );

                            if (_isDeletingSnapshot(message)) {
                              return _HighlightedMessage(
                                key: Key('chat-message-${message.id}'),
                                highlighted: message.id == highlightedMessageId,
                                highlightRevision: highlightedMessageRevision,
                                child: _deletingSnapshot(
                                  message: message,
                                  child: child,
                                ),
                              );
                            }

                            return _HighlightedMessage(
                              key: Key('chat-message-${message.id}'),
                              highlighted: message.id == highlightedMessageId,
                              highlightRevision: highlightedMessageRevision,
                              child: MessageContextMenuRow(
                                messageText: message.name,
                                copyLabel: l10n.copy,
                                copiedLabel: l10n.messageCopied,
                                isSentByMe: isSentByMe,
                                actions: _messageContextActions(message, l10n),
                                reactions: _messageContextReactions(message),
                                onDoubleTap: () =>
                                    _handleMessageDoubleTap(message),
                                onSwipeReply: _messageSwipeReplyCallback(
                                  message,
                                ),
                                swipeReplyIndicatorKey: Key(
                                  'reply-swipe-indicator-${message.id}',
                                ),
                                child: _messageWithReactionChips(
                                  message: message,
                                  isSentByMe: isSentByMe,
                                  child: child,
                                ),
                              ),
                            );
                          },
                      customMessageBuilder:
                          (
                            context,
                            message,
                            index, {
                            required isSentByMe,
                            groupStatus,
                          }) {
                            final session =
                                message.metadata?[_callEventSessionMetadataKey];
                            if (session is! CallSessionSummary) {
                              return const SizedBox.shrink();
                            }

                            return CallEventRow(
                              key: Key('chat-call-event-${session.callId}'),
                              session: session,
                            );
                          },
                      emptyChatListBuilder: (context) =>
                          _pollingController.isLoadingInitial
                          ? const _ChatLoadingSkeleton()
                          : Center(child: Text(l10n.noMessagesYet)),
                      chatAnimatedListBuilder: (context, itemBuilder) =>
                          VideoNotePreviewVisibilityScope(
                            revision: _videoNotePreviewVisibilityRevision,
                            scrolling: _videoNotePreviewScrolling,
                            child: NotificationListener<ScrollNotification>(
                              onNotification: _handleChatScrollNotification,
                              child: chat_ui.ChatAnimatedList(
                                itemBuilder: itemBuilder,
                                onEndReached: _pollingController.hasMoreBefore
                                    ? () async {
                                        await _pollingController.loadOlder();
                                        await _applyPolledMessages();
                                      }
                                    : null,
                                onStartReached: _pollingController.hasMoreAfter
                                    ? () async {
                                        await _pollingController.loadNewer();
                                        await _applyPolledMessages();
                                      }
                                    : null,
                                paginationThreshold: 0.01,
                                startPaginationThreshold: 0.99,
                                initialScrollToEndMode: hasHighlightedWindow
                                    ? chat_ui.InitialScrollToEndMode.none
                                    : chat_ui.InitialScrollToEndMode.jump,
                                shouldScrollToEndWhenAtBottom:
                                    !hasHighlightedWindow,
                                keyboardDismissBehavior:
                                    ScrollViewKeyboardDismissBehavior.onDrag,
                                topPadding: hasHighlightedWindow
                                    ? _highlightedMessageViewportOffset
                                    : 8,
                              ),
                            ),
                          ),
                    ),
                  ),
                ),
              ),
            ],
          ),
          if (_videoSession case final VideoNoteRecordingSession session)
            Positioned.fill(
              child: VideoNoteRecordingOverlay(
                preview: session.preview,
                previewAspectRatio: session.previewAspectRatio,
                elapsedMillis: _videoElapsedMillis,
                maxDurationMillis: maxVideoNoteDurationMillis,
                canSwitchCamera: session.canSwitchCamera,
                onSwitchCamera: session.switchCamera,
                onScreenLightChanged: session.setScreenLightEnabled,
                onCancel: _cancelVideoRecording,
                onSend: _stopVideoRecording,
              ),
            ),
        ],
      ),
    );
  }

  Future<void> _loadHighlightedMessageWindowIfNeeded({
    bool forceScroll = false,
  }) async {
    final cursor = widget.highlightedMessageCursor;

    if (cursor == null) {
      return;
    }

    final cursorKey = _highlightedCursorKey(widget.contact, cursor);
    if (_loadedHighlightedCursorKey == cursorKey) {
      if (forceScroll) {
        _invalidateHighlightedWindowLoad();
        await _scrollMessageIntoView(cursor.messageId);
      }
      return;
    }

    final request = ++_highlightedWindowRequest;
    final contactUserId = widget.contact.userId;
    late final List<ChatMessageSummary> window;

    try {
      window = await widget.onLoadMessageWindow(widget.contact, cursor);
    } catch (error) {
      if (!_isCurrentHighlightedWindowLoad(
        request: request,
        contactUserId: contactUserId,
        cursorKey: cursorKey,
      )) {
        return;
      }

      setState(() => _attachmentError = error.toString());
      return;
    }

    if (!_isCurrentHighlightedWindowLoad(
      request: request,
      contactUserId: contactUserId,
      cursorKey: cursorKey,
    )) {
      return;
    }

    _loadedHighlightedCursorKey = cursorKey;
    _pollingController.setMessagesFromWindow(window);
    _attachmentError = null;
    await _applyPolledMessages();

    if (_isCurrentHighlightedWindowLoad(
      request: request,
      contactUserId: contactUserId,
      cursorKey: cursorKey,
    )) {
      await _scrollMessageIntoView(cursor.messageId);
    }
  }

  void _invalidateHighlightedWindowLoad() {
    _highlightedWindowRequest += 1;
  }

  ChatMessageCursor? get _activeMessageWindowCursor =>
      widget.highlightedMessageCursor;

  bool _isCurrentHighlightedWindowLoad({
    required int request,
    required String contactUserId,
    required String cursorKey,
  }) {
    final cursor = widget.highlightedMessageCursor;

    return mounted &&
        request == _highlightedWindowRequest &&
        widget.contact.userId == contactUserId &&
        cursor != null &&
        _highlightedCursorKey(widget.contact, cursor) == cursorKey;
  }

  bool _isCurrentActiveWindowReload(String contactUserId, String cursorKey) {
    final cursor = _activeMessageWindowCursor;

    return mounted &&
        widget.contact.userId == contactUserId &&
        cursor != null &&
        _highlightedCursorKey(widget.contact, cursor) == cursorKey;
  }

  Future<void> _reloadVisibleMessages() async {
    final cursor = _activeMessageWindowCursor;

    if (cursor == null) {
      await _pollingController.pollNewer();
      await _applyPolledMessages();
      return;
    }

    final contactUserId = widget.contact.userId;
    final cursorKey = _highlightedCursorKey(widget.contact, cursor);
    late final List<ChatMessageSummary> window;

    try {
      window = await widget.onLoadMessageWindow(widget.contact, cursor);
    } catch (error) {
      if (!_isCurrentActiveWindowReload(contactUserId, cursorKey)) {
        return;
      }

      setState(() => _attachmentError = error.toString());
      return;
    }

    if (!_isCurrentActiveWindowReload(contactUserId, cursorKey)) {
      return;
    }

    _pollingController.setMessagesFromWindow(window);
    _attachmentError = null;
    await _applyPolledMessages();
  }

  Future<void> _scrollMessageIntoView(String messageId) async {
    // ChatAnimatedList applies controller operations asynchronously.
    // Retry across frames so a newly loaded window reaches its internal list.
    for (var attempt = 0; attempt < 10; attempt += 1) {
      await WidgetsBinding.instance.endOfFrame;

      if (!mounted ||
          !_chatController.messages.any((message) => message.id == messageId)) {
        return;
      }

      await _chatController.scrollToMessage(
        messageId,
        alignment: 0.32,
        offset: _highlightedMessageViewportOffset,
        duration: Duration.zero,
      );
    }
  }

  Future<void> _scrollNewestMessageIntoView() async {
    final newestMessageId = _chatController.messages.isEmpty
        ? null
        : _chatController.messages.last.id;

    if (newestMessageId == null) {
      return;
    }

    for (var attempt = 0; attempt < 10; attempt += 1) {
      await WidgetsBinding.instance.endOfFrame;

      if (!mounted ||
          widget.highlightedMessageCursor != null ||
          !_chatController.messages.any(
            (message) => message.id == newestMessageId,
          )) {
        return;
      }

      await _chatController.scrollToMessage(
        newestMessageId,
        alignment: 1,
        duration: Duration.zero,
      );
    }
  }

  Future<chat_core.User?> _resolveUser(String userId) async {
    if (userId == widget.identity.userId) {
      return chat_core.User(id: userId, name: widget.identity.displayName);
    }

    if (userId == widget.contact.userId) {
      return chat_core.User(id: userId, name: _contactLabel(widget.contact));
    }

    return chat_core.User(id: userId, name: userId);
  }

  String _displayNameForUser(String userId) {
    if (userId == widget.identity.userId) {
      return widget.identity.displayName;
    }

    if (userId == widget.contact.userId) {
      return _contactLabel(widget.contact);
    }

    return userId;
  }

  void _beginReplyToMessage(chat_core.Message message) {
    final reply = _replySummaryFromMessage(message);
    if (reply == null) {
      return;
    }

    final wasEditing = _editingMessage != null;
    setState(() {
      _cancelEditMessage();
      if (wasEditing) {
        _composerTextController.clear();
      }
      _replyingTo = reply;
      _replyingToStoredMessageId = _pollingController.storedMessageIdFor(
        message.id,
      );
    });
    if (!_composerFocusNode.hasFocus) {
      _composerFocusNode.requestFocus();
    }
  }

  void _startEditMessage(ChatMessageSummary summary) {
    setState(() {
      _editingMessage = summary;
      _clearReplyMode();
      _pendingAttachments = const [];
      _attachmentError = null;
      _composerTextController.value = TextEditingValue(
        text: _editableTextForSummary(summary),
        selection: TextSelection.collapsed(
          offset: _editableTextForSummary(summary).length,
        ),
      );
    });
    if (!_composerFocusNode.hasFocus) {
      _composerFocusNode.requestFocus();
    }
  }

  void _cancelEditMessage() {
    _editingMessage = null;
  }

  Future<void> _requestEditLastMessage() async {
    try {
      final summary = await widget.onFindLastEditableSentMessage(
        widget.contact,
      );
      if (!mounted || summary == null || !_canEditMessageSummary(summary)) {
        return;
      }

      _startEditMessage(summary);
    } catch (_) {
      if (!mounted) {
        return;
      }

      setState(() => _attachmentError = context.t.messageEditFailed);
    }
  }

  void _handleMessageDoubleTap(chat_core.Message message) {
    if (_isDesktopPlatform(defaultTargetPlatform)) {
      _beginReplyToMessage(message);
      return;
    }

    if (!_isMobilePlatform(defaultTargetPlatform) ||
        _isSendingMessage(message) ||
        message.resolvedStatus == chat_core.MessageStatus.error) {
      return;
    }

    unawaited(_toggleThumbsUpReaction(message));
  }

  VoidCallback? _messageSwipeReplyCallback(chat_core.Message message) {
    if (!_isMobilePlatform(defaultTargetPlatform)) {
      return null;
    }

    return () => _beginReplyToMessage(message);
  }

  Future<void> _toggleThumbsUpReaction(chat_core.Message message) async {
    final activeReactionKey = _chatReactionSummaries(message)
        .where((reaction) => reaction.reactedByMe)
        .map((reaction) => reaction.reactionKey)
        .firstOrNull;

    if (activeReactionKey == 'thumbs_up') {
      await _clearReaction(message);
      return;
    }

    await _selectReaction(message, 'thumbs_up');
  }

  ChatReplySummary? _replySummaryFromMessage(chat_core.Message message) {
    if (_isSendingMessage(message)) {
      return null;
    }

    final fileName = switch (message) {
      chat_core.FileMessage(:final name) => name,
      _ => null,
    };
    final previewText = switch (message) {
      chat_core.TextMessage(:final text) => text,
      chat_core.FileMessage(:final name) => name,
      _ => null,
    };

    if (previewText == null || previewText.trim().isEmpty) {
      return null;
    }

    return ChatReplySummary(
      messageId: message.id,
      authorUserId: message.authorId,
      previewText: previewText,
      fileName: fileName,
    );
  }

  void _clearReplyMode() {
    _replyingTo = null;
    _replyingToStoredMessageId = null;
  }

  Future<void> _openReplyTarget(ChatReplySummary reply) async {
    final visibleMessageId = _pollingController.visibleMessageIdFor(
      reply.messageId,
    );
    if (_chatController.messages.any(
      (message) => message.id == visibleMessageId,
    )) {
      _highlightAndScrollToMessage(visibleMessageId);
      return;
    }

    final storedMessageId = _pollingController.storedMessageIdFor(
      reply.messageId,
    );
    late final List<ChatMessageSummary> window;
    try {
      window = await widget.onLoadMessageWindowById(
        widget.contact,
        storedMessageId,
      );
    } catch (_) {
      if (!mounted) {
        return;
      }
      _showSnackBar(context.t.messageNotFound);
      return;
    }

    if (!mounted) {
      return;
    }

    _pollingController.setMessagesFromWindow(window);
    await _applyPolledMessages();
    _highlightAndScrollToMessage(
      _pollingController.visibleMessageIdFor(storedMessageId),
    );
  }

  void _highlightAndScrollToMessage(String messageId) {
    setState(() {
      _replyHighlightedMessageId = messageId;
      _replyHighlightRevision += 1;
    });
    unawaited(_scrollMessageIntoView(messageId));
  }

  Future<void> _selectReaction(
    chat_core.Message message,
    String reactionKey,
  ) async {
    final storedMessageId = _pollingController.storedMessageIdFor(message.id);
    try {
      final updated = await widget.onSetMessageReaction(
        widget.contact,
        storedMessageId,
        reactionKey,
      );
      _pollingController.mergeMessages([updated]);
      await _applyPolledMessages();
    } catch (error) {
      if (!mounted) {
        return;
      }
      _showSnackBar(context.t.reactionFailed(error: error.toString()));
    }
  }

  Future<void> _clearReaction(chat_core.Message message) async {
    final storedMessageId = _pollingController.storedMessageIdFor(message.id);
    try {
      final updated = await widget.onClearMessageReaction(
        widget.contact,
        storedMessageId,
      );
      _pollingController.mergeMessages([updated]);
      await _applyPolledMessages();
    } catch (error) {
      if (!mounted) {
        return;
      }
      _showSnackBar(context.t.reactionFailed(error: error.toString()));
    }
  }

  void _showSnackBar(String message) {
    ScaffoldMessenger.of(context)
      ..hideCurrentSnackBar()
      ..showSnackBar(
        SnackBar(content: Text(message), duration: const Duration(seconds: 2)),
      );
  }

  Future<void> _pickPendingAttachments(AttachmentPickKind kind) async {
    if (_editingMessage != null) {
      return;
    }

    try {
      final files = await widget.onPickAttachments(kind);
      _attachmentError = null;
      _addPendingAttachments(files);
    } catch (error) {
      if (!mounted) {
        return;
      }

      setState(() => _attachmentError = error.toString());
    }
  }

  Future<void> _pastePendingAttachments() async {
    if (_editingMessage != null) {
      return;
    }

    try {
      final files = await widget.onPasteAttachments();
      _attachmentError = null;
      _addPendingAttachments(files);
    } catch (error) {
      if (!mounted) {
        return;
      }

      setState(() => _attachmentError = error.toString());
    }
  }

  void _addPendingAttachments(List<PickedAttachment> files) {
    if (files.isEmpty || !mounted || _editingMessage != null) {
      return;
    }

    setState(() {
      _pendingAttachments = [..._pendingAttachments, ...files];
    });
    _composerFocusNode.requestFocus();
  }

  void _removePendingAttachment(PickedAttachment attachment) {
    setState(() {
      _pendingAttachments = _pendingAttachments
          .where((pending) => !identical(pending, attachment))
          .toList(growable: false);
    });
  }

  void _openPendingAttachment(PickedAttachment attachment) {
    final files = _pendingImageFiles();
    final index = files.indexWhere(
      (file) =>
          file.localPath == attachment.path &&
          file.fileName == attachment.fileName,
    );
    if (index == -1) {
      return;
    }

    Navigator.of(context).push(
      MaterialPageRoute<void>(
        builder: (_) => PhotoViewerScreen(files: files, initialIndex: index),
      ),
    );
  }

  List<FileItemSummary> _pendingImageFiles() {
    return [
      for (final attachment in _pendingAttachments)
        if (attachment.presentation == 'image' &&
            File(attachment.path).existsSync())
          FileItemSummary(
            fileId: 'pending:${attachment.path}',
            fileName: attachment.fileName,
            mimeType: attachment.mimeType,
            presentation: attachment.presentation,
            size: attachment.sizeBytes ?? File(attachment.path).lengthSync(),
            localPath: attachment.path,
            status: 'pending',
          ),
    ];
  }

  Future<void> _refreshVoiceCapability() async {
    final requestId = ++_voiceCapabilityRequestId;
    final contactUserId = widget.contact.userId;
    final service = widget.voiceRecordingService;
    var available = false;
    try {
      available = await service.isAvailable();
    } catch (_) {
      available = false;
    }
    if (mounted &&
        requestId == _voiceCapabilityRequestId &&
        widget.contact.userId == contactUserId &&
        widget.voiceRecordingService == service) {
      setState(() => _voiceRecordingAvailable = available);
    }
  }

  Future<void> _refreshVoicePlaybackCapability() async {
    final requestId = ++_voicePlaybackCapabilityRequestId;
    final contactUserId = widget.contact.userId;
    final controller = widget.voicePlaybackController;
    var available = false;
    try {
      available = await controller.isAvailable();
    } catch (_) {
      available = false;
    }
    if (mounted &&
        requestId == _voicePlaybackCapabilityRequestId &&
        widget.contact.userId == contactUserId &&
        widget.voicePlaybackController == controller) {
      setState(() => _voicePlaybackAvailable = available);
    }
  }

  Future<void> _refreshVideoNotePlaybackCapability() async {
    final requestId = ++_videoNotePlaybackCapabilityRequestId;
    final contactUserId = widget.contact.userId;
    final controller = widget.videoNotePlaybackController;
    var available = false;
    try {
      available = await controller.isAvailable();
    } catch (_) {
      available = false;
    }
    if (mounted &&
        requestId == _videoNotePlaybackCapabilityRequestId &&
        widget.contact.userId == contactUserId &&
        widget.videoNotePlaybackController == controller) {
      setState(() => _videoNotePlaybackAvailable = available);
    }
  }

  Future<void> _refreshVideoCapability() async {
    final requestId = ++_videoCapabilityRequestId;
    final contactUserId = widget.contact.userId;
    final service = widget.videoNoteRecordingService;
    var available = false;
    try {
      available = await service.isAvailable();
    } catch (_) {
      available = false;
    }
    if (mounted &&
        requestId == _videoCapabilityRequestId &&
        widget.contact.userId == contactUserId &&
        widget.videoNoteRecordingService == service) {
      setState(() => _videoRecordingAvailable = available);
    }
  }

  Future<void> _startVoiceRecording() async {
    if (_voiceSession != null ||
        _voiceStartInFlight ||
        !_voiceRecordingAvailable) {
      return;
    }

    final requestId = ++_voiceRecordingRequestId;
    _voiceStartInFlight = true;
    _pendingVoiceRecordingAction = null;
    try {
      final session = await widget.voiceRecordingService.start();
      if (!mounted || requestId != _voiceRecordingRequestId) {
        if (requestId == _voiceRecordingRequestId) {
          _voiceStartInFlight = false;
          _pendingVoiceRecordingAction = null;
        }
        await _cancelVoiceSession(session, reportError: mounted);
        return;
      }

      final pendingAction = _pendingVoiceRecordingAction;
      _voiceStartInFlight = false;
      _pendingVoiceRecordingAction = null;
      _attachVoiceSession(session);
      if (pendingAction == _PendingVoiceRecordingAction.stop) {
        await _stopVoiceRecording();
      } else if (pendingAction == _PendingVoiceRecordingAction.cancel) {
        await _cancelVoiceRecording();
      }
    } catch (error) {
      if (requestId == _voiceRecordingRequestId) {
        _voiceStartInFlight = false;
        _pendingVoiceRecordingAction = null;
      }
      if (mounted) {
        setState(() {
          _voiceRecordingAvailable = false;
          _attachmentError = error.toString();
        });
      }
    }
  }

  void _attachVoiceSession(VoiceRecordingSession session) {
    _clearVoiceSessionState();
    _voiceSession = session;
    _voiceElapsedMillis = 0;
    _voiceWaveform = const [];
    _voiceElapsedSubscription = session.elapsedMillis.listen((elapsedMillis) {
      if (mounted && identical(_voiceSession, session)) {
        setState(() => _voiceElapsedMillis = elapsedMillis);
      }
    });
    _voiceWaveformSubscription = session.liveWaveform.listen((waveform) {
      if (mounted && identical(_voiceSession, session)) {
        setState(() => _voiceWaveform = List<int>.unmodifiable(waveform));
      }
    });
    if (mounted) {
      setState(() {});
    }
  }

  void _clearVoiceSessionState({bool notify = false}) {
    unawaited(_voiceElapsedSubscription?.cancel());
    unawaited(_voiceWaveformSubscription?.cancel());
    _voiceElapsedSubscription = null;
    _voiceWaveformSubscription = null;
    _voiceSession = null;
    _voiceElapsedMillis = 0;
    _voiceWaveform = const [];
    if (notify && mounted) {
      setState(() {});
    }
  }

  Future<void> _stopVoiceRecording() async {
    final session = _voiceSession;
    if (session == null && _voiceStartInFlight) {
      _pendingVoiceRecordingAction = _PendingVoiceRecordingAction.stop;
      return;
    }
    if (session == null) {
      return;
    }

    _clearVoiceSessionState(notify: true);
    RecordedVoiceMessage? recorded;
    try {
      recorded = await session.stop();
    } catch (error) {
      if (mounted) {
        setState(() => _attachmentError = error.toString());
      }
      return;
    }
    if (recorded == null || recorded.durationMillis < minVoiceDurationMillis) {
      return;
    }

    await _sendPendingVoice(recorded);
  }

  Future<void> _cancelVoiceRecording() async {
    final session = _voiceSession;
    if (session == null && _voiceStartInFlight) {
      _pendingVoiceRecordingAction = _PendingVoiceRecordingAction.cancel;
      return;
    }
    _clearVoiceSessionState(notify: true);
    if (session != null) {
      await _cancelVoiceSession(session);
    }
  }

  Future<void> _startVideoRecording() async {
    if (_videoSession != null ||
        _videoStartInFlight ||
        !_videoRecordingAvailable) {
      return;
    }

    final requestId = ++_videoRecordingRequestId;
    _videoStartInFlight = true;
    _pendingVideoRecordingAction = null;
    try {
      final session = await widget.videoNoteRecordingService.start();
      if (!mounted || requestId != _videoRecordingRequestId) {
        if (requestId == _videoRecordingRequestId) {
          _videoStartInFlight = false;
          _pendingVideoRecordingAction = null;
        }
        await _cancelVideoSession(session, reportError: mounted);
        return;
      }

      final pendingAction = _pendingVideoRecordingAction;
      _videoStartInFlight = false;
      _pendingVideoRecordingAction = null;
      _attachVideoSession(session, requestId: requestId);
      if (pendingAction == _PendingVoiceRecordingAction.stop) {
        await _stopVideoRecording();
      } else if (pendingAction == _PendingVoiceRecordingAction.cancel) {
        await _cancelVideoRecording();
      }
    } catch (error) {
      if (requestId == _videoRecordingRequestId) {
        _videoStartInFlight = false;
        _pendingVideoRecordingAction = null;
      }
      if (mounted) {
        setState(() {
          _videoRecordingAvailable = false;
          _attachmentError = error.toString();
        });
      }
    }
  }

  void _attachVideoSession(
    VideoNoteRecordingSession session, {
    required int requestId,
  }) {
    _clearVideoSessionState();
    _videoSession = session;
    _videoElapsedMillis = 0;
    unawaited(_handleVideoSessionFinished(session, requestId));
    _videoElapsedSubscription = session.elapsedMillis.listen((elapsedMillis) {
      if (!mounted || !identical(_videoSession, session)) {
        return;
      }
      final clamped = elapsedMillis.clamp(0, maxVideoNoteDurationMillis);
      setState(() => _videoElapsedMillis = clamped);
      if (clamped >= maxVideoNoteDurationMillis) {
        unawaited(_stopVideoRecording());
      }
    });
    if (mounted) {
      setState(() {});
    }
  }

  void _clearVideoSessionState({bool notify = false}) {
    unawaited(_videoElapsedSubscription?.cancel());
    _videoElapsedSubscription = null;
    _videoSession = null;
    _videoElapsedMillis = 0;
    if (notify && mounted) {
      setState(() {});
    }
  }

  Future<void> _stopVideoRecording() async {
    if (_videoStoppingSession != null) {
      return;
    }
    final session = _videoSession;
    if (session == null && _videoStartInFlight) {
      _pendingVideoRecordingAction = _PendingVoiceRecordingAction.stop;
      return;
    }
    if (session == null) {
      return;
    }

    _videoStoppingSession = session;
    _clearVideoSessionState(notify: true);
    unawaited(session.stop().catchError((_) => null));
  }

  Future<void> _cancelVideoRecording() async {
    final stoppingSession = _videoStoppingSession;
    if (stoppingSession != null) {
      _videoRecordingRequestId += 1;
      _videoStoppingSession = null;
      _clearVideoSessionState(notify: true);
      return;
    }
    final session = _videoSession;
    if (session == null && _videoStartInFlight) {
      _pendingVideoRecordingAction = _PendingVoiceRecordingAction.cancel;
      return;
    }
    _videoRecordingRequestId += 1;
    _clearVideoSessionState(notify: true);
    if (session != null) {
      await _cancelVideoSession(session);
    }
  }

  Future<void> _toggleVoicePlayback(FileItemSummary file) async {
    final item = _mediaPlaybackItemForFile(file);
    if (item == null) {
      return;
    }
    try {
      await widget.mediaPlaybackCoordinator.playOrToggle(
        item,
        queue: _localMediaPlaybackItems(),
      );
      if (mounted) {
        setState(() => _attachmentError = null);
      }
    } catch (error) {
      if (mounted) {
        setState(() => _attachmentError = error.toString());
      }
    }
  }

  Future<void> _seekVoicePlayback(FileItemSummary file, double progress) async {
    final item = _mediaPlaybackItemForFile(file);
    if (item == null) {
      return;
    }
    try {
      await widget.mediaPlaybackCoordinator.seek(item, progress);
      if (mounted) {
        setState(() => _attachmentError = null);
      }
    } catch (error) {
      if (mounted) {
        setState(() => _attachmentError = error.toString());
      }
    }
  }

  Future<void> _toggleVideoNotePlayback(FileItemSummary file) async {
    final item = _mediaPlaybackItemForFile(file);
    if (item == null) {
      return;
    }
    try {
      await widget.mediaPlaybackCoordinator.playOrToggle(
        item,
        queue: _localMediaPlaybackItems(),
      );
      if (mounted) {
        setState(() => _attachmentError = null);
      }
    } catch (error) {
      if (mounted) {
        setState(() => _attachmentError = error.toString());
      }
    }
  }

  Future<void> _seekVideoNotePlayback(
    FileItemSummary file,
    double progress,
  ) async {
    final item = _mediaPlaybackItemForFile(file);
    if (item == null) {
      return;
    }
    try {
      await widget.mediaPlaybackCoordinator.seek(item, progress);
      if (mounted) {
        setState(() => _attachmentError = null);
      }
    } catch (error) {
      if (mounted) {
        setState(() => _attachmentError = error.toString());
      }
    }
  }

  Widget _buildVideoNotePreview(FileItemSummary file, bool paused, BoxFit fit) {
    final localPath = file.localPath;
    if (localPath == null || localPath.isEmpty) {
      return const SizedBox.shrink();
    }
    return VideoNoteInlinePreview(
      key: Key('video-note-inline-preview-${file.fileId}'),
      path: localPath,
      paused: paused,
      fit: fit,
    );
  }

  MediaPlaybackItem? _mediaPlaybackItemForFile(FileItemSummary file) {
    for (final item in _localMediaPlaybackItems()) {
      if (item.fileId == file.fileId) {
        return item;
      }
    }
    return null;
  }

  bool _transferContainsFile(
    FileTransferSummary transfer,
    String? targetFileId,
  ) {
    if (targetFileId == null) {
      return false;
    }
    return transfer.files.any((file) => file.fileId == targetFileId);
  }

  List<MediaPlaybackItem> _localMediaPlaybackItems() {
    final messages = [
      for (final message in _chatController.messages)
        ?_sourceSummaryForMessage(message),
    ];
    final messageIds = messages.map((message) => message.messageId).toSet();

    for (final task in _uploadTasks.values) {
      if (task.transfer.contactUserId != widget.contact.userId) {
        continue;
      }
      final uploadMessage = _chatUploadMessage(
        task.transfer,
        senderUserId: widget.identity.userId,
        recipientUserId: task.transfer.contactUserId,
        reply: _uploadReplies[task.transfer.transferId],
      );
      if (messageIds.add(uploadMessage.messageId)) {
        messages.add(uploadMessage);
      }
    }

    messages.sort(_compareChatMessageSummaries);
    return [for (final message in messages) ?_localMediaPlaybackItem(message)];
  }

  MediaPlaybackItem? _localMediaPlaybackItem(ChatMessageSummary message) {
    final transfer = message.fileTransfer;
    if (transfer == null ||
        (transfer.presentation != 'voice' &&
            transfer.presentation != 'video_note') ||
        transfer.files.length != 1) {
      return null;
    }

    final file = transfer.files.single;
    final localPath = file.localPath;
    if (localPath == null || localPath.isEmpty) {
      return null;
    }
    if (transfer.presentation == 'voice') {
      return MediaPlaybackItem.voice(
        contactUserId: widget.contact.userId,
        contactDisplayName: _contactLabel(widget.contact),
        messageId: message.messageId,
        messageCreatedAtMillis: message.createdAtMillis,
        file: file,
      );
    }
    return MediaPlaybackItem.videoNote(
      contactUserId: widget.contact.userId,
      contactDisplayName: _contactLabel(widget.contact),
      messageId: message.messageId,
      messageCreatedAtMillis: message.createdAtMillis,
      file: file,
    );
  }

  int _compareChatMessageSummaries(
    ChatMessageSummary left,
    ChatMessageSummary right,
  ) {
    final createdAt = left.createdAtMillis.compareTo(right.createdAtMillis);
    if (createdAt != 0) {
      return createdAt;
    }
    return left.messageId.compareTo(right.messageId);
  }

  Future<void> _cancelVoiceSession(
    VoiceRecordingSession session, {
    bool reportError = true,
  }) async {
    try {
      await session.cancel();
    } catch (error) {
      if (reportError && mounted) {
        setState(() => _attachmentError = error.toString());
      }
    }
  }

  Future<void> _cancelVideoSession(
    VideoNoteRecordingSession session, {
    bool reportError = true,
  }) async {
    try {
      await session.cancel();
    } catch (error) {
      if (reportError && mounted) {
        setState(() => _attachmentError = error.toString());
      }
    }
  }

  Future<void> _handleVideoSessionFinished(
    VideoNoteRecordingSession session,
    int requestId,
  ) async {
    RecordedVideoNoteMessage? recorded;
    try {
      recorded = await session.finished;
    } catch (error) {
      final current = _isCurrentVideoSessionResult(session, requestId);
      if (current && mounted) {
        setState(() => _attachmentError = error.toString());
      }
      _clearFinishedVideoSession(session, notify: current);
      return;
    }

    final current = _isCurrentVideoSessionResult(session, requestId);
    _clearFinishedVideoSession(session, notify: current);
    if (!current) {
      if (recorded != null) {
        await deleteRecordedVideoNoteFile(recorded);
      }
      return;
    }

    if (recorded == null ||
        recorded.durationMillis < minVideoNoteDurationMillis) {
      if (recorded != null) {
        await deleteRecordedVideoNoteFile(recorded);
      }
      return;
    }

    await _sendPendingVideoNote(recorded);
  }

  bool _isCurrentVideoSessionResult(
    VideoNoteRecordingSession session,
    int requestId,
  ) {
    return mounted &&
        requestId == _videoRecordingRequestId &&
        (identical(_videoSession, session) ||
            identical(_videoStoppingSession, session));
  }

  void _clearFinishedVideoSession(
    VideoNoteRecordingSession session, {
    required bool notify,
  }) {
    if (identical(_videoSession, session)) {
      _clearVideoSessionState(notify: notify);
    }
    if (identical(_videoStoppingSession, session)) {
      _videoStoppingSession = null;
      if (notify && mounted) {
        setState(() {});
      }
    }
  }

  Future<void> _sendPendingVoice(RecordedVoiceMessage recorded) async {
    final replyToMessageId = _replyingToStoredMessageId;
    final reply = _replyingTo;
    try {
      final task = await widget.onSendVoiceMessage(
        widget.contact,
        recorded,
        replyToMessageId: replyToMessageId,
      );
      _attachmentError = null;
      if (task != null && mounted) {
        setState(_clearReplyMode);
      }
      if (task != null) {
        await _startUploadTask(task, reply: reply);
      }
    } catch (error) {
      if (!mounted) {
        return;
      }

      setState(() => _attachmentError = error.toString());
    }
  }

  Future<void> _sendPendingVideoNote(RecordedVideoNoteMessage recorded) async {
    final replyToMessageId = _replyingToStoredMessageId;
    final reply = _replyingTo;
    try {
      final task = await transferRecordedVideoNoteOwnership<FileUploadTask>(
        recorded: recorded,
        transfer: () => widget.onSendVideoNoteMessage(
          widget.contact,
          recorded,
          replyToMessageId: replyToMessageId,
        ),
      );
      _attachmentError = null;
      if (task != null && mounted) {
        setState(_clearReplyMode);
      }
      if (task != null) {
        await _startUploadTask(task, reply: reply);
      }
    } catch (error) {
      if (!mounted) {
        return;
      }

      setState(() => _attachmentError = error.toString());
    }
  }

  Future<void> _sendPendingAttachments({required String caption}) async {
    final files = List<PickedAttachment>.of(_pendingAttachments);
    if (files.isEmpty) {
      return;
    }

    final replyToMessageId = _replyingToStoredMessageId;
    final reply = _replyingTo;
    try {
      final task = await widget.onSendDroppedAttachments(
        files,
        caption: caption.isEmpty ? null : caption,
        replyToMessageId: replyToMessageId,
      );
      _attachmentError = null;
      if (task != null && mounted) {
        setState(() {
          _pendingAttachments = _pendingAttachments
              .where(
                (pending) => !files.any((file) => identical(file, pending)),
              )
              .toList(growable: false);
          _clearReplyMode();
        });
      }
      if (task != null) {
        await _startUploadTask(task, reply: reply);
      }
    } catch (error) {
      if (!mounted) {
        return;
      }

      setState(() => _attachmentError = error.toString());
    }
  }

  Future<void> _retryFileTransfer(String transferId) async {
    final reply = _replyForTransfer(transferId);
    try {
      final task = await widget.onRetryFileTransfer(transferId);
      _attachmentError = null;
      await _startUploadTask(task, reply: reply);
    } catch (error) {
      if (!mounted) {
        return;
      }

      setState(() => _attachmentError = error.toString());
    }
  }

  Future<void> _refreshCallHistory() async {
    final requestId = ++_callHistoryRequestId;
    late final List<CallSessionSummary> sessions;
    try {
      sessions = await widget.onLoadCallHistory(widget.contact);
    } catch (_) {
      return;
    }
    if (!mounted || requestId != _callHistoryRequestId) {
      return;
    }

    setState(() => _callSessions = sessions);
    await _applyPolledMessages();
  }

  ChatReplySummary? _replyForTransfer(String transferId) {
    for (final message in _pollingController.messages) {
      if (message.fileTransfer?.transferId == transferId) {
        return message.reply;
      }
    }

    return null;
  }

  Future<void> _startUploadTask(
    FileUploadTask task, {
    ChatReplySummary? reply,
  }) async {
    final transferId = task.transfer.transferId;
    if (_uploadTasks.containsKey(transferId)) {
      return;
    }

    if (!mounted) {
      await task.cancel();
      return;
    }

    late final StreamSubscription<FileUploadProgress> subscription;
    subscription = task.progress.listen(
      (progress) => _handleUploadProgress(transferId, progress),
      onError: (Object error) {
        if (!mounted) {
          return;
        }

        setState(() => _attachmentError = error.toString());
        unawaited(_finishUpload(transferId, reload: false));
      },
      onDone: () => unawaited(_finishUpload(transferId, reload: true)),
    );

    setState(() {
      _attachmentError = null;
      _uploadTasks[transferId] = task;
      _uploadSubscriptions[transferId] = subscription;
      if (reply != null) {
        _uploadReplies[transferId] = reply;
      }
      _uploadProgress[transferId] = {
        for (final file in task.transfer.files)
          file.fileId: FileUploadProgress(
            transferId: transferId,
            fileId: file.fileId,
            fileName: file.fileName,
            uploadedBytes: 0,
            totalBytes: file.size,
            status: 'uploading',
            error: null,
          ),
      };
    });

    if (task.transfer.contactUserId == widget.contact.userId) {
      _pollingController.mergeMessages([
        _chatUploadMessage(
          task.transfer,
          senderUserId: widget.identity.userId,
          recipientUserId: task.transfer.contactUserId,
          reply: reply,
        ),
      ]);
      await _applyPolledMessages();
    }
  }

  Future<void> _cancelFileTransferUpload(String transferId) async {
    final task = _uploadTasks[transferId];
    if (task == null) {
      return;
    }

    await task.cancel();
    await _finishUpload(transferId, reload: true, cancelSubscription: true);
  }

  void _handleUploadProgress(String transferId, FileUploadProgress progress) {
    if (!mounted || progress.transferId != transferId) {
      return;
    }

    if (progress.status == 'uploading' && progress.fileId != null) {
      setState(() {
        final transferProgress = _uploadProgress.putIfAbsent(
          transferId,
          () => {},
        );
        transferProgress[progress.fileId!] = progress;
      });
      return;
    }

    if (progress.status == 'failed') {
      setState(() {
        _attachmentError = progress.error ?? 'file upload failed';
      });
      unawaited(_finishUpload(transferId, reload: true));
      return;
    }

    if (progress.status == 'canceled') {
      unawaited(_finishUpload(transferId, reload: true));
      return;
    }

    if (progress.status == 'completed') {
      unawaited(_finishUpload(transferId, reload: true));
    }
  }

  Future<void> _finishUpload(
    String transferId, {
    required bool reload,
    bool cancelSubscription = false,
  }) async {
    final subscription = _uploadSubscriptions.remove(transferId);
    _uploadTasks.remove(transferId);
    _uploadReplies.remove(transferId);

    if (cancelSubscription) {
      await subscription?.cancel();
    }

    if (!mounted) {
      return;
    }

    setState(() {
      _uploadProgress.remove(transferId);
    });

    if (reload) {
      await _reloadVisibleMessages();
    }
  }

  Future<void> _downloadFileTransfer(String transferId) async {
    if (_downloadTasks.containsKey(transferId)) {
      return;
    }

    setState(() {
      _downloadProgress[transferId] = {};
      _attachmentError = null;
    });

    try {
      final task = await widget.onDownloadFileTransfer(transferId);
      if (!mounted) {
        await task.cancel();
        return;
      }

      late final StreamSubscription<FileDownloadProgress> subscription;
      subscription = task.progress.listen(
        (progress) => _handleDownloadProgress(transferId, progress),
        onError: (Object error) {
          if (!mounted) {
            return;
          }

          setState(() => _attachmentError = error.toString());
          unawaited(_finishDownload(transferId, reload: false));
        },
        onDone: () => unawaited(_finishDownload(transferId, reload: true)),
      );

      setState(() {
        _downloadTasks[transferId] = task;
        _downloadSubscriptions[transferId] = subscription;
      });
    } catch (error) {
      if (!mounted) {
        return;
      }

      setState(() => _attachmentError = error.toString());
      await _finishDownload(transferId, reload: false);
    }
  }

  Future<void> _cancelFileTransferDownload(String transferId) async {
    final task = _downloadTasks[transferId];
    if (task == null) {
      return;
    }

    await task.cancel();
    await _finishDownload(transferId, reload: true, cancelSubscription: true);
  }

  void _handleDownloadProgress(
    String transferId,
    FileDownloadProgress progress,
  ) {
    if (!mounted || progress.transferId != transferId) {
      return;
    }

    if (progress.status == 'downloading' && progress.fileId != null) {
      setState(() {
        final transferProgress = _downloadProgress.putIfAbsent(
          transferId,
          () => {},
        );
        transferProgress[progress.fileId!] = progress;
      });
      return;
    }

    if (progress.status == 'failed') {
      setState(() {
        _attachmentError = progress.error ?? 'file download failed';
      });
      unawaited(_finishDownload(transferId, reload: false));
      return;
    }

    if (progress.status == 'canceled') {
      unawaited(_finishDownload(transferId, reload: true));
      return;
    }

    if (progress.status == 'completed') {
      unawaited(_finishDownload(transferId, reload: true));
    }
  }

  Future<void> _finishDownload(
    String transferId, {
    required bool reload,
    bool cancelSubscription = false,
  }) async {
    final subscription = _downloadSubscriptions.remove(transferId);
    _downloadTasks.remove(transferId);

    if (cancelSubscription) {
      await subscription?.cancel();
    }

    if (!mounted) {
      return;
    }

    setState(() {
      _downloadProgress.remove(transferId);
    });

    if (reload) {
      await _reloadVisibleMessages();
    }
  }

  void _clearDownloadState({required bool cancelActive}) {
    if (cancelActive) {
      for (final task in _downloadTasks.values) {
        unawaited(task.cancel());
      }
    }

    for (final subscription in _downloadSubscriptions.values) {
      unawaited(subscription.cancel());
    }

    _downloadTasks.clear();
    _downloadSubscriptions.clear();
    _downloadProgress.clear();
  }

  void _clearUploadState({required bool cancelActive}) {
    if (cancelActive) {
      for (final task in _uploadTasks.values) {
        unawaited(task.cancel());
      }
    }

    for (final subscription in _uploadSubscriptions.values) {
      unawaited(subscription.cancel());
    }

    _uploadTasks.clear();
    _uploadSubscriptions.clear();
    _uploadProgress.clear();
    _uploadReplies.clear();
  }

  bool _isDownloading(String transferId) {
    return _downloadTasks.containsKey(transferId) ||
        _downloadProgress.containsKey(transferId);
  }

  bool _isUploading(String transferId) {
    return _uploadTasks.containsKey(transferId) ||
        _uploadProgress.containsKey(transferId);
  }

  Future<void> _openFile(FileItemSummary file) async {
    try {
      await widget.onOpenFile(file);
      _attachmentError = null;
    } catch (error) {
      if (!mounted) {
        return;
      }

      setState(() => _attachmentError = error.toString());
    }
  }

  void _openPhotoViewer(FileItemSummary file) {
    final files = _visibleLocalImageFiles();
    final index = files.indexWhere((photo) => photo.fileId == file.fileId);
    if (index == -1) {
      return;
    }

    Navigator.of(context).push(
      MaterialPageRoute<void>(
        builder: (_) => PhotoViewerScreen(files: files, initialIndex: index),
      ),
    );
  }

  Future<void> _saveFileAs(FileItemSummary file) async {
    try {
      final savedPath = await widget.onSaveFile(file);
      _attachmentError = null;

      if (!mounted || savedPath == null) {
        return;
      }

      ScaffoldMessenger.of(context)
        ..hideCurrentSnackBar()
        ..showSnackBar(
          SnackBar(
            content: Text(context.t.fileSavedTo(path: savedPath)),
            duration: const Duration(seconds: 2),
          ),
        );
    } catch (error) {
      if (!mounted) {
        return;
      }

      setState(() => _attachmentError = error.toString());
    }
  }

  Future<void> _showFileInFolder(FileItemSummary file) async {
    try {
      await widget.onShowFileInFolder(file);
      _attachmentError = null;
    } catch (error) {
      if (!mounted) {
        return;
      }

      setState(() => _attachmentError = error.toString());
    }
  }

  List<MessageContextMenuAction> _fileContextActions(
    FileItemSummary file,
    Translations l10n,
  ) {
    if (file.localPath == null || file.localPath!.isEmpty) {
      return const [];
    }

    return [
      MessageContextMenuAction(
        key: Key('file-context-save-as-${file.fileId}'),
        icon: Icons.save_alt_outlined,
        label: widget.canShowFileInFolder ? l10n.saveAs : l10n.saveToDownloads,
        onSelected: () => _saveFileAs(file),
      ),
      if (widget.canShowFileInFolder)
        MessageContextMenuAction(
          key: Key('file-context-show-in-folder-${file.fileId}'),
          icon: Icons.folder_open_outlined,
          label: l10n.showInFolder,
          onSelected: () => _showFileInFolder(file),
        ),
    ];
  }

  List<MessageContextMenuAction> _messageContextActions(
    chat_core.Message message,
    Translations l10n,
  ) {
    if (_isSendingMessage(message)) {
      return const [];
    }

    final source = _sourceSummaryForMessage(message);

    return [
      if (source != null && _canEditMessageSummary(source))
        MessageContextMenuAction(
          key: Key('message-edit-action-${message.id}'),
          icon: Icons.edit_outlined,
          label: l10n.editMessage,
          onSelected: () async => _startEditMessage(source),
        ),
      MessageContextMenuAction(
        key: Key('message-reply-action-${message.id}'),
        icon: Icons.reply,
        label: l10n.reply,
        onSelected: () async => _beginReplyToMessage(message),
      ),
      MessageContextMenuAction(
        key: const Key('message-action-forward'),
        icon: Icons.shortcut,
        label: l10n.forward,
        onSelected: () => _forwardMessage(message),
      ),
      if (source != null && _canDeleteMessageSummary(source))
        MessageContextMenuAction(
          key: Key('message-delete-action-${message.id}'),
          icon: Icons.delete_outline,
          label: l10n.deleteMessage,
          onSelected: () => _confirmAndDeleteMessage(message),
        ),
    ];
  }

  bool _canDeleteMessageSummary(ChatMessageSummary summary) {
    if (summary.isPendingDelete || summary.deliveryStatus == 'sending') {
      return false;
    }

    return true;
  }

  bool _canDeleteForEveryone(ChatMessageSummary summary) {
    if (summary.fileTransfer?.status == 'failed') {
      return false;
    }

    return summary.isOutgoing &&
        summary.senderUserId == widget.identity.userId &&
        summary.deliveryStatus != 'failed' &&
        summary.deliveryStatus != 'sending' &&
        !summary.isPendingDelete;
  }

  Future<void> _confirmAndDeleteMessage(chat_core.Message message) async {
    final source = _sourceSummaryForMessage(message);
    if (source == null || !_canDeleteMessageSummary(source)) {
      _showSnackBar(context.t.messageNotFound);
      return;
    }

    final deleteForEveryone = await _showDeleteMessageDialog(source);
    if (deleteForEveryone == null || !mounted) {
      return;
    }

    _pollingController.markMessagePendingDelete(message.id);
    try {
      if (deleteForEveryone) {
        await widget.onDeleteMessageForEveryone(
          widget.contact,
          source.messageId,
        );
      } else {
        await widget.onHideMessage(widget.contact, source.messageId);
      }
    } catch (_) {
      _pollingController.restoreMessage(source);
      if (!mounted) {
        return;
      }

      _showSnackBar(context.t.messageDeleteFailed);
    }
  }

  Future<bool?> _showDeleteMessageDialog(ChatMessageSummary source) {
    final settings = AppSettingsScope.of(context);
    final canDeleteForEveryone = _canDeleteForEveryone(source);
    var alsoDeleteForContact = settings.alsoDeleteForContactByDefault;

    return showDialog<bool>(
      context: context,
      builder: (dialogContext) {
        return StatefulBuilder(
          builder: (context, setDialogState) {
            return AlertDialog(
              key: const Key('delete-message-dialog'),
              title: Text(context.t.deleteMessage),
              content: Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(context.t.deleteMessageQuestion),
                  if (canDeleteForEveryone) ...[
                    const SizedBox(height: 8),
                    CheckboxListTile(
                      key: const Key('also-delete-for-contact-checkbox'),
                      value: alsoDeleteForContact,
                      onChanged: (value) {
                        setDialogState(() {
                          alsoDeleteForContact = value ?? false;
                        });
                      },
                      contentPadding: EdgeInsets.zero,
                      controlAffinity: ListTileControlAffinity.leading,
                      title: Text(
                        context.t.alsoDeleteForContact(
                          name: _contactLabel(widget.contact),
                        ),
                      ),
                    ),
                  ],
                ],
              ),
              actions: [
                TextButton(
                  onPressed: () => Navigator.of(dialogContext).pop(),
                  child: Text(context.t.cancel),
                ),
                FilledButton(
                  key: const Key('delete-message-confirm'),
                  onPressed: () async {
                    if (canDeleteForEveryone) {
                      await settings.setAlsoDeleteForContactByDefault(
                        alsoDeleteForContact,
                      );
                    }

                    if (dialogContext.mounted) {
                      Navigator.of(
                        dialogContext,
                      ).pop(canDeleteForEveryone && alsoDeleteForContact);
                    }
                  },
                  child: Text(context.t.deleteMessage),
                ),
              ],
            );
          },
        );
      },
    );
  }

  List<MessageContextMenuReaction> _messageContextReactions(
    chat_core.Message message,
  ) {
    if (_isSendingMessage(message) ||
        message.resolvedStatus == chat_core.MessageStatus.error) {
      return const [];
    }

    final activeReactionKey = _chatReactionSummaries(message)
        .where((reaction) => reaction.reactedByMe)
        .map((reaction) => reaction.reactionKey)
        .firstOrNull;

    return [
      for (final reaction in _reactionOptions)
        MessageContextMenuReaction(
          key: Key('message-reaction-${message.id}-${reaction.key}'),
          reactionKey: reaction.key,
          emoji: reaction.emoji,
          selected: activeReactionKey == reaction.key,
          onSelected: () => activeReactionKey == reaction.key
              ? _clearReaction(message)
              : _selectReaction(message, reaction.key),
        ),
    ];
  }

  bool _canEditMessageSummary(ChatMessageSummary summary) {
    if (!summary.isOutgoing ||
        summary.senderUserId != widget.identity.userId ||
        summary.deliveryStatus == 'failed' ||
        summary.deliveryStatus == 'sending' ||
        summary.isPendingDelete) {
      return false;
    }

    final transfer = summary.fileTransfer;
    if (transfer != null) {
      return transfer.status != 'failed';
    }

    return summary.text.trim().isNotEmpty &&
        !_isContactCodeMessage(summary.text);
  }

  String _editableTextForSummary(ChatMessageSummary summary) {
    final caption = summary.fileTransfer?.caption;
    if (caption != null) {
      return caption;
    }

    if (summary.fileTransfer != null) {
      return '';
    }

    return summary.text;
  }

  Widget? _replyHeader(chat_core.Message message, bool isSentByMe) {
    final reply = _chatReplySummary(message);
    if (reply == null) {
      return null;
    }

    return MessageContextTapShield(
      child: MessageReplyPreview(
        key: Key('message-reply-preview-${message.id}'),
        reply: reply,
        authorLabel: _displayNameForUser(reply.authorUserId),
        isSentByMe: isSentByMe,
        compact: true,
        onTap: () => unawaited(_openReplyTarget(reply)),
      ),
    );
  }

  Widget? _forwardHeader(chat_core.Message message, bool isSentByMe) {
    final forwarded = _chatForwardSummary(message);
    if (forwarded == null) {
      return null;
    }

    return MessageForwardHeader(
      key: Key('message-forward-header-${message.id}'),
      forwarded: forwarded,
      isSentByMe: isSentByMe,
    );
  }

  Widget? _messageHeader(chat_core.Message message, bool isSentByMe) {
    final forwardHeader = _forwardHeader(message, isSentByMe);
    final replyHeader = _replyHeader(message, isSentByMe);

    if (forwardHeader == null) {
      return replyHeader;
    }

    if (replyHeader == null) {
      return forwardHeader;
    }

    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [forwardHeader, const SizedBox(height: 6), replyHeader],
    );
  }

  Future<void> _forwardMessage(chat_core.Message message) async {
    final source = _sourceSummaryForMessage(message);
    if (source == null) {
      _showSnackBar(context.t.messageNotFound);
      return;
    }

    if (!_canForwardFileTransfer(source.fileTransfer)) {
      if (mounted) {
        setState(() => _attachmentError = null);
      } else {
        _attachmentError = null;
      }
      _showSnackBar(context.t.forwardFileUnavailable);
      return;
    }

    try {
      final task = await widget.onForwardMessage(widget.contact, source);
      if (mounted) {
        setState(() => _attachmentError = null);
      } else {
        _attachmentError = null;
      }
      if (task != null) {
        await _startUploadTask(task);
      }
    } catch (error) {
      if (!mounted) {
        return;
      }

      if (_isInvalidFileTransferError(error)) {
        setState(() => _attachmentError = null);
        _showSnackBar(context.t.forwardFileUnavailable);
        return;
      }

      setState(() => _attachmentError = error.toString());
    }
  }

  ChatMessageSummary? _sourceSummaryForMessage(chat_core.Message message) {
    final visibleMessageId = message.id;
    final storedMessageId = _pollingController.storedMessageIdFor(
      visibleMessageId,
    );
    final metadataSource = message.metadata?['sourceSummary'];
    if (metadataSource is ChatMessageSummary) {
      if (metadataSource.messageId == storedMessageId) {
        return metadataSource;
      }
      return _copySourceSummary(metadataSource, messageId: storedMessageId);
    }

    for (final source in _pollingController.messages) {
      if (source.messageId == visibleMessageId) {
        if (source.messageId == storedMessageId) {
          return source;
        }

        return _copySourceSummary(source, messageId: storedMessageId);
      }
    }

    for (final source in _pollingController.messages) {
      if (source.messageId == storedMessageId) {
        return source;
      }
    }

    return null;
  }

  ChatMessageSummary _copySourceSummary(
    ChatMessageSummary source, {
    required String messageId,
  }) {
    return ChatMessageSummary(
      messageId: messageId,
      senderUserId: source.senderUserId,
      recipientUserId: source.recipientUserId,
      text: source.text,
      createdAtMillis: source.createdAtMillis,
      isOutgoing: source.isOutgoing,
      editedAtMillis: source.editedAtMillis,
      isEdited: source.isEdited,
      isPendingDelete: source.isPendingDelete,
      deliveryStatus: source.deliveryStatus,
      fileTransfer: source.fileTransfer,
      reply: source.reply,
      forwarded: source.forwarded,
      reactions: source.reactions,
    );
  }

  Widget _deletingSnapshot({
    required chat_core.Message message,
    required Widget child,
  }) {
    return DeleteSnapEffect(
      key: Key('delete-snap-effect-${message.id}'),
      onCompleted: () {
        if (!mounted) {
          return;
        }

        _pollingController.completeSnapRemoval(message.id);
      },
      child: IgnorePointer(child: child),
    );
  }

  Widget _messageWithReactionChips({
    required chat_core.Message message,
    required bool isSentByMe,
    required Widget child,
  }) {
    final chips = _reactionChipsPadding(
      message: message,
      isSentByMe: isSentByMe,
    );
    if (chips is SizedBox) {
      return child;
    }

    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: isSentByMe
          ? CrossAxisAlignment.end
          : CrossAxisAlignment.start,
      children: [child, chips],
    );
  }

  Widget _reactionChipsPadding({
    required chat_core.Message message,
    required bool isSentByMe,
  }) {
    final reactions = _chatReactionSummaries(message);
    if (reactions.isEmpty) {
      return const SizedBox.shrink();
    }

    return Padding(
      padding: const EdgeInsets.only(top: 4),
      child: MessageContextTapShield(
        child: MessageReactionChips(
          messageId: message.id,
          reactions: reactions,
          onReactionSelected: (reaction) => unawaited(
            reaction.reactedByMe
                ? _clearReaction(message)
                : _selectReaction(message, reaction.reactionKey),
          ),
        ),
      ),
    );
  }

  List<chat_core.Message> _nextVisibleMessages() {
    final messages = List<ChatMessageSummary>.of(_pollingController.messages);
    final messageIds = messages.map((message) => message.messageId).toSet();
    final deletingMessages = List<ChatMessageSummary>.of(
      _pollingController.deletingMessages,
    );

    for (final task in _uploadTasks.values) {
      if (task.transfer.contactUserId != widget.contact.userId) {
        continue;
      }

      final uploadMessage = _chatUploadMessage(
        task.transfer,
        senderUserId: widget.identity.userId,
        recipientUserId: task.transfer.contactUserId,
        reply: _uploadReplies[task.transfer.transferId],
      );
      if (messageIds.add(uploadMessage.messageId)) {
        messages.add(uploadMessage);
      }
    }

    messages.sort((left, right) {
      final createdAt = left.createdAtMillis.compareTo(right.createdAtMillis);
      if (createdAt != 0) {
        return createdAt;
      }

      return left.messageId.compareTo(right.messageId);
    });

    deletingMessages.sort((left, right) {
      final createdAt = left.createdAtMillis.compareTo(right.createdAtMillis);
      if (createdAt != 0) {
        return createdAt;
      }

      return left.messageId.compareTo(right.messageId);
    });

    final visible = messages.map(_chatMessage).toList();
    for (final session in _callSessions) {
      if (session.mediaKind != 'audio') {
        continue;
      }

      visible.add(_chatCallEventMessage(session));
    }
    for (final deleting in deletingMessages) {
      if (messageIds.contains(deleting.messageId)) {
        continue;
      }

      visible.add(_chatMessage(deleting, deletingSnapshot: true));
    }
    visible.sort((left, right) {
      final createdAt =
          (left.createdAt ?? DateTime.fromMillisecondsSinceEpoch(0)).compareTo(
            right.createdAt ?? DateTime.fromMillisecondsSinceEpoch(0),
          );
      if (createdAt != 0) {
        return createdAt;
      }

      return left.id.compareTo(right.id);
    });

    return visible;
  }

  chat_core.Message _chatCallEventMessage(CallSessionSummary session) {
    return chat_core.Message.custom(
      id: 'call-event-${session.callId}',
      authorId: session.direction == 'outgoing'
          ? widget.identity.userId
          : widget.contact.userId,
      createdAt: DateTime.fromMillisecondsSinceEpoch(
        session.endedAtMillis ??
            session.answeredAtMillis ??
            session.startedAtMillis,
      ),
      metadata: {_callEventSessionMetadataKey: session},
    );
  }

  List<FileItemSummary> _visibleLocalImageFiles() {
    final transfers = <String, FileTransferSummary>{};
    for (final message in _pollingController.messages) {
      final transfer = message.fileTransfer;
      if (transfer != null) {
        transfers[transfer.transferId] = transfer;
      }
    }

    for (final task in _uploadTasks.values) {
      transfers.putIfAbsent(task.transfer.transferId, () => task.transfer);
    }

    final sortedTransfers = transfers.values.toList(growable: false)
      ..sort((left, right) {
        final createdAt = left.createdAtMillis.compareTo(right.createdAtMillis);
        if (createdAt != 0) {
          return createdAt;
        }

        return left.transferId.compareTo(right.transferId);
      });

    return [
      for (final transfer in sortedTransfers)
        for (final file in transfer.files)
          if (_isLocalImageFile(file)) file,
    ];
  }
}

bool _isLocalImageFile(FileItemSummary file) {
  return file.presentation == 'image' &&
      file.localPath != null &&
      file.localPath!.isNotEmpty;
}

class _HighlightedMessage extends StatelessWidget {
  const _HighlightedMessage({
    super.key,
    required this.highlighted,
    required this.highlightRevision,
    required this.child,
  });

  final bool highlighted;
  final int highlightRevision;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    if (!highlighted) {
      return child;
    }

    return TweenAnimationBuilder<double>(
      key: ValueKey(highlightRevision),
      tween: Tween(begin: 1, end: 0),
      duration: const Duration(seconds: 5),
      curve: Curves.easeOutCubic,
      child: child,
      builder: (context, intensity, child) {
        final theme = Theme.of(context);
        final colorScheme = theme.colorScheme;
        final highlightedPrimary = Color.alphaBlend(
          colorScheme.onPrimary.withValues(alpha: 0.20),
          colorScheme.primary,
        );
        final highlightedSurface = Color.alphaBlend(
          colorScheme.primary.withValues(
            alpha: colorScheme.brightness == Brightness.dark ? 0.34 : 0.18,
          ),
          colorScheme.surfaceContainer,
        );

        return Theme(
          data: theme.copyWith(
            colorScheme: colorScheme.copyWith(
              primary: Color.lerp(
                colorScheme.primary,
                highlightedPrimary,
                intensity,
              ),
              surfaceContainer: Color.lerp(
                colorScheme.surfaceContainer,
                highlightedSurface,
                intensity,
              ),
            ),
          ),
          child: child!,
        );
      },
    );
  }
}

bool _sameMessageOrder(
  List<chat_core.Message> current,
  List<chat_core.Message> next,
) {
  if (current.length != next.length) {
    return false;
  }

  for (var index = 0; index < current.length; index += 1) {
    if (current[index].id != next[index].id) {
      return false;
    }
  }

  return true;
}

ChatReplySummary? _chatReplySummary(chat_core.Message message) {
  return message.metadata?['reply'] as ChatReplySummary?;
}

ChatForwardSummary? _chatForwardSummary(chat_core.Message message) {
  return message.metadata?['hognetForwarded'] as ChatForwardSummary?;
}

List<ChatReactionSummary> _chatReactionSummaries(chat_core.Message message) {
  return switch (message.metadata?['reactions']) {
    final List<ChatReactionSummary> reactions => reactions,
    _ => const [],
  };
}

bool _isEditedMessage(chat_core.Message message) {
  return message.metadata?['isEdited'] == true;
}

Map<String, List<String>>? _chatCoreReactions(
  List<ChatReactionSummary> reactions,
) {
  if (reactions.isEmpty) {
    return null;
  }

  return {
    for (final reaction in reactions) reaction.reactionKey: reaction.userIds,
  };
}

Map<String, Object?>? _chatMetadata(
  ChatMessageSummary message, {
  FileTransferSummary? transfer,
  bool sending = false,
  bool deletingSnapshot = false,
}) {
  final metadata = <String, Object?>{
    'sourceSummary': message,
    'fileTransfer': ?transfer,
    if (sending) 'sending': true,
    if (deletingSnapshot) 'deletingSnapshot': true,
    if (message.isEdited) 'isEdited': true,
    'reply': ?message.reply,
    'hognetForwarded': ?message.forwarded,
    if (message.reactions.isNotEmpty) 'reactions': message.reactions,
  };

  return metadata.isEmpty ? null : metadata;
}

class _EditedMessageFooter extends StatelessWidget {
  const _EditedMessageFooter({
    required this.label,
    required this.textStyle,
    required this.timeAndStatus,
  });

  final String label;
  final TextStyle textStyle;
  final Widget timeAndStatus;

  @override
  Widget build(BuildContext context) {
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        Text(label, style: textStyle),
        const SizedBox(width: 4),
        timeAndStatus,
      ],
    );
  }
}

bool _isSendingMessage(chat_core.Message message) {
  return message.metadata?['sending'] == true;
}

bool _isDeletingSnapshot(chat_core.Message message) {
  return message.metadata?['deletingSnapshot'] == true;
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

bool _isMobilePlatform(TargetPlatform platform) {
  return switch (platform) {
    TargetPlatform.android || TargetPlatform.iOS => true,
    TargetPlatform.fuchsia ||
    TargetPlatform.linux ||
    TargetPlatform.macOS ||
    TargetPlatform.windows => false,
  };
}

const _reactionOptions = [
  _ReactionOption('thumbs_up', '👍'),
  _ReactionOption('heart', '❤️'),
  _ReactionOption('laugh', '😂'),
  _ReactionOption('surprise', '😮'),
  _ReactionOption('sad', '😢'),
  _ReactionOption('pray', '🙏'),
  _ReactionOption('angry', '😡'),
];

class _ReactionOption {
  const _ReactionOption(this.key, this.emoji);

  final String key;
  final String emoji;
}

class _ChatLoadingSkeleton extends StatelessWidget {
  const _ChatLoadingSkeleton();

  @override
  Widget build(BuildContext context) {
    return ListView(
      key: const Key('chat-loading-skeleton'),
      padding: const EdgeInsets.fromLTRB(18, 24, 18, 112),
      children: const [
        _ChatLoadingSkeletonBubble(
          alignment: Alignment.centerLeft,
          widthFactor: 0.48,
          lineFractions: [0.72, 0.44],
        ),
        _ChatLoadingSkeletonBubble(
          alignment: Alignment.centerRight,
          widthFactor: 0.36,
          outgoing: true,
          lineFractions: [0.68],
        ),
        _ChatLoadingSkeletonBubble(
          alignment: Alignment.centerLeft,
          widthFactor: 0.58,
          lineFractions: [0.84, 0.62, 0.36],
        ),
        _ChatLoadingSkeletonBubble(
          alignment: Alignment.centerRight,
          widthFactor: 0.44,
          outgoing: true,
          lineFractions: [0.74, 0.42],
        ),
        _ChatLoadingSkeletonBubble(
          alignment: Alignment.centerLeft,
          widthFactor: 0.40,
          lineFractions: [0.80],
        ),
      ],
    );
  }
}

class _ChatLoadingSkeletonBubble extends StatelessWidget {
  const _ChatLoadingSkeletonBubble({
    required this.alignment,
    required this.widthFactor,
    required this.lineFractions,
    this.outgoing = false,
  });

  final Alignment alignment;
  final double widthFactor;
  final List<double> lineFractions;
  final bool outgoing;

  @override
  Widget build(BuildContext context) {
    final colorScheme = Theme.of(context).colorScheme;
    final bubbleColor = outgoing
        ? Color.alphaBlend(
            colorScheme.primary.withValues(alpha: 0.26),
            colorScheme.surfaceContainerHighest,
          )
        : colorScheme.surfaceContainerHighest;
    final lineColor = colorScheme.onSurface.withValues(
      alpha: colorScheme.brightness == Brightness.dark ? 0.16 : 0.10,
    );

    return Align(
      alignment: alignment,
      child: FractionallySizedBox(
        widthFactor: widthFactor,
        child: Container(
          margin: const EdgeInsets.only(bottom: 12),
          padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 12),
          decoration: BoxDecoration(
            color: bubbleColor,
            borderRadius: BorderRadius.circular(14),
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              for (var index = 0; index < lineFractions.length; index += 1) ...[
                FractionallySizedBox(
                  alignment: Alignment.centerLeft,
                  widthFactor: lineFractions[index],
                  child: DecoratedBox(
                    decoration: BoxDecoration(
                      color: lineColor,
                      borderRadius: BorderRadius.circular(999),
                    ),
                    child: SizedBox(height: index == 0 ? 14 : 10),
                  ),
                ),
                if (index != lineFractions.length - 1)
                  const SizedBox(height: 8),
              ],
            ],
          ),
        ),
      ),
    );
  }
}

class _ChatHeader extends StatelessWidget {
  const _ChatHeader({
    required this.contact,
    required this.onOpenContactDetails,
    required this.onStartVoiceCall,
    required this.onSearchMessages,
    this.onBack,
  });

  final ContactSummary contact;
  final VoidCallback onOpenContactDetails;
  final VoidCallback? onStartVoiceCall;
  final VoidCallback onSearchMessages;
  final VoidCallback? onBack;

  @override
  Widget build(BuildContext context) {
    final colorScheme = Theme.of(context).colorScheme;
    final l10n = context.t;
    final contactLabel = _contactLabel(contact);
    final hasPresenceLabel =
        _isOnline(contact) || contact.lastSeenAtMillis != null;

    return DecoratedBox(
      decoration: BoxDecoration(
        color: colorScheme.surface,
        border: Border(
          bottom: BorderSide(color: Theme.of(context).dividerColor),
        ),
      ),
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 14),
        child: Row(
          children: [
            if (onBack case final back?) ...[
              IconButton(
                key: const Key('back-to-chat-list'),
                tooltip: l10n.back,
                onPressed: back,
                icon: const Icon(Icons.arrow_back),
              ),
              const SizedBox(width: 4),
            ],
            InkWell(
              onTap: onOpenContactDetails,
              borderRadius: BorderRadius.circular(999),
              child: ContactAvatar(
                label: contactLabel,
                avatarBytes: contact.avatarBytes,
                isOnline: _isOnline(contact),
              ),
            ),
            const SizedBox(width: 12),
            Expanded(
              child: InkWell(
                key: const Key('open-contact-details'),
                onTap: onOpenContactDetails,
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      contactLabel,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: Theme.of(context).textTheme.titleMedium?.copyWith(
                        fontWeight: FontWeight.w700,
                      ),
                    ),
                    const SizedBox(height: 2),
                    DefaultTextStyle.merge(
                      style: Theme.of(context).textTheme.bodySmall?.copyWith(
                        color: colorScheme.onSurfaceVariant,
                      ),
                      child: hasPresenceLabel
                          ? ContactPresenceLabel(
                              lastSeenAtMillis: contact.lastSeenAtMillis,
                              onlineUntilMillis: contact.onlineUntilMillis,
                            )
                          : Text(
                              _shortUserId(contact.userId),
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                            ),
                    ),
                  ],
                ),
              ),
            ),
            IconButton(
              key: const Key('chat-start-voice-call-button'),
              tooltip: l10n.voiceCall,
              onPressed: onStartVoiceCall,
              icon: const Icon(Icons.call_outlined),
            ),
            IconButton(
              key: const Key('open-chat-search'),
              tooltip: l10n.searchMessages,
              onPressed: onSearchMessages,
              icon: const Icon(Icons.search),
            ),
          ],
        ),
      ),
    );
  }
}

chat_core.Message _chatMessage(
  ChatMessageSummary message, {
  bool deletingSnapshot = false,
}) {
  final createdAt = DateTime.fromMillisecondsSinceEpoch(
    message.createdAtMillis,
  );
  final failed = message.deliveryStatus == 'failed';
  final sending = message.deliveryStatus == 'sending';
  final reactions = _chatCoreReactions(message.reactions);
  final status = _chatCoreMessageStatus(message);

  final transfer = message.fileTransfer;
  if (transfer != null) {
    return chat_core.Message.file(
      id: message.messageId,
      authorId: message.senderUserId,
      replyToMessageId: message.reply?.messageId,
      createdAt: createdAt,
      failedAt: failed ? createdAt : null,
      sentAt: message.isOutgoing && !failed && !sending ? createdAt : null,
      reactions: reactions,
      metadata: _chatMetadata(
        message,
        transfer: transfer,
        sending: sending,
        deletingSnapshot: deletingSnapshot,
      ),
      status: status,
      source: _firstFile(transfer)?.localPath ?? transfer.transferId,
      name: _fileTransferTitle(transfer),
      size: transfer.totalSize,
      mimeType: _firstFile(transfer)?.mimeType,
    );
  }

  return chat_core.Message.text(
    id: message.messageId,
    authorId: message.senderUserId,
    replyToMessageId: message.reply?.messageId,
    createdAt: createdAt,
    failedAt: failed ? createdAt : null,
    sentAt: message.isOutgoing && !failed && !sending ? createdAt : null,
    reactions: reactions,
    metadata: _chatMetadata(
      message,
      sending: sending,
      deletingSnapshot: deletingSnapshot,
    ),
    status: status,
    text: message.text,
  );
}

chat_core.MessageStatus? _chatCoreMessageStatus(ChatMessageSummary message) {
  if (!message.isOutgoing) {
    return null;
  }

  return switch (message.deliveryStatus) {
    'failed' => chat_core.MessageStatus.error,
    'sending' => chat_core.MessageStatus.sending,
    'delivered' => chat_core.MessageStatus.delivered,
    'read' => chat_core.MessageStatus.seen,
    _ => chat_core.MessageStatus.sent,
  };
}

ChatMessageSummary _chatUploadMessage(
  FileTransferSummary transfer, {
  required String senderUserId,
  required String recipientUserId,
  ChatReplySummary? reply,
}) {
  return ChatMessageSummary(
    messageId: transfer.messageId,
    senderUserId: senderUserId,
    recipientUserId: recipientUserId,
    text: 'File: ${_fileTransferTitle(transfer)}',
    createdAtMillis: transfer.createdAtMillis,
    isOutgoing: transfer.direction == 'outgoing',
    deliveryStatus: 'sending',
    fileTransfer: transfer,
    reply: reply,
  );
}

FileItemSummary? _firstFile(FileTransferSummary transfer) {
  return transfer.files.isEmpty ? null : transfer.files.first;
}

String _fileTransferTitle(FileTransferSummary transfer) {
  if (transfer.files.length == 1) {
    return transfer.files.single.fileName;
  }

  return transfer.files.map((file) => file.fileName).join(', ');
}

bool _canRetryTransfer(FileTransferSummary transfer) {
  return transfer.direction == 'outgoing' && transfer.status == 'failed';
}

bool _canDownloadTransfer(FileTransferSummary transfer) {
  return transfer.direction == 'incoming' &&
      (transfer.status == 'ready' || transfer.status == 'downloading') &&
      transfer.files.any((file) => file.localPath == null);
}

bool _canForwardFileTransfer(FileTransferSummary? transfer) {
  if (transfer == null) {
    return true;
  }

  return transfer.files.isNotEmpty &&
      transfer.files.every(
        (file) => file.localPath != null && file.localPath!.isNotEmpty,
      );
}

bool _isInvalidFileTransferError(Object error) {
  return error.toString().contains('invalid file transfer');
}

String _contactLabel(ContactSummary contact) {
  return contact.displayName.isEmpty ? contact.userId : contact.displayName;
}

String _shortUserId(String userId) {
  if (userId.length <= 18) {
    return userId;
  }

  return '${userId.substring(0, 10)}...${userId.substring(userId.length - 6)}';
}

bool _isOnline(ContactSummary contact) {
  final onlineUntil = contact.onlineUntilMillis;
  return onlineUntil != null &&
      onlineUntil > DateTime.now().millisecondsSinceEpoch;
}

String _highlightedCursorKey(ContactSummary contact, ChatMessageCursor cursor) {
  return '${contact.userId}:${cursor.createdAtMillis}:${cursor.messageId}';
}

bool _isContactCodeMessage(String text) {
  return text.startsWith('hognet-contact-v1:') ||
      text.startsWith('hognet-contact-v2:');
}

Future<void> _openExternalLink(Uri uri) async {
  await launchUrl(uri, mode: LaunchMode.externalApplication);
}
