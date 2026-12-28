import 'dart:async';

import '../hognet_api.dart';

typedef ChatMessagePageLoader =
    Future<List<ChatMessageSummary>> Function(
      ContactSummary contact, {
      ChatMessageCursor? before,
      ChatMessageCursor? after,
      required int limit,
      required bool syncMailbox,
    });

typedef ChatMessagesLoader = ChatMessagePageLoader;

typedef ChatMessagesByIdsLoader =
    Future<List<ChatMessageSummary>> Function(
      ContactSummary contact,
      List<String> messageIds,
    );
typedef ConversationReadMarker =
    Future<void> Function(ContactSummary contact, int readAtMillis);
typedef ConversationReadGate = bool Function();

Future<void> _ignoreConversationRead(
  ContactSummary contact,
  int readAtMillis,
) async {}

bool _allowConversationRead() => true;

typedef LocalChatMessageSender =
    Future<ChatMessageSummary> Function(
      ContactSummary contact,
      String text, {
      String? replyToMessageId,
    });

typedef ChatMessageRetrier =
    Future<ChatMessageSummary> Function(
      ContactSummary contact,
      String messageId,
    );

class ChatPollingController {
  ChatPollingController({
    required this.localUserId,
    required this.contact,
    required this.loadMessages,
    required this.loadMessagesByIds,
    this.canMarkConversationRead = _allowConversationRead,
    this.markConversationRead = _ignoreConversationRead,
    required this.sendMessage,
    required this.retryMessage,
    this.isPushActive,
  });

  static const pollInterval = Duration(seconds: 5);
  static const defaultPageSize = 80;

  final String localUserId;
  final ContactSummary contact;
  final ChatMessagesLoader loadMessages;
  final ChatMessagesByIdsLoader loadMessagesByIds;
  final ConversationReadGate canMarkConversationRead;
  final ConversationReadMarker markConversationRead;
  final LocalChatMessageSender sendMessage;
  final ChatMessageRetrier retryMessage;
  final bool Function()? isPushActive;
  final _changes = StreamController<void>.broadcast();

  Timer? _timer;
  bool _disposed = false;
  bool _reloadQueued = false;
  bool _isViewingMessageWindow = false;
  Completer<void>? _queuedReloadCompleter;
  final Map<String, ChatMessageSummary> _pendingMessages = {};
  final Map<String, ChatMessageSummary> _deletingMessages = {};
  final Map<String, String> _localMessageIdsBySavedId = {};

  List<ChatMessageSummary> messages = const [];
  String? error;
  bool hasMoreBefore = true;
  bool hasMoreAfter = false;
  bool isLoadingInitial = false;
  bool isLoadingBefore = false;
  bool isLoadingAfter = false;
  ChatMessageCursor? oldestCursor;
  ChatMessageCursor? newestCursor;
  int? _lastMarkedReadAtMillis;

  Stream<void> get changes => _changes.stream;

  List<ChatMessageSummary> get deletingMessages =>
      List.unmodifiable(_deletingMessages.values);

  Future<void> markLoadedIncomingMessagesRead() async {
    if (_disposed) {
      return;
    }

    await _markIncomingMessagesRead(messages);
  }

  String storedMessageIdFor(String visibleMessageId) {
    for (final entry in _localMessageIdsBySavedId.entries) {
      if (entry.value == visibleMessageId) {
        return entry.key;
      }
    }

    return visibleMessageId;
  }

  String visibleMessageIdFor(String storedMessageId) {
    return _localMessageIdsBySavedId[storedMessageId] ?? storedMessageId;
  }

  Future<void> start() async {
    await loadInitial();
    if (_disposed) {
      return;
    }

    _timer ??= Timer.periodic(pollInterval, (_) {
      if (isPushActive?.call() == true) {
        return;
      }
      unawaited(pollNewer());
    });
  }

  Future<void> reload() async {
    if (_disposed) {
      return;
    }

    if (_isLoadingAnyPage) {
      return _queueReload();
    }

    await _loadLatestPage(updateHasMoreBefore: false);
  }

