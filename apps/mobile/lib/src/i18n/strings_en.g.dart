///
/// Generated file. Do not edit.
///
// coverage:ignore-file
// ignore_for_file: type=lint, unused_import
// dart format off

part of 'strings.g.dart';

// Path: <root>
typedef TranslationsEn = Translations; // ignore: unused_element
class Translations with BaseTranslations<AppLocale, Translations> {
	/// Returns the current translations of the given [context].
	///
	/// Usage:
	/// final t = Translations.of(context);
	static Translations of(BuildContext context) => InheritedLocaleData.of<AppLocale, Translations>(context).translations;

	/// You can call this constructor and build your own translation instance of this locale.
	/// Constructing via the enum [AppLocale.build] is preferred.
	Translations({Map<String, Node>? overrides, PluralResolver? cardinalResolver, PluralResolver? ordinalResolver, TranslationMetadata<AppLocale, Translations>? meta})
		: assert(overrides == null, 'Set "translation_overrides: true" in order to enable this feature.'),
		  $meta = meta ?? TranslationMetadata(
		    locale: AppLocale.en,
		    overrides: overrides ?? {},
		    cardinalResolver: cardinalResolver,
		    ordinalResolver: ordinalResolver,
		  );

	/// Metadata for the translations of <en>.
	@override final TranslationMetadata<AppLocale, Translations> $meta;

	late final Translations _root = this; // ignore: unused_field

	Translations $copyWith({TranslationMetadata<AppLocale, Translations>? meta}) => Translations(meta: meta ?? this.$meta);

	// Translations

	/// en: 'Add contact'
	String get addContact => 'Add contact';

	/// en: 'Add relay'
	String get addRelay => 'Add relay';

	/// en: 'Already added'
	String get alreadyAdded => 'Already added';

	/// en: 'Attach'
	String get attach => 'Attach';

	/// en: 'Back'
	String get back => 'Back';

	/// en: 'Background connection'
	String get backgroundConnection => 'Background connection';

	/// en: 'Android foreground service; unavailable on this platform.'
	String get backgroundConnectionAndroidOnly => 'Android foreground service; unavailable on this platform.';

	/// en: 'Background connection failed: $error'
	String backgroundConnectionFailed({required Object error}) => 'Background connection failed: ${error}';

	/// en: 'Keep HOGNET waiting for new messages while the app is in the background.'
	String get backgroundConnectionSubtitle => 'Keep HOGNET waiting for new messages while the app is in the background.';

	/// en: 'Back up profile'
	String get backupProfile => 'Back up profile';

	/// en: 'Include chats'
	String get backupIncludeMessages => 'Include chats';

	/// en: 'Include media files'
	String get backupIncludeMedia => 'Include media files';

	/// en: 'Encrypted with this profile passphrase.'
	String get backupPassphraseHelp => 'Encrypted with this profile passphrase.';

	/// en: 'Backup saved.'
	String get backupSaved => 'Backup saved.';

	/// en: 'Calling'
	String get calling => 'Calling';

	/// en: 'Voice call'
	String get voiceCall => 'Voice call';

	/// en: 'Connected'
	String get connectedCall => 'Connected';

	/// en: 'Incoming voice call'
	String get incomingVoiceCall => 'Incoming voice call';

	/// en: 'Trying another route'
	String get tryingAnotherRoute => 'Trying another route';

	/// en: 'Could not connect call'
	String get couldNotConnectCall => 'Could not connect call';

	/// en: 'Call ended'
	String get callEnded => 'Call ended';

	/// en: 'Input devices'
	String get audioInputDevices => 'Input devices';

	/// en: 'Output devices'
	String get audioOutputDevices => 'Output devices';

	/// en: 'Output selection unavailable'
	String get audioOutputUnavailable => 'Output selection unavailable';

	/// en: 'Missed voice call'
	String get missedVoiceCall => 'Missed voice call';

	/// en: 'Declined voice call'
	String get declinedVoiceCall => 'Declined voice call';

	/// en: 'No answer'
	String get outgoingVoiceCallNoAnswer => 'No answer';

	/// en: 'Voice call'
	String get completedVoiceCall => 'Voice call';

	/// en: 'Mute'
	String get muteCall => 'Mute';

