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
class TranslationsRu extends Translations with BaseTranslations<AppLocale, Translations> {
	/// You can call this constructor and build your own translation instance of this locale.
	/// Constructing via the enum [AppLocale.build] is preferred.
	TranslationsRu({Map<String, Node>? overrides, PluralResolver? cardinalResolver, PluralResolver? ordinalResolver, TranslationMetadata<AppLocale, Translations>? meta})
		: assert(overrides == null, 'Set "translation_overrides: true" in order to enable this feature.'),
		  $meta = meta ?? TranslationMetadata(
		    locale: AppLocale.ru,
		    overrides: overrides ?? {},
		    cardinalResolver: cardinalResolver,
		    ordinalResolver: ordinalResolver,
		  ),
		  super(cardinalResolver: cardinalResolver, ordinalResolver: ordinalResolver);

	/// Metadata for the translations of <ru>.
	@override final TranslationMetadata<AppLocale, Translations> $meta;

	late final TranslationsRu _root = this; // ignore: unused_field

	@override
	TranslationsRu $copyWith({TranslationMetadata<AppLocale, Translations>? meta}) => TranslationsRu(meta: meta ?? this.$meta);

	// Translations
	@override String get addContact => 'Добавить контакт';
	@override String get addRelay => 'Добавить релей';
	@override String get alreadyAdded => 'Уже добавлен';
	@override String get attach => 'Прикрепить';
	@override String get back => 'Назад';
	@override String get backgroundConnection => 'Фоновое подключение';
	@override String get backgroundConnectionAndroidOnly => 'Android foreground service; на этой платформе недоступно.';
	@override String backgroundConnectionFailed({required Object error}) => 'Фоновое подключение не запустилось: ${error}';
	@override String get backgroundConnectionSubtitle => 'HOGNET будет ожидать новые сообщения, пока приложение в фоне.';
	@override String get backupProfile => 'Создать резервную копию';
	@override String get backupIncludeMessages => 'Включить переписки';
	@override String get backupIncludeMedia => 'Включить медиафайлы';
	@override String get backupPassphraseHelp => 'Будет зашифровано кодовой фразой профиля.';
	@override String get backupSaved => 'Резервная копия сохранена.';
	@override String get calling => 'Звонок';
	@override String get voiceCall => 'Голосовой вызов';
	@override String get connectedCall => 'Соединено';
	@override String get incomingVoiceCall => 'Входящий голосовой вызов';
	@override String get tryingAnotherRoute => 'Пробуем другой путь';
	@override String get couldNotConnectCall => 'Не удалось соединить вызов';
	@override String get callEnded => 'Вызов завершен';
	@override String get audioInputDevices => 'Устройства ввода';
	@override String get audioOutputDevices => 'Устройства вывода';
	@override String get audioOutputUnavailable => 'Выбор вывода недоступен';
	@override String get missedVoiceCall => 'Пропущенный голосовой вызов';
	@override String get declinedVoiceCall => 'Отклоненный голосовой вызов';
	@override String get outgoingVoiceCallNoAnswer => 'Нет ответа';
	@override String get completedVoiceCall => 'Голосовой вызов';
	@override String get muteCall => 'Выключить микрофон';
	@override String get speakerCall => 'Динамик';
	@override String get hangUpCall => 'Завершить';
	@override String get acceptCall => 'Принять';
	@override String get declineCall => 'Отклонить';
	@override String get minimizeCall => 'Свернуть звонок';
	@override String get callQualityGood => 'Хорошее соединение';
	@override String get callQualityFair => 'Нестабильное соединение';
	@override String get callQualityPoor => 'Плохое соединение';
	@override String get cancel => 'Отмена';
	@override String get clearAvatar => 'Очистить';
	@override String get chatPickerSearch => 'Поиск чатов';
	@override String get checking => 'Проверяется';
	@override String get checkingNetworkNodes => 'Проверяем узлы сети';
	@override String get checkingRelays => 'Проверяем релеи';
	@override String get checkStatus => 'Проверить статус';
	@override String get chooseIdentityFile => 'Выбрать файл профиля';
	@override String get chooseAnotherFile => 'Выбрать другой файл';
	@override String get chooseIdentityFileFirst => 'Сначала выберите файл профиля';
	@override String get copy => 'Копировать';
	@override String get createIdentity => 'Создать профиль';
	@override String get createInvite => 'Создать приглашение';
	@override String get createNewIdentity => 'Создать новый профиль';
	@override String get confirmPassphrase => 'Подтвердите кодовую фразу';
	@override String get contact => 'Контакт';
	@override String get displayName => 'Отображаемое имя';
	@override String get document => 'Документ';
	@override String get encryptionKey => 'Ключ шифрования';
	@override String get english => 'English';
	@override String get spanish => 'Español';
	@override String get portuguese => 'Português';
	@override String get indonesian => 'Bahasa Indonesia';
	@override String get french => 'Français';
	@override String get german => 'Deutsch';
	@override String get turkish => 'Türkçe';
	@override String get ukrainian => 'Українська';
	@override String get chineseSimplified => '简体中文';
	@override String get expired => 'Истек срок';
	@override String get exportIdentity => 'Экспортировать профиль';
	@override String get editMessage => 'Изменить';
	@override String get editingMessage => 'Редактирование сообщения';
	@override String get editedMessageMarker => 'изменено';
	@override String get deleteMessage => 'Удалить';
	@override String get deleteMessageQuestion => 'Удалить это сообщение?';
	@override String alsoDeleteForContact({required Object name}) => 'Также удалить для ${name}';
	@override String get messageDeleteFailed => 'Не удалось удалить сообщение';
	@override String get forward => 'Переслать';
	@override String get forwardFileUnavailable => 'Сначала скачайте файл, чтобы переслать его.';
	@override String get forwardTo => 'Переслать в...';
	@override String forwardedFrom({required Object author}) => 'Переслано от ${author}';
	@override String get identity => 'Профиль';
	@override String get identityCreated => 'Профиль создан';
	@override String get identityFileSelected => 'Файл профиля выбран';
	@override String get identityRemoved => 'Профиль удален с этого устройства.';
	@override String get importFromFile => 'Импорт из файла';
	@override String get importBackup => 'Импорт полной копии';
	@override String get importIdentity => 'Импортировать профиль';
	@override String get invalid => 'Некорректен';
	@override String get invite => 'Приглашение';
	@override String get inviteCode => 'Код приглашения';
	@override String get inviteSomeone => 'Пригласить человека';
	@override String get inviteCopied => 'Приглашение скопировано.';
	@override String get inviteCreated => 'Приглашение создано.';
	@override String get inviteShared => 'Приглашение отправлено.';
	@override String get inviteOrContactCode => 'Код приглашения или контакта';
	@override String get joinHognet => 'Подключение к HOGNET';
	@override String get language => 'Язык';
	@override String lastSeenAt({required Object time}) => 'Был(а) в сети в ${time}';
	@override String get loadingContact => 'Загружаем контакт...';
	@override String get logout => 'Выйти';
	@override String get menu => 'Меню';
	@override String get minimizeToTrayOnClose => 'Сворачивать в трей при закрытии';
	@override String get minimizeToTrayOnCloseSubtitle => 'HOGNET продолжит работать, когда окно на десктопе закрыто.';
	@override String get nightMode => 'Ночной режим';
	@override String get noContacts => 'Нет контактов';
	@override String get noContactsYet => 'Пока нет контактов';
	@override String get noEndpoint => 'Нет адреса';
	@override String newMessages({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('ru'))(n,
		one: '1 новое сообщение',
		few: '${n} новых сообщения',
		many: '${n} новых сообщений',
		other: '${n} новых сообщения',
	);
	@override String get noMessagesYet => 'Пока нет сообщений';
	@override String get noNetworkNodesYet => 'Пока нет узлов сети';
	@override String get noRelaysYet => 'Пока нет релеев';
	@override String get offline => 'Недоступен';
	@override String get online => 'Доступен';
	@override String get passphrase => 'Кодовая фраза';
	@override String get passphraseForExport => 'Кодовая фраза для экспорта';
	@override String get passphrasesDoNotMatch => 'Пароли не совпадают.';
	@override String get photoOrVideo => 'Фото или видео';
	@override String get preview => 'Предпросмотр';
	@override String get publicKey => 'Публичный ключ';
	@override String get quickUnlock => 'Быстрое открытие';
	@override String get quickUnlockHelp => 'Используйте отпечаток, Face ID или код устройства, чтобы открыть локальный профиль.';
	@override String get enableQuickUnlock => 'Включить быстрое открытие';
	@override String get disableQuickUnlock => 'Отключить быстрое открытие';
	@override String get openWithQuickUnlock => 'Открыть быстрым способом';
	@override String get quickUnlockEnabled => 'Быстрое открытие включено.';
	@override String get quickUnlockDisabled => 'Быстрое открытие отключено.';
	@override String get quickUnlockUnavailable => 'Быстрое открытие недоступно на этом устройстве.';
	@override String get quickUnlockInvalidPassphrase => 'Неверная кодовая фраза.';
	@override String get quickUnlockReset => 'Быстрое открытие сброшено. Введите кодовую фразу.';
	@override String get quickUnlockCanceled => 'Быстрое открытие отменено.';
	@override String get quickUnlockEnablePromptTitle => 'Включить быстрое открытие?';
	@override String get quickUnlockEnablePromptBody => 'HOGNET может сохранить кодовую фразу профиля в защищенном хранилище этого устройства.';
	@override String get quickUnlockPassphraseRequired => 'Введите кодовую фразу, чтобы включить быстрое открытие.';
	@override String get quickUnlockAuthenticateReason => 'Подтвердите вход, чтобы открыть профиль HOGNET.';
	@override String get quickUnlockStoreReason => 'Подтвердите вход, чтобы включить быстрое открытие для HOGNET.';
	@override String get quickUnlockPromptSubtitle => 'Используйте это устройство, чтобы открыть локальный профиль';
	@override String get refreshRelays => 'Обновить релеи';
	@override String get refreshingNetworkNodes => 'Обновляем узлы сети';
	@override String get refreshingRelays => 'Обновляем релеи';
	@override String get removeManually => 'Удалить вручную';
	@override String get removeAvatar => 'Удалить аватар';
	@override String get networkConnected => 'Подключено';
	@override String networkNodeAdded({required Object nodeId}) => 'Узел сети добавлен: ${nodeId}.';
	@override String get networkNodeEndpoint => 'Ссылка на узел сети';
	@override String get networkNoAvailablePath => 'Подключение отсутствует';
	@override String get networkNodes => 'Узлы сети';
	@override String get networkRecovering => 'Восстановление';
	@override String get relayEndpoint => 'Адрес релея';
	@override String relayAdded({required Object relayId}) => 'Релей добавлен: ${relayId}.';
	@override String get relayPool => 'Пул релеев';
	@override String get relays => 'Релеи';
	@override String get reply => 'Ответить';
	@override String get messageNotFound => 'Сообщение не найдено';
	@override String reactionFailed({required Object error}) => 'Реакция не отправлена: ${error}';
	@override String get retry => 'Повторить';
	@override String get russian => 'Русский';
	@override String get saveAs => 'Сохранить как';
	@override String get saveDisplayName => 'Сохранить имя';
	@override String get saveExportFile => 'Сохранить файл профиля';
	@override String get saveToDownloads => 'Сохранить в Загрузки';
	@override String get search => 'Поиск';
	@override String get searchMessages => 'Поиск сообщений';
	@override String get searchAllChats => 'Поиск по всем чатам';
	@override String get selectAContact => 'Выберите контакт';
	@override String get sendTo => 'Отправить в...';
	@override String get setAvatar => 'Выбрать аватар';
	@override String get security => 'Безопасность';
	@override String get settings => 'Настройки';
	@override String get share => 'Поделиться';
	@override String get shareContact => 'Поделиться контактом';
	@override String get shareUnsupported => 'Этот контент для отправки не поддерживается';
	@override String get contactCopied => 'Контакт скопирован.';
	@override String get contactShared => 'Контакт отправлен.';
	@override String get messageCopied => 'Сообщение скопировано.';
	@override String get messageEditFailed => 'Не удалось изменить сообщение';
	@override String get skipForNow => 'Пропустить сейчас';
	@override String get unknown => 'Неизвестно';
	@override String get unlockIdentity => 'Открыть профиль';
	@override String get userId => 'User ID';
	@override String get voiceLocked => 'Без удержания';
	@override String get voiceReleaseToCancel => 'Отпустите для отмены';
	@override String get voiceSlideToCancel => 'Потяните влево для отмены';
	@override String get voiceSwipeUpToLock => 'Потяните вверх для фиксации';
	@override String get recordVideoHint => 'Удерживайте для записи видео. Нажмите, чтобы переключиться на аудио.';
	@override String get recordVoiceHint => 'Удерживайте для записи аудио. Нажмите, чтобы переключиться на видео.';
	@override String get writeMessage => 'Написать сообщение...';
	@override String get appIntro => 'Всегда есть другой путь.';
	@override String get addContactHelp => 'Вставьте код приглашения или контакта и проверьте его перед добавлением.';
	@override String get addNodeFromLinkOrQr => 'Добавить узел по ссылке или QR';
	@override String bootstrapHelp({required Object displayName}) => '${displayName}, выберите путь: принять приглашение от доверенного человека или добавить свой узел сети.';
	@override String get createIdentityHelp => 'Отображаемое имя — видимая метка. User ID генерируется из публичного ключа и не выбирается вручную.';
	@override String get importIdentityHelp => 'Выберите зашифрованную резервную копию профиля и введите кодовую фразу экспорта.';
	@override String get inviteShareHelp => 'Отправьте это приглашение текстом или QR человеку, которому доверяете.';
	@override String get contactShareHelp => 'Отправьте этот contact code текстом или QR.';
	@override String get logoutTitle => 'Выйти с этого устройства?';
	@override String get logoutWarning => 'Это удалит локальный зашифрованный профиль с устройства. Если вы не экспортировали профиль, восстановить его не получится.';
	@override String get noContactsHelp => 'Создайте приглашение и отправьте его текстом или QR человеку, которому доверяете.';
	@override String get noSearchResults => 'Ничего не найдено';
	@override String get postCreateExportHelp => 'Сохраните зашифрованную резервную копию профиля в безопасном месте. Она восстановит профиль на другом устройстве.';
	@override String get relayPoolHelp => 'Добавляйте свои релеи или получайте их через доверенные приглашения.';
	@override String get settingsIdentitySubtitle => 'Отображаемое имя, публичный ключ, экспорт';
	@override String get settingsInviteSubtitle => 'QR-код, текст приглашения, копирование и отправка';
	@override String get settingsLanguageSubtitle => '10 языков';
	@override String get settingsSecuritySubtitle => 'Быстрое открытие на этом устройстве';
	@override String get settingsStorageDataSubtitle => 'Скачивания и лимиты автозагрузки';
	@override String get updateAvatar => 'Обновить';
	@override String get unlockIdentityHelp => 'На этом устройстве уже есть зашифрованный профиль. Введите кодовую фразу, чтобы открыть его.';
	@override String get storageAndData => 'Хранилище и данные';
	@override String get automaticFileDownloads => 'Автоматически скачивать файлы';
	@override String get automaticFileDownloadsSubtitle => 'Скачивать готовые файлы автоматически, если они укладываются в лимит.';
	@override String get maximumAutomaticDownloadSize => 'Максимальный размер автоскачивания';
	@override String get maximumAutomaticDownloadSizeSubtitle => 'Файлы больше этого размера останутся готовыми до ручного скачивания.';
	@override String get downloadFolder => 'Папка скачивания';
	@override String get useDefaultFolder => 'Использовать папку по умолчанию';
	@override String get megabytesShort => 'МБ';
	@override String get iHaveInvite => 'У меня есть приглашение';
	@override String get iHaveNetworkNode => 'У меня есть узел сети';
	@override String get iRunRelay => 'У меня есть релей';
	@override String expires({required Object value}) => 'Действует до: ${value}';
	@override String contactShareHeading({required Object displayName}) => 'Поделиться контактом ${displayName}';
	@override String contactAdded({required Object displayName}) => 'Контакт добавлен: ${displayName}.';
	@override String get displayNameUpdated => 'Отображаемое имя обновлено.';
	@override String get exportFileNotSaved => 'Файл профиля не сохранен';
	@override String get exportFileSaved => 'Файл профиля сохранен';
	@override String fileSavedTo({required Object path}) => 'Файл сохранен: ${path}.';
	@override String get senderUploadingFile => 'Отправитель загружает файл';
	@override String inviteAccepted({required Object userId, required Object relayCount}) => 'Invite принят от ${userId}; импортировано: ${relayCount}.';
	@override String get noOtherContactsToShare => 'Нет других контактов для отправки.';
	@override String get postCreateExportStatus => 'Сохраните файл профиля, чтобы потом восстановить его.';
	@override String sharedContactWith({required Object contact, required Object recipient}) => '${contact} отправлен контакту ${recipient}.';
	@override String relayHints({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('ru'))(n,
		one: '1 подсказка релея',
		few: '${n} подсказки релеев',
		many: '${n} подсказок релеев',
		other: '${n} подсказки релеев',
	);
	@override String relayImported({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('ru'))(n,
		one: '1 релей',
		few: '${n} релея',
		many: '${n} релеев',
		other: '${n} релея',
	);
	@override String relaySubtitle({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('ru'))(n,
		one: '1 релей в пуле',
		few: '${n} релея в пуле',
		many: '${n} релеев в пуле',
		other: '${n} релея в пуле',
	);
	@override String sharedBy({required Object introducer}) => 'Поделился ${introducer}';
	@override String get showInFolder => 'Показать в папке';
	@override String get typeToSearch => 'Введите запрос...';
	@override String get you => 'Вы';
	@override String voiceMessagePreview({required Object duration}) => 'Голосовое сообщение (${duration})';
	@override String offeredVoiceMessagePreview({required Object name, required Object duration}) => '${name} отправил(а) голосовое сообщение (${duration})';
	@override String videoMessagePreview({required Object duration}) => 'Видеосообщение (${duration})';
	@override String offeredVideoMessagePreview({required Object name, required Object duration}) => '${name} отправил(а) видеосообщение (${duration})';
}
