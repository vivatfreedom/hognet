import 'dart:async';

// ignore: depend_on_referenced_packages
import 'package:hognet_mobile/src/hognet_api.dart';
// ignore: depend_on_referenced_packages

class FakeHognetApi implements HognetApi {
  FakeHognetApi({required bool hasIdentityVault, this.validPassphrase})
    : _state = ClientStartupState(hasIdentityVault: hasIdentityVault);

  @override
  String get localDatabasePath => '/tmp/hognet-test.sqlite3';

  final String? validPassphrase;

  ClientStartupState _state;
  BootstrapState _bootstrapState = const BootstrapState(
    relayCount: 0,
    contactCount: 0,
  );
  List<ContactSummary> _contacts = const [];
  List<RelaySummary> _relays = const [];
  List<NodeSummary> _nodes = const [];
  List<ChatMessageSummary> _messages = const [];
  ClientIdentitySummary? _identity;

  set identity(ClientIdentitySummary value) {
    _identity = value;
  }

  int unlockCount = 0;
  String? lastUnlockPassphrase;
  int resetCount = 0;
  int bootstrapStateCount = 0;
  int listChatMessagesCount = 0;
  int listChatMessagesByIdsCount = 0;
  int listChatMessagePageCount = 0;
  final List<bool> listChatMessagePageSyncMailboxValues = [];
  int listChatMessageWindowCount = 0;
  int listChatMessageWindowByIdCount = 0;
  int markConversationReadCount = 0;
  String? markedConversationReadLocalUserId;
  String? markedConversationReadContactUserId;
  int? markedConversationReadAtMillis;
  int searchMessagesInConversationCount = 0;
  int searchMessagesAcrossConversationsCount = 0;
  int listAutoDownloadFileTransfersCount = 0;
  int syncMailboxCount = 0;
  final StreamController<MailboxStreamEvent> mailboxStreamController =
      StreamController<MailboxStreamEvent>.broadcast();
  final List<String> startedMailboxStreamIds = [];
  final List<String> cancelledMailboxStreamIds = [];
  final List<String> callCommandLog = [];
  final List<FakeSentCallSdp> sentCallOffers = [];
  final List<FakeSentCallSdp> sentCallAnswers = [];
  final List<FakeSentCallIceCandidate> sentCallIceCandidates = [];
  int startVoiceCallCount = 0;
  int fetchCallRelayCredentialsCount = 0;
  Completer<void>? startVoiceCallGate;
  Completer<void>? fetchCallRelayCredentialsGate;
  Object? fetchCallRelayCredentialsError;
  Object? acceptCallError;
  Object? declineCallError;
  Object? hangUpCallError;
  Object? sendCallAnswerError;
  String? startedVoiceCallContactUserId;
  int? startedVoiceCallNowMillis;
  String? acceptedCallId;
  int? acceptedCallNowMillis;
  String? declinedCallId;
  int? declinedCallNowMillis;
  String? declinedCallReason;
  String? hungUpCallId;
  int? hungUpCallNowMillis;
  List<CallSessionSummary> callHistoryToReturn = const [];
  CallRelayCredentialsSummary callRelayCredentialsToReturn =
      const CallRelayCredentialsSummary(
        nodeId: 'node:turn',
        iceServers: [
          IceServerSummary(
            urls: ['turn:relay.example.test'],
            username: 'turn-user-secret',
            credential: 'turn-credential-secret',
          ),
        ],
        expiresAtMillis: 4000000000000,
      );
  CallSignalApplySummary callSignalApplySummaryToReturn =
      const CallSignalApplySummary(
        callId: null,
        status: 'ignored',
        changed: false,
        buffered: false,
        appliedBufferedEvents: 0,
      );
  int sendPresenceUpdateCount = 0;
  String? sentPresenceContactUserId;
  int? sentPresenceLastSeenAtMillis;
  int? sentPresenceOnlineUntilMillis;
  int? sentPresenceNowMillis;
  int refreshRelaysCount = 0;
  int refreshNodesCount = 0;
  String? addedRelayEndpoint;
  int? addRelayNowMillis;
  String? addedNodeEndpoint;
  int? addNodeNowMillis;
  String? removedNodeId;
  String? acceptedInviteCode;
  int? acceptInviteImportedAtMillis;
  int? createInviteCreatedAtMillis;
  int? createInviteExpiresAtMillis;
  bool createInviteShouldFail = false;
  String? checkedRelayEndpoint;
  int? checkedRelayNowMillis;
  String? checkedNodeEndpoint;
  int? checkedNodeNowMillis;
  String? savedChatSenderUserId;
  String? savedChatRecipientUserId;
  String? savedChatText;
  final List<String> savedChatTexts = [];
  int? savedChatCreatedAtMillis;
  String? savedChatReplyToMessageId;
  Completer<void>? saveChatGate;
  Completer<void>? listChatMessagePageGate;
  String? retriedMessageId;
  String? forwardedSourceContactUserId;
  String? forwardedTargetContactUserId;
  String? forwardedSourceMessageId;
  int? forwardedCreatedAtMillis;
  String? forwardedFileSourceContactUserId;
  String? forwardedFileTargetContactUserId;
  String? forwardedFileSourceMessageId;
  int? forwardedFileCreatedAtMillis;
  int? forwardedFileUploadExpiresAtMillis;
  bool forwardFileOfferShouldFailInvalidTransfer = false;
  String? createdFileOfferRecipientUserId;
  List<FileTransferInput> createdFileOfferFiles = const [];
  int? createdFileOfferAtMillis;
  int? uploadFileOfferExpiresAtMillis;
  String? createdFileOfferCaption;
  String? createdFileOfferReplyToMessageId;
  String? setReactionContactUserId;
  String? setReactionTargetMessageId;
  String? setReactionKey;
  int? setReactionAtMillis;
  String? clearReactionContactUserId;
  String? clearReactionTargetMessageId;
  int? clearReactionAtMillis;
  String? editedChatMessageContactUserId;
  String? editedChatMessageTargetMessageId;
  String? editedChatMessageText;
  int? editedChatMessageAtMillis;
  String? editedFileOfferContactUserId;
  String? editedFileOfferTargetMessageId;
  String? editedFileOfferCaption;
  int? editedFileOfferAtMillis;
  String? hiddenChatMessageLocalUserId;
  String? hiddenChatMessageContactUserId;
  String? hiddenChatMessageTargetMessageId;
  int? hiddenChatMessageAtMillis;
  bool hideChatMessageShouldFail = false;
  String? deletedChatMessageContactUserId;
  String? deletedChatMessageTargetMessageId;
  int? deletedChatMessageAtMillis;
  bool deleteChatMessageForEveryoneShouldFail = false;
  String? lastEditableSentMessageLocalUserId;
  String? lastEditableSentMessageContactUserId;
  String? uploadedFileTransferId;
  int uploadFileTransferCount = 0;
  int uploadFileTransferWithProgressCount = 0;
  String? canceledUploadTransferId;
  Completer<void>? uploadGate;
  StreamController<FileUploadProgress>? _uploadProgressController;
  String? downloadedFileTransferId;
  String? downloadOutputDir;
  String? canceledDownloadTransferId;
  Completer<void>? downloadGate;
  StreamController<FileDownloadProgress>? _downloadProgressController;
  String? previewedContactCode;
  String? addedContactCode;
  String? sharedContactUserId;
  String relayStatusToReturn = 'online';
  String nodeStatusToReturn = 'online';
  MailboxSyncSummary syncMailboxSummaryToReturn = const MailboxSyncSummary(
    receivedMessages: 0,
    joinAcks: 0,
    acknowledgedMessages: 0,
  );
  List<ChatMessageSearchResult> searchResults = const [];
  final Map<String, Completer<void>> listChatMessageWindowGatesByMessageId = {};
  final List<List<String>> listChatMessagesByIdsMessageIds = [];
  final List<String> listChatMessageWindowMessageIds = [];
  final List<String> listChatMessageWindowByIdMessageIds = [];
  List<FileTransferSummary> autoDownloadFileTransfers = const [];
  Map<String, String> autoDownloadLocalUserIdsByTransferId = const {};
  List<ContactSummary>? contactsAfterMailboxSync;
  List<int>? updatedAvatarBytes;
  String? updatedAvatarMimeType;
  int? updatedAvatarWidth;
  int? updatedAvatarHeight;
  int? updatedAvatarAtMillis;
  int? removedAvatarAtMillis;
  String? lastBackupPassphrase;
  bool? lastBackupIncludeMessages;
  bool? lastBackupIncludeMedia;
  int? lastBackupCreatedAtMillis;
  List<int>? lastImportedBackupBytes;
  String? lastImportedBackupPassphrase;
  int? lastImportedBackupAtMillis;
  List<int>? lastInspectedBackupBytes;
  String? lastInspectedBackupPassphrase;
  BackupExportSummary backupExportSummaryToReturn = const BackupExportSummary(
    bytes: [1, 2, 3],
    sizeBytes: 3,
    includesMessages: true,
    includesMedia: false,
  );
  BackupImportSummary backupImportSummaryToReturn = const BackupImportSummary(
    userId: 'user:imported',
    displayName: 'imported',
    contactsCount: 0,
    relaysCount: 0,
    nodesCount: 0,
    messagesCount: 0,
    mediaFilesCount: 0,
  );
  BackupSummary backupSummaryToReturn = const BackupSummary(
    userId: 'user:imported',
    displayName: 'imported',
    createdAtMillis: 1,
    includesMessages: true,
    includesMedia: false,
  );

