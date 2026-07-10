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
class TranslationsTr extends Translations with BaseTranslations<AppLocale, Translations> {
	/// You can call this constructor and build your own translation instance of this locale.
	/// Constructing via the enum [AppLocale.build] is preferred.
	TranslationsTr({Map<String, Node>? overrides, PluralResolver? cardinalResolver, PluralResolver? ordinalResolver, TranslationMetadata<AppLocale, Translations>? meta})
		: assert(overrides == null, 'Set "translation_overrides: true" in order to enable this feature.'),
		  $meta = meta ?? TranslationMetadata(
		    locale: AppLocale.tr,
		    overrides: overrides ?? {},
		    cardinalResolver: cardinalResolver,
		    ordinalResolver: ordinalResolver,
		  ),
		  super(cardinalResolver: cardinalResolver, ordinalResolver: ordinalResolver);

	/// Metadata for the translations of <tr>.
	@override final TranslationMetadata<AppLocale, Translations> $meta;

	late final TranslationsTr _root = this; // ignore: unused_field

	@override
	TranslationsTr $copyWith({TranslationMetadata<AppLocale, Translations>? meta}) => TranslationsTr(meta: meta ?? this.$meta);

	// Translations
	@override String get addContact => 'Kişi ekle';
	@override String get addRelay => 'Relay ekle';
	@override String get alreadyAdded => 'Zaten eklendi';
	@override String get attach => 'Ekle';
	@override String get back => 'Geri';
	@override String get backgroundConnection => 'Arka plan bağlantısı';
	@override String get backgroundConnectionAndroidOnly => 'Android foreground service; bu platformda kullanılamaz.';
	@override String backgroundConnectionFailed({required Object error}) => 'Arka plan bağlantısı başarısız: ${error}';
	@override String get backgroundConnectionSubtitle => 'Uygulama arka plandayken HOGNET yeni mesajları beklesin.';
	@override String get backupProfile => 'Profili yedekle';
	@override String get backupIncludeMessages => 'Sohbetleri dahil et';
	@override String get backupIncludeMedia => 'Medya dosyalarını dahil et';
	@override String get backupPassphraseHelp => 'Bu profil parolasıyla şifrelenir.';
	@override String get backupSaved => 'Yedek kaydedildi.';
	@override String get calling => 'Aranıyor';
	@override String get voiceCall => 'Sesli arama';
	@override String get connectedCall => 'Bağlandı';
	@override String get incomingVoiceCall => 'Gelen sesli arama';
	@override String get tryingAnotherRoute => 'Başka bir yol deneniyor';
	@override String get couldNotConnectCall => 'Arama bağlanamadı';
	@override String get callEnded => 'Arama bitti';
	@override String get audioInputDevices => 'Giriş cihazları';
	@override String get audioOutputDevices => 'Çıkış cihazları';
	@override String get audioOutputUnavailable => 'Çıkış seçimi kullanılamıyor';
	@override String get missedVoiceCall => 'Cevapsız sesli arama';
	@override String get declinedVoiceCall => 'Reddedilen sesli arama';
	@override String get outgoingVoiceCallNoAnswer => 'Yanıt yok';
	@override String get completedVoiceCall => 'Sesli arama';
	@override String get muteCall => 'Sessize al';
	@override String get speakerCall => 'Hoparlör';
	@override String get hangUpCall => 'Kapat';
	@override String get acceptCall => 'Kabul et';
	@override String get declineCall => 'Reddet';
	@override String get minimizeCall => 'Aramayı küçült';
	@override String get callQualityGood => 'İyi bağlantı';
	@override String get callQualityFair => 'Kararsız bağlantı';
	@override String get callQualityPoor => 'Kötü bağlantı';
	@override String get cancel => 'İptal';
	@override String get clearAvatar => 'Avatarı temizle';
	@override String get chatPickerSearch => 'Sohbet ara';
	@override String get checking => 'Kontrol ediliyor';
	@override String get checkingNetworkNodes => 'Ağ düğümleri kontrol ediliyor';
	@override String get checkingRelays => 'Relay\'ler kontrol ediliyor';
	@override String get checkStatus => 'Durumu kontrol et';
	@override String get chooseIdentityFile => 'Profil dosyası seç';
	@override String get chooseAnotherFile => 'Başka dosya seç';
	@override String get chooseIdentityFileFirst => 'Önce bir profil dosyası seç';
	@override String get copy => 'Kopyala';
	@override String get createIdentity => 'Profil oluştur';
	@override String get createInvite => 'Davet oluştur';
	@override String get createNewIdentity => 'Yeni profil oluştur';
	@override String get confirmPassphrase => 'Parolayı onayla';
	@override String get contact => 'Kişi';
	@override String get displayName => 'Görünen ad';
	@override String get document => 'Belge';
	@override String get encryptionKey => 'Şifreleme anahtarı';
	@override String get english => 'English';
	@override String get spanish => 'Español';
	@override String get portuguese => 'Português';
	@override String get indonesian => 'Bahasa Indonesia';
	@override String get french => 'Français';
	@override String get german => 'Deutsch';
	@override String get turkish => 'Türkçe';
	@override String get ukrainian => 'Українська';
	@override String get chineseSimplified => '简体中文';
	@override String get expired => 'Süresi doldu';
	@override String get exportIdentity => 'Profili dışa aktar';
	@override String get editMessage => 'Düzenle';
	@override String get editingMessage => 'Mesaj düzenleniyor';
	@override String get editedMessageMarker => 'düzenlendi';
	@override String get deleteMessage => 'Sil';
	@override String get deleteMessageQuestion => 'Bu mesajı silmek istiyor musunuz?';
	@override String alsoDeleteForContact({required Object name}) => '${name} için de sil';
	@override String get messageDeleteFailed => 'Mesaj silinemedi';
	@override String get forward => 'İlet';
	@override String get forwardFileUnavailable => 'İletmeden önce dosyayı indirin.';
	@override String get forwardTo => 'Şuna ilet...';
	@override String forwardedFrom({required Object author}) => '${author} tarafından iletildi';
	@override String get identity => 'Profil';
	@override String get identityCreated => 'Profil oluşturuldu';
	@override String get identityFileSelected => 'Profil dosyası seçildi';
	@override String get identityRemoved => 'Profil bu cihazdan kaldırıldı.';
	@override String get importFromFile => 'Dosyadan içe aktar';
	@override String get importBackup => 'Tam yedeği içe aktar';
	@override String get importIdentity => 'Profili içe aktar';
	@override String get invalid => 'Geçersiz';
	@override String get invite => 'Davet';
	@override String get inviteCode => 'Davet kodu';
	@override String get inviteSomeone => 'Birini davet et';
	@override String get inviteCopied => 'Davet kopyalandı.';
	@override String get inviteCreated => 'Davet oluşturuldu.';
	@override String get inviteShared => 'Davet paylaşıldı.';
	@override String get inviteOrContactCode => 'Davet veya kişi kodu';
	@override String get joinHognet => 'HOGNET\'e katıl';
	@override String get language => 'Dil';
	@override String lastSeenAt({required Object time}) => 'Son görülme: ${time}';
	@override String get loadingContact => 'Kişi yükleniyor...';
	@override String get logout => 'Çıkış yap';
	@override String get menu => 'Menü';
	@override String get minimizeToTrayOnClose => 'Kapatınca sistem tepsisine küçült';
	@override String get minimizeToTrayOnCloseSubtitle => 'Masaüstü penceresi kapatıldığında HOGNET çalışmaya devam etsin.';
	@override String get nightMode => 'Gece modu';
	@override String get noContacts => 'Kişi yok';
	@override String get noContactsYet => 'Henüz kişi yok';
	@override String get noEndpoint => 'Endpoint yok';
	@override String newMessages({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('tr'))(n,
		one: '1 yeni mesaj',
		other: '${n} yeni mesaj',
	);
	@override String get noMessagesYet => 'Henüz mesaj yok';
	@override String get noNetworkNodesYet => 'Henüz ağ düğümü yok';
	@override String get noRelaysYet => 'Henüz relay yok';
	@override String get offline => 'Çevrimdışı';
	@override String get online => 'Çevrimiçi';
	@override String get passphrase => 'Parola';
	@override String get passphraseForExport => 'Dışa aktarma parolası';
	@override String get passphrasesDoNotMatch => 'Parolalar eşleşmiyor.';
	@override String get photoOrVideo => 'Fotoğraf veya video';
	@override String get preview => 'Önizleme';
	@override String get publicKey => 'Açık anahtar';
	@override String get quickUnlock => 'Hızlı açma';
	@override String get quickUnlockHelp => 'Bu yerel profili açmak için parmak izi, Face ID veya cihaz kodunu kullanın.';
	@override String get enableQuickUnlock => 'Hızlı açmayı etkinleştir';
	@override String get disableQuickUnlock => 'Hızlı açmayı devre dışı bırak';
	@override String get openWithQuickUnlock => 'Hızlı açma ile aç';
	@override String get quickUnlockEnabled => 'Hızlı açma etkinleştirildi.';
	@override String get quickUnlockDisabled => 'Hızlı açma devre dışı bırakıldı.';
	@override String get quickUnlockUnavailable => 'Hızlı açma bu cihazda kullanılamıyor.';
	@override String get quickUnlockInvalidPassphrase => 'Geçersiz parola.';
	@override String get quickUnlockReset => 'Hızlı açma sıfırlandı. Parolanızı girin.';
	@override String get quickUnlockCanceled => 'Hızlı açma iptal edildi.';
	@override String get quickUnlockEnablePromptTitle => 'Hızlı açma etkinleştirilsin mi?';
	@override String get quickUnlockEnablePromptBody => 'HOGNET bu profil parolasını cihazın korumalı güvenli deposunda saklayabilir.';
	@override String get quickUnlockPassphraseRequired => 'Hızlı açmayı etkinleştirmek için parolanızı girin.';
	@override String get quickUnlockAuthenticateReason => 'HOGNET profilinizi açmak için kimlik doğrulayın.';
	@override String get quickUnlockStoreReason => 'HOGNET için hızlı açmayı etkinleştirmek üzere kimlik doğrulayın.';
	@override String get quickUnlockPromptSubtitle => 'Yerel profilinizi açmak için bu cihazı kullanın';
	@override String get refreshRelays => 'Relay\'leri yenile';
	@override String get refreshingNetworkNodes => 'Ağ düğümleri yenileniyor';
	@override String get refreshingRelays => 'Relay\'ler yenileniyor';
	@override String get removeManually => 'Elle kaldır';
	@override String get removeAvatar => 'Avatarı kaldır';
	@override String get networkConnected => 'Bağlandı';
	@override String networkNodeAdded({required Object nodeId}) => 'Ağ düğümü eklendi: ${nodeId}.';
	@override String get networkNodeEndpoint => 'Ağ düğümü bağlantısı';
	@override String get networkNoAvailablePath => 'Bağlantı yok';
	@override String get networkNodes => 'Ağ düğümleri';
	@override String get networkRecovering => 'Kurtarılıyor';
	@override String get relayEndpoint => 'Relay endpoint\'i';
	@override String relayAdded({required Object relayId}) => 'Relay eklendi: ${relayId}.';
	@override String get relayPool => 'Relay havuzu';
	@override String get relays => 'Relay\'ler';
	@override String get reply => 'Yanıtla';
	@override String get messageNotFound => 'Mesaj bulunamadı';
	@override String reactionFailed({required Object error}) => 'Tepki gönderilemedi: ${error}';
	@override String get retry => 'Tekrar dene';
	@override String get russian => 'Русский';
	@override String get saveAs => 'Farklı kaydet';
	@override String get saveDisplayName => 'Görünen adı kaydet';
	@override String get saveExportFile => 'Profil dosyasını kaydet';
	@override String get saveToDownloads => 'İndirilenlere kaydet';
	@override String get search => 'Ara';
	@override String get searchMessages => 'Mesajlarda ara';
	@override String get searchAllChats => 'Tüm sohbetlerde ara';
	@override String get selectAContact => 'Bir kişi seç';
	@override String get sendTo => 'Şuna gönder...';
	@override String get setAvatar => 'Avatar seç';
	@override String get security => 'Güvenlik';
	@override String get settings => 'Ayarlar';
	@override String get share => 'Paylaş';
	@override String get shareContact => 'Kişiyi paylaş';
	@override String get shareUnsupported => 'Bu paylaşılan içerik desteklenmiyor';
	@override String get contactCopied => 'Kişi kopyalandı.';
	@override String get contactShared => 'Kişi paylaşıldı.';
	@override String get messageCopied => 'Mesaj kopyalandı.';
	@override String get messageEditFailed => 'Mesaj düzenlenemedi';
	@override String get skipForNow => 'Şimdilik geç';
	@override String get unknown => 'Bilinmiyor';
	@override String get unlockIdentity => 'Profili aç';
	@override String get userId => 'Kullanıcı ID\'si';
	@override String get voiceLocked => 'Kilitli';
	@override String get voiceReleaseToCancel => 'İptal etmek için bırak';
	@override String get voiceSlideToCancel => 'İptal etmek için kaydır';
	@override String get voiceSwipeUpToLock => 'Kilitlemek için yukarı kaydır';
	@override String get recordVideoHint => 'Video kaydetmek için basılı tutun. Sese geçmek için dokunun.';
	@override String get recordVoiceHint => 'Ses kaydetmek için basılı tutun. Videoya geçmek için dokunun.';
	@override String get writeMessage => 'Mesaj yaz...';
	@override String get appIntro => 'Her zaman başka bir yol vardır.';
	@override String get addContactHelp => 'Bir davet veya kişi kodu yapıştırın ve eklemeden önce gözden geçirin.';
	@override String get addNodeFromLinkOrQr => 'Bağlantı veya QR ile düğüm ekle';
	@override String bootstrapHelp({required Object displayName}) => '${displayName}, bir yol seçin: güvendiğiniz birinden gelen daveti kabul edin veya işlettiğiniz bir ağ düğümünü ekleyin.';
	@override String get createIdentityHelp => 'Profil adı görünen etiketinizdir. Kullanıcı ID\'si açık anahtarınızdan üretilir ve seçilemez.';
	@override String get importIdentityHelp => 'Şifreli profil yedeğini seçin ve dışa aktarma sırasında kullanılan parolayı girin.';
	@override String get inviteShareHelp => 'Bu daveti güvendiğiniz birine metin veya QR olarak gönderin.';
	@override String get contactShareHelp => 'Bu kişi kodunu metin veya QR olarak gönderin.';
	@override String get logoutTitle => 'Bu cihazdan çıkış yapılsın mı?';
	@override String get logoutWarning => 'Bu işlem yerel şifreli profili bu cihazdan kaldırır. Bu profili dışa aktarmadıysanız geri yükleyemezsiniz.';
	@override String get noContactsHelp => 'Bir davet oluşturun ve güvendiğiniz birine metin veya QR olarak gönderin.';
	@override String get noSearchResults => 'Sonuç yok';
	@override String get postCreateExportHelp => 'Şifreli profil yedeğini güvenli bir yerde saklayın. Bu profil başka bir cihazda geri yüklenebilir.';
	@override String get relayPoolHelp => 'İşlettiğiniz relay\'leri ekleyin veya güvenilir davetlerle alın.';
	@override String get settingsIdentitySubtitle => 'Profil adı, açık anahtar, dışa aktarma';
	@override String get settingsInviteSubtitle => 'QR kodu, davet metni, kopyala ve paylaş';
	@override String get settingsLanguageSubtitle => '10 dil';
	@override String get settingsSecuritySubtitle => 'Bu cihazda hızlı açma';
	@override String get settingsStorageDataSubtitle => 'İndirmeler ve otomatik sınırlar';
	@override String get updateAvatar => 'Avatarı güncelle';
	@override String get unlockIdentityHelp => 'Bu cihazda zaten şifreli bir profil var. Açmak için parolayı girin.';
	@override String get storageAndData => 'Depolama ve veri';
	@override String get automaticFileDownloads => 'Otomatik dosya indirmeleri';
	@override String get automaticFileDownloadsSubtitle => 'Hazır dosyaları boyut sınırı içindeyse otomatik indir.';
	@override String get maximumAutomaticDownloadSize => 'Maksimum otomatik indirme boyutu';
	@override String get maximumAutomaticDownloadSizeSubtitle => 'Bu boyutun üzerindeki dosyalar siz elle indirene kadar hazır kalır.';
	@override String get downloadFolder => 'İndirme klasörü';
	@override String get useDefaultFolder => 'Varsayılan klasörü kullan';
	@override String get megabytesShort => 'MB';
	@override String get iHaveInvite => 'Davetim var';
	@override String get iHaveNetworkNode => 'Ağ düğümüm var';
	@override String get iRunRelay => 'Relay çalıştırıyorum';
	@override String expires({required Object value}) => 'Geçerli olduğu tarih: ${value}';
	@override String contactShareHeading({required Object displayName}) => '${displayName} paylaş';
	@override String contactAdded({required Object displayName}) => 'Kişi eklendi: ${displayName}.';
	@override String get displayNameUpdated => 'Görünen ad güncellendi.';
	@override String get exportFileNotSaved => 'Profil dosyası kaydedilmedi';
	@override String get exportFileSaved => 'Profil dosyası kaydedildi';
	@override String fileSavedTo({required Object path}) => 'Dosya ${path} konumuna kaydedildi.';
	@override String get senderUploadingFile => 'Gönderen dosyayı yüklüyor';
	@override String inviteAccepted({required Object userId, required Object relayCount}) => '${userId} kullanıcısından davet kabul edildi; ${relayCount} içe aktarıldı.';
	@override String get noOtherContactsToShare => 'Paylaşılacak başka kişi yok.';
	@override String get postCreateExportStatus => 'Daha sonra geri yükleyebilmek için profil dışa aktarma dosyası kaydedin.';
	@override String sharedContactWith({required Object contact, required Object recipient}) => '${contact}, ${recipient} ile paylaşıldı.';
	@override String relayHints({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('tr'))(n,
		one: '1 relay ipucu',
		other: '${n} relay ipucu',
	);
	@override String relayImported({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('tr'))(n,
		one: '1 relay',
		other: '${n} relay',
	);
	@override String relaySubtitle({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('tr'))(n,
		one: 'Havuzda 1 relay',
		other: 'Havuzda ${n} relay',
	);
	@override String sharedBy({required Object introducer}) => '${introducer} tarafından paylaşıldı';
	@override String get showInFolder => 'Klasörde göster';
	@override String get typeToSearch => 'Aramak için yazın...';
	@override String get you => 'Sen';
	@override String voiceMessagePreview({required Object duration}) => 'Sesli mesaj (${duration})';
	@override String offeredVoiceMessagePreview({required Object name, required Object duration}) => '${name} sesli mesaj sundu (${duration})';
	@override String videoMessagePreview({required Object duration}) => 'Video mesajı (${duration})';
	@override String offeredVideoMessagePreview({required Object name, required Object duration}) => '${name} video mesajı sundu (${duration})';
}
