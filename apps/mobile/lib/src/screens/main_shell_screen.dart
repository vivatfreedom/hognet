import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

import '../app_settings.dart';
import '../attachment_file_service.dart';
import '../chat/chat_polling_controller.dart';
import '../hognet_api.dart';
import '../i18n/strings.g.dart';
import '../media/media_playback_coordinator.dart';
import '../notifications/hognet_notification_service.dart';
import '../video_note/video_note_playback_service.dart';
import '../video_note/video_note_recording_service.dart';
import '../voice/voice_playback_controller.dart';
import '../voice/voice_playback_service.dart';
import '../voice/voice_recording_service.dart';
import '../widgets/chat_search_sidebar.dart';
import '../widgets/contact_avatar.dart';
import '../widgets/contact_last_message_preview.dart';
import '../widgets/hognet_logo.dart';
import '../widgets/media_now_playing_bar.dart';
import '../widgets/video_note_floating_player.dart';
import 'chat_screen.dart';

const _minDesktopDetailPaneWidth = 320.0;

class MainShellScreen extends StatefulWidget {
  const MainShellScreen({
    super.key,
    required this.identity,
    required this.contacts,
    required this.relays,
    required this.networkState,
    required this.onLoadChatMessages,
    required this.onLoadChatMessagesByIds,
    required this.onMarkConversationRead,
    required this.canMarkConversationRead,
    required this.onSearchChatMessages,
    required this.onSearchAllMessages,
    required this.onLoadChatMessageWindow,
    required this.onLoadChatMessageWindowById,
    required this.onLoadCallHistory,
    required this.onSendChatMessage,
    required this.onForwardChatMessage,
    required this.onEditChatMessageText,
    required this.onEditFileOfferCaption,
    required this.onFindLastEditableSentMessage,
    required this.onHideChatMessage,
    required this.onDeleteChatMessageForEveryone,
    required this.onPickAttachments,
    required this.onPasteAttachments,
    required this.onSendDroppedAttachments,
    required this.onSendVoiceMessage,
    required this.onSendVideoNoteMessage,
    required this.voiceRecordingService,
    required this.voicePlaybackService,
    required this.videoNotePlaybackService,
    required this.videoNoteRecordingService,
    required this.onSetMessageReaction,
    required this.onClearMessageReaction,
    required this.onRetryFileTransfer,
    required this.onDownloadFileTransfer,
    required this.onSaveFile,
    required this.onShowFileInFolder,
    required this.onOpenFile,
    required this.onRetryChatMessage,
    required this.onOpenSettings,
    required this.onOpenIdentitySettings,
    required this.onOpenInvite,
    required this.onOpenAddContact,
    required this.onOpenContactDetails,
    required this.onStartVoiceCall,
    required this.onShareContactInChat,
    required this.chatReloadRevision,
    this.isMailboxPushActive,
    required this.onActiveContactChanged,
    this.notificationTarget,
    required this.onNotificationTargetHandled,
    required this.onPreviewContactCode,
    required this.onAddContactCode,
    required this.canShowFileInFolder,
  });