  Future<void> loadInitial() async {
    if (_disposed || _isLoadingAnyPage) {
      return;
    }

    await _loadLatestPage(updateHasMoreBefore: true);
  }

  Future<void> _loadLatestPage({required bool updateHasMoreBefore}) async {
    isLoadingInitial = true;
    if (updateHasMoreBefore && messages.isEmpty) {
      _notify();
    }
    try {
      final page = await loadMessages(
        contact,
        limit: defaultPageSize,
        syncMailbox: true,
      );
      await _markIncomingMessagesRead(page);
      _isViewingMessageWindow = false;
      messages = _mergeLoadedMessages(page);
      _refreshCursorsFromInitialPage(page);
      hasMoreAfter = false;
      if (updateHasMoreBefore) {
        hasMoreBefore = page.length >= defaultPageSize;
      }
      error = null;
    } catch (loadError) {
      error = loadError.toString();
    } finally {
      isLoadingInitial = false;
      _notify();
      await _runQueuedReloadIfNeeded();
    }
  }

  Future<void> loadOlder() async {
    if (_disposed ||
        isLoadingInitial ||
        isLoadingBefore ||
        !hasMoreBefore ||
        oldestCursor == null) {
      return;
    }

    isLoadingBefore = true;
    try {
      final page = await loadMessages(
        contact,
        before: oldestCursor,
        limit: defaultPageSize,
        syncMailbox: false,
      );
      messages = _mergeLoadedMessages(page);
      _refreshCursorsFromOlderPage(page);
      if (page.length < defaultPageSize) {
        hasMoreBefore = false;
      }
      error = null;
    } catch (loadError) {
      error = loadError.toString();
    } finally {
      isLoadingBefore = false;
      _notify();
      await _runQueuedReloadIfNeeded();
    }
  }

  Future<void> pollNewer() async {
    if (_disposed ||
        _isViewingMessageWindow ||
        isLoadingInitial ||
        isLoadingAfter) {
      return;
    }

    if (newestCursor == null) {
      await loadInitial();
      return;
    }

    isLoadingAfter = true;
    try {
      final page = await loadMessages(
        contact,
        after: newestCursor,
        limit: defaultPageSize,
        syncMailbox: true,
      );
      await _markIncomingMessagesRead(page);
      messages = _mergeLoadedMessages(page);
      _refreshCursorsFromNewerPage(page);
      await _refreshLoadedMessagesByIds();
      error = null;
    } catch (loadError) {
      error = loadError.toString();
    } finally {
      isLoadingAfter = false;
      _notify();
      await _runQueuedReloadIfNeeded();
    }
  }

  Future<void> loadNewer() async {
    if (_disposed ||
        isLoadingInitial ||
        isLoadingAfter ||
        !hasMoreAfter ||
        newestCursor == null) {
      return;
    }

    isLoadingAfter = true;
    try {
      final page = await loadMessages(
        contact,
        after: newestCursor,
        limit: defaultPageSize,
        syncMailbox: false,
      );
      messages = _mergeLoadedMessages(page);
      _refreshCursorsFromNewerPage(page);
      if (page.length < defaultPageSize) {
        hasMoreAfter = false;
        _isViewingMessageWindow = false;
      }
      error = null;
    } catch (loadError) {
      error = loadError.toString();
    } finally {
      isLoadingAfter = false;
      _notify();
      await _runQueuedReloadIfNeeded();
    }
  }

  Future<void> refreshLoadedMessages() async {
    if (_disposed || _isLoadingAnyPage) {
      return;
    }

    if (messages.isEmpty) {
      await loadInitial();
      return;
    }

    isLoadingAfter = true;
    try {
      await _refreshLoadedMessagesByIds();
      error = null;
    } catch (loadError) {
      error = loadError.toString();
    } finally {
      isLoadingAfter = false;
      _notify();
      await _runQueuedReloadIfNeeded();
    }
  }

