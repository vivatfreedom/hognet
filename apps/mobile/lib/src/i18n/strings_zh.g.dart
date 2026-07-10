///
/// Generated file. Do not edit.
///
// coverage:ignore-file
// ignore_for_file: type=lint, unused_import
// dart format off

import 'package:flutter/widgets.dart';
import 'package:intl/intl.dart';
import 'package:slang/generated.dart';
import 'strings.g.dart';

// Path: <root>
class TranslationsZh extends Translations with BaseTranslations<AppLocale, Translations> {
	/// You can call this constructor and build your own translation instance of this locale.
	/// Constructing via the enum [AppLocale.build] is preferred.
	TranslationsZh({Map<String, Node>? overrides, PluralResolver? cardinalResolver, PluralResolver? ordinalResolver, TranslationMetadata<AppLocale, Translations>? meta})
		: assert(overrides == null, 'Set "translation_overrides: true" in order to enable this feature.'),
		  $meta = meta ?? TranslationMetadata(
		    locale: AppLocale.zh,
		    overrides: overrides ?? {},
		    cardinalResolver: cardinalResolver,
		    ordinalResolver: ordinalResolver,
		  ),
		  super(cardinalResolver: cardinalResolver, ordinalResolver: ordinalResolver);

	/// Metadata for the translations of <zh>.
	@override final TranslationMetadata<AppLocale, Translations> $meta;

	late final TranslationsZh _root = this; // ignore: unused_field

	@override
	TranslationsZh $copyWith({TranslationMetadata<AppLocale, Translations>? meta}) => TranslationsZh(meta: meta ?? this.$meta);