  final ClientIdentitySummary identity;
  final List<ContactSummary> contacts;
  final List<RelaySummary> relays;
  final NetworkStateSummary networkState;
  final ChatMessagesLoader onLoadChatMessages;
  final ChatMessagesByIdsLoader onLoadChatMessagesByIds;
  final ConversationReadMarker onMarkConversationRead;
  final bool canMarkConversationRead;
  final Future<List<ChatMessageSearchResult>> Function(
    ContactSummary contact,
    String query,
  )
  onSearchChatMessages;
  final Future<List<ChatMessageSearchResult>> Function(String query)
  onSearchAllMessages;
  final Future<List<ChatMessageSummary>> Function(
    ContactSummary contact,
    ChatMessageCursor around,
  )
  onLoadChatMessageWindow;
  final Future<List<ChatMessageSummary>> Function(
    ContactSummary contact,
    String messageId,
  )
  onLoadChatMessageWindowById;
  final CallHistoryLoader onLoadCallHistory;
  final LocalChatMessageSender onSendChatMessage;
  final ChatMessageForwarder onForwardChatMessage;
  final ChatMessageTextEditor onEditChatMessageText;
  final FileOfferCaptionEditor onEditFileOfferCaption;
  final LastEditableMessageFinder onFindLastEditableSentMessage;
  final ChatMessageHider onHideChatMessage;
  final ChatMessageRemoteDeleter onDeleteChatMessageForEveryone;
  final Future<List<PickedAttachment>> Function(AttachmentPickKind kind)
  onPickAttachments;
  final Future<List<PickedAttachment>> Function() onPasteAttachments;
  final Future<FileUploadTask?> Function(
    ContactSummary contact,
    List<PickedAttachment> files, {
    String? caption,
    String? replyToMessageId,
  })
  onSendDroppedAttachments;
  final Future<FileUploadTask?> Function(
    ContactSummary contact,
    RecordedVoiceMessage voice, {
    String? replyToMessageId,
  })
  onSendVoiceMessage;
  final Future<FileUploadTask?> Function(
    ContactSummary contact,
    RecordedVideoNoteMessage videoNote, {
    String? replyToMessageId,
  })
  onSendVideoNoteMessage;
  final VoiceRecordingService voiceRecordingService;
  final VoicePlaybackService voicePlaybackService;
  final VideoNotePlaybackService videoNotePlaybackService;
  final VideoNoteRecordingService videoNoteRecordingService;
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
  final ChatMessageRetrier onRetryChatMessage;
  final VoidCallback onOpenSettings;
  final VoidCallback onOpenIdentitySettings;
  final VoidCallback onOpenInvite;
  final VoidCallback onOpenAddContact;
  final void Function(ContactSummary contact) onOpenContactDetails;
  final Future<void> Function(ContactSummary contact)? onStartVoiceCall;
  final Future<void> Function(ContactSummary recipient) onShareContactInChat;
  final int chatReloadRevision;
  final bool Function()? isMailboxPushActive;
  final ValueChanged<String?> onActiveContactChanged;
  final HognetNotificationTarget? notificationTarget;
  final VoidCallback onNotificationTargetHandled;
  final Future<ContactCodePreview> Function(String code) onPreviewContactCode;
  final Future<void> Function(String code) onAddContactCode;
  final bool canShowFileInFolder;

  @override
  State<MainShellScreen> createState() => _MainShellScreenState();
}

class _MainShellScreenState extends State<MainShellScreen> {
  final FocusNode _searchFocusNode = FocusNode();
  late VoicePlaybackController _voicePlaybackController;
  late VideoNotePlaybackController _videoNotePlaybackController;
  late ChatMediaPlaybackCoordinator _mediaPlaybackCoordinator;
  AppSettingsController? _settings;
  ContactSummary? _selectedContact;
  double? _desktopSidebarWidthOverride;
  String? _highlightedMessageId;
  ChatMessageCursor? _highlightedMessageCursor;
  int _highlightedMessageRevision = 0;
  bool _isSearchOpen = false;
  bool _isCompactSearchResultOpen = false;
  bool _activeVideoNoteBubbleVisible = false;
  ContactSummary? _searchContactFilter;
  String? _selectedSearchMessageId;

  @override
  void initState() {
    super.initState();
    _voicePlaybackController = _createVoicePlaybackController(
      widget.voicePlaybackService,
    );
    _videoNotePlaybackController = VideoNotePlaybackController(
      service: widget.videoNotePlaybackService,
    );
    _mediaPlaybackCoordinator = _createMediaPlaybackCoordinator();
    _applyNotificationTarget(widget.notificationTarget);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();

    final settings = AppSettingsScope.of(context);
    if (identical(_settings, settings)) {
      return;
    }

    _settings?.removeListener(_handleAppSettingsChanged);
    _settings = settings;
    settings.addListener(_handleAppSettingsChanged);
    _handleAppSettingsChanged();
  }

  @override
  void dispose() {
    _settings?.removeListener(_handleAppSettingsChanged);
    _mediaPlaybackCoordinator.dispose();
    _voicePlaybackController.dispose();
    _videoNotePlaybackController.dispose();
    _searchFocusNode.dispose();
    super.dispose();
  }

  @override
  void didUpdateWidget(covariant MainShellScreen oldWidget) {
    super.didUpdateWidget(oldWidget);

    if (oldWidget.notificationTarget != widget.notificationTarget) {
      _applyNotificationTarget(widget.notificationTarget);
    }

    if (oldWidget.voicePlaybackService != widget.voicePlaybackService) {
      _mediaPlaybackCoordinator.dispose();
      _voicePlaybackController.dispose();
      _voicePlaybackController = _createVoicePlaybackController(
        widget.voicePlaybackService,
      );
      _videoNotePlaybackController.dispose();
      _videoNotePlaybackController = VideoNotePlaybackController(
        service: widget.videoNotePlaybackService,
      );
      _mediaPlaybackCoordinator = _createMediaPlaybackCoordinator();
    } else if (oldWidget.videoNotePlaybackService !=
        widget.videoNotePlaybackService) {
      _mediaPlaybackCoordinator.dispose();
      _videoNotePlaybackController.dispose();
      _videoNotePlaybackController = VideoNotePlaybackController(
        service: widget.videoNotePlaybackService,
      );
      _mediaPlaybackCoordinator = _createMediaPlaybackCoordinator();
    }

    final selected = _selectedContact;
    if (selected == null) {
      return;
    }

    for (final contact in widget.contacts) {
      if (contact.userId == selected.userId) {
        _selectedContact = contact;
        return;
      }
    }

    _selectedContact = null;
    _highlightedMessageId = null;
    _highlightedMessageCursor = null;
    _selectedSearchMessageId = null;
    _activeVideoNoteBubbleVisible = false;
    widget.onActiveContactChanged(null);
  }