  @override
  Future<String> sdkVersion() async => '0.1.0-test';

  @override
  Future<ClientStartupState> startupState() async => _state;

  @override
  Future<BootstrapState> bootstrapState() async {
    bootstrapStateCount += 1;
    return _bootstrapState;
  }

  @override
  Future<List<ContactSummary>> listContacts() async => _contacts;

  @override
  Future<List<RelaySummary>> listRelays() async => _relays;

  @override
  Future<List<NodeSummary>> listNodes() async {
    if (_nodes.isNotEmpty) {
      return _nodes;
    }

    return _relays.map(_nodeFromRelay).toList(growable: false);
  }

  @override
  Future<ContactCodePreview> previewContactCode({
    required String code,
    required int nowMillis,
  }) async {
    previewedContactCode = code;

    return const ContactCodePreview(
      codeKind: 'contact',
      userId: 'user:shared',
      displayName: 'Shared',
      introducerDisplayName: 'Alice',
      relayCount: 1,
      alreadyContact: false,
    );
  }

  @override
  Future<ContactSummary> addContactCode({
    required String code,
    required int importedAtMillis,
  }) async {
    addedContactCode = code;
    const contact = ContactSummary(
      userId: 'user:shared',
      displayName: 'Shared',
      publicKey: [9, 9, 9],
      encryptionPublicKey: [8, 8, 8],
    );

    _contacts = [..._contacts, contact];
    _bootstrapState = BootstrapState(
      relayCount: _relays.length,
      contactCount: _contacts.length,
    );

    return contact;
  }

  @override
  Future<String> createContactShare({
    required String contactUserId,
    required int createdAtMillis,
    required int expiresAtMillis,
  }) async {
    sharedContactUserId = contactUserId;

    return 'hognet-contact-v1:fake-contact-code';
  }

  @override
  Future<List<ChatMessageSummary>> listChatMessages({
    required String localUserId,
    required String contactUserId,
  }) async {
    listChatMessagesCount += 1;

    return _messages
        .where(
          (message) =>
              (message.senderUserId == localUserId &&
                  message.recipientUserId == contactUserId) ||
              (message.senderUserId == contactUserId &&
                  message.recipientUserId == localUserId),
        )
        .toList(growable: false);
  }

  @override
  Future<List<ChatMessageSummary>> listChatMessagesByIds({
    required String localUserId,
    required String contactUserId,
    required List<String> messageIds,
  }) async {
    listChatMessagesByIdsCount += 1;
    listChatMessagesByIdsMessageIds.add(messageIds);
    final requestedIds = messageIds.toSet();

    return _conversationMessages(localUserId, contactUserId)
        .where((message) => requestedIds.contains(message.messageId))
        .toList(growable: false);
  }

  @override
  Future<List<ChatMessageSummary>> listChatMessagePage({
    required String localUserId,
    required String contactUserId,
    ChatMessageCursor? before,
    ChatMessageCursor? after,
    int limit = 80,
    bool syncMailbox = true,
  }) async {
    if (before != null && after != null) {
      throw ArgumentError('before and after cannot both be set');
    }

    listChatMessagePageCount += 1;
    listChatMessagePageSyncMailboxValues.add(syncMailbox);
    await listChatMessagePageGate?.future;
    final pageLimit = _clampPageLimit(limit);
    var messages = _conversationMessages(localUserId, contactUserId);

    if (before != null) {
      messages = messages
          .where((message) => _compareMessageToCursor(message, before) < 0)
          .toList();
      messages = messages
          .skip((messages.length - pageLimit).clamp(0, messages.length).toInt())
          .toList();
    } else if (after != null) {
      messages = messages
          .where((message) => _compareMessageToCursor(message, after) > 0)
          .take(pageLimit)
          .toList();
    } else if (messages.length > pageLimit) {
      messages = messages.skip(messages.length - pageLimit).toList();
    }

    return messages;
  }

  @override
  Future<void> markConversationRead({
    required String localUserId,
    required String contactUserId,
    required int readAtMillis,
  }) async {
    markConversationReadCount += 1;
    markedConversationReadLocalUserId = localUserId;
    markedConversationReadContactUserId = contactUserId;
    markedConversationReadAtMillis = readAtMillis;
  }

  @override
  Future<List<ChatMessageSummary>> listChatMessageWindow({
    required String localUserId,
    required String contactUserId,
    required ChatMessageCursor around,
    int beforeLimit = 40,
    int afterLimit = 40,
  }) async {
    listChatMessageWindowCount += 1;
    listChatMessageWindowMessageIds.add(around.messageId);
    await listChatMessageWindowGatesByMessageId[around.messageId]?.future;

    final messages = _conversationMessages(localUserId, contactUserId);
    final anchorIndex = messages.indexWhere(
      (message) => message.messageId == around.messageId,
    );

    if (anchorIndex == -1) {
      return const [];
    }

    final clampedBeforeLimit = _clampPageLimit(beforeLimit);
    final clampedAfterLimit = _clampPageLimit(afterLimit);
    final beforeStart = (anchorIndex - clampedBeforeLimit)
        .clamp(0, anchorIndex)
        .toInt();

    return [
      ...messages.getRange(beforeStart, anchorIndex),
      messages[anchorIndex],
      ...messages.skip(anchorIndex + 1).take(clampedAfterLimit),
    ];
  }

  @override
  Future<List<ChatMessageSummary>> listChatMessageWindowById({
    required String localUserId,
    required String contactUserId,
    required String messageId,
    int beforeLimit = 40,
    int afterLimit = 40,
  }) async {
    listChatMessageWindowByIdCount += 1;
    listChatMessageWindowByIdMessageIds.add(messageId);
    await listChatMessageWindowGatesByMessageId[messageId]?.future;

    final messages = _conversationMessages(localUserId, contactUserId);
    final anchorIndex = messages.indexWhere(
      (message) => message.messageId == messageId,
    );

    if (anchorIndex == -1) {
      throw StateError('message not found');
    }

    final clampedBeforeLimit = _clampPageLimit(beforeLimit);
    final clampedAfterLimit = _clampPageLimit(afterLimit);
    final beforeStart = (anchorIndex - clampedBeforeLimit)
        .clamp(0, anchorIndex)
        .toInt();

    return [
      ...messages.getRange(beforeStart, anchorIndex),
      messages[anchorIndex],
      ...messages.skip(anchorIndex + 1).take(clampedAfterLimit),
    ];
  }

  @override
  Future<List<ChatMessageSearchResult>> searchMessagesInConversation({
    required String localUserId,
    required String contactUserId,
    required String query,
    ChatMessageCursor? before,
    int limit = 50,
  }) async {
    searchMessagesInConversationCount += 1;
    final normalizedQuery = _normalizedSearchQuery(query);
    if (normalizedQuery == null) {
      return const [];
    }

    var results = searchResults
        .where((result) => _searchResultVisibleToLocalUser(result, localUserId))
        .where((result) => result.contactUserId == contactUserId)
        .where((result) => _searchResultMatchesQuery(result, normalizedQuery))
        .toList();
    results.sort(_compareConversationSearchResults);

    if (before != null) {
      results = results
          .where(
            (result) => _compareSearchResultToMessageCursor(result, before) < 0,
          )
          .toList();
    }

    return results.take(_clampPageLimit(limit)).toList();
  }

  @override
  Future<List<ChatMessageSearchResult>> searchMessagesAcrossConversations({
    required String localUserId,
    required String query,
    ChatMessageSearchCursor? before,
    int limit = 50,
  }) async {
    searchMessagesAcrossConversationsCount += 1;
    final normalizedQuery = _normalizedSearchQuery(query);
    if (normalizedQuery == null) {
      return const [];
    }

    var results = searchResults
        .where((result) => _searchResultVisibleToLocalUser(result, localUserId))
        .where((result) => _searchResultMatchesQuery(result, normalizedQuery))
        .toList();
    results.sort(_compareGlobalSearchResults);

    if (before != null) {
      results = results
          .where((result) => _compareSearchResultToCursor(result, before) < 0)
          .toList();
    }

    return results.take(_clampPageLimit(limit)).toList();
  }

