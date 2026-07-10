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
class TranslationsId extends Translations with BaseTranslations<AppLocale, Translations> {
	/// You can call this constructor and build your own translation instance of this locale.
	/// Constructing via the enum [AppLocale.build] is preferred.
	TranslationsId({Map<String, Node>? overrides, PluralResolver? cardinalResolver, PluralResolver? ordinalResolver, TranslationMetadata<AppLocale, Translations>? meta})
		: assert(overrides == null, 'Set "translation_overrides: true" in order to enable this feature.'),
		  $meta = meta ?? TranslationMetadata(
		    locale: AppLocale.id,
		    overrides: overrides ?? {},
		    cardinalResolver: cardinalResolver,
		    ordinalResolver: ordinalResolver,
		  ),
		  super(cardinalResolver: cardinalResolver, ordinalResolver: ordinalResolver);

	/// Metadata for the translations of <id>.
	@override final TranslationMetadata<AppLocale, Translations> $meta;

	late final TranslationsId _root = this; // ignore: unused_field

	@override
	TranslationsId $copyWith({TranslationMetadata<AppLocale, Translations>? meta}) => TranslationsId(meta: meta ?? this.$meta);

	// Translations
	@override String get addContact => 'Tambah kontak';
	@override String get addRelay => 'Tambah relay';
	@override String get alreadyAdded => 'Sudah ditambahkan';
	@override String get attach => 'Lampirkan';
	@override String get back => 'Kembali';
	@override String get backgroundConnection => 'Koneksi latar belakang';
	@override String get backgroundConnectionAndroidOnly => 'Layanan foreground Android; tidak tersedia di platform ini.';
	@override String backgroundConnectionFailed({required Object error}) => 'Koneksi latar belakang gagal: ${error}';
	@override String get backgroundConnectionSubtitle => 'Biarkan HOGNET menunggu pesan baru saat aplikasi berada di latar belakang.';
	@override String get backupProfile => 'Cadangkan profil';
	@override String get backupIncludeMessages => 'Sertakan chat';
	@override String get backupIncludeMedia => 'Sertakan file media';
	@override String get backupPassphraseHelp => 'Dienkripsi dengan frasa sandi profil ini.';
	@override String get backupSaved => 'Cadangan disimpan.';
	@override String get calling => 'Memanggil';
	@override String get voiceCall => 'Panggilan suara';
	@override String get connectedCall => 'Terhubung';
	@override String get incomingVoiceCall => 'Panggilan suara masuk';
	@override String get tryingAnotherRoute => 'Mencoba rute lain';
	@override String get couldNotConnectCall => 'Tidak dapat menghubungkan panggilan';
	@override String get callEnded => 'Panggilan berakhir';
	@override String get audioInputDevices => 'Perangkat input';
	@override String get audioOutputDevices => 'Perangkat output';
	@override String get audioOutputUnavailable => 'Pemilihan output tidak tersedia';
	@override String get missedVoiceCall => 'Panggilan suara tak terjawab';
	@override String get declinedVoiceCall => 'Panggilan suara ditolak';
	@override String get outgoingVoiceCallNoAnswer => 'Tidak ada jawaban';
	@override String get completedVoiceCall => 'Panggilan suara';
	@override String get muteCall => 'Bisukan';
	@override String get speakerCall => 'Speaker';
	@override String get hangUpCall => 'Tutup';
	@override String get acceptCall => 'Terima';
	@override String get declineCall => 'Tolak';
	@override String get minimizeCall => 'Minimalkan panggilan';
	@override String get callQualityGood => 'Koneksi baik';
	@override String get callQualityFair => 'Koneksi kurang stabil';
	@override String get callQualityPoor => 'Koneksi buruk';
	@override String get cancel => 'Batal';
	@override String get clearAvatar => 'Hapus avatar';
	@override String get chatPickerSearch => 'Cari chat';
	@override String get checking => 'Memeriksa';
	@override String get checkingNetworkNodes => 'Memeriksa node jaringan';
	@override String get checkingRelays => 'Memeriksa relay';
	@override String get checkStatus => 'Periksa status';
	@override String get chooseIdentityFile => 'Pilih file profil';
	@override String get chooseAnotherFile => 'Pilih file lain';
	@override String get chooseIdentityFileFirst => 'Pilih file profil terlebih dahulu';
	@override String get copy => 'Salin';
	@override String get createIdentity => 'Buat profil';
	@override String get createInvite => 'Buat undangan';
	@override String get createNewIdentity => 'Buat profil baru';
	@override String get confirmPassphrase => 'Konfirmasi frasa sandi';
	@override String get contact => 'Kontak';
	@override String get displayName => 'Nama tampilan';
	@override String get document => 'Dokumen';
	@override String get encryptionKey => 'Kunci enkripsi';
	@override String get english => 'English';
	@override String get spanish => 'Español';
	@override String get portuguese => 'Português';
	@override String get indonesian => 'Bahasa Indonesia';
	@override String get french => 'Français';
	@override String get german => 'Deutsch';
	@override String get turkish => 'Türkçe';
	@override String get ukrainian => 'Українська';
	@override String get chineseSimplified => '简体中文';
	@override String get expired => 'Kedaluwarsa';
	@override String get exportIdentity => 'Ekspor profil';
	@override String get editMessage => 'Edit';
	@override String get editingMessage => 'Mengedit pesan';
	@override String get editedMessageMarker => 'diedit';
	@override String get deleteMessage => 'Hapus';
	@override String get deleteMessageQuestion => 'Apakah Anda ingin menghapus pesan ini?';
	@override String alsoDeleteForContact({required Object name}) => 'Hapus juga untuk ${name}';
	@override String get messageDeleteFailed => 'Tidak dapat menghapus pesan';
	@override String get forward => 'Teruskan';
	@override String get forwardFileUnavailable => 'Unduh file sebelum meneruskannya.';
	@override String get forwardTo => 'Teruskan ke...';
	@override String forwardedFrom({required Object author}) => 'Diteruskan dari ${author}';
	@override String get identity => 'Profil';
	@override String get identityCreated => 'Profil dibuat';
	@override String get identityFileSelected => 'File profil dipilih';
	@override String get identityRemoved => 'Profil dihapus dari perangkat ini.';
	@override String get importFromFile => 'Impor dari file';
	@override String get importBackup => 'Impor cadangan lengkap';
	@override String get importIdentity => 'Impor profil';
	@override String get invalid => 'Tidak valid';
	@override String get invite => 'Undangan';
	@override String get inviteCode => 'Kode undangan';
	@override String get inviteSomeone => 'Undang seseorang';
	@override String get inviteCopied => 'Undangan disalin.';
	@override String get inviteCreated => 'Undangan dibuat.';
	@override String get inviteShared => 'Undangan dibagikan.';
	@override String get inviteOrContactCode => 'Kode undangan atau kontak';
	@override String get joinHognet => 'Bergabung ke HOGNET';
	@override String get language => 'Bahasa';
	@override String lastSeenAt({required Object time}) => 'Terakhir terlihat pada ${time}';
	@override String get loadingContact => 'Memuat kontak...';
	@override String get logout => 'Keluar';
	@override String get menu => 'Menu';
	@override String get minimizeToTrayOnClose => 'Minimalkan ke tray saat ditutup';
	@override String get minimizeToTrayOnCloseSubtitle => 'Biarkan HOGNET berjalan saat jendela desktop ditutup.';
	@override String get nightMode => 'Mode malam';
	@override String get noContacts => 'Tidak ada kontak';
	@override String get noContactsYet => 'Belum ada kontak';
	@override String get noEndpoint => 'Tidak ada endpoint';
	@override String newMessages({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('id'))(n,
		one: '1 pesan baru',
		other: '${n} pesan baru',
	);
	@override String get noMessagesYet => 'Belum ada pesan';
	@override String get noNetworkNodesYet => 'Belum ada node jaringan';
	@override String get noRelaysYet => 'Belum ada relay';
	@override String get offline => 'Offline';
	@override String get online => 'Online';
	@override String get passphrase => 'Frasa sandi';
	@override String get passphraseForExport => 'Frasa sandi untuk ekspor';
	@override String get passphrasesDoNotMatch => 'Frasa sandi tidak cocok.';
	@override String get photoOrVideo => 'Foto atau video';
	@override String get preview => 'Pratinjau';
	@override String get publicKey => 'Kunci publik';
	@override String get quickUnlock => 'Buka cepat';
	@override String get quickUnlockHelp => 'Gunakan sidik jari, Face ID, atau kode perangkat untuk membuka profil lokal ini.';
	@override String get enableQuickUnlock => 'Aktifkan buka cepat';
	@override String get disableQuickUnlock => 'Nonaktifkan buka cepat';
	@override String get openWithQuickUnlock => 'Buka dengan buka cepat';
	@override String get quickUnlockEnabled => 'Buka cepat diaktifkan.';
	@override String get quickUnlockDisabled => 'Buka cepat dinonaktifkan.';
	@override String get quickUnlockUnavailable => 'Buka cepat tidak tersedia di perangkat ini.';
	@override String get quickUnlockInvalidPassphrase => 'Frasa sandi tidak valid.';
	@override String get quickUnlockReset => 'Buka cepat direset. Masukkan frasa sandi Anda.';
	@override String get quickUnlockCanceled => 'Buka cepat dibatalkan.';
	@override String get quickUnlockEnablePromptTitle => 'Aktifkan buka cepat?';
	@override String get quickUnlockEnablePromptBody => 'HOGNET dapat menyimpan frasa sandi profil ini di penyimpanan aman yang dilindungi perangkat ini.';
	@override String get quickUnlockPassphraseRequired => 'Masukkan frasa sandi Anda untuk mengaktifkan buka cepat.';
	@override String get quickUnlockAuthenticateReason => 'Autentikasi untuk membuka profil HOGNET Anda.';
	@override String get quickUnlockStoreReason => 'Autentikasi untuk mengaktifkan buka cepat untuk HOGNET.';
	@override String get quickUnlockPromptSubtitle => 'Gunakan perangkat ini untuk membuka profil lokal Anda';
	@override String get refreshRelays => 'Segarkan relay';
	@override String get refreshingNetworkNodes => 'Menyegarkan node jaringan';
	@override String get refreshingRelays => 'Menyegarkan relay';
	@override String get removeManually => 'Hapus manual';
	@override String get removeAvatar => 'Hapus avatar';
	@override String get networkConnected => 'Terhubung';
	@override String networkNodeAdded({required Object nodeId}) => 'Node jaringan ditambahkan: ${nodeId}.';
	@override String get networkNodeEndpoint => 'Tautan node jaringan';
	@override String get networkNoAvailablePath => 'Tidak ada koneksi';
	@override String get networkNodes => 'Node jaringan';
	@override String get networkRecovering => 'Memulihkan';
	@override String get relayEndpoint => 'Endpoint relay';
	@override String relayAdded({required Object relayId}) => 'Relay ditambahkan: ${relayId}.';
	@override String get relayPool => 'Pool relay';
	@override String get relays => 'Relay';
	@override String get reply => 'Balas';
	@override String get messageNotFound => 'Pesan tidak ditemukan';
	@override String reactionFailed({required Object error}) => 'Reaksi gagal dikirim: ${error}';
	@override String get retry => 'Coba lagi';
	@override String get russian => 'Русский';
	@override String get saveAs => 'Simpan sebagai';
	@override String get saveDisplayName => 'Simpan nama tampilan';
	@override String get saveExportFile => 'Simpan file profil';
	@override String get saveToDownloads => 'Simpan ke Unduhan';
	@override String get search => 'Cari';
	@override String get searchMessages => 'Cari pesan';
	@override String get searchAllChats => 'Cari semua chat';
	@override String get selectAContact => 'Pilih kontak';
	@override String get sendTo => 'Kirim ke...';
	@override String get setAvatar => 'Pilih avatar';
	@override String get security => 'Keamanan';
	@override String get settings => 'Pengaturan';
	@override String get share => 'Bagikan';
	@override String get shareContact => 'Bagikan kontak';
	@override String get shareUnsupported => 'Konten yang dibagikan ini tidak didukung';
	@override String get contactCopied => 'Kontak disalin.';
	@override String get contactShared => 'Kontak dibagikan.';
	@override String get messageCopied => 'Pesan disalin.';
	@override String get messageEditFailed => 'Tidak dapat mengedit pesan';
	@override String get skipForNow => 'Lewati sekarang';
	@override String get unknown => 'Tidak diketahui';
	@override String get unlockIdentity => 'Buka profil';
	@override String get userId => 'ID pengguna';
	@override String get voiceLocked => 'Terkunci';
	@override String get voiceReleaseToCancel => 'Lepaskan untuk membatalkan';
	@override String get voiceSlideToCancel => 'Geser untuk membatalkan';
	@override String get voiceSwipeUpToLock => 'Geser ke atas untuk mengunci';
	@override String get recordVideoHint => 'Tahan untuk merekam video. Ketuk untuk beralih ke audio.';
	@override String get recordVoiceHint => 'Tahan untuk merekam audio. Ketuk untuk beralih ke video.';
	@override String get writeMessage => 'Tulis pesan...';
	@override String get appIntro => 'Selalu ada jalan lain.';
	@override String get addContactHelp => 'Tempel undangan atau kode kontak dan tinjau sebelum menambahkan.';
	@override String get addNodeFromLinkOrQr => 'Tambah node dari tautan atau QR';
	@override String bootstrapHelp({required Object displayName}) => '${displayName}, pilih satu jalur: terima undangan dari orang yang Anda percaya, atau tambahkan node jaringan yang Anda operasikan.';
	@override String get createIdentityHelp => 'Nama profil adalah label yang terlihat. ID pengguna dibuat dari kunci publik Anda dan tidak dapat dipilih.';
	@override String get importIdentityHelp => 'Pilih cadangan profil terenkripsi dan masukkan frasa sandi yang digunakan untuk ekspor.';
	@override String get inviteShareHelp => 'Kirim undangan ini sebagai teks atau QR kepada orang yang Anda percaya.';
	@override String get contactShareHelp => 'Kirim kode kontak ini sebagai teks atau QR.';
	@override String get logoutTitle => 'Keluar dari perangkat ini?';
	@override String get logoutWarning => 'Ini menghapus profil lokal terenkripsi dari perangkat ini. Jika Anda belum mengekspor profil ini, Anda tidak akan dapat memulihkannya.';
	@override String get noContactsHelp => 'Buat undangan dan kirim sebagai teks atau QR kepada orang yang Anda percaya.';
	@override String get noSearchResults => 'Tidak ada hasil';
	@override String get postCreateExportHelp => 'Simpan cadangan profil terenkripsi di tempat aman. Cadangan itu dapat memulihkan profil ini di perangkat lain.';
	@override String get relayPoolHelp => 'Tambahkan relay yang Anda operasikan atau terima melalui undangan tepercaya.';
	@override String get settingsIdentitySubtitle => 'Nama profil, kunci publik, ekspor';
	@override String get settingsInviteSubtitle => 'Kode QR, teks undangan, salin dan bagikan';
	@override String get settingsLanguageSubtitle => '10 bahasa';
	@override String get settingsSecuritySubtitle => 'Buka cepat di perangkat ini';
	@override String get settingsStorageDataSubtitle => 'Unduhan dan batas otomatis';
	@override String get updateAvatar => 'Perbarui avatar';
	@override String get unlockIdentityHelp => 'Perangkat ini sudah memiliki profil terenkripsi. Masukkan frasa sandi untuk membukanya.';
	@override String get storageAndData => 'Penyimpanan dan data';
	@override String get automaticFileDownloads => 'Unduhan file otomatis';
	@override String get automaticFileDownloadsSubtitle => 'Unduh file siap secara otomatis saat ukurannya berada dalam batas.';
	@override String get maximumAutomaticDownloadSize => 'Ukuran unduhan otomatis maksimum';
	@override String get maximumAutomaticDownloadSizeSubtitle => 'File di atas ukuran ini tetap siap sampai Anda mengunduhnya manual.';
	@override String get downloadFolder => 'Folder unduhan';
	@override String get useDefaultFolder => 'Gunakan folder default';
	@override String get megabytesShort => 'MB';
	@override String get iHaveInvite => 'Saya punya undangan';
	@override String get iHaveNetworkNode => 'Saya punya node jaringan';
	@override String get iRunRelay => 'Saya menjalankan relay';
	@override String expires({required Object value}) => 'Berlaku sampai: ${value}';
	@override String contactShareHeading({required Object displayName}) => 'Bagikan ${displayName}';
	@override String contactAdded({required Object displayName}) => 'Kontak ditambahkan: ${displayName}.';
	@override String get displayNameUpdated => 'Nama tampilan diperbarui.';
	@override String get exportFileNotSaved => 'File profil tidak disimpan';
	@override String get exportFileSaved => 'File profil disimpan';
	@override String fileSavedTo({required Object path}) => 'File disimpan ke ${path}.';
	@override String get senderUploadingFile => 'Pengirim sedang mengunggah file';
	@override String inviteAccepted({required Object userId, required Object relayCount}) => 'Undangan diterima dari ${userId}; ${relayCount} diimpor.';
	@override String get noOtherContactsToShare => 'Tidak ada kontak lain untuk dibagikan.';
	@override String get postCreateExportStatus => 'Simpan file ekspor profil agar Anda dapat memulihkannya nanti.';
	@override String sharedContactWith({required Object contact, required Object recipient}) => '${contact} dibagikan dengan ${recipient}.';
	@override String relayHints({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('id'))(n,
		one: '1 petunjuk relay',
		other: '${n} petunjuk relay',
	);
	@override String relayImported({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('id'))(n,
		one: '1 relay',
		other: '${n} relay',
	);
	@override String relaySubtitle({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('id'))(n,
		one: '1 relay di pool',
		other: '${n} relay di pool',
	);
	@override String sharedBy({required Object introducer}) => 'Dibagikan oleh ${introducer}';
	@override String get showInFolder => 'Tampilkan di folder';
	@override String get typeToSearch => 'Ketik untuk mencari...';
	@override String get you => 'Anda';
	@override String voiceMessagePreview({required Object duration}) => 'Pesan suara (${duration})';
	@override String offeredVoiceMessagePreview({required Object name, required Object duration}) => '${name} menawarkan pesan suara (${duration})';
	@override String videoMessagePreview({required Object duration}) => 'Pesan video (${duration})';
	@override String offeredVideoMessagePreview({required Object name, required Object duration}) => '${name} menawarkan pesan video (${duration})';
}