	/// en: 'Speaker'
	String get speakerCall => 'Speaker';

	/// en: 'Hang up'
	String get hangUpCall => 'Hang up';

	/// en: 'Accept'
	String get acceptCall => 'Accept';

	/// en: 'Decline'
	String get declineCall => 'Decline';

	/// en: 'Minimize call'
	String get minimizeCall => 'Minimize call';

	/// en: 'Good connection'
	String get callQualityGood => 'Good connection';

	/// en: 'Fair connection'
	String get callQualityFair => 'Fair connection';

	/// en: 'Poor connection'
	String get callQualityPoor => 'Poor connection';

	/// en: 'Cancel'
	String get cancel => 'Cancel';

	/// en: 'Clear avatar'
	String get clearAvatar => 'Clear avatar';

	/// en: 'Search chats'
	String get chatPickerSearch => 'Search chats';

	/// en: 'Checking'
	String get checking => 'Checking';

	/// en: 'Checking network nodes'
	String get checkingNetworkNodes => 'Checking network nodes';

	/// en: 'Checking relays'
	String get checkingRelays => 'Checking relays';

	/// en: 'Check status'
	String get checkStatus => 'Check status';

	/// en: 'Choose profile file'
	String get chooseIdentityFile => 'Choose profile file';

	/// en: 'Choose another file'
	String get chooseAnotherFile => 'Choose another file';

	/// en: 'Choose a profile file first'
	String get chooseIdentityFileFirst => 'Choose a profile file first';

	/// en: 'Copy'
	String get copy => 'Copy';

	/// en: 'Create profile'
	String get createIdentity => 'Create profile';

	/// en: 'Create invite'
	String get createInvite => 'Create invite';

	/// en: 'Create new profile'
	String get createNewIdentity => 'Create new profile';

	/// en: 'Confirm passphrase'
	String get confirmPassphrase => 'Confirm passphrase';

	/// en: 'Contact'
	String get contact => 'Contact';

	/// en: 'Display name'
	String get displayName => 'Display name';

	/// en: 'Document'
	String get document => 'Document';

	/// en: 'Encryption key'
	String get encryptionKey => 'Encryption key';

	/// en: 'English'
	String get english => 'English';

	/// en: 'Español'
	String get spanish => 'Español';

	/// en: 'Português'
	String get portuguese => 'Português';

	/// en: 'Bahasa Indonesia'
	String get indonesian => 'Bahasa Indonesia';

	/// en: 'Français'
	String get french => 'Français';

	/// en: 'Deutsch'
	String get german => 'Deutsch';

	/// en: 'Türkçe'
	String get turkish => 'Türkçe';

	/// en: 'Українська'
	String get ukrainian => 'Українська';

	/// en: '简体中文'
	String get chineseSimplified => '简体中文';

	/// en: 'Expired'
	String get expired => 'Expired';

	/// en: 'Export profile'
	String get exportIdentity => 'Export profile';

	/// en: 'Edit'
	String get editMessage => 'Edit';

	/// en: 'Editing message'
	String get editingMessage => 'Editing message';

	/// en: 'edited'
	String get editedMessageMarker => 'edited';

	/// en: 'Delete'
	String get deleteMessage => 'Delete';

	/// en: 'Do you want to delete this message?'
	String get deleteMessageQuestion => 'Do you want to delete this message?';

	/// en: 'Also delete for $name'
	String alsoDeleteForContact({required Object name}) => 'Also delete for ${name}';

	/// en: 'Could not delete message'
	String get messageDeleteFailed => 'Could not delete message';

	/// en: 'Forward'
	String get forward => 'Forward';

	/// en: 'Download the file before forwarding.'
	String get forwardFileUnavailable => 'Download the file before forwarding.';

	/// en: 'Forward to...'
	String get forwardTo => 'Forward to...';

	/// en: 'Forwarded from $author'
	String forwardedFrom({required Object author}) => 'Forwarded from ${author}';

	/// en: 'Profile'
	String get identity => 'Profile';

	/// en: 'Profile created'
	String get identityCreated => 'Profile created';

	/// en: 'Profile file selected'
	String get identityFileSelected => 'Profile file selected';