  @override
  Future<List<FileTransferSummary>> listAutoDownloadFileTransfers({
    required String localUserId,
    required int maxTotalSize,
    int? voiceMaxTotalSize,
    int? videoNoteMaxTotalSize,
    int limit = 20,
  }) async {
    listAutoDownloadFileTransfersCount += 1;
    final effectiveVoiceMaxTotalSize = voiceMaxTotalSize ?? maxTotalSize;
    final effectiveVideoNoteMaxTotalSize =
        videoNoteMaxTotalSize ?? maxTotalSize;

    final transfers = autoDownloadFileTransfers
        .where(
          (transfer) =>
              _autoDownloadTransferBelongsToLocalUser(transfer, localUserId) &&
              transfer.direction == 'incoming' &&
              transfer.status == 'ready' &&
              (transfer.totalSize <= maxTotalSize ||
                  (_fakeFileTransferIsVideoNote(transfer) &&
                      transfer.totalSize <= effectiveVideoNoteMaxTotalSize) ||
                  (_fakeFileTransferIsVoice(transfer) &&
                      transfer.totalSize <= effectiveVoiceMaxTotalSize)) &&
              transfer.files.any((file) => file.localPath == null),
        )
        .toList();
    transfers.sort(_compareAutoDownloadTransfers);

    return transfers.take(_clampPageLimit(limit)).toList();
  }

  @override
  Future<ChatMessageSummary> saveLocalChatMessage({
    required String senderUserId,
    required String recipientUserId,
    required String text,
    required int createdAtMillis,
    String? replyToMessageId,
  }) async {
    savedChatSenderUserId = senderUserId;
    savedChatRecipientUserId = recipientUserId;
    savedChatText = text;
    savedChatTexts.add(text);
    savedChatCreatedAtMillis = createdAtMillis;
    savedChatReplyToMessageId = replyToMessageId;
    await saveChatGate?.future;
    final reply = replyToMessageId == null
        ? null
        : _replySummaryForMessageId(replyToMessageId);

    final message = ChatMessageSummary(
      messageId: 'message:${_messages.length + 1}',
      senderUserId: senderUserId,
      recipientUserId: recipientUserId,
      text: text,
      createdAtMillis: createdAtMillis,
      isOutgoing: true,
      reply: reply,
    );
    _messages = [..._messages, message];

    return message;
  }

  @override
  Future<ChatMessageSummary> retryChatMessage({
    required String messageId,
    required int nowMillis,
  }) async {
    retriedMessageId = messageId;
    final index = _messages.indexWhere(
      (message) => message.messageId == messageId,
    );

    if (index == -1) {
      throw StateError('message not found');
    }

    final previous = _messages[index];
    final retried = ChatMessageSummary(
      messageId: previous.messageId,
      senderUserId: previous.senderUserId,
      recipientUserId: previous.recipientUserId,
      text: previous.text,
      createdAtMillis: previous.createdAtMillis,
      isOutgoing: previous.isOutgoing,
      deliveryStatus: 'sent',
      fileTransfer: previous.fileTransfer,
      reply: previous.reply,
      forwarded: previous.forwarded,
      reactions: previous.reactions,
    );
    _messages = [
      ..._messages.take(index),
      retried,
      ..._messages.skip(index + 1),
    ];

    return retried;
  }

  @override
  Future<ChatMessageSummary> forwardChatMessage({
    required String sourceContactUserId,
    required String targetContactUserId,
    required String sourceMessageId,
    required int createdAtMillis,
  }) async {
    forwardedSourceContactUserId = sourceContactUserId;
    forwardedTargetContactUserId = targetContactUserId;
    forwardedSourceMessageId = sourceMessageId;
    forwardedCreatedAtMillis = createdAtMillis;

    final source = _messages.firstWhere(
      (message) => message.messageId == sourceMessageId,
      orElse: () => throw StateError('message not found'),
    );
    final message = ChatMessageSummary(
      messageId: 'message:${_messages.length + 1}',
      senderUserId: _identity?.userId ?? 'user:fake',
      recipientUserId: targetContactUserId,
      text: source.text,
      createdAtMillis: createdAtMillis,
      isOutgoing: true,
      forwarded: ChatForwardSummary(
        sourceMessageId: source.messageId,
        sourceAuthorUserId: source.senderUserId,
        sourceAuthorName: _displayNameForUser(source.senderUserId),
        originalSentAtMillis: source.createdAtMillis,
      ),
    );
    _messages = [..._messages, message];

    return message;
  }

  @override
  Future<ChatMessageSummary> setMessageReaction({
    required String contactUserId,
    required String targetMessageId,
    required String reactionKey,
    required int reactedAtMillis,
  }) async {
    setReactionContactUserId = contactUserId;
    setReactionTargetMessageId = targetMessageId;
    setReactionKey = reactionKey;
    setReactionAtMillis = reactedAtMillis;

    return _updateMessageReaction(targetMessageId, reactionKey);
  }

  @override
  Future<ChatMessageSummary> clearMessageReaction({
    required String contactUserId,
    required String targetMessageId,
    required int reactedAtMillis,
  }) async {
    clearReactionContactUserId = contactUserId;
    clearReactionTargetMessageId = targetMessageId;
    clearReactionAtMillis = reactedAtMillis;

    return _updateMessageReaction(targetMessageId, null);
  }

  @override
  Future<ChatMessageSummary> editChatMessageText({
    required String contactUserId,
    required String targetMessageId,
    required String text,
    required int editedAtMillis,
  }) async {
    editedChatMessageContactUserId = contactUserId;
    editedChatMessageTargetMessageId = targetMessageId;
    editedChatMessageText = text;
    editedChatMessageAtMillis = editedAtMillis;

    final index = _messages.indexWhere(
      (message) => message.messageId == targetMessageId,
    );
    if (index == -1) {
      throw StateError('message not found');
    }

    final previous = _messages[index];
    final updated = ChatMessageSummary(
      messageId: previous.messageId,
      senderUserId: previous.senderUserId,
      recipientUserId: previous.recipientUserId,
      text: text,
      createdAtMillis: previous.createdAtMillis,
      isOutgoing: previous.isOutgoing,
      editedAtMillis: editedAtMillis,
      isEdited: true,
      isPendingDelete: previous.isPendingDelete,
      deliveryStatus: previous.deliveryStatus,
      fileTransfer: previous.fileTransfer,
      reply: previous.reply,
      forwarded: previous.forwarded,
      reactions: previous.reactions,
    );
    _messages = [
      ..._messages.take(index),
      updated,
      ..._messages.skip(index + 1),
    ];

    return updated;
  }

  @override
  Future<ChatMessageSummary> editFileOfferCaption({
    required String contactUserId,
    required String targetMessageId,
    required String? caption,
    required int editedAtMillis,
  }) async {
    editedFileOfferContactUserId = contactUserId;
    editedFileOfferTargetMessageId = targetMessageId;
    editedFileOfferCaption = caption;
    editedFileOfferAtMillis = editedAtMillis;

    final index = _messages.indexWhere(
      (message) => message.messageId == targetMessageId,
    );
    if (index == -1) {
      throw StateError('message not found');
    }

    final previous = _messages[index];
    final transfer = previous.fileTransfer;
    if (transfer == null) {
      throw StateError('message is not a file offer');
    }
    final updatedTransfer = FileTransferSummary(
      transferId: transfer.transferId,
      messageId: transfer.messageId,
      contactUserId: transfer.contactUserId,
      direction: transfer.direction,
      status: transfer.status,
      presentation: transfer.presentation,
      caption: caption,
      totalSize: transfer.totalSize,
      createdAtMillis: transfer.createdAtMillis,
      readyAtMillis: transfer.readyAtMillis,
      expiresAtMillis: transfer.expiresAtMillis,
      files: transfer.files,
    );
    final text = caption?.trim().isNotEmpty == true
        ? caption!.trim()
        : previous.text;
    final updated = ChatMessageSummary(
      messageId: previous.messageId,
      senderUserId: previous.senderUserId,
      recipientUserId: previous.recipientUserId,
      text: text,
      createdAtMillis: previous.createdAtMillis,
      isOutgoing: previous.isOutgoing,
      editedAtMillis: editedAtMillis,
      isEdited: true,
      isPendingDelete: previous.isPendingDelete,
      deliveryStatus: previous.deliveryStatus,
      fileTransfer: updatedTransfer,
      reply: previous.reply,
      forwarded: previous.forwarded,
      reactions: previous.reactions,
    );
    _messages = [
      ..._messages.take(index),
      updated,
      ..._messages.skip(index + 1),
    ];

    return updated;
  }