  VoicePlaybackController _createVoicePlaybackController(
    VoicePlaybackService service,
  ) {
    final settings = _settings;
    return VoicePlaybackController(
      service: service,
      initialSpeed: settings?.voicePlaybackSpeed ?? defaultVoicePlaybackSpeed,
      onSpeedChanged: _saveVoicePlaybackSpeed,
    );
  }

  ChatMediaPlaybackCoordinator _createMediaPlaybackCoordinator() {
    final settings = _settings;
    return ChatMediaPlaybackCoordinator(
      voiceController: _voicePlaybackController,
      videoNoteController: _videoNotePlaybackController,
      initialSpeed: settings?.voicePlaybackSpeed ?? defaultVoicePlaybackSpeed,
      onSpeedChanged: _saveVoicePlaybackSpeed,
    );
  }

  Future<void> _saveVoicePlaybackSpeed(double speed) async {
    await _settings?.setVoicePlaybackSpeed(speed);
  }

  void _handleAppSettingsChanged() {
    final settings = _settings;
    if (settings == null) {
      return;
    }

    unawaited(
      _voicePlaybackController
          .setPreferredSpeed(settings.voicePlaybackSpeed)
          .catchError((_) {}),
    );
    unawaited(
      _mediaPlaybackCoordinator
          .setPreferredSpeed(settings.voicePlaybackSpeed)
          .catchError((_) {}),
    );
  }

  void _applyNotificationTarget(HognetNotificationTarget? target) {
    if (target == null) {
      return;
    }

    for (final contact in widget.contacts) {
      if (contact.userId == target.contactUserId) {
        _selectedContact = contact;
        _highlightedMessageId = target.messageId;
        _highlightedMessageCursor = target.messageId == null
            ? null
            : ChatMessageCursor(
                createdAtMillis: 0,
                messageId: target.messageId!,
              );
        if (target.messageId != null) {
          _highlightedMessageRevision += 1;
        }
        _selectedSearchMessageId = null;
        _activeVideoNoteBubbleVisible = false;
        widget.onActiveContactChanged(contact.userId);
        WidgetsBinding.instance.addPostFrameCallback((_) {
          if (mounted) {
            widget.onNotificationTargetHandled();
          }
        });
        return;
      }
    }
  }

  void _clearSelectedContact() {
    setState(() {
      _selectedContact = null;
      _highlightedMessageId = null;
      _highlightedMessageCursor = null;
      _isCompactSearchResultOpen = false;
      _activeVideoNoteBubbleVisible = false;
      _selectedSearchMessageId = null;
    });
    widget.onActiveContactChanged(null);
  }