  Future<bool> send(
    String text, {
    String? replyToMessageId,
    ChatReplySummary? reply,
  }) async {
    final trimmed = text.trim();

    if (trimmed.isEmpty || _disposed) {
      return false;
    }

    final now = DateTime.now();
    final pending = ChatMessageSummary(
      messageId: 'local:${now.microsecondsSinceEpoch}',
      senderUserId: localUserId,
      recipientUserId: contact.userId,
      text: trimmed,
      createdAtMillis: now.millisecondsSinceEpoch,
      isOutgoing: true,
      deliveryStatus: 'sending',
      reply: reply,
    );

    try {
      _pendingMessages[pending.messageId] = pending;
      messages = _mergeMessage(messages, pending);
      error = null;
      _notify();

      final message = await sendMessage(
        contact,
        trimmed,
        replyToMessageId: replyToMessageId,
      );
      _localMessageIdsBySavedId[message.messageId] = pending.messageId;
      _pendingMessages.remove(pending.messageId);
      messages = _replaceMessage(
        messages,
        pending.messageId,
        _copyMessage(message, messageId: pending.messageId, reply: reply),
        savedMessageId: message.messageId,
      );
      _refreshCursorsFromSavedMessage(message);
      error = null;
      _notify();
      return true;
    } catch (sendError) {
      _pendingMessages.remove(pending.messageId);
      messages = messages
          .where((message) => message.messageId != pending.messageId)
          .toList(growable: false);
      error = sendError.toString();
    }

    _notify();
    return false;
  }

  Future<void> retry(String messageId) async {
    if (_disposed) {
      return;
    }

    try {
      final message = await retryMessage(contact, messageId);
      messages = _mergeMessage(messages, message);
      error = null;
    } catch (retryError) {
      error = retryError.toString();
    }

    _notify();
  }

  void setMessagesFromWindow(List<ChatMessageSummary> window) {
    if (_disposed) {
      return;
    }

    _isViewingMessageWindow = true;
    messages = _mergePendingMessages(
      _withLocalMessageIds(window, _localMessageIdsBySavedId),
      _pendingMessages,
    );
    oldestCursor = _oldestCursor(null, messages);
    newestCursor = _newestCursor(null, messages);
    hasMoreBefore = window.isNotEmpty;
    hasMoreAfter = window.isNotEmpty;
    error = null;
    _notify();
  }

  void mergeMessages(List<ChatMessageSummary> loadedMessages) {
    if (_disposed || loadedMessages.isEmpty) {
      return;
    }

    messages = _mergeLoadedMessages(loadedMessages);
    oldestCursor = _oldestCursor(null, messages);
    newestCursor = _newestCursor(null, messages);
    error = null;
    _notify();
  }

  void applyMessageUpdate(ChatMessageSummary summary) {
    if (_disposed) {
      return;
    }

    final visibleMessageId = visibleMessageIdFor(summary.messageId);
    final visibleSummary = visibleMessageId == summary.messageId
        ? summary
        : _copyMessage(summary, messageId: visibleMessageId);
    final hasVisibleMessage = messages.any(
      (message) => message.messageId == visibleMessageId,
    );
    final hasPendingMessage = _pendingMessages.containsKey(visibleMessageId);
    if (!hasVisibleMessage && !hasPendingMessage) {
      return;
    }

    if (hasPendingMessage) {
      _pendingMessages[visibleMessageId] = visibleSummary;
    }
    messages = _replaceMessage(
      messages,
      visibleMessageId,
      visibleSummary,
      savedMessageId: summary.messageId,
    );
    _deletingMessages.remove(summary.messageId);
    _deletingMessages.remove(visibleMessageId);
    _notify();
  }

  void removeVisibleMessage(String messageId) {
    if (_disposed) {
      return;
    }

    final removed = _removeVisibleMessageWithoutNotify(messageId);
    if (removed) {
      _notify();
    }
  }

  void snapRemoveVisibleMessage(String messageId) {
    if (_disposed) {
      return;
    }

    final removed = _snapRemoveVisibleMessageWithoutNotify(messageId);
    if (removed) {
      _notify();
    }
  }