  @override
  Future<void> hideChatMessage({
    required String localUserId,
    required String contactUserId,
    required String targetMessageId,
    required int hiddenAtMillis,
  }) async {
    hiddenChatMessageLocalUserId = localUserId;
    hiddenChatMessageContactUserId = contactUserId;
    hiddenChatMessageTargetMessageId = targetMessageId;
    hiddenChatMessageAtMillis = hiddenAtMillis;
    if (hideChatMessageShouldFail) {
      throw StateError('hide failed');
    }
    _messages = _messages
        .where((message) => message.messageId != targetMessageId)
        .toList(growable: false);
  }

  @override
  Future<void> deleteChatMessageForEveryone({
    required String contactUserId,
    required String targetMessageId,
    required int deletedAtMillis,
  }) async {
    deletedChatMessageContactUserId = contactUserId;
    deletedChatMessageTargetMessageId = targetMessageId;
    deletedChatMessageAtMillis = deletedAtMillis;
    if (deleteChatMessageForEveryoneShouldFail) {
      throw StateError('delete failed');
    }
    _messages = _messages
        .where((message) => message.messageId != targetMessageId)
        .toList(growable: false);
  }

  @override
  Future<ChatMessageSummary?> findLastEditableSentMessage({
    required String localUserId,
    required String contactUserId,
  }) async {
    lastEditableSentMessageLocalUserId = localUserId;
    lastEditableSentMessageContactUserId = contactUserId;

    for (final message in _messages.reversed) {
      if (message.senderUserId == localUserId &&
          message.recipientUserId == contactUserId &&
          !message.isPendingDelete &&
          message.deliveryStatus == 'sent' &&
          _fakeMessageIsLastEditableSentCandidate(message)) {
        return message;
      }
    }

    return null;
  }

  @override
  Future<FileTransferSummary> createFileOffer({
    required String recipientUserId,
    required List<FileTransferInput> files,
    required int createdAtMillis,
    required int uploadExpiresAtMillis,
    String? caption,
    String? replyToMessageId,
  }) async {
    createdFileOfferRecipientUserId = recipientUserId;
    createdFileOfferFiles = files;
    createdFileOfferAtMillis = createdAtMillis;
    uploadFileOfferExpiresAtMillis = uploadExpiresAtMillis;
    createdFileOfferCaption = caption;
    createdFileOfferReplyToMessageId = replyToMessageId;
    final reply = replyToMessageId == null
        ? null
        : _replySummaryForMessageId(replyToMessageId);

    final transfer = FileTransferSummary(
      transferId: 'transfer:${_messages.length + 1}',
      messageId: 'message:${_messages.length + 1}',
      contactUserId: recipientUserId,
      direction: 'outgoing',
      status: 'offered',
      presentation: files.length == 1
          ? files.first.presentation
          : 'media_group',
      caption: caption,
      totalSize: 123,
      createdAtMillis: createdAtMillis,
      readyAtMillis: null,
      expiresAtMillis: uploadExpiresAtMillis,
      files: files
          .map(
            (file) => FileItemSummary(
              fileId: 'file:${file.fileName}',
              fileName: file.fileName,
              mimeType: file.mimeType,
              presentation: file.presentation,
              size: 123,
              localPath: file.path,
              status: 'pending',
              voiceDurationMillis: file.voice?.durationMillis,
              voiceWaveform: file.voice?.waveform,
            ),
          )
          .toList(growable: false),
    );
    _messages = [
      ..._messages,
      ChatMessageSummary(
        messageId: transfer.messageId,
        senderUserId: _identity?.userId ?? 'user:fake',
        recipientUserId: recipientUserId,
        text: caption?.trim().isNotEmpty == true
            ? caption!.trim()
            : 'File: ${files.map((file) => file.fileName).join(', ')}',
        createdAtMillis: createdAtMillis,
        isOutgoing: true,
        fileTransfer: transfer,
        reply: reply,
      ),
    ];

    return transfer;
  }

  @override
  Future<FileTransferSummary> forwardFileOffer({
    required String sourceContactUserId,
    required String targetContactUserId,
    required String sourceMessageId,
    required int createdAtMillis,
    required int uploadExpiresAtMillis,
  }) async {
    forwardedFileSourceContactUserId = sourceContactUserId;
    forwardedFileTargetContactUserId = targetContactUserId;
    forwardedFileSourceMessageId = sourceMessageId;
    forwardedFileCreatedAtMillis = createdAtMillis;
    forwardedFileUploadExpiresAtMillis = uploadExpiresAtMillis;

    final source = _messages.firstWhere(
      (message) => message.messageId == sourceMessageId,
      orElse: () => throw StateError('message not found'),
    );
    final sourceTransfer = source.fileTransfer;
    if (sourceTransfer == null) {
      throw StateError('message is not a file offer');
    }
    if (forwardFileOfferShouldFailInvalidTransfer ||
        sourceTransfer.files.any(
          (file) => file.localPath == null || file.localPath!.isEmpty,
        )) {
      throw StateError('invalid file transfer');
    }

    final transfer = FileTransferSummary(
      transferId: 'transfer:${_messages.length + 1}',
      messageId: 'message:${_messages.length + 1}',
      contactUserId: targetContactUserId,
      direction: 'outgoing',
      status: 'offered',
      presentation: sourceTransfer.presentation,
      caption: sourceTransfer.caption,
      totalSize: sourceTransfer.totalSize,
      createdAtMillis: createdAtMillis,
      readyAtMillis: null,
      expiresAtMillis: uploadExpiresAtMillis,
      files: sourceTransfer.files
          .map(
            (file) => FileItemSummary(
              fileId: 'file:${file.fileName}',
              fileName: file.fileName,
              mimeType: file.mimeType,
              presentation: file.presentation,
              size: file.size,
              localPath: file.localPath,
              status: 'pending',
            ),
          )
          .toList(growable: false),
    );
    _messages = [
      ..._messages,
      ChatMessageSummary(
        messageId: transfer.messageId,
        senderUserId: _identity?.userId ?? 'user:fake',
        recipientUserId: targetContactUserId,
        text: source.text,
        createdAtMillis: createdAtMillis,
        isOutgoing: true,
        fileTransfer: transfer,
        forwarded: ChatForwardSummary(
          sourceMessageId: source.messageId,
          sourceAuthorUserId: source.senderUserId,
          sourceAuthorName: _displayNameForUser(source.senderUserId),
          originalSentAtMillis: source.createdAtMillis,
        ),
      ),
    ];

    return transfer;
  }

  ChatReplySummary _replySummaryForMessageId(String messageId) {
    final message = _messages.firstWhere(
      (message) => message.messageId == messageId,
      orElse: () => throw StateError('message not found'),
    );
    final fileName = message.fileTransfer?.files.isEmpty ?? true
        ? null
        : message.fileTransfer!.files.first.fileName;

    return ChatReplySummary(
      messageId: message.messageId,
      authorUserId: message.senderUserId,
      previewText: message.text,
      fileName: fileName,
    );
  }

  ChatMessageSummary _updateMessageReaction(
    String targetMessageId,
    String? reactionKey,
  ) {
    final index = _messages.indexWhere(
      (message) => message.messageId == targetMessageId,
    );

    if (index == -1) {
      throw StateError('message not found');
    }

    final userId = _identity?.userId ?? 'user:fake';
    final previous = _messages[index];
    final reactions = <ChatReactionSummary>[];

    for (final reaction in previous.reactions) {
      final remainingUserIds = reaction.userIds
          .where((reactorUserId) => reactorUserId != userId)
          .toList(growable: false);

      if (remainingUserIds.isNotEmpty) {
        reactions.add(
          ChatReactionSummary(
            reactionKey: reaction.reactionKey,
            emoji: reaction.emoji,
            count: remainingUserIds.length,
            reactedByMe: false,
            userIds: remainingUserIds,
          ),
        );
      }
    }

    if (reactionKey != null) {
      final existingIndex = reactions.indexWhere(
        (reaction) => reaction.reactionKey == reactionKey,
      );
      if (existingIndex == -1) {
        reactions.add(
          ChatReactionSummary(
            reactionKey: reactionKey,
            emoji: _reactionEmoji(reactionKey),
            count: 1,
            reactedByMe: true,
            userIds: [userId],
          ),
        );
      } else {
        final existing = reactions[existingIndex];
        final userIds = [...existing.userIds, userId]..sort();
        reactions[existingIndex] = ChatReactionSummary(
          reactionKey: existing.reactionKey,
          emoji: existing.emoji,
          count: userIds.length,
          reactedByMe: true,
          userIds: userIds,
        );
      }
    }

    final updated = ChatMessageSummary(
      messageId: previous.messageId,
      senderUserId: previous.senderUserId,
      recipientUserId: previous.recipientUserId,
      text: previous.text,
      createdAtMillis: previous.createdAtMillis,
      isOutgoing: previous.isOutgoing,
      deliveryStatus: previous.deliveryStatus,
      fileTransfer: previous.fileTransfer,
      reply: previous.reply,
      forwarded: previous.forwarded,
      reactions: reactions,
    );
    _messages = [
      ..._messages.take(index),
      updated,
      ..._messages.skip(index + 1),
    ];

    return updated;
  }