  void _openSidebarSearch({ContactSummary? contactFilter}) {
    setState(() {
      _isSearchOpen = true;
      _isCompactSearchResultOpen = false;
      _activeVideoNoteBubbleVisible = false;
      _searchContactFilter = contactFilter;
      _selectedSearchMessageId = null;
    });

    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) {
        _searchFocusNode.requestFocus();
      }
    });
  }

  void _closeSidebarSearch() {
    setState(() {
      _isSearchOpen = false;
      _isCompactSearchResultOpen = false;
      _activeVideoNoteBubbleVisible = false;
      _searchContactFilter = null;
      _selectedSearchMessageId = null;
    });
  }

  void _returnToSidebarSearch() {
    setState(() {
      _isCompactSearchResultOpen = false;
      _activeVideoNoteBubbleVisible = false;
    });

    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) {
        _searchFocusNode.requestFocus();
      }
    });
  }

  void _openSearchResult(ChatMessageSearchResult result) {
    final contact = _findContact(result.contactUserId);

    if (contact == null) {
      return;
    }

    final compact = _usesCompactLayout(context);
    setState(() {
      _selectedContact = contact;
      _highlightedMessageId = result.messageId;
      _highlightedMessageCursor = ChatMessageCursor(
        createdAtMillis: result.createdAtMillis,
        messageId: result.messageId,
      );
      _highlightedMessageRevision += 1;
      _selectedSearchMessageId = result.messageId;
      _activeVideoNoteBubbleVisible = false;
      if (compact) {
        _isCompactSearchResultOpen = true;
      }
    });
    widget.onActiveContactChanged(contact.userId);
  }

  void _openMediaPlaybackItem(MediaPlaybackItem item) {
    final contact = _findContact(item.contactUserId);

    if (contact == null) {
      return;
    }

    final compact = _usesCompactLayout(context);
    setState(() {
      _selectedContact = contact;
      _highlightedMessageId = item.messageId;
      _highlightedMessageCursor = ChatMessageCursor(
        createdAtMillis: item.messageCreatedAtMillis,
        messageId: item.messageId,
      );
      _highlightedMessageRevision += 1;
      _selectedSearchMessageId = null;
      _activeVideoNoteBubbleVisible = false;
      if (compact && _isSearchOpen) {
        _isCompactSearchResultOpen = true;
      }
    });
    widget.onActiveContactChanged(contact.userId);
  }

  ContactSummary? _findContact(String userId) {
    for (final contact in widget.contacts) {
      if (contact.userId == userId) {
        return contact;
      }
    }

    return null;
  }

  @override
  Widget build(BuildContext context) {
    final compact = _usesCompactLayout(context);
    final content = compact
        ? _buildCompactPane(context)
        : LayoutBuilder(
            builder: (context, constraints) {
              return _buildDesktopSplit(context, constraints.maxWidth);
            },
          );
    final shortcutContent = Shortcuts(
      shortcuts: {
        const SingleActivator(LogicalKeyboardKey.keyF, control: true):
            const _OpenSearchIntent(),
        if (_isSearchOpen)
          const SingleActivator(LogicalKeyboardKey.escape):
              const _CloseSearchIntent(),
      },
      child: Actions(
        actions: {
          _OpenSearchIntent: CallbackAction<_OpenSearchIntent>(
            onInvoke: (_) {
              _openSidebarSearch(contactFilter: _selectedContact);
              return null;
            },
          ),
          _CloseSearchIntent: CallbackAction<_CloseSearchIntent>(
            onInvoke: (_) {
              if (_isSearchOpen) {
                _closeSidebarSearch();
              }
              return null;
            },
          ),
        },
        child: Focus(autofocus: true, child: content),
      ),
    );

    final shellBody = Stack(
      fit: StackFit.expand,
      children: [
        shortcutContent,
        ValueListenableBuilder<MediaPlaybackState>(
          valueListenable: _mediaPlaybackCoordinator,
          builder: (context, state, _) {
            return VideoNoteFloatingPlayerOverlay(
              state: state,
              visible: _shouldShowFloatingVideoNote(state),
              onOpenItem: _openMediaPlaybackItem,
              onDismiss: _mediaPlaybackCoordinator.stopAndHide,
            );
          },
        ),
      ],
    );

    return PopScope(
      canPop: !_isSearchOpen && (!compact || _selectedContact == null),
      onPopInvokedWithResult: (didPop, result) {
        if (didPop) {
          return;
        }

        if (_isSearchOpen) {
          if (compact && _isCompactSearchResultOpen) {
            _returnToSidebarSearch();
            return;
          }

          _closeSidebarSearch();
          return;
        }

        if (compact && _selectedContact != null) {
          _clearSelectedContact();
        }
      },
      child: Scaffold(
        key: const Key('main-shell-screen'),
        drawer: _MainMenu(
          identity: widget.identity,
          onOpenSettings: widget.onOpenSettings,
          onOpenIdentitySettings: widget.onOpenIdentitySettings,
          onOpenInvite: widget.onOpenInvite,
          onOpenAddContact: widget.onOpenAddContact,
        ),
        body: SafeArea(child: shellBody),
      ),
    );
  }

  bool _shouldShowFloatingVideoNote(MediaPlaybackState state) {
    final item = state.item;
    if (item?.kind != MediaPlaybackKind.videoNote) {
      return false;
    }

    final selectedContact = _selectedContact;
    if (selectedContact == null) {
      return true;
    }

    if (selectedContact.userId != item!.contactUserId) {
      return true;
    }

    if (!_activeVideoNoteBubbleVisible) {
      return true;
    }

    return _isSearchOpen && !_isCompactSearchResultOpen;
  }

  void _handleActiveVideoNoteVisibilityChanged(bool visible) {
    if (_activeVideoNoteBubbleVisible == visible) {
      return;
    }
    setState(() {
      _activeVideoNoteBubbleVisible = visible;
    });
  }

  Widget _buildDesktopSplit(BuildContext context, double availableWidth) {
    final settings = AppSettingsScope.of(context);
    final sidebarWidth = _clampDesktopSidebarWidth(
      _desktopSidebarWidthOverride ?? settings.chatSidebarWidth,
      availableWidth,
    );

    void handleDragDelta(double delta) {
      setState(() {
        final currentWidth = _desktopSidebarWidthOverride ?? sidebarWidth;
        _desktopSidebarWidthOverride = _clampDesktopSidebarWidth(
          currentWidth + delta,
          availableWidth,
        );
      });
    }

    void handleDragEnd() {
      final width = _desktopSidebarWidthOverride;
      if (width != null) {
        unawaited(settings.setChatSidebarWidth(width));
      }
    }

    void handleReset() {
      setState(() {
        _desktopSidebarWidthOverride = defaultChatSidebarWidth;
      });
      unawaited(settings.setChatSidebarWidth(defaultChatSidebarWidth));
    }

    return Stack(
      children: [
        Row(
          children: [
            SizedBox(
              key: const Key('chat-sidebar-pane'),
              width: sidebarWidth,
              child: _buildSidebar(context),
            ),
            const _ChatSplitDivider(),
            Expanded(child: _buildDetailPane(context)),
          ],
        ),
        PositionedDirectional(
          top: 0,
          bottom: 0,
          start:
              sidebarWidth -
              ((_ChatSplitResizer.hitWidth - _ChatSplitDivider.width) / 2),
          width: _ChatSplitResizer.hitWidth,
          child: _ChatSplitResizer(
            onDragDelta: handleDragDelta,
            onDragEnd: handleDragEnd,
            onReset: handleReset,
          ),
        ),
      ],
    );
  }

  Widget _buildCompactPane(BuildContext context) {
    if (_isSearchOpen) {
      final showSearchResult =
          _isCompactSearchResultOpen && _selectedContact != null;

      return IndexedStack(
        index: showSearchResult ? 1 : 0,
        children: [
          _PaneWithMediaPlayer(
            controller: _mediaPlaybackCoordinator,
            onOpenItem: _openMediaPlaybackItem,
            child: _buildSidebar(context),
          ),
          if (_selectedContact != null)
            _buildDetailPane(context, onBack: _returnToSidebarSearch)
          else
            const SizedBox.shrink(),
        ],
      );
    }

    final selectedContact = _selectedContact;

    if (selectedContact == null) {
      return _PaneWithMediaPlayer(
        controller: _mediaPlaybackCoordinator,
        onOpenItem: _openMediaPlaybackItem,
        child: _buildSidebar(context),
      );
    }

    return _buildDetailPane(context, onBack: _clearSelectedContact);
  }

  Widget _buildSidebar(BuildContext context) {
    if (_isSearchOpen) {
      return ChatSearchSidebar(
        contacts: widget.contacts,
        focusNode: _searchFocusNode,
        contactFilter: _searchContactFilter,
        selectedMessageId: _selectedSearchMessageId,
        onBack: _closeSidebarSearch,
        onSearchAllMessages: widget.onSearchAllMessages,
        onSearchChatMessages: widget.onSearchChatMessages,
        onResultSelected: _openSearchResult,
      );
    }

    final textTheme = Theme.of(context).textTheme;
    final colorScheme = Theme.of(context).colorScheme;
    final l10n = context.t;

    return Material(
      color: colorScheme.surface,
      child: Column(
        children: [
          Padding(
            padding: const EdgeInsets.all(12),
            child: Row(
              children: [
                Builder(
                  builder: (context) {
                    return IconButton(
                      key: const Key('open-main-menu'),
                      tooltip: l10n.menu,
                      onPressed: () => Scaffold.of(context).openDrawer(),
                      icon: const Icon(Icons.menu),
                    );
                  },
                ),
                const SizedBox(width: 8),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        widget.identity.displayName,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: textTheme.titleMedium?.copyWith(
                          fontWeight: FontWeight.w700,
                        ),
                      ),
                      const SizedBox(height: 2),
                      Text(
                        _networkStateLabel(context, widget.networkState.state),
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: textTheme.bodySmall?.copyWith(
                          color: colorScheme.onSurfaceVariant,
                        ),
                      ),
                    ],
                  ),
                ),
                IconButton(
                  key: const Key('open-global-chat-search'),
                  tooltip: l10n.searchAllChats,
                  onPressed: () => _openSidebarSearch(),
                  icon: const Icon(Icons.search),
                ),
              ],
            ),
          ),
          const Divider(height: 1),
          Expanded(
            child: widget.contacts.isEmpty
                ? Center(child: Text(l10n.noContacts))
                : ListView.builder(
                    itemCount: widget.contacts.length,
                    itemBuilder: (context, index) {
                      final contact = widget.contacts[index];
                      final label = contact.displayName.isEmpty
                          ? contact.userId
                          : contact.displayName;
                      final hasSubtitle = ContactLastMessagePreview.hasPreview(
                        contact,
                      );

                      return ListTile(
                        selected: _selectedContact?.userId == contact.userId,
                        leading: ContactAvatar(
                          label: label,
                          avatarBytes: contact.avatarBytes,
                          isOnline: _isOnline(contact),
                        ),
                        title: Text(label),
                        subtitle: !hasSubtitle
                            ? null
                            : ContactLastMessagePreview(contact: contact),
                        trailing: contact.unreadCount == 0
                            ? null
                            : _UnreadBadge(count: contact.unreadCount),
                        onTap: () {
                          setState(() {
                            _selectedContact = contact;
                            _highlightedMessageId = null;
                            _highlightedMessageCursor = null;
                            _selectedSearchMessageId = null;
                            _activeVideoNoteBubbleVisible = false;
                          });
                          widget.onActiveContactChanged(contact.userId);
                        },
                      );
                    },
                  ),
          ),
        ],
      ),
    );
  }

  Widget _buildDetailPane(BuildContext context, {VoidCallback? onBack}) {
    final selectedContact = _selectedContact;
    final Widget child;

    if (selectedContact != null) {
      child = ChatScreen(
        key: ValueKey('chat-${selectedContact.userId}'),
        identity: widget.identity,
        contact: selectedContact,
        onLoadMessages: widget.onLoadChatMessages,
        onLoadMessagesByIds: widget.onLoadChatMessagesByIds,
        onMarkConversationRead: widget.onMarkConversationRead,
        canMarkConversationRead: widget.canMarkConversationRead,
        onLoadMessageWindow: widget.onLoadChatMessageWindow,
        onLoadMessageWindowById: widget.onLoadChatMessageWindowById,
        onLoadCallHistory: widget.onLoadCallHistory,
        onSendMessage: widget.onSendChatMessage,
        onForwardMessage: widget.onForwardChatMessage,
        onEditMessageText: widget.onEditChatMessageText,
        onEditFileOfferCaption: widget.onEditFileOfferCaption,
        onFindLastEditableSentMessage: widget.onFindLastEditableSentMessage,
        onHideMessage: widget.onHideChatMessage,
        onDeleteMessageForEveryone: widget.onDeleteChatMessageForEveryone,
        onPickAttachments: widget.onPickAttachments,
        onPasteAttachments: widget.onPasteAttachments,
        onSendDroppedAttachments: (files, {caption, replyToMessageId}) =>
            widget.onSendDroppedAttachments(
              selectedContact,
              files,
              caption: caption,
              replyToMessageId: replyToMessageId,
            ),
        onSendVoiceMessage: widget.onSendVoiceMessage,
        onSendVideoNoteMessage: widget.onSendVideoNoteMessage,
        voiceRecordingService: widget.voiceRecordingService,
        videoNoteRecordingService: widget.videoNoteRecordingService,
        voicePlaybackController: _voicePlaybackController,
        videoNotePlaybackController: _videoNotePlaybackController,
        mediaPlaybackCoordinator: _mediaPlaybackCoordinator,
        onActiveVideoNoteVisibilityChanged:
            _handleActiveVideoNoteVisibilityChanged,
        onSetMessageReaction: widget.onSetMessageReaction,
        onClearMessageReaction: widget.onClearMessageReaction,
        onRetryFileTransfer: widget.onRetryFileTransfer,
        onDownloadFileTransfer: widget.onDownloadFileTransfer,
        onSaveFile: widget.onSaveFile,
        onShowFileInFolder: widget.onShowFileInFolder,
        onOpenFile: widget.onOpenFile,
        onRetryMessage: widget.onRetryChatMessage,
        onOpenContactDetails: () =>
            widget.onOpenContactDetails(selectedContact),
        onStartVoiceCall: widget.onStartVoiceCall == null
            ? null
            : () => widget.onStartVoiceCall!(selectedContact),
        onShareContact: () => widget.onShareContactInChat(selectedContact),
        onOpenSearchMessages: () =>
            _openSidebarSearch(contactFilter: selectedContact),
        focusComposer: !_isSearchOpen && _usesDesktopKeyboardFocus(),
        captureComposerKeyboard: !_isSearchOpen,
        onBack: onBack,
        reloadRevision: widget.chatReloadRevision,
        isMailboxPushActive: widget.isMailboxPushActive,
        onPreviewContactCode: widget.onPreviewContactCode,
        onAddContactCode: widget.onAddContactCode,
        highlightedMessageId: _highlightedMessageId,
        highlightedMessageCursor: _highlightedMessageCursor,
        highlightedMessageRevision: _highlightedMessageRevision,
        canShowFileInFolder: widget.canShowFileInFolder,
      );
    } else if (widget.contacts.isEmpty) {
      child = _NoContactsPane(
        canCreateInvite: widget.relays.isNotEmpty,
        onOpenInvite: widget.onOpenInvite,
      );
    } else {
      child = Center(child: Text(context.t.selectAContact));
    }

    return _PaneWithMediaPlayer(
      controller: _mediaPlaybackCoordinator,
      onOpenItem: _openMediaPlaybackItem,
      child: child,
    );
  }
}