	// Translations
	@override String get addContact => '添加联系人';
	@override String get addRelay => '添加中继';
	@override String get alreadyAdded => '已添加';
	@override String get attach => '附加';
	@override String get back => '返回';
	@override String get backgroundConnection => '后台连接';
	@override String get backgroundConnectionAndroidOnly => 'Android 前台服务；此平台不可用。';
	@override String backgroundConnectionFailed({required Object error}) => '后台连接失败：${error}';
	@override String get backgroundConnectionSubtitle => '应用在后台时，让 HOGNET 继续等待新消息。';
	@override String get backupProfile => '备份个人资料';
	@override String get backupIncludeMessages => '包含聊天';
	@override String get backupIncludeMedia => '包含媒体文件';
	@override String get backupPassphraseHelp => '使用此个人资料的口令加密。';
	@override String get backupSaved => '备份已保存。';
	@override String get calling => '正在呼叫';
	@override String get voiceCall => '语音通话';
	@override String get connectedCall => '已连接';
	@override String get incomingVoiceCall => '来电语音通话';
	@override String get tryingAnotherRoute => '正在尝试其他路径';
	@override String get couldNotConnectCall => '无法连接通话';
	@override String get callEnded => '通话已结束';
	@override String get audioInputDevices => '输入设备';
	@override String get audioOutputDevices => '输出设备';
	@override String get audioOutputUnavailable => '输出选择不可用';
	@override String get missedVoiceCall => '未接语音通话';
	@override String get declinedVoiceCall => '已拒绝语音通话';
	@override String get outgoingVoiceCallNoAnswer => '无人接听';
	@override String get completedVoiceCall => '语音通话';
	@override String get muteCall => '静音';
	@override String get speakerCall => '扬声器';
	@override String get hangUpCall => '挂断';
	@override String get acceptCall => '接听';
	@override String get declineCall => '拒绝';
	@override String get minimizeCall => '最小化通话';
	@override String get callQualityGood => '连接良好';
	@override String get callQualityFair => '连接不稳定';
	@override String get callQualityPoor => '连接较差';
	@override String get cancel => '取消';
	@override String get clearAvatar => '清除头像';
	@override String get chatPickerSearch => '搜索聊天';
	@override String get checking => '正在检查';
	@override String get checkingNetworkNodes => '正在检查网络节点';
	@override String get checkingRelays => '正在检查中继';
	@override String get checkStatus => '检查状态';
	@override String get chooseIdentityFile => '选择个人资料文件';
	@override String get chooseAnotherFile => '选择其他文件';
	@override String get chooseIdentityFileFirst => '请先选择个人资料文件';
	@override String get copy => '复制';
	@override String get createIdentity => '创建个人资料';
	@override String get createInvite => '创建邀请';
	@override String get createNewIdentity => '创建新个人资料';
	@override String get confirmPassphrase => '确认口令';
	@override String get contact => '联系人';
	@override String get displayName => '显示名称';
	@override String get document => '文档';
	@override String get encryptionKey => '加密密钥';
	@override String get english => 'English';
	@override String get spanish => 'Español';
	@override String get portuguese => 'Português';
	@override String get indonesian => 'Bahasa Indonesia';
	@override String get french => 'Français';
	@override String get german => 'Deutsch';
	@override String get turkish => 'Türkçe';
	@override String get ukrainian => 'Українська';
	@override String get chineseSimplified => '简体中文';
	@override String get expired => '已过期';
	@override String get exportIdentity => '导出个人资料';
	@override String get editMessage => '编辑';
	@override String get editingMessage => '正在编辑消息';
	@override String get editedMessageMarker => '已编辑';
	@override String get deleteMessage => '删除';
	@override String get deleteMessageQuestion => '要删除这条消息吗？';
	@override String alsoDeleteForContact({required Object name}) => '也为 ${name} 删除';
	@override String get messageDeleteFailed => '无法删除消息';
	@override String get forward => '转发';
	@override String get forwardFileUnavailable => '请先下载文件再转发。';
	@override String get forwardTo => '转发到...';
	@override String forwardedFrom({required Object author}) => '转发自 ${author}';
	@override String get identity => '个人资料';
	@override String get identityCreated => '个人资料已创建';
	@override String get identityFileSelected => '已选择个人资料文件';
	@override String get identityRemoved => '个人资料已从此设备移除。';
	@override String get importFromFile => '从文件导入';
	@override String get importBackup => '导入完整备份';
	@override String get importIdentity => '导入个人资料';
	@override String get invalid => '无效';
	@override String get invite => '邀请';
	@override String get inviteCode => '邀请码';
	@override String get inviteSomeone => '邀请某人';
	@override String get inviteCopied => '邀请已复制。';
	@override String get inviteCreated => '邀请已创建。';
	@override String get inviteShared => '邀请已分享。';
	@override String get inviteOrContactCode => '邀请或联系人代码';
	@override String get joinHognet => '加入 HOGNET';
	@override String get language => '语言';
	@override String lastSeenAt({required Object time}) => '最后在线时间：${time}';
	@override String get loadingContact => '正在加载联系人...';
	@override String get logout => '退出登录';
	@override String get menu => '菜单';
	@override String get minimizeToTrayOnClose => '关闭时最小化到托盘';
	@override String get minimizeToTrayOnCloseSubtitle => '桌面窗口关闭后继续运行 HOGNET。';
	@override String get nightMode => '夜间模式';
	@override String get noContacts => '没有联系人';
	@override String get noContactsYet => '还没有联系人';
	@override String get noEndpoint => '没有端点';
	@override String newMessages({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('zh'))(n,
		one: '1 条新消息',
		other: '${n} 条新消息',
	);
	@override String get noMessagesYet => '还没有消息';
	@override String get noNetworkNodesYet => '还没有网络节点';
	@override String get noRelaysYet => '还没有中继';
	@override String get offline => '离线';
	@override String get online => '在线';
	@override String get passphrase => '口令';
	@override String get passphraseForExport => '导出口令';
	@override String get passphrasesDoNotMatch => '口令不匹配。';
	@override String get photoOrVideo => '照片或视频';
	@override String get preview => '预览';
	@override String get publicKey => '公钥';
	@override String get quickUnlock => '快速解锁';
	@override String get quickUnlockHelp => '使用指纹、Face ID 或设备密码打开此本地个人资料。';
	@override String get enableQuickUnlock => '启用快速解锁';
	@override String get disableQuickUnlock => '停用快速解锁';
	@override String get openWithQuickUnlock => '使用快速解锁打开';
	@override String get quickUnlockEnabled => '快速解锁已启用。';
	@override String get quickUnlockDisabled => '快速解锁已停用。';
	@override String get quickUnlockUnavailable => '此设备不支持快速解锁。';
	@override String get quickUnlockInvalidPassphrase => '口令无效。';
	@override String get quickUnlockReset => '快速解锁已重置。请输入口令。';
	@override String get quickUnlockCanceled => '快速解锁已取消。';
	@override String get quickUnlockEnablePromptTitle => '启用快速解锁？';
	@override String get quickUnlockEnablePromptBody => 'HOGNET 可以将此个人资料口令存储在受此设备保护的安全存储中。';
	@override String get quickUnlockPassphraseRequired => '请输入口令以启用快速解锁。';
	@override String get quickUnlockAuthenticateReason => '请验证身份以打开你的 HOGNET 个人资料。';
	@override String get quickUnlockStoreReason => '请验证身份以为 HOGNET 启用快速解锁。';
	@override String get quickUnlockPromptSubtitle => '使用此设备打开你的本地个人资料';
	@override String get refreshRelays => '刷新中继';
	@override String get refreshingNetworkNodes => '正在刷新网络节点';
	@override String get refreshingRelays => '正在刷新中继';
	@override String get removeManually => '手动移除';
	@override String get removeAvatar => '移除头像';
	@override String get networkConnected => '已连接';
	@override String networkNodeAdded({required Object nodeId}) => '已添加网络节点：${nodeId}。';
	@override String get networkNodeEndpoint => '网络节点链接';
	@override String get networkNoAvailablePath => '无连接';
	@override String get networkNodes => '网络节点';
	@override String get networkRecovering => '正在恢复';
	@override String get relayEndpoint => '中继端点';
	@override String relayAdded({required Object relayId}) => '已添加中继：${relayId}。';
	@override String get relayPool => '中继池';
	@override String get relays => '中继';
	@override String get reply => '回复';
	@override String get messageNotFound => '未找到消息';
	@override String reactionFailed({required Object error}) => '发送反应失败：${error}';
	@override String get retry => '重试';
	@override String get russian => 'Русский';
	@override String get saveAs => '另存为';
	@override String get saveDisplayName => '保存显示名称';
	@override String get saveExportFile => '保存个人资料文件';
	@override String get saveToDownloads => '保存到下载';
	@override String get search => '搜索';
	@override String get searchMessages => '搜索消息';
	@override String get searchAllChats => '搜索所有聊天';
	@override String get selectAContact => '选择联系人';
	@override String get sendTo => '发送到...';
	@override String get setAvatar => '选择头像';
	@override String get security => '安全';
	@override String get settings => '设置';
	@override String get share => '分享';
	@override String get shareContact => '分享联系人';
	@override String get shareUnsupported => '不支持此分享内容';
	@override String get contactCopied => '联系人已复制。';
	@override String get contactShared => '联系人已分享。';
	@override String get messageCopied => '消息已复制。';
	@override String get messageEditFailed => '无法编辑消息';
	@override String get skipForNow => '暂时跳过';
	@override String get unknown => '未知';
	@override String get unlockIdentity => '打开个人资料';
	@override String get userId => '用户 ID';
	@override String get voiceLocked => '已锁定';
	@override String get voiceReleaseToCancel => '松开以取消';
	@override String get voiceSlideToCancel => '滑动以取消';
	@override String get voiceSwipeUpToLock => '向上滑动以锁定';
	@override String get recordVideoHint => '按住录制视频。点击切换到音频。';
	@override String get recordVoiceHint => '按住录制音频。点击切换到视频。';
	@override String get writeMessage => '输入消息...';
	@override String get appIntro => '总有另一条路。';
	@override String get addContactHelp => '粘贴邀请或联系人代码，并在添加前检查。';
	@override String get addNodeFromLinkOrQr => '通过链接或二维码添加节点';
	@override String bootstrapHelp({required Object displayName}) => '${displayName}，选择一种方式：接受可信任的人发来的邀请，或添加你运营的网络节点。';
	@override String get createIdentityHelp => '个人资料名称是你的可见标签。用户 ID 根据你的公钥生成，无法手动选择。';
	@override String get importIdentityHelp => '选择加密的个人资料备份，并输入导出时使用的口令。';
	@override String get inviteShareHelp => '把此邀请以文本或二维码发送给你信任的人。';
	@override String get contactShareHelp => '把此联系人代码以文本或二维码发送出去。';
	@override String get logoutTitle => '从此设备退出登录？';
	@override String get logoutWarning => '这会从此设备移除本地加密个人资料。如果你没有导出此个人资料，将无法恢复。';
	@override String get noContactsHelp => '创建邀请，并以文本或二维码发送给你信任的人。';
	@override String get noSearchResults => '没有结果';
	@override String get postCreateExportHelp => '将加密的个人资料备份保存在安全位置。它可以在另一台设备上恢复此个人资料。';
	@override String get relayPoolHelp => '添加你运营的中继，或通过可信邀请接收中继。';
	@override String get settingsIdentitySubtitle => '个人资料名称、公钥、导出';
	@override String get settingsInviteSubtitle => '二维码、邀请文本、复制和分享';
	@override String get settingsLanguageSubtitle => '10 种语言';
	@override String get settingsSecuritySubtitle => '此设备上的快速解锁';
	@override String get settingsStorageDataSubtitle => '下载和自动限制';
	@override String get updateAvatar => '更新头像';
	@override String get unlockIdentityHelp => '此设备已有加密个人资料。请输入口令打开它。';
	@override String get storageAndData => '存储和数据';
	@override String get automaticFileDownloads => '自动下载文件';
	@override String get automaticFileDownloadsSubtitle => '当已准备好的文件在大小限制内时自动下载。';
	@override String get maximumAutomaticDownloadSize => '最大自动下载大小';
	@override String get maximumAutomaticDownloadSizeSubtitle => '超过此大小的文件会保持就绪，直到你手动下载。';
	@override String get downloadFolder => '下载文件夹';
	@override String get useDefaultFolder => '使用默认文件夹';
	@override String get megabytesShort => 'MB';
	@override String get iHaveInvite => '我有邀请';
	@override String get iHaveNetworkNode => '我有网络节点';
	@override String get iRunRelay => '我运行中继';
	@override String expires({required Object value}) => '有效期至：${value}';
	@override String contactShareHeading({required Object displayName}) => '分享 ${displayName}';
	@override String contactAdded({required Object displayName}) => '已添加联系人：${displayName}。';
	@override String get displayNameUpdated => '显示名称已更新。';
	@override String get exportFileNotSaved => '个人资料文件未保存';
	@override String get exportFileSaved => '个人资料文件已保存';
	@override String fileSavedTo({required Object path}) => '文件已保存到 ${path}。';
	@override String get senderUploadingFile => '发送者正在上传文件';
	@override String inviteAccepted({required Object userId, required Object relayCount}) => '已接受来自 ${userId} 的邀请；已导入 ${relayCount} 个。';
	@override String get noOtherContactsToShare => '没有其他可分享的联系人。';
	@override String get postCreateExportStatus => '保存个人资料导出文件，以便稍后恢复。';
	@override String sharedContactWith({required Object contact, required Object recipient}) => '已将 ${contact} 分享给 ${recipient}。';
	@override String relayHints({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('zh'))(n,
		one: '1 条中继提示',
		other: '${n} 条中继提示',
	);
	@override String relayImported({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('zh'))(n,
		one: '1 个中继',
		other: '${n} 个中继',
	);
	@override String relaySubtitle({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('zh'))(n,
		one: '池中有 1 个中继',
		other: '池中有 ${n} 个中继',
	);
	@override String sharedBy({required Object introducer}) => '由 ${introducer} 分享';
	@override String get showInFolder => '在文件夹中显示';
	@override String get typeToSearch => '输入以搜索...';
	@override String get you => '你';
	@override String voiceMessagePreview({required Object duration}) => '语音消息（${duration}）';
	@override String offeredVoiceMessagePreview({required Object name, required Object duration}) => '${name} 发送了语音消息（${duration}）';
	@override String videoMessagePreview({required Object duration}) => '视频消息（${duration}）';
	@override String offeredVideoMessagePreview({required Object name, required Object duration}) => '${name} 发送了视频消息（${duration}）';
}