  String _reactionEmoji(String reactionKey) {
    return switch (reactionKey) {
      'thumbs_up' => '👍',
      'heart' => '❤️',
      'laugh' => '😂',
      'surprise' => '😮',
      'sad' => '😢',
      'pray' => '🙏',
      'angry' => '😡',
      _ => reactionKey,
    };
  }

  String _displayNameForUser(String userId) {
    if (_identity?.userId == userId) {
      return _identity!.displayName;
    }

    for (final contact in _contacts) {
      if (contact.userId == userId) {
        return contact.displayName.isEmpty
            ? contact.userId
            : contact.displayName;
      }
    }

    return userId;
  }

  @override
  Future<FileTransferSummary> uploadFileTransfer({
    required String transferId,
    required int nowMillis,
  }) async {
    uploadFileTransferCount += 1;
    uploadedFileTransferId = transferId;
    await uploadGate?.future;

    return _markUploadedTransfer(
      transferId: transferId,
      readyAtMillis: nowMillis,
    );
  }

  @override
  Stream<FileUploadProgress> uploadFileTransferWithProgress({
    required String transferId,
    required int nowMillis,
  }) {
    late final StreamController<FileUploadProgress> controller;
    controller = StreamController<FileUploadProgress>(
      onListen: () {
        uploadFileTransferWithProgressCount += 1;
        uploadedFileTransferId = transferId;

        unawaited(
          (() async {
            await uploadGate?.future;

            if (canceledUploadTransferId == transferId) {
              await controller.close();
              return;
            }

            final transfer = _markUploadedTransfer(
              transferId: transferId,
              readyAtMillis: nowMillis,
            );
            controller.add(
              FileUploadProgress(
                transferId: transferId,
                fileId: null,
                fileName: null,
                uploadedBytes: transfer.totalSize,
                totalBytes: transfer.totalSize,
                status: 'completed',
                error: null,
              ),
            );
            await controller.close();
          })(),
        );
      },
    );
    _uploadProgressController = controller;

    return controller.stream;
  }

  @override
  Future<void> cancelFileTransferUpload({required String transferId}) async {
    canceledUploadTransferId = transferId;
    _markFailedTransfer(transferId);
    _uploadProgressController?.add(
      FileUploadProgress(
        transferId: transferId,
        fileId: null,
        fileName: null,
        uploadedBytes: 0,
        totalBytes: 0,
        status: 'canceled',
        error: null,
      ),
    );
    await _uploadProgressController?.close();
  }

  void emitUploadProgress({
    required String fileId,
    required String fileName,
    required int uploadedBytes,
    required int totalBytes,
  }) {
    _uploadProgressController?.add(
      FileUploadProgress(
        transferId: uploadedFileTransferId!,
        fileId: fileId,
        fileName: fileName,
        uploadedBytes: uploadedBytes,
        totalBytes: totalBytes,
        status: 'uploading',
        error: null,
      ),
    );
  }

  FileTransferSummary _markUploadedTransfer({
    required String transferId,
    required int readyAtMillis,
  }) {
    final message = _messages.firstWhere(
      (message) => message.fileTransfer?.transferId == transferId,
    );
    final previous = message.fileTransfer!;
    final transfer = FileTransferSummary(
      transferId: previous.transferId,
      messageId: previous.messageId,
      contactUserId: previous.contactUserId,
      direction: previous.direction,
      status: 'ready',
      presentation: previous.presentation,
      caption: previous.caption,
      totalSize: previous.totalSize,
      createdAtMillis: previous.createdAtMillis,
      readyAtMillis: readyAtMillis,
      expiresAtMillis: previous.expiresAtMillis,
      files: previous.files,
    );
    final index = _messages.indexOf(message);
    _messages = [
      ..._messages.take(index),
      ChatMessageSummary(
        messageId: message.messageId,
        senderUserId: message.senderUserId,
        recipientUserId: message.recipientUserId,
        text: message.text,
        createdAtMillis: message.createdAtMillis,
        isOutgoing: message.isOutgoing,
        deliveryStatus: message.deliveryStatus,
        fileTransfer: transfer,
        reply: message.reply,
        forwarded: message.forwarded,
        reactions: message.reactions,
      ),
      ..._messages.skip(index + 1),
    ];

    return transfer;
  }

  void _markFailedTransfer(String transferId) {
    final message = _messages.firstWhere(
      (message) => message.fileTransfer?.transferId == transferId,
    );
    final previous = message.fileTransfer!;
    final transfer = FileTransferSummary(
      transferId: previous.transferId,
      messageId: previous.messageId,
      contactUserId: previous.contactUserId,
      direction: previous.direction,
      status: 'failed',
      presentation: previous.presentation,
      caption: previous.caption,
      totalSize: previous.totalSize,
      createdAtMillis: previous.createdAtMillis,
      readyAtMillis: previous.readyAtMillis,
      expiresAtMillis: previous.expiresAtMillis,
      files: previous.files,
    );
    final index = _messages.indexOf(message);
    _messages = [
      ..._messages.take(index),
      ChatMessageSummary(
        messageId: message.messageId,
        senderUserId: message.senderUserId,
        recipientUserId: message.recipientUserId,
        text: message.text,
        createdAtMillis: message.createdAtMillis,
        isOutgoing: message.isOutgoing,
        deliveryStatus: message.deliveryStatus,
        fileTransfer: transfer,
        reply: message.reply,
        forwarded: message.forwarded,
        reactions: message.reactions,
      ),
      ..._messages.skip(index + 1),
    ];
  }

  @override
  Future<FileTransferSummary> downloadFileTransfer({
    required String transferId,
    required String outputDir,
    required int nowMillis,
  }) async {
    downloadedFileTransferId = transferId;
    downloadOutputDir = outputDir;
    await downloadGate?.future;

    return _storeDownloadedTransfer(
      transferId: transferId,
      outputDir: outputDir,
    );
  }

  @override
  Stream<FileDownloadProgress> downloadFileTransferWithProgress({
    required String transferId,
    required String outputDir,
    required int nowMillis,
  }) {
    downloadedFileTransferId = transferId;
    downloadOutputDir = outputDir;
    final controller = StreamController<FileDownloadProgress>();
    _downloadProgressController = controller;

    unawaited(
      (() async {
        await downloadGate?.future;

        if (canceledDownloadTransferId == transferId) {
          await controller.close();
          return;
        }

        final transfer = _storeDownloadedTransfer(
          transferId: transferId,
          outputDir: outputDir,
        );
        controller.add(
          FileDownloadProgress(
            transferId: transferId,
            fileId: null,
            fileName: null,
            downloadedBytes: transfer.totalSize,
            totalBytes: transfer.totalSize,
            status: 'completed',
            error: null,
          ),
        );
        await controller.close();
      })(),
    );

    return controller.stream;
  }

  @override
  Future<void> cancelFileTransferDownload({required String transferId}) async {
    canceledDownloadTransferId = transferId;
    _downloadProgressController?.add(
      FileDownloadProgress(
        transferId: transferId,
        fileId: null,
        fileName: null,
        downloadedBytes: 0,
        totalBytes: 0,
        status: 'canceled',
        error: null,
      ),
    );
    await _downloadProgressController?.close();
  }

  void emitDownloadProgress({
    required String fileId,
    required String fileName,
    required int downloadedBytes,
    required int totalBytes,
  }) {
    _downloadProgressController?.add(
      FileDownloadProgress(
        transferId: downloadedFileTransferId!,
        fileId: fileId,
        fileName: fileName,
        downloadedBytes: downloadedBytes,
        totalBytes: totalBytes,
        status: 'downloading',
        error: null,
      ),
    );
  }

  FileTransferSummary _storeDownloadedTransfer({
    required String transferId,
    required String outputDir,
  }) {
    final message = _messages.firstWhere(
      (message) => message.fileTransfer?.transferId == transferId,
    );
    final previous = message.fileTransfer!;
    final transfer = FileTransferSummary(
      transferId: previous.transferId,
      messageId: previous.messageId,
      contactUserId: previous.contactUserId,
      direction: previous.direction,
      status: 'stored_local',
      presentation: previous.presentation,
      caption: previous.caption,
      totalSize: previous.totalSize,
      createdAtMillis: previous.createdAtMillis,
      readyAtMillis: previous.readyAtMillis,
      expiresAtMillis: previous.expiresAtMillis,
      files: previous.files
          .map(
            (file) => FileItemSummary(
              fileId: file.fileId,
              fileName: file.fileName,
              mimeType: file.mimeType,
              presentation: file.presentation,
              size: file.size,
              localPath: '$outputDir/${file.fileName}',
              status: 'stored_local',
            ),
          )
          .toList(growable: false),
    );
    final index = _messages.indexOf(message);
    _messages = [
      ..._messages.take(index),
      ChatMessageSummary(
        messageId: message.messageId,
        senderUserId: message.senderUserId,
        recipientUserId: message.recipientUserId,
        text: message.text,
        createdAtMillis: message.createdAtMillis,
        isOutgoing: message.isOutgoing,
        deliveryStatus: message.deliveryStatus,
        fileTransfer: transfer,
        reply: message.reply,
        forwarded: message.forwarded,
        reactions: message.reactions,
      ),
      ..._messages.skip(index + 1),
    ];

    return transfer;
  }

