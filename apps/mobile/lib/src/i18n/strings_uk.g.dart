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
class TranslationsUk extends Translations with BaseTranslations<AppLocale, Translations> {
	/// You can call this constructor and build your own translation instance of this locale.
	/// Constructing via the enum [AppLocale.build] is preferred.
	TranslationsUk({Map<String, Node>? overrides, PluralResolver? cardinalResolver, PluralResolver? ordinalResolver, TranslationMetadata<AppLocale, Translations>? meta})
		: assert(overrides == null, 'Set "translation_overrides: true" in order to enable this feature.'),
		  $meta = meta ?? TranslationMetadata(
		    locale: AppLocale.uk,
		    overrides: overrides ?? {},
		    cardinalResolver: cardinalResolver,
		    ordinalResolver: ordinalResolver,
		  ),
		  super(cardinalResolver: cardinalResolver, ordinalResolver: ordinalResolver);

	/// Metadata for the translations of <uk>.
	@override final TranslationMetadata<AppLocale, Translations> $meta;

	late final TranslationsUk _root = this; // ignore: unused_field

	@override
	TranslationsUk $copyWith({TranslationMetadata<AppLocale, Translations>? meta}) => TranslationsUk(meta: meta ?? this.$meta);

	// Translations
	@override String get addContact => 'Додати контакт';
	@override String get addRelay => 'Додати релей';
	@override String get alreadyAdded => 'Уже додано';
	@override String get attach => 'Прикріпити';
	@override String get back => 'Назад';
	@override String get backgroundConnection => 'Фонове підключення';
	@override String get backgroundConnectionAndroidOnly => 'Android foreground service; недоступно на цій платформі.';
	@override String backgroundConnectionFailed({required Object error}) => 'Фонове підключення не вдалося: ${error}';
	@override String get backgroundConnectionSubtitle => 'HOGNET очікуватиме нові повідомлення, коли застосунок у фоні.';
	@override String get backupProfile => 'Створити резервну копію профілю';
	@override String get backupIncludeMessages => 'Включити чати';
	@override String get backupIncludeMedia => 'Включити медіафайли';
	@override String get backupPassphraseHelp => 'Буде зашифровано парольною фразою цього профілю.';
	@override String get backupSaved => 'Резервну копію збережено.';
	@override String get calling => 'Виклик';
	@override String get voiceCall => 'Голосовий виклик';
	@override String get connectedCall => 'З\'єднано';
	@override String get incomingVoiceCall => 'Вхідний голосовий виклик';
	@override String get tryingAnotherRoute => 'Пробуємо інший шлях';
	@override String get couldNotConnectCall => 'Не вдалося з\'єднати виклик';
	@override String get callEnded => 'Виклик завершено';
	@override String get audioInputDevices => 'Пристрої вводу';
	@override String get audioOutputDevices => 'Пристрої виводу';
	@override String get audioOutputUnavailable => 'Вибір виводу недоступний';
	@override String get missedVoiceCall => 'Пропущений голосовий виклик';
	@override String get declinedVoiceCall => 'Відхилений голосовий виклик';
	@override String get outgoingVoiceCallNoAnswer => 'Немає відповіді';
	@override String get completedVoiceCall => 'Голосовий виклик';
	@override String get muteCall => 'Вимкнути мікрофон';
	@override String get speakerCall => 'Динамік';
	@override String get hangUpCall => 'Завершити';
	@override String get acceptCall => 'Прийняти';
	@override String get declineCall => 'Відхилити';
	@override String get minimizeCall => 'Згорнути дзвінок';
	@override String get callQualityGood => 'Хороше з\'єднання';
	@override String get callQualityFair => 'Нестабільне з\'єднання';
	@override String get callQualityPoor => 'Погане з\'єднання';
	@override String get cancel => 'Скасувати';
	@override String get clearAvatar => 'Очистити аватар';
	@override String get chatPickerSearch => 'Пошук чатів';
	@override String get checking => 'Перевіряється';
	@override String get checkingNetworkNodes => 'Перевіряємо вузли мережі';
	@override String get checkingRelays => 'Перевіряємо релеї';
	@override String get checkStatus => 'Перевірити статус';
	@override String get chooseIdentityFile => 'Вибрати файл профілю';
	@override String get chooseAnotherFile => 'Вибрати інший файл';
	@override String get chooseIdentityFileFirst => 'Спочатку виберіть файл профілю';
	@override String get copy => 'Копіювати';
	@override String get createIdentity => 'Створити профіль';
	@override String get createInvite => 'Створити запрошення';
	@override String get createNewIdentity => 'Створити новий профіль';
	@override String get confirmPassphrase => 'Підтвердьте парольну фразу';
	@override String get contact => 'Контакт';
	@override String get displayName => 'Відображуване ім\'я';
	@override String get document => 'Документ';
	@override String get encryptionKey => 'Ключ шифрування';
	@override String get english => 'English';
	@override String get spanish => 'Español';
	@override String get portuguese => 'Português';
	@override String get indonesian => 'Bahasa Indonesia';
	@override String get french => 'Français';
	@override String get german => 'Deutsch';
	@override String get turkish => 'Türkçe';
	@override String get ukrainian => 'Українська';
	@override String get chineseSimplified => '简体中文';
	@override String get expired => 'Термін минув';
	@override String get exportIdentity => 'Експортувати профіль';
	@override String get editMessage => 'Змінити';
	@override String get editingMessage => 'Редагування повідомлення';
	@override String get editedMessageMarker => 'змінено';
	@override String get deleteMessage => 'Видалити';
	@override String get deleteMessageQuestion => 'Видалити це повідомлення?';
	@override String alsoDeleteForContact({required Object name}) => 'Також видалити для ${name}';
	@override String get messageDeleteFailed => 'Не вдалося видалити повідомлення';
	@override String get forward => 'Переслати';
	@override String get forwardFileUnavailable => 'Спочатку завантажте файл, щоб переслати його.';
	@override String get forwardTo => 'Переслати до...';
	@override String forwardedFrom({required Object author}) => 'Переслано від ${author}';
	@override String get identity => 'Профіль';
	@override String get identityCreated => 'Профіль створено';
	@override String get identityFileSelected => 'Файл профілю вибрано';
	@override String get identityRemoved => 'Профіль видалено з цього пристрою.';
	@override String get importFromFile => 'Імпорт із файлу';
	@override String get importBackup => 'Імпорт повної копії';
	@override String get importIdentity => 'Імпортувати профіль';
	@override String get invalid => 'Некоректно';
	@override String get invite => 'Запрошення';
	@override String get inviteCode => 'Код запрошення';
	@override String get inviteSomeone => 'Запросити когось';
	@override String get inviteCopied => 'Запрошення скопійовано.';
	@override String get inviteCreated => 'Запрошення створено.';
	@override String get inviteShared => 'Запрошення надіслано.';
	@override String get inviteOrContactCode => 'Код запрошення або контакту';
	@override String get joinHognet => 'Приєднатися до HOGNET';
	@override String get language => 'Мова';
	@override String lastSeenAt({required Object time}) => 'Був(ла) у мережі о ${time}';
	@override String get loadingContact => 'Завантажуємо контакт...';
	@override String get logout => 'Вийти';
	@override String get menu => 'Меню';
	@override String get minimizeToTrayOnClose => 'Згортати в трей під час закриття';
	@override String get minimizeToTrayOnCloseSubtitle => 'HOGNET продовжить працювати, коли desktop-вікно закрито.';
	@override String get nightMode => 'Нічний режим';
	@override String get noContacts => 'Немає контактів';
	@override String get noContactsYet => 'Поки немає контактів';
	@override String get noEndpoint => 'Немає endpoint';
	@override String newMessages({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('uk'))(n,
		one: '1 нове повідомлення',
		few: '${n} нові повідомлення',
		many: '${n} нових повідомлень',
		other: '${n} нового повідомлення',
	);
	@override String get noMessagesYet => 'Поки немає повідомлень';
	@override String get noNetworkNodesYet => 'Поки немає вузлів мережі';
	@override String get noRelaysYet => 'Поки немає релеїв';
	@override String get offline => 'Поза мережею';
	@override String get online => 'У мережі';
	@override String get passphrase => 'Парольна фраза';
	@override String get passphraseForExport => 'Парольна фраза для експорту';
	@override String get passphrasesDoNotMatch => 'Парольні фрази не збігаються.';
	@override String get photoOrVideo => 'Фото або відео';
	@override String get preview => 'Попередній перегляд';
	@override String get publicKey => 'Публічний ключ';
	@override String get quickUnlock => 'Швидке відкриття';
	@override String get quickUnlockHelp => 'Використовуйте відбиток, Face ID або код пристрою, щоб відкрити цей локальний профіль.';
	@override String get enableQuickUnlock => 'Увімкнути швидке відкриття';
	@override String get disableQuickUnlock => 'Вимкнути швидке відкриття';
	@override String get openWithQuickUnlock => 'Відкрити швидким способом';
	@override String get quickUnlockEnabled => 'Швидке відкриття увімкнено.';
	@override String get quickUnlockDisabled => 'Швидке відкриття вимкнено.';
	@override String get quickUnlockUnavailable => 'Швидке відкриття недоступне на цьому пристрої.';
	@override String get quickUnlockInvalidPassphrase => 'Неправильна парольна фраза.';
	@override String get quickUnlockReset => 'Швидке відкриття скинуто. Введіть парольну фразу.';
	@override String get quickUnlockCanceled => 'Швидке відкриття скасовано.';
	@override String get quickUnlockEnablePromptTitle => 'Увімкнути швидке відкриття?';
	@override String get quickUnlockEnablePromptBody => 'HOGNET може зберегти парольну фразу цього профілю в захищеному сховищі цього пристрою.';
	@override String get quickUnlockPassphraseRequired => 'Введіть парольну фразу, щоб увімкнути швидке відкриття.';
	@override String get quickUnlockAuthenticateReason => 'Підтвердьте вхід, щоб відкрити профіль HOGNET.';
	@override String get quickUnlockStoreReason => 'Підтвердьте вхід, щоб увімкнути швидке відкриття для HOGNET.';
	@override String get quickUnlockPromptSubtitle => 'Використовуйте цей пристрій, щоб відкрити локальний профіль';
	@override String get refreshRelays => 'Оновити релеї';
	@override String get refreshingNetworkNodes => 'Оновлюємо вузли мережі';
	@override String get refreshingRelays => 'Оновлюємо релеї';
	@override String get removeManually => 'Видалити вручну';
	@override String get removeAvatar => 'Видалити аватар';
	@override String get networkConnected => 'Підключено';
	@override String networkNodeAdded({required Object nodeId}) => 'Вузол мережі додано: ${nodeId}.';
	@override String get networkNodeEndpoint => 'Посилання на вузол мережі';
	@override String get networkNoAvailablePath => 'Немає підключення';
	@override String get networkNodes => 'Вузли мережі';
	@override String get networkRecovering => 'Відновлення';
	@override String get relayEndpoint => 'Адреса релея';
	@override String relayAdded({required Object relayId}) => 'Релей додано: ${relayId}.';
	@override String get relayPool => 'Пул релеїв';
	@override String get relays => 'Релеї';
	@override String get reply => 'Відповісти';
	@override String get messageNotFound => 'Повідомлення не знайдено';
	@override String reactionFailed({required Object error}) => 'Реакцію не надіслано: ${error}';
	@override String get retry => 'Повторити';
	@override String get russian => 'Русский';
	@override String get saveAs => 'Зберегти як';
	@override String get saveDisplayName => 'Зберегти ім\'я';
	@override String get saveExportFile => 'Зберегти файл профілю';
	@override String get saveToDownloads => 'Зберегти в Завантаження';
	@override String get search => 'Пошук';
	@override String get searchMessages => 'Пошук повідомлень';
	@override String get searchAllChats => 'Пошук у всіх чатах';
	@override String get selectAContact => 'Виберіть контакт';
	@override String get sendTo => 'Надіслати до...';
	@override String get setAvatar => 'Вибрати аватар';
	@override String get security => 'Безпека';
	@override String get settings => 'Налаштування';
	@override String get share => 'Поділитися';
	@override String get shareContact => 'Поділитися контактом';
	@override String get shareUnsupported => 'Цей контент для надсилання не підтримується';
	@override String get contactCopied => 'Контакт скопійовано.';
	@override String get contactShared => 'Контакт надіслано.';
	@override String get messageCopied => 'Повідомлення скопійовано.';
	@override String get messageEditFailed => 'Не вдалося змінити повідомлення';
	@override String get skipForNow => 'Пропустити зараз';
	@override String get unknown => 'Невідомо';
	@override String get unlockIdentity => 'Відкрити профіль';
	@override String get userId => 'User ID';
	@override String get voiceLocked => 'Зафіксовано';
	@override String get voiceReleaseToCancel => 'Відпустіть, щоб скасувати';
	@override String get voiceSlideToCancel => 'Потягніть, щоб скасувати';
	@override String get voiceSwipeUpToLock => 'Потягніть вгору для фіксації';
	@override String get recordVideoHint => 'Утримуйте для запису відео. Натисніть, щоб перемкнутися на аудіо.';
	@override String get recordVoiceHint => 'Утримуйте для запису аудіо. Натисніть, щоб перемкнутися на відео.';
	@override String get writeMessage => 'Написати повідомлення...';
	@override String get appIntro => 'Завжди є інший шлях.';
	@override String get addContactHelp => 'Вставте код запрошення або контакту й перевірте його перед додаванням.';
	@override String get addNodeFromLinkOrQr => 'Додати вузол за посиланням або QR';
	@override String bootstrapHelp({required Object displayName}) => '${displayName}, виберіть шлях: прийняти запрошення від довіреної людини або додати свій вузол мережі.';
	@override String get createIdentityHelp => 'Назва профілю — це видима мітка. User ID генерується з публічного ключа й не вибирається вручну.';
	@override String get importIdentityHelp => 'Виберіть зашифровану резервну копію профілю й введіть парольну фразу, використану для експорту.';
	@override String get inviteShareHelp => 'Надішліть це запрошення текстом або QR людині, якій довіряєте.';
	@override String get contactShareHelp => 'Надішліть цей код контакту текстом або QR.';
	@override String get logoutTitle => 'Вийти з цього пристрою?';
	@override String get logoutWarning => 'Це видалить локальний зашифрований профіль із пристрою. Якщо ви не експортували профіль, відновити його не вийде.';
	@override String get noContactsHelp => 'Створіть запрошення й надішліть його текстом або QR людині, якій довіряєте.';
	@override String get noSearchResults => 'Нічого не знайдено';
	@override String get postCreateExportHelp => 'Збережіть зашифровану резервну копію профілю в безпечному місці. Вона відновить цей профіль на іншому пристрої.';
	@override String get relayPoolHelp => 'Додавайте свої релеї або отримуйте їх через довірені запрошення.';
	@override String get settingsIdentitySubtitle => 'Відображуване ім\'я, публічний ключ, експорт';
	@override String get settingsInviteSubtitle => 'QR-код, текст запрошення, копіювання й надсилання';
	@override String get settingsLanguageSubtitle => '10 мов';
	@override String get settingsSecuritySubtitle => 'Швидке відкриття на цьому пристрої';
	@override String get settingsStorageDataSubtitle => 'Завантаження та ліміти автозавантаження';
	@override String get updateAvatar => 'Оновити аватар';
	@override String get unlockIdentityHelp => 'На цьому пристрої вже є зашифрований профіль. Введіть парольну фразу, щоб відкрити його.';
	@override String get storageAndData => 'Сховище й дані';
	@override String get automaticFileDownloads => 'Автоматично завантажувати файли';
	@override String get automaticFileDownloadsSubtitle => 'Автоматично завантажувати готові файли, якщо вони вкладаються в ліміт.';
	@override String get maximumAutomaticDownloadSize => 'Максимальний розмір автозавантаження';
	@override String get maximumAutomaticDownloadSizeSubtitle => 'Файли більшого розміру залишаться готовими до ручного завантаження.';
	@override String get downloadFolder => 'Папка завантаження';
	@override String get useDefaultFolder => 'Використовувати типову папку';
	@override String get megabytesShort => 'МБ';
	@override String get iHaveInvite => 'У мене є запрошення';
	@override String get iHaveNetworkNode => 'У мене є вузол мережі';
	@override String get iRunRelay => 'У мене є релей';
	@override String expires({required Object value}) => 'Дійсне до: ${value}';
	@override String contactShareHeading({required Object displayName}) => 'Поділитися ${displayName}';
	@override String contactAdded({required Object displayName}) => 'Контакт додано: ${displayName}.';
	@override String get displayNameUpdated => 'Відображуване ім\'я оновлено.';
	@override String get exportFileNotSaved => 'Файл профілю не збережено';
	@override String get exportFileSaved => 'Файл профілю збережено';
	@override String fileSavedTo({required Object path}) => 'Файл збережено: ${path}.';
	@override String get senderUploadingFile => 'Відправник завантажує файл';
	@override String inviteAccepted({required Object userId, required Object relayCount}) => 'Запрошення прийнято від ${userId}; імпортовано: ${relayCount}.';
	@override String get noOtherContactsToShare => 'Немає інших контактів для надсилання.';
	@override String get postCreateExportStatus => 'Збережіть файл експорту профілю, щоб потім відновити його.';
	@override String sharedContactWith({required Object contact, required Object recipient}) => '${contact} надіслано контакту ${recipient}.';
	@override String relayHints({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('uk'))(n,
		one: '1 підказка релея',
		few: '${n} підказки релеїв',
		many: '${n} підказок релеїв',
		other: '${n} підказки релеїв',
	);
	@override String relayImported({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('uk'))(n,
		one: '1 релей',
		few: '${n} релеї',
		many: '${n} релеїв',
		other: '${n} релея',
	);
	@override String relaySubtitle({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('uk'))(n,
		one: '1 релей у пулі',
		few: '${n} релеї в пулі',
		many: '${n} релеїв у пулі',
		other: '${n} релея в пулі',
	);
	@override String sharedBy({required Object introducer}) => 'Поділився ${introducer}';
	@override String get showInFolder => 'Показати в папці';
	@override String get typeToSearch => 'Введіть запит...';
	@override String get you => 'Ви';
	@override String voiceMessagePreview({required Object duration}) => 'Голосове повідомлення (${duration})';
	@override String offeredVoiceMessagePreview({required Object name, required Object duration}) => '${name} надіслав(-ла) голосове повідомлення (${duration})';
	@override String videoMessagePreview({required Object duration}) => 'Відеоповідомлення (${duration})';
	@override String offeredVideoMessagePreview({required Object name, required Object duration}) => '${name} надіслав(-ла) відеоповідомлення (${duration})';
}