  void markMessagePendingDelete(String messageId) {
    if (_disposed) {
      return;
    }

    final message = _visibleMessage(messageId);
    if (message == null) {
      return;
    }

    final pendingDelete = _copyMessage(
      message,
      messageId: message.messageId,
      isPendingDelete: true,
    );
    _deletingMessages[messageId] = pendingDelete;
    _removeVisibleMessageWithoutNotify(messageId);
    _notify();
  }

  void restoreMessage(ChatMessageSummary summary) {
    if (_disposed) {
      return;
    }

    final visibleMessageId = visibleMessageIdFor(summary.messageId);
    final visibleSummary = visibleMessageId == summary.messageId
        ? summary
        : _copyMessage(summary, messageId: visibleMessageId);
    _deletingMessages.remove(summary.messageId);
    _deletingMessages.remove(visibleMessageId);
    messages = _replaceMessage(
      messages,
      visibleMessageId,
      visibleSummary,
      savedMessageId: summary.messageId,
    );
    _notify();
  }

  void completeSnapRemoval(String messageId) {
    if (_disposed) {
      return;
    }

    if (_deletingMessages.remove(messageId) != null) {
      _notify();
    }
  }

  bool get _isLoadingAnyPage =>
      isLoadingInitial || isLoadingBefore || isLoadingAfter;

  Future<void> _queueReload() {
    _reloadQueued = true;
    final completer = _queuedReloadCompleter ??= Completer<void>();
    return completer.future;
  }

  Future<void> _runQueuedReloadIfNeeded() async {
    if (_disposed || !_reloadQueued) {
      if (_disposed) {
        _completeQueuedReload();
      }
      return;
    }

    final completer = _queuedReloadCompleter;
    _reloadQueued = false;
    _queuedReloadCompleter = null;

    await _loadLatestPage(updateHasMoreBefore: false);

    if (completer != null && !completer.isCompleted) {
      completer.complete();
    }
  }

  void _completeQueuedReload() {
    _reloadQueued = false;
    final completer = _queuedReloadCompleter;
    _queuedReloadCompleter = null;
    if (completer != null && !completer.isCompleted) {
      completer.complete();
    }
  }

  List<ChatMessageSummary> _mergeLoadedMessages(List<ChatMessageSummary> page) {
    return _mergePendingMessages(
      _mergeMessages(
        messages,
        _withLocalMessageIds(page, _localMessageIdsBySavedId),
      ),
      _pendingMessages,
    );
  }

  Future<void> _markIncomingMessagesRead(
    List<ChatMessageSummary> loadedMessages,
  ) async {
    if (!canMarkConversationRead()) {
      return;
    }

    final readAtMillis = loadedMessages
        .where((message) => !message.isOutgoing)
        .map((message) => message.createdAtMillis)
        .fold<int?>(null, (latest, createdAtMillis) {
          if (latest == null || createdAtMillis > latest) {
            return createdAtMillis;
          }

          return latest;
        });

    if (readAtMillis == null ||
        (_lastMarkedReadAtMillis != null &&
            readAtMillis <= _lastMarkedReadAtMillis!)) {
      return;
    }

    try {
      await markConversationRead(contact, readAtMillis);
      _lastMarkedReadAtMillis = readAtMillis;
    } catch (_) {
      // Read receipts are best-effort UI state; loading the chat should not fail
      // because the receipt write or delivery failed.
    }
  }

  void _refreshCursorsFromInitialPage(List<ChatMessageSummary> page) {
    if (page.isEmpty) {
      oldestCursor = _oldestCursor(oldestCursor, messages);
      newestCursor = _newestCursor(newestCursor, messages);
      return;
    }

    oldestCursor = _oldestCursor(oldestCursor, page);
    newestCursor = _newestCursor(newestCursor, page);
  }

  void _refreshCursorsFromOlderPage(List<ChatMessageSummary> page) {
    if (page.isEmpty) {
      return;
    }

    oldestCursor = _oldestCursor(oldestCursor, page);
    newestCursor ??= _newestCursor(null, page);
  }