	/// en: 'Profile removed from this device.'
	String get identityRemoved => 'Profile removed from this device.';

	/// en: 'Import from file'
	String get importFromFile => 'Import from file';

	/// en: 'Import full backup'
	String get importBackup => 'Import full backup';

	/// en: 'Import profile'
	String get importIdentity => 'Import profile';

	/// en: 'Invalid'
	String get invalid => 'Invalid';

	/// en: 'Invite'
	String get invite => 'Invite';

	/// en: 'Invite code'
	String get inviteCode => 'Invite code';

	/// en: 'Invite someone'
	String get inviteSomeone => 'Invite someone';

	/// en: 'Invite copied.'
	String get inviteCopied => 'Invite copied.';

	/// en: 'Invite created.'
	String get inviteCreated => 'Invite created.';

	/// en: 'Invite shared.'
	String get inviteShared => 'Invite shared.';

	/// en: 'Invite or contact code'
	String get inviteOrContactCode => 'Invite or contact code';

	/// en: 'Join HOGNET'
	String get joinHognet => 'Join HOGNET';

	/// en: 'Language'
	String get language => 'Language';

	/// en: 'Last seen at $time'
	String lastSeenAt({required Object time}) => 'Last seen at ${time}';

	/// en: 'Loading contact...'
	String get loadingContact => 'Loading contact...';

	/// en: 'Logout'
	String get logout => 'Logout';

	/// en: 'Menu'
	String get menu => 'Menu';

	/// en: 'Minimize to tray on close'
	String get minimizeToTrayOnClose => 'Minimize to tray on close';

	/// en: 'Keep HOGNET running when the desktop window is closed.'
	String get minimizeToTrayOnCloseSubtitle => 'Keep HOGNET running when the desktop window is closed.';

	/// en: 'Night Mode'
	String get nightMode => 'Night Mode';

	/// en: 'No contacts'
	String get noContacts => 'No contacts';

	/// en: 'No contacts yet'
	String get noContactsYet => 'No contacts yet';

	/// en: 'No endpoint'
	String get noEndpoint => 'No endpoint';