class _PaneWithMediaPlayer extends StatelessWidget {
  const _PaneWithMediaPlayer({
    required this.controller,
    required this.onOpenItem,
    required this.child,
  });

  final ChatMediaPlaybackCoordinator controller;
  final ValueChanged<MediaPlaybackItem> onOpenItem;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    return Column(
      children: [
        MediaNowPlayingHost(controller: controller, onOpenItem: onOpenItem),
        Expanded(child: child),
      ],
    );
  }
}

double _clampDesktopSidebarWidth(double width, double availableWidth) {
  final maxAllowedByWindow = availableWidth.isFinite
      ? availableWidth - _ChatSplitDivider.width - _minDesktopDetailPaneWidth
      : maxChatSidebarWidth;
  final maxAllowed = maxAllowedByWindow
      .clamp(minChatSidebarWidth, maxChatSidebarWidth)
      .toDouble();

  return width.clamp(minChatSidebarWidth, maxAllowed).toDouble();
}

class _ChatSplitDivider extends StatelessWidget {
  const _ChatSplitDivider();

  static const width = 1.0;

  @override
  Widget build(BuildContext context) {
    return Container(width: width, color: Theme.of(context).dividerColor);
  }
}

class _ChatSplitResizer extends StatelessWidget {
  const _ChatSplitResizer({
    required this.onDragDelta,
    required this.onDragEnd,
    required this.onReset,
  });