  void _refreshCursorsFromNewerPage(List<ChatMessageSummary> page) {
    if (page.isEmpty) {
      return;
    }

    oldestCursor ??= _oldestCursor(null, page);
    newestCursor = _newestCursor(newestCursor, page);
  }

  void _refreshCursorsFromSavedMessage(ChatMessageSummary message) {
    final cursor = _cursorForMessage(message);
    if (oldestCursor == null || _compareCursors(cursor, oldestCursor!) < 0) {
      oldestCursor = cursor;
    }
    if (newestCursor == null || _compareCursors(cursor, newestCursor!) > 0) {
      newestCursor = cursor;
    }
  }

  void dispose() {
    _disposed = true;
    _completeQueuedReload();
    _pendingMessages.clear();
    _deletingMessages.clear();
    _localMessageIdsBySavedId.clear();
    _timer?.cancel();
    unawaited(_changes.close());
  }

  void _notify() {
    if (!_disposed) {
      _changes.add(null);
    }
  }

  Future<void> _refreshLoadedMessagesByIds() async {
    final messageIds = _storedMessageIdsForRefresh();
    if (messageIds.isEmpty) {
      return;
    }

    final visibleMessageIdsByStoredId = {
      for (final message in messages)
        storedMessageIdFor(message.messageId): message.messageId,
    };
    final refreshed = await loadMessagesByIds(contact, messageIds);
    final refreshedIds = refreshed.map((message) => message.messageId).toSet();

    for (final messageId in messageIds) {
      if (refreshedIds.contains(messageId)) {
        continue;
      }

      final visibleMessageId = visibleMessageIdsByStoredId[messageId];
      if (visibleMessageId != null) {
        _snapRemoveVisibleMessageWithoutNotify(visibleMessageId);
      }
    }

    if (refreshed.isNotEmpty) {
      messages = _mergeLoadedMessages(refreshed);
    }
  }

  List<String> _storedMessageIdsForRefresh() {
    final ids = <String>[];
    final seen = <String>{};

    for (final message in messages) {
      final storedMessageId = storedMessageIdFor(message.messageId);
      if (storedMessageId.startsWith('local:') || !seen.add(storedMessageId)) {
        continue;
      }

      ids.add(storedMessageId);
    }

    return ids;
  }

  ChatMessageSummary? _visibleMessage(String messageId) {
    for (final message in messages) {
      if (message.messageId == messageId) {
        return message;
      }
    }

    return null;
  }

  bool _removeVisibleMessageWithoutNotify(String messageId) {
    final beforeCount = messages.length;
    _pendingMessages.remove(messageId);
    messages = messages
        .where((message) => message.messageId != messageId)
        .toList(growable: false);
    return messages.length != beforeCount;
  }

  bool _snapRemoveVisibleMessageWithoutNotify(String messageId) {
    final message = _visibleMessage(messageId);
    if (message == null) {
      return false;
    }

    _deletingMessages[messageId] = message;
    _removeVisibleMessageWithoutNotify(messageId);
    return true;
  }
}

ChatMessageCursor? _oldestCursor(
  ChatMessageCursor? current,
  Iterable<ChatMessageSummary> messages,
) {
  var oldest = current;
  for (final message in messages) {
    final cursor = _cursorForMessage(message);
    if (oldest == null || _compareCursors(cursor, oldest) < 0) {
      oldest = cursor;
    }
  }

  return oldest;
}

ChatMessageCursor? _newestCursor(
  ChatMessageCursor? current,
  Iterable<ChatMessageSummary> messages,
) {
  var newest = current;
  for (final message in messages) {
    final cursor = _cursorForMessage(message);
    if (newest == null || _compareCursors(cursor, newest) > 0) {
      newest = cursor;
    }
  }

  return newest;
}

ChatMessageCursor _cursorForMessage(ChatMessageSummary message) {
  return ChatMessageCursor(
    createdAtMillis: message.createdAtMillis,
    messageId: message.messageId,
  );
}