  @override
  Future<FileTransferSummary> getFileTransfer({
    required String transferId,
  }) async {
    return _messages
        .firstWhere((message) => message.fileTransfer?.transferId == transferId)
        .fileTransfer!;
  }

  @override
  Future<MailboxSyncSummary> syncMailbox({required int nowMillis}) async {
    syncMailboxCount += 1;

    if (contactsAfterMailboxSync case final contacts?) {
      _contacts = contacts;
    }

    return syncMailboxSummaryToReturn;
  }

  @override
  Stream<MailboxStreamEvent> watchMailboxStream({required String streamId}) {
    startedMailboxStreamIds.add(streamId);
    return mailboxStreamController.stream;
  }

  @override
  Future<void> cancelMailboxStream({required String streamId}) async {
    cancelledMailboxStreamIds.add(streamId);
  }

  void clearCallCommandLog() {
    callCommandLog.clear();
  }

  @override
  Future<CallSessionSummary> startVoiceCall({
    required String contactUserId,
    required int nowMillis,
  }) async {
    startVoiceCallCount += 1;
    final callNumber = startVoiceCallCount;
    await startVoiceCallGate?.future;
    startedVoiceCallContactUserId = contactUserId;
    startedVoiceCallNowMillis = nowMillis;
    final session = CallSessionSummary(
      callId: 'call:$callNumber',
      contactUserId: contactUserId,
      direction: 'outgoing',
      mediaKind: 'audio',
      status: 'ringing',
      startedAtMillis: nowMillis,
    );
    callCommandLog.add('startVoiceCall:${session.callId}');
    callHistoryToReturn = [session, ...callHistoryToReturn];
    return session;
  }

  @override
  Future<CallSessionSummary> acceptCall({
    required String callId,
    required int nowMillis,
  }) async {
    acceptedCallId = callId;
    acceptedCallNowMillis = nowMillis;
    callCommandLog.add('acceptCall:$callId');
    if (acceptCallError case final error?) {
      throw error;
    }
    return _callSession(
      callId: callId,
      status: 'connecting',
      direction: 'incoming',
      answeredAtMillis: nowMillis,
    );
  }

  @override
  Future<CallSessionSummary> declineCall({
    required String callId,
    required int nowMillis,
    String? reason,
  }) async {
    declinedCallId = callId;
    declinedCallNowMillis = nowMillis;
    declinedCallReason = reason;
    callCommandLog.add('declineCall:$callId:${reason ?? ''}');
    if (declineCallError case final error?) {
      throw error;
    }
    return _callSession(
      callId: callId,
      status: 'ended',
      direction: 'incoming',
      endedAtMillis: nowMillis,
      endReason: reason ?? 'declined',
    );
  }

  @override
  Future<CallSessionSummary> hangUpCall({
    required String callId,
    required int nowMillis,
  }) async {
    hungUpCallId = callId;
    hungUpCallNowMillis = nowMillis;
    callCommandLog.add('hangUpCall:$callId');
    if (hangUpCallError case final error?) {
      throw error;
    }
    return _callSession(
      callId: callId,
      status: 'ended',
      direction: 'outgoing',
      endedAtMillis: nowMillis,
      endReason: 'local_hangup',
    );
  }

  @override
  Future<List<CallSessionSummary>> listCallHistory({
    required String contactUserId,
    int limit = 50,
  }) async {
    return callHistoryToReturn
        .where((call) => call.contactUserId == contactUserId)
        .take(limit)
        .toList(growable: false);
  }

  @override
  Future<CallRelayCredentialsSummary> fetchCallRelayCredentials({
    required String callId,
    required int nowMillis,
  }) async {
    fetchCallRelayCredentialsCount += 1;
    callCommandLog.add('fetchCallRelayCredentials:$callId');
    await fetchCallRelayCredentialsGate?.future;
    if (fetchCallRelayCredentialsError case final error?) {
      throw error;
    }
    return callRelayCredentialsToReturn;
  }

  @override
  Future<CallSignalApplySummary> applyCallSignalMessage({
    required String messageId,
    required int nowMillis,
  }) async {
    return callSignalApplySummaryToReturn;
  }

  @override
  Future<void> sendCallOffer({
    required String callId,
    required String sdp,
    int revision = 1,
    required int nowMillis,
  }) async {
    sentCallOffers.add(
      FakeSentCallSdp(
        callId: callId,
        sdp: sdp,
        revision: revision,
        nowMillis: nowMillis,
      ),
    );
    callCommandLog.add('sendCallOffer:$callId');
  }

  @override
  Future<void> sendCallAnswer({
    required String callId,
    required String sdp,
    int revision = 1,
    required int nowMillis,
  }) async {
    if (sendCallAnswerError case final error?) {
      throw error;
    }
    sentCallAnswers.add(
      FakeSentCallSdp(
        callId: callId,
        sdp: sdp,
        revision: revision,
        nowMillis: nowMillis,
      ),
    );
    callCommandLog.add('sendCallAnswer:$callId');
  }

  @override
  Future<void> sendCallIceCandidate({
    required String callId,
    required String candidate,
    String? sdpMid,
    int? sdpMLineIndex,
    int revision = 1,
    required int nowMillis,
  }) async {
    sentCallIceCandidates.add(
      FakeSentCallIceCandidate(
        callId: callId,
        candidate: candidate,
        revision: revision,
        sdpMid: sdpMid,
        sdpMLineIndex: sdpMLineIndex,
        nowMillis: nowMillis,
      ),
    );
    callCommandLog.add('sendCallIceCandidate:$callId');
  }

  @override
  Future<void> sendPresenceUpdate({
    required String contactUserId,
    required int lastSeenAtMillis,
    required int onlineUntilMillis,
    required int nowMillis,
  }) async {
    sendPresenceUpdateCount += 1;
    sentPresenceContactUserId = contactUserId;
    sentPresenceLastSeenAtMillis = lastSeenAtMillis;
    sentPresenceOnlineUntilMillis = onlineUntilMillis;
    sentPresenceNowMillis = nowMillis;
  }

  @override
  Future<RelaySummary> addRelay({
    required String endpoint,
    required int nowMillis,
  }) async {
    addedRelayEndpoint = endpoint;
    addRelayNowMillis = nowMillis;
    _bootstrapState = const BootstrapState(relayCount: 1, contactCount: 0);
    final relay = RelaySummary(
      relayId: 'relay:fake',
      endpointCount: 1,
      endpoints: [endpoint],
      capabilities: const ['rendezvous'],
      expiresAtMillis: 4000000000000,
    );
    _relays = [..._relays, relay];
    return relay;
  }

  @override
  Future<NodeSummary> addNode({
    required String endpoint,
    required int nowMillis,
  }) async {
    addedNodeEndpoint = endpoint;
    addNodeNowMillis = nowMillis;
    _bootstrapState = const BootstrapState(relayCount: 1, contactCount: 0);
    final node = NodeSummary(
      nodeId: 'node:fake',
      endpointCount: 1,
      endpoints: [
        NodeEndpointSummary(
          endpointId: 'endpoint:fake',
          transport: 'https',
          address: endpoint,
          priority: 0,
          declaredCost: 20,
          score: const NodeStatusSummary(status: 'online'),
          lastEffectiveCost: null,
        ),
      ],
      capabilities: const ['mailbox'],
      issuedAtMillis: nowMillis,
      expiresAtMillis: 4000000000000,
      sources: const ['manual'],
      status: const NodeStatusSummary(status: 'online'),
    );
    final existingNodes = _nodes.isNotEmpty
        ? _nodes
        : _relays.map(_nodeFromRelay).toList(growable: false);
    _nodes = [...existingNodes, node];
    _relays = [
      ..._relays,
      RelaySummary(
        relayId: node.nodeId,
        endpointCount: 1,
        endpoints: [endpoint],
        capabilities: const ['mailbox'],
        expiresAtMillis: node.expiresAtMillis,
      ),
    ];
    return node;
  }

  @override
  Future<void> removeNode({required String nodeId}) async {
    removedNodeId = nodeId;
    final existingNodes = _nodes.isNotEmpty
        ? _nodes
        : _relays.map(_nodeFromRelay).toList(growable: false);

    _nodes = existingNodes
        .where((node) => node.nodeId != nodeId)
        .toList(growable: false);
    _relays = _relays
        .where((relay) => relay.relayId != nodeId)
        .toList(growable: false);
    _bootstrapState = BootstrapState(
      relayCount: _nodes.isNotEmpty ? _nodes.length : _relays.length,
      contactCount: _contacts.length,
    );
  }