  static const hitWidth = 16.0;

  final ValueChanged<double> onDragDelta;
  final VoidCallback onDragEnd;
  final VoidCallback onReset;

  @override
  Widget build(BuildContext context) {
    return MouseRegion(
      cursor: SystemMouseCursors.resizeColumn,
      child: GestureDetector(
        key: const Key('chat-split-resizer'),
        behavior: HitTestBehavior.translucent,
        onHorizontalDragUpdate: (details) => onDragDelta(details.delta.dx),
        onHorizontalDragEnd: (_) => onDragEnd(),
        onHorizontalDragCancel: onDragEnd,
        onDoubleTap: onReset,
        child: const SizedBox(width: hitWidth, height: double.infinity),
      ),
    );
  }
}

class _MainMenu extends StatelessWidget {
  const _MainMenu({
    required this.identity,
    required this.onOpenSettings,
    required this.onOpenIdentitySettings,
    required this.onOpenInvite,
    required this.onOpenAddContact,
  });

  final ClientIdentitySummary identity;
  final VoidCallback onOpenSettings;
  final VoidCallback onOpenIdentitySettings;
  final VoidCallback onOpenInvite;
  final VoidCallback onOpenAddContact;

  @override
  Widget build(BuildContext context) {
    final settings = AppSettingsScope.of(context);
    final l10n = context.t;

    return Drawer(
      child: SafeArea(
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Padding(
              padding: const EdgeInsets.all(18),
              child: Row(
                children: [
                  Expanded(
                    child: InkWell(
                      key: const Key('drawer-profile-header'),
                      borderRadius: BorderRadius.circular(8),
                      onTap: () {
                        Navigator.of(context).pop();
                        onOpenIdentitySettings();
                      },
                      child: Padding(
                        padding: const EdgeInsets.symmetric(vertical: 4),
                        child: Row(
                          children: [
                            if (identity.avatarBytes?.isNotEmpty == true)
                              ContactAvatar(
                                key: const Key('drawer-profile-avatar'),
                                label: identity.displayName,
                                avatarBytes: identity.avatarBytes,
                                radius: 19,
                              )
                            else
                              const HognetLogo(size: 38),
                            const SizedBox(width: 12),
                            Expanded(
                              child: Column(
                                crossAxisAlignment: CrossAxisAlignment.start,
                                children: [
                                  Text(
                                    identity.displayName,
                                    maxLines: 1,
                                    overflow: TextOverflow.ellipsis,
                                    style: Theme.of(context)
                                        .textTheme
                                        .titleLarge
                                        ?.copyWith(fontWeight: FontWeight.w700),
                                  ),
                                  const SizedBox(height: 4),
                                  Text(
                                    _shortUserId(identity.userId),
                                    maxLines: 1,
                                    overflow: TextOverflow.ellipsis,
                                  ),
                                ],
                              ),
                            ),
                          ],
                        ),
                      ),
                    ),
                  ),
                  IconButton(
                    key: const Key('open-invite-from-menu'),
                    tooltip: l10n.invite,
                    onPressed: () {
                      Navigator.of(context).pop();
                      onOpenInvite();
                    },
                    icon: const Icon(Icons.ios_share_outlined),
                  ),
                ],
              ),
            ),
            ListTile(
              key: const Key('open-add-contact'),
              leading: const Icon(Icons.person_add_alt_1_outlined),
              title: Text(l10n.addContact),
              onTap: () {
                Navigator.of(context).pop();
                onOpenAddContact();
              },
            ),
            ListTile(
              key: const Key('open-settings'),
              leading: const Icon(Icons.settings_outlined),
              title: Text(l10n.settings),
              onTap: () {
                Navigator.of(context).pop();
                onOpenSettings();
              },
            ),
            const Spacer(),
            SwitchListTile(
              key: const Key('drawer-night-mode'),
              secondary: const Icon(Icons.nightlight_round_outlined),
              title: Text(l10n.nightMode),
              value: settings.darkMode,
              onChanged: settings.setDarkMode,
            ),
          ],
        ),
      ),
    );
  }
}