int _compareCursors(ChatMessageCursor left, ChatMessageCursor right) {
  final createdAt = left.createdAtMillis.compareTo(right.createdAtMillis);

  if (createdAt != 0) {
    return createdAt;
  }

  return left.messageId.compareTo(right.messageId);
}

List<ChatMessageSummary> _withLocalMessageIds(
  List<ChatMessageSummary> messages,
  Map<String, String> localMessageIdsBySavedId,
) {
  if (localMessageIdsBySavedId.isEmpty) {
    return messages;
  }

  return messages
      .map((message) {
        final localMessageId = localMessageIdsBySavedId[message.messageId];
        final reply = _withLocalReplyMessageId(
          message.reply,
          localMessageIdsBySavedId,
        );
        if (localMessageId == null && identical(reply, message.reply)) {
          return message;
        }

        return _copyMessage(
          message,
          messageId: localMessageId ?? message.messageId,
          reply: reply,
        );
      })
      .toList(growable: false);
}

ChatReplySummary? _withLocalReplyMessageId(
  ChatReplySummary? reply,
  Map<String, String> localMessageIdsBySavedId,
) {
  if (reply == null) {
    return null;
  }

  final localMessageId = localMessageIdsBySavedId[reply.messageId];
  if (localMessageId == null) {
    return reply;
  }

  return ChatReplySummary(
    messageId: localMessageId,
    authorUserId: reply.authorUserId,
    previewText: reply.previewText,
    fileName: reply.fileName,
  );
}

List<ChatMessageSummary> _mergePendingMessages(
  List<ChatMessageSummary> messages,
  Map<String, ChatMessageSummary> pendingMessages,
) {
  var next = List<ChatMessageSummary>.of(messages);
  for (final pending in pendingMessages.values) {
    next = _mergeMessage(next, pending);
  }

  return next;
}

ChatMessageSummary _copyMessage(
  ChatMessageSummary message, {
  required String messageId,
  ChatReplySummary? reply,
  int? editedAtMillis,
  bool? isEdited,
  bool? isPendingDelete,
}) {
  return ChatMessageSummary(
    messageId: messageId,
    senderUserId: message.senderUserId,
    recipientUserId: message.recipientUserId,
    text: message.text,
    createdAtMillis: message.createdAtMillis,
    isOutgoing: message.isOutgoing,
    editedAtMillis: editedAtMillis ?? message.editedAtMillis,
    isEdited: isEdited ?? message.isEdited,
    isPendingDelete: isPendingDelete ?? message.isPendingDelete,
    deliveryStatus: message.deliveryStatus,
    fileTransfer: message.fileTransfer,
    reply: reply ?? message.reply,
    forwarded: message.forwarded,
    reactions: message.reactions,
  );
}

List<ChatMessageSummary> _replaceMessage(
  List<ChatMessageSummary> messages,
  String oldMessageId,
  ChatMessageSummary message, {
  String? savedMessageId,
}) {
  final next = messages
      .where(
        (existing) =>
            existing.messageId != oldMessageId &&
            existing.messageId != message.messageId &&
            existing.messageId != savedMessageId,
      )
      .toList();

  next.add(message);
  next.sort(_compareMessages);

  return next;
}

List<ChatMessageSummary> _mergeMessage(
  List<ChatMessageSummary> messages,
  ChatMessageSummary message,
) {
  return _mergeMessages(messages, [message]);
}

List<ChatMessageSummary> _mergeMessages(
  List<ChatMessageSummary> messages,
  Iterable<ChatMessageSummary> nextMessages,
) {
  final byId = {for (final message in messages) message.messageId: message};

  for (final message in nextMessages) {
    byId[message.messageId] = message;
  }

  final next = byId.values.toList();
  next.sort(_compareMessages);

  return next;
}

int _compareMessages(ChatMessageSummary left, ChatMessageSummary right) {
  final createdAt = left.createdAtMillis.compareTo(right.createdAtMillis);

  if (createdAt != 0) {
    return createdAt;
  }

  return left.messageId.compareTo(right.messageId);
}