  @override
  Future<RelayStatusSummary> checkRelayStatus({
    required String endpoint,
    required int nowMillis,
  }) async {
    checkedRelayEndpoint = endpoint;
    checkedRelayNowMillis = nowMillis;

    return RelayStatusSummary(status: relayStatusToReturn);
  }

  @override
  Future<NodeStatusSummary> checkNodeStatus({
    required String endpoint,
    required int nowMillis,
  }) async {
    checkedNodeEndpoint = endpoint;
    checkedNodeNowMillis = nowMillis;

    return NodeStatusSummary(status: nodeStatusToReturn);
  }

  @override
  Future<RelayRefreshSummary> refreshRelays({required int nowMillis}) async {
    refreshRelaysCount += 1;

    return const RelayRefreshSummary(refreshedCount: 1, failedCount: 0);
  }

  @override
  Future<NodeRefreshSummary> refreshNodes({required int nowMillis}) async {
    refreshNodesCount += 1;

    return const NodeRefreshSummary(refreshedCount: 1, failedCount: 0);
  }

  @override
  Future<NetworkStateSummary> networkState({required int nowMillis}) async {
    if (_nodes.any((node) => node.endpoints.isNotEmpty)) {
      return const NetworkStateSummary(state: 'connected');
    }

    if (_relays.any((relay) => relay.endpoints.isNotEmpty)) {
      return const NetworkStateSummary(state: 'recovering');
    }

    return const NetworkStateSummary(state: 'no_available_path');
  }

  @override
  Future<InviteSummary> acceptInvite({
    required String inviteCode,
    required int importedAtMillis,
  }) async {
    acceptedInviteCode = inviteCode;
    acceptInviteImportedAtMillis = importedAtMillis;
    _bootstrapState = const BootstrapState(relayCount: 2, contactCount: 1);
    _contacts = const [
      ContactSummary(
        userId: 'user:inviter',
        displayName: '',
        publicKey: [1, 2, 3],
        encryptionPublicKey: [4, 5, 6],
      ),
    ];
    return const InviteSummary(inviterUserId: 'user:inviter', relayCount: 2);
  }

  @override
  Future<String> createInvite({
    required int createdAtMillis,
    required int expiresAtMillis,
  }) async {
    if (createInviteShouldFail) {
      throw Exception('invite failed');
    }

    createInviteCreatedAtMillis = createdAtMillis;
    createInviteExpiresAtMillis = expiresAtMillis;
    return 'hognet-invite-v1:fake-code';
  }

  @override
  Future<ClientIdentitySummary> createIdentity({
    required String displayName,
    required String passphrase,
    required int createdAtMillis,
  }) async {
    _state = const ClientStartupState(hasIdentityVault: true);
    _identity = ClientIdentitySummary(
      userId: 'user:fake',
      displayName: displayName,
      publicKey: const [1, 2, 3],
      deviceCount: 1,
    );
    return _identity!;
  }

  @override
  Future<ClientIdentitySummary> unlockIdentity({
    required String passphrase,
  }) async {
    unlockCount += 1;
    lastUnlockPassphrase = passphrase;
    final validPassphrase = this.validPassphrase;
    if (validPassphrase != null && passphrase != validPassphrase) {
      throw Exception('invalid passphrase');
    }

    _identity ??= const ClientIdentitySummary(
      userId: 'user:fake',
      displayName: 'kit',
      publicKey: [1, 2, 3],
      deviceCount: 1,
    );
    return _identity!;
  }

  @override
  Future<String> exportIdentity({required String passphrase}) async {
    return '{"version":1,"cipher":"chacha20poly1305-v1"}';
  }

  @override
  Future<ClientIdentitySummary> importIdentity({
    required String bundleJson,
    required String passphrase,
    required int importedAtMillis,
  }) async {
    _state = const ClientStartupState(hasIdentityVault: true);
    _identity = const ClientIdentitySummary(
      userId: 'user:imported',
      displayName: 'imported',
      publicKey: [4, 5, 6],
      deviceCount: 1,
    );
    return _identity!;
  }

  @override
  Future<BackupExportSummary> exportBackup({
    required String passphrase,
    required bool includeMessages,
    required bool includeMedia,
    required int createdAtMillis,
  }) async {
    lastBackupPassphrase = passphrase;
    lastBackupIncludeMessages = includeMessages;
    lastBackupIncludeMedia = includeMedia;
    lastBackupCreatedAtMillis = createdAtMillis;

    return backupExportSummaryToReturn;
  }

  @override
  Future<BackupImportSummary> importBackup({
    required List<int> backupBytes,
    required String passphrase,
    required int importedAtMillis,
  }) async {
    lastImportedBackupBytes = backupBytes;
    lastImportedBackupPassphrase = passphrase;
    lastImportedBackupAtMillis = importedAtMillis;
    _state = const ClientStartupState(hasIdentityVault: true);
    _identity = ClientIdentitySummary(
      userId: backupImportSummaryToReturn.userId,
      displayName: backupImportSummaryToReturn.displayName,
      publicKey: const [4, 5, 6],
      deviceCount: 1,
    );
    _contacts = _restoredContacts(backupImportSummaryToReturn);
    _relays = _restoredRelays(backupImportSummaryToReturn);
    _nodes = _restoredNodes(backupImportSummaryToReturn);
    _bootstrapState = BootstrapState(
      relayCount: _nodes.isNotEmpty ? _nodes.length : _relays.length,
      contactCount: _contacts.length,
    );

    return backupImportSummaryToReturn;
  }

  @override
  Future<BackupSummary> inspectBackup({
    required List<int> backupBytes,
    required String passphrase,
  }) async {
    lastInspectedBackupBytes = backupBytes;
    lastInspectedBackupPassphrase = passphrase;

    return backupSummaryToReturn;
  }

  @override
  Future<ClientIdentitySummary> renameIdentity({
    required String passphrase,
    required String displayName,
    required int updatedAtMillis,
  }) async {
    if (passphrase == 'wrong passphrase') {
      throw Exception('invalid passphrase');
    }

    _identity = ClientIdentitySummary(
      userId: _identity?.userId ?? 'user:fake',
      displayName: displayName,
      publicKey: _identity?.publicKey ?? const [1, 2, 3],
      deviceCount: _identity?.deviceCount ?? 1,
      avatarHash: _identity?.avatarHash,
      avatarMimeType: _identity?.avatarMimeType,
      avatarBytes: _identity?.avatarBytes,
    );

    return _identity!;
  }

  @override
  Future<ClientIdentitySummary> updateAvatar({
    required List<int> bytes,
    required String mimeType,
    required int width,
    required int height,
    required int nowMillis,
  }) async {
    updatedAvatarBytes = bytes;
    updatedAvatarMimeType = mimeType;
    updatedAvatarWidth = width;
    updatedAvatarHeight = height;
    updatedAvatarAtMillis = nowMillis;
    final current = _identity;
    _identity = ClientIdentitySummary(
      userId: current?.userId ?? 'user:fake',
      displayName: current?.displayName ?? 'kit',
      publicKey: current?.publicKey ?? const [1, 2, 3],
      deviceCount: current?.deviceCount ?? 1,
      avatarMimeType: mimeType,
      avatarBytes: bytes,
    );

    return _identity!;
  }

  @override
  Future<ClientIdentitySummary> removeAvatar({required int nowMillis}) async {
    removedAvatarAtMillis = nowMillis;
    final current = _identity;
    _identity = ClientIdentitySummary(
      userId: current?.userId ?? 'user:fake',
      displayName: current?.displayName ?? 'kit',
      publicKey: current?.publicKey ?? const [1, 2, 3],
      deviceCount: current?.deviceCount ?? 1,
    );

    return _identity!;
  }

  @override
  Future<void> resetIdentity() async {
    resetCount += 1;
    _state = const ClientStartupState(hasIdentityVault: false);
    _bootstrapState = const BootstrapState(relayCount: 0, contactCount: 0);
    _contacts = const [];
    _relays = const [];
    _identity = null;
  }

  List<ChatMessageSummary> _conversationMessages(
    String localUserId,
    String contactUserId,
  ) {
    final messages = _messages
        .where(
          (message) =>
              (message.senderUserId == localUserId &&
                  message.recipientUserId == contactUserId) ||
              (message.senderUserId == contactUserId &&
                  message.recipientUserId == localUserId),
        )
        .toList();
    messages.sort(_compareChatMessages);
    return messages;
  }

  int _compareChatMessages(ChatMessageSummary left, ChatMessageSummary right) {
    final createdAt = left.createdAtMillis.compareTo(right.createdAtMillis);
    if (createdAt != 0) {
      return createdAt;
    }

    return left.messageId.compareTo(right.messageId);
  }