class _UnreadBadge extends StatelessWidget {
  const _UnreadBadge({required this.count});

  final int count;

  @override
  Widget build(BuildContext context) {
    return DecoratedBox(
      key: const Key('unread-badge'),
      decoration: BoxDecoration(
        color: Theme.of(context).colorScheme.primary,
        borderRadius: BorderRadius.circular(999),
      ),
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 3),
        child: Text(
          count > 99 ? '99+' : '$count',
          style: Theme.of(context).textTheme.labelSmall?.copyWith(
            color: Colors.white,
            fontWeight: FontWeight.w800,
          ),
        ),
      ),
    );
  }
}

class _NoContactsPane extends StatelessWidget {
  const _NoContactsPane({
    required this.canCreateInvite,
    required this.onOpenInvite,
  });

  final bool canCreateInvite;
  final VoidCallback onOpenInvite;

  @override
  Widget build(BuildContext context) {
    final l10n = context.t;

    return Center(
      child: SingleChildScrollView(
        padding: const EdgeInsets.all(24),
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 460),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Text(
                l10n.noContactsYet,
                style: Theme.of(context).textTheme.headlineSmall?.copyWith(
                  fontWeight: FontWeight.w700,
                ),
              ),
              const SizedBox(height: 8),
              Text(l10n.noContactsHelp),
              const SizedBox(height: 18),
              FilledButton.icon(
                key: const Key('open-invite-from-empty'),
                onPressed: canCreateInvite ? onOpenInvite : null,
                icon: const Icon(Icons.qr_code_2_outlined),
                label: Text(l10n.createInvite),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _OpenSearchIntent extends Intent {
  const _OpenSearchIntent();
}

class _CloseSearchIntent extends Intent {
  const _CloseSearchIntent();
}

String _shortUserId(String userId) {
  if (userId.length <= 18) {
    return userId;
  }

  return '${userId.substring(0, 10)}...${userId.substring(userId.length - 6)}';
}

String _networkStateLabel(BuildContext context, String state) {
  final l10n = context.t;
  return switch (state) {
    'connected' => l10n.networkConnected,
    'recovering' => l10n.networkRecovering,
    'no_available_path' => l10n.networkNoAvailablePath,
    _ => l10n.networkNoAvailablePath,
  };
}

bool _isOnline(ContactSummary contact) {
  final onlineUntil = contact.onlineUntilMillis;
  return onlineUntil != null &&
      onlineUntil > DateTime.now().millisecondsSinceEpoch;
}

bool _usesCompactLayout(BuildContext context) {
  return MediaQuery.sizeOf(context).shortestSide < 600;
}

bool _usesDesktopKeyboardFocus() {
  return switch (defaultTargetPlatform) {
    TargetPlatform.linux ||
    TargetPlatform.macOS ||
    TargetPlatform.windows => true,
    TargetPlatform.android ||
    TargetPlatform.fuchsia ||
    TargetPlatform.iOS => false,
  };
}