	/// en: '(one) {1 new message} (other) {$n new messages}'
	String newMessages({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('en'))(n,
		one: '1 new message',
		other: '${n} new messages',
	);

	/// en: 'No messages yet'
	String get noMessagesYet => 'No messages yet';

	/// en: 'No network nodes yet'
	String get noNetworkNodesYet => 'No network nodes yet';

	/// en: 'No relays yet'
	String get noRelaysYet => 'No relays yet';

	/// en: 'Offline'
	String get offline => 'Offline';

	/// en: 'Online'
	String get online => 'Online';

	/// en: 'Passphrase'
	String get passphrase => 'Passphrase';

	/// en: 'Passphrase for export'
	String get passphraseForExport => 'Passphrase for export';

	/// en: 'Passphrases do not match.'
	String get passphrasesDoNotMatch => 'Passphrases do not match.';

	/// en: 'Photo or video'
	String get photoOrVideo => 'Photo or video';

	/// en: 'Preview'
	String get preview => 'Preview';

	/// en: 'Public key'
	String get publicKey => 'Public key';

	/// en: 'Quick unlock'
	String get quickUnlock => 'Quick unlock';

	/// en: 'Use fingerprint, Face ID, or the device passcode to open this local profile.'
	String get quickUnlockHelp => 'Use fingerprint, Face ID, or the device passcode to open this local profile.';

	/// en: 'Enable quick unlock'
	String get enableQuickUnlock => 'Enable quick unlock';

	/// en: 'Disable quick unlock'
	String get disableQuickUnlock => 'Disable quick unlock';

	/// en: 'Open with quick unlock'
	String get openWithQuickUnlock => 'Open with quick unlock';

	/// en: 'Quick unlock enabled.'
	String get quickUnlockEnabled => 'Quick unlock enabled.';

	/// en: 'Quick unlock disabled.'
	String get quickUnlockDisabled => 'Quick unlock disabled.';

	/// en: 'Quick unlock is unavailable on this device.'
	String get quickUnlockUnavailable => 'Quick unlock is unavailable on this device.';

	/// en: 'Invalid passphrase.'
	String get quickUnlockInvalidPassphrase => 'Invalid passphrase.';

	/// en: 'Quick unlock was reset. Enter your passphrase.'
	String get quickUnlockReset => 'Quick unlock was reset. Enter your passphrase.';

	/// en: 'Quick unlock canceled.'
	String get quickUnlockCanceled => 'Quick unlock canceled.';

	/// en: 'Enable quick unlock?'
	String get quickUnlockEnablePromptTitle => 'Enable quick unlock?';

	/// en: 'HOGNET can store this profile passphrase in secure storage protected by this device.'
	String get quickUnlockEnablePromptBody => 'HOGNET can store this profile passphrase in secure storage protected by this device.';

	/// en: 'Enter your passphrase to enable quick unlock.'
	String get quickUnlockPassphraseRequired => 'Enter your passphrase to enable quick unlock.';

	/// en: 'Authenticate to open your HOGNET profile.'
	String get quickUnlockAuthenticateReason => 'Authenticate to open your HOGNET profile.';

	/// en: 'Authenticate to enable quick unlock for HOGNET.'
	String get quickUnlockStoreReason => 'Authenticate to enable quick unlock for HOGNET.';

	/// en: 'Use this device to open your local profile'
	String get quickUnlockPromptSubtitle => 'Use this device to open your local profile';

	/// en: 'Refresh relays'
	String get refreshRelays => 'Refresh relays';

	/// en: 'Refreshing network nodes'
	String get refreshingNetworkNodes => 'Refreshing network nodes';

	/// en: 'Refreshing relays'
	String get refreshingRelays => 'Refreshing relays';

	/// en: 'Remove manually'
	String get removeManually => 'Remove manually';

	/// en: 'Remove avatar'
	String get removeAvatar => 'Remove avatar';

	/// en: 'Connected'
	String get networkConnected => 'Connected';

	/// en: 'Network node added: $nodeId.'
	String networkNodeAdded({required Object nodeId}) => 'Network node added: ${nodeId}.';

	/// en: 'Network node link'
	String get networkNodeEndpoint => 'Network node link';

	/// en: 'No connection'
	String get networkNoAvailablePath => 'No connection';

	/// en: 'Network nodes'
	String get networkNodes => 'Network nodes';

	/// en: 'Recovering'
	String get networkRecovering => 'Recovering';

	/// en: 'Relay endpoint'
	String get relayEndpoint => 'Relay endpoint';

	/// en: 'Relay added: $relayId.'
	String relayAdded({required Object relayId}) => 'Relay added: ${relayId}.';

	/// en: 'Relay pool'
	String get relayPool => 'Relay pool';

	/// en: 'Relays'
	String get relays => 'Relays';

	/// en: 'Reply'
	String get reply => 'Reply';

	/// en: 'Message not found'
	String get messageNotFound => 'Message not found';

	/// en: 'Reaction failed: $error'
	String reactionFailed({required Object error}) => 'Reaction failed: ${error}';

	/// en: 'Retry'
	String get retry => 'Retry';

	/// en: 'Русский'
	String get russian => 'Русский';

	/// en: 'Save as'
	String get saveAs => 'Save as';

	/// en: 'Save display name'
	String get saveDisplayName => 'Save display name';

	/// en: 'Save export file'
	String get saveExportFile => 'Save export file';

	/// en: 'Save to Downloads'
	String get saveToDownloads => 'Save to Downloads';

	/// en: 'Search'
	String get search => 'Search';

	/// en: 'Search messages'
	String get searchMessages => 'Search messages';

	/// en: 'Search all chats'
	String get searchAllChats => 'Search all chats';

	/// en: 'Select a contact'
	String get selectAContact => 'Select a contact';

	/// en: 'Send to...'
	String get sendTo => 'Send to...';

	/// en: 'Set avatar'
	String get setAvatar => 'Set avatar';

	/// en: 'Security'
	String get security => 'Security';

	/// en: 'Settings'
	String get settings => 'Settings';

	/// en: 'Share'
	String get share => 'Share';

	/// en: 'Share contact'
	String get shareContact => 'Share contact';

	/// en: 'This shared content is not supported'
	String get shareUnsupported => 'This shared content is not supported';

	/// en: 'Contact copied.'
	String get contactCopied => 'Contact copied.';

	/// en: 'Contact shared.'
	String get contactShared => 'Contact shared.';

	/// en: 'Message copied.'
	String get messageCopied => 'Message copied.';

	/// en: 'Could not edit message'
	String get messageEditFailed => 'Could not edit message';

	/// en: 'Skip for now'
	String get skipForNow => 'Skip for now';

	/// en: 'Unknown'
	String get unknown => 'Unknown';

	/// en: 'Open profile'
	String get unlockIdentity => 'Open profile';

	/// en: 'User ID'
	String get userId => 'User ID';

	/// en: 'Locked'
	String get voiceLocked => 'Locked';

	/// en: 'Release to cancel'
	String get voiceReleaseToCancel => 'Release to cancel';

	/// en: 'Slide to cancel'
	String get voiceSlideToCancel => 'Slide to cancel';

	/// en: 'Swipe up to lock'
	String get voiceSwipeUpToLock => 'Swipe up to lock';

	/// en: 'Hold to record video. Tap to switch to audio.'
	String get recordVideoHint => 'Hold to record video. Tap to switch to audio.';

	/// en: 'Hold to record audio. Tap to switch to video.'
	String get recordVoiceHint => 'Hold to record audio. Tap to switch to video.';

	/// en: 'Write a message...'
	String get writeMessage => 'Write a message...';

	/// en: 'There is always another way.'
	String get appIntro => 'There is always another way.';

	/// en: 'Paste an invite or contact code and review it before adding.'
	String get addContactHelp => 'Paste an invite or contact code and review it before adding.';

	/// en: 'Add node from link or QR'
	String get addNodeFromLinkOrQr => 'Add node from link or QR';

	/// en: '$displayName, choose one path: accept an invite from someone you trust, or add a network node you operate.'
	String bootstrapHelp({required Object displayName}) => '${displayName}, choose one path: accept an invite from someone you trust, or add a network node you operate.';

	/// en: 'Profile name is your visible label. User ID is generated from your public key and cannot be chosen.'
	String get createIdentityHelp => 'Profile name is your visible label. User ID is generated from your public key and cannot be chosen.';

	/// en: 'Choose an encrypted profile backup and enter the passphrase used for export.'
	String get importIdentityHelp => 'Choose an encrypted profile backup and enter the passphrase used for export.';

	/// en: 'Send this invite as text or QR to someone you trust.'
	String get inviteShareHelp => 'Send this invite as text or QR to someone you trust.';

	/// en: 'Send this contact code as text or QR.'
	String get contactShareHelp => 'Send this contact code as text or QR.';

	/// en: 'Logout from this device?'
	String get logoutTitle => 'Logout from this device?';

	/// en: 'This removes the local encrypted profile from this device. If you have not exported this profile, you will not be able to restore it.'
	String get logoutWarning => 'This removes the local encrypted profile from this device. If you have not exported this profile, you will not be able to restore it.';

	/// en: 'Create an invite and send it as text or QR to someone you trust.'
	String get noContactsHelp => 'Create an invite and send it as text or QR to someone you trust.';

	/// en: 'No results'
	String get noSearchResults => 'No results';

	/// en: 'Save the encrypted profile backup somewhere safe. It can restore this profile on another device.'
	String get postCreateExportHelp => 'Save the encrypted profile backup somewhere safe. It can restore this profile on another device.';

	/// en: 'Add relays you operate or receive through trusted invites.'
	String get relayPoolHelp => 'Add relays you operate or receive through trusted invites.';

	/// en: 'Profile name, public key, export'
	String get settingsIdentitySubtitle => 'Profile name, public key, export';

	/// en: 'QR code, invite text, copy and share'
	String get settingsInviteSubtitle => 'QR code, invite text, copy and share';

	/// en: '10 languages'
	String get settingsLanguageSubtitle => '10 languages';

	/// en: 'Quick unlock on this device'
	String get settingsSecuritySubtitle => 'Quick unlock on this device';

	/// en: 'Downloads, automatic file limits'
	String get settingsStorageDataSubtitle => 'Downloads, automatic file limits';

	/// en: 'Update avatar'
	String get updateAvatar => 'Update avatar';

	/// en: 'This device already has an encrypted profile. Enter the passphrase to open it.'
	String get unlockIdentityHelp => 'This device already has an encrypted profile. Enter the passphrase to open it.';

	/// en: 'Storage and data'
	String get storageAndData => 'Storage and data';

	/// en: 'Automatic file downloads'
	String get automaticFileDownloads => 'Automatic file downloads';

	/// en: 'Download ready files automatically when they are within the size limit.'
	String get automaticFileDownloadsSubtitle => 'Download ready files automatically when they are within the size limit.';

	/// en: 'Maximum automatic download size'
	String get maximumAutomaticDownloadSize => 'Maximum automatic download size';

	/// en: 'Files above this size stay ready until you download them manually.'
	String get maximumAutomaticDownloadSizeSubtitle => 'Files above this size stay ready until you download them manually.';

	/// en: 'Download folder'
	String get downloadFolder => 'Download folder';

	/// en: 'Use default folder'
	String get useDefaultFolder => 'Use default folder';

	/// en: 'MB'
	String get megabytesShort => 'MB';

	/// en: 'I have an invite'
	String get iHaveInvite => 'I have an invite';

	/// en: 'I have a network node'
	String get iHaveNetworkNode => 'I have a network node';

	/// en: 'I run a relay'
	String get iRunRelay => 'I run a relay';

	/// en: 'Valid until: $value'
	String expires({required Object value}) => 'Valid until: ${value}';

	/// en: 'Share $displayName'
	String contactShareHeading({required Object displayName}) => 'Share ${displayName}';

	/// en: 'Contact added: $displayName.'
	String contactAdded({required Object displayName}) => 'Contact added: ${displayName}.';

	/// en: 'Display name updated.'
	String get displayNameUpdated => 'Display name updated.';

	/// en: 'Profile file not saved'
	String get exportFileNotSaved => 'Profile file not saved';

	/// en: 'Profile file saved'
	String get exportFileSaved => 'Profile file saved';

	/// en: 'File saved to $path.'
	String fileSavedTo({required Object path}) => 'File saved to ${path}.';

	/// en: 'Sender is uploading file'
	String get senderUploadingFile => 'Sender is uploading file';

	/// en: 'Invite accepted from $userId; $relayCount imported.'
	String inviteAccepted({required Object userId, required Object relayCount}) => 'Invite accepted from ${userId}; ${relayCount} imported.';

	/// en: 'No other contacts to share.'
	String get noOtherContactsToShare => 'No other contacts to share.';

	/// en: 'Save a profile export file so you can restore it later.'
	String get postCreateExportStatus => 'Save a profile export file so you can restore it later.';

	/// en: 'Shared $contact with $recipient.'
	String sharedContactWith({required Object contact, required Object recipient}) => 'Shared ${contact} with ${recipient}.';

	/// en: '(one) {1 relay hint} (other) {$n relay hints}'
	String relayHints({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('en'))(n,
		one: '1 relay hint',
		other: '${n} relay hints',
	);

	/// en: '(one) {1 relay} (other) {$n relays}'
	String relayImported({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('en'))(n,
		one: '1 relay',
		other: '${n} relays',
	);

	/// en: '(one) {1 relay in pool} (other) {$n relays in pool}'
	String relaySubtitle({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('en'))(n,
		one: '1 relay in pool',
		other: '${n} relays in pool',
	);

	/// en: 'Shared by $introducer'
	String sharedBy({required Object introducer}) => 'Shared by ${introducer}';

	/// en: 'Show in folder'
	String get showInFolder => 'Show in folder';

	/// en: 'Type to search...'
	String get typeToSearch => 'Type to search...';

	/// en: 'You'
	String get you => 'You';

	/// en: 'Voice message ($duration)'
	String voiceMessagePreview({required Object duration}) => 'Voice message (${duration})';

	/// en: '$name offered voice message ($duration)'
	String offeredVoiceMessagePreview({required Object name, required Object duration}) => '${name} offered voice message (${duration})';

	/// en: 'Video message ($duration)'
	String videoMessagePreview({required Object duration}) => 'Video message (${duration})';

	/// en: '$name offered video message ($duration)'
	String offeredVideoMessagePreview({required Object name, required Object duration}) => '${name} offered video message (${duration})';
}