  int _compareMessageToCursor(
    ChatMessageSummary message,
    ChatMessageCursor cursor,
  ) {
    final createdAt = message.createdAtMillis.compareTo(cursor.createdAtMillis);
    if (createdAt != 0) {
      return createdAt;
    }

    return message.messageId.compareTo(cursor.messageId);
  }

  int _compareSearchResultToMessageCursor(
    ChatMessageSearchResult result,
    ChatMessageCursor cursor,
  ) {
    final createdAt = result.createdAtMillis.compareTo(cursor.createdAtMillis);
    if (createdAt != 0) {
      return createdAt;
    }

    return result.messageId.compareTo(cursor.messageId);
  }

  int _compareConversationSearchResults(
    ChatMessageSearchResult left,
    ChatMessageSearchResult right,
  ) {
    final createdAt = right.createdAtMillis.compareTo(left.createdAtMillis);
    if (createdAt != 0) {
      return createdAt;
    }

    return right.messageId.compareTo(left.messageId);
  }

  int _compareSearchResultToCursor(
    ChatMessageSearchResult result,
    ChatMessageSearchCursor cursor,
  ) {
    final createdAt = result.createdAtMillis.compareTo(cursor.createdAtMillis);
    if (createdAt != 0) {
      return createdAt;
    }

    final contactUserId = result.contactUserId.compareTo(cursor.contactUserId);
    if (contactUserId != 0) {
      return contactUserId;
    }

    return result.messageId.compareTo(cursor.messageId);
  }

  int _compareGlobalSearchResults(
    ChatMessageSearchResult left,
    ChatMessageSearchResult right,
  ) {
    final createdAt = right.createdAtMillis.compareTo(left.createdAtMillis);
    if (createdAt != 0) {
      return createdAt;
    }

    final contactUserId = right.contactUserId.compareTo(left.contactUserId);
    if (contactUserId != 0) {
      return contactUserId;
    }

    return right.messageId.compareTo(left.messageId);
  }

  String? _normalizedSearchQuery(String query) {
    final trimmed = query.trim();
    if (trimmed.runes.length < 2) {
      return null;
    }

    return trimmed.toLowerCase();
  }

  bool _searchResultMatchesQuery(
    ChatMessageSearchResult result,
    String normalizedQuery,
  ) {
    return result.previewText.toLowerCase().contains(normalizedQuery) ||
        (result.matchedFileName?.toLowerCase().contains(normalizedQuery) ??
            false);
  }

  bool _searchResultVisibleToLocalUser(
    ChatMessageSearchResult result,
    String localUserId,
  ) {
    return result.senderUserId == localUserId ||
        result.recipientUserId == localUserId;
  }

  bool _autoDownloadTransferBelongsToLocalUser(
    FileTransferSummary transfer,
    String localUserId,
  ) {
    final mappedLocalUserId =
        autoDownloadLocalUserIdsByTransferId[transfer.transferId];
    return mappedLocalUserId == null || mappedLocalUserId == localUserId;
  }

  bool _fakeFileTransferIsVoice(FileTransferSummary transfer) {
    return transfer.presentation == 'voice' ||
        transfer.files.any((file) => file.presentation == 'voice');
  }

  bool _fakeFileTransferIsVideoNote(FileTransferSummary transfer) {
    return transfer.presentation == 'video_note' ||
        transfer.files.any((file) => file.presentation == 'video_note');
  }

  int _clampPageLimit(int limit) => limit.clamp(1, 200).toInt();

  int _compareAutoDownloadTransfers(
    FileTransferSummary left,
    FileTransferSummary right,
  ) {
    final leftSortAt = left.readyAtMillis ?? left.createdAtMillis;
    final rightSortAt = right.readyAtMillis ?? right.createdAtMillis;
    final sortAt = leftSortAt.compareTo(rightSortAt);
    if (sortAt != 0) {
      return sortAt;
    }

    return left.transferId.compareTo(right.transferId);
  }

  CallSessionSummary _callSession({
    required String callId,
    required String status,
    required String direction,
    int? answeredAtMillis,
    int? endedAtMillis,
    String? endReason,
  }) {
    return CallSessionSummary(
      callId: callId,
      contactUserId: 'user:fake-call-contact',
      direction: direction,
      mediaKind: 'audio',
      status: status,
      startedAtMillis: 1000,
      answeredAtMillis: answeredAtMillis,
      endedAtMillis: endedAtMillis,
      endReason: endReason,
    );
  }

  void seedBootstrap({
    List<ContactSummary> contacts = const [],
    List<RelaySummary> relays = const [],
    List<NodeSummary> nodes = const [],
    List<ChatMessageSummary> messages = const [],
  }) {
    _contacts = contacts;
    _relays = relays;
    _nodes = nodes;
    _messages = messages;
    _bootstrapState = BootstrapState(
      relayCount: nodes.isNotEmpty ? nodes.length : relays.length,
      contactCount: contacts.length,
    );
  }

  void seedMessages(List<ChatMessageSummary> messages) {
    _messages = messages;
  }
}

NodeSummary _nodeFromRelay(RelaySummary relay) {
  return NodeSummary(
    nodeId: relay.relayId,
    endpointCount: relay.endpointCount,
    endpoints: [
      for (final indexed in relay.endpoints.indexed)
        NodeEndpointSummary(
          endpointId: 'endpoint:${indexed.$1}',
          transport: _transportFromEndpoint(indexed.$2),
          address: indexed.$2,
          priority: 0,
          declaredCost: 20,
          score: const NodeStatusSummary(status: 'unknown'),
          lastEffectiveCost: null,
        ),
    ],
    capabilities: relay.capabilities,
    issuedAtMillis: 0,
    expiresAtMillis: relay.expiresAtMillis,
    sources: const ['compatibility'],
    status: const NodeStatusSummary(status: 'unknown'),
  );
}

String _transportFromEndpoint(String endpoint) {
  final separator = endpoint.indexOf('://');
  if (separator <= 0) {
    return 'unknown';
  }

  return endpoint.substring(0, separator);
}

List<ContactSummary> _restoredContacts(BackupImportSummary summary) {
  return List.generate(summary.contactsCount, (index) {
    final ordinal = index + 1;
    return ContactSummary(
      userId: 'user:restored-contact-$ordinal',
      displayName: 'Restored contact $ordinal',
      publicKey: [ordinal, 2, 3],
      encryptionPublicKey: [ordinal, 5, 6],
    );
  }, growable: false);
}

List<RelaySummary> _restoredRelays(BackupImportSummary summary) {
  return List.generate(summary.relaysCount, (index) {
    final ordinal = index + 1;
    return RelaySummary(
      relayId: 'relay:restored-$ordinal',
      endpointCount: 1,
      endpoints: ['https://restored-relay-$ordinal.example'],
      capabilities: const ['relay-forward', 'rendezvous', 'mailbox'],
      expiresAtMillis: 4000000000000,
    );
  }, growable: false);
}

List<NodeSummary> _restoredNodes(BackupImportSummary summary) {
  return List.generate(summary.nodesCount, (index) {
    final ordinal = index + 1;
    return NodeSummary(
      nodeId: 'node:restored-$ordinal',
      endpointCount: 1,
      endpoints: [
        NodeEndpointSummary(
          endpointId: 'endpoint:restored-$ordinal',
          transport: 'https',
          address: 'https://restored-node-$ordinal.example',
          priority: 0,
          declaredCost: 20,
          score: const NodeStatusSummary(status: 'online'),
          lastEffectiveCost: null,
        ),
      ],
      capabilities: const ['mailbox'],
      issuedAtMillis: 0,
      expiresAtMillis: 4000000000000,
      sources: const ['backup'],
      status: const NodeStatusSummary(status: 'online'),
    );
  }, growable: false);
}

bool _fakeMessageIsLastEditableSentCandidate(ChatMessageSummary message) {
  final transfer = message.fileTransfer;
  if (transfer != null) {
    return transfer.status != 'failed';
  }

  final text = message.text.trim();
  return text.isNotEmpty &&
      !text.startsWith('hognet-contact-v1:') &&
      !text.startsWith('hognet-contact-v2:');
}

class FakeSentCallSdp {
  const FakeSentCallSdp({
    required this.callId,
    required this.sdp,
    required this.revision,
    required this.nowMillis,
  });

  final String callId;
  final String sdp;
  final int revision;
  final int nowMillis;
}

class FakeSentCallIceCandidate {
  const FakeSentCallIceCandidate({
    required this.callId,
    required this.candidate,
    required this.revision,
    required this.nowMillis,
    this.sdpMid,
    this.sdpMLineIndex,
  });

  final String callId;
  final String candidate;
  final int revision;
  final int nowMillis;
  final String? sdpMid;
  final int? sdpMLineIndex;
}
