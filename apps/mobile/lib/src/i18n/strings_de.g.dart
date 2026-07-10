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
class TranslationsDe extends Translations with BaseTranslations<AppLocale, Translations> {
	/// You can call this constructor and build your own translation instance of this locale.
	/// Constructing via the enum [AppLocale.build] is preferred.
	TranslationsDe({Map<String, Node>? overrides, PluralResolver? cardinalResolver, PluralResolver? ordinalResolver, TranslationMetadata<AppLocale, Translations>? meta})
		: assert(overrides == null, 'Set "translation_overrides: true" in order to enable this feature.'),
		  $meta = meta ?? TranslationMetadata(
		    locale: AppLocale.de,
		    overrides: overrides ?? {},
		    cardinalResolver: cardinalResolver,
		    ordinalResolver: ordinalResolver,
		  ),
		  super(cardinalResolver: cardinalResolver, ordinalResolver: ordinalResolver);

	/// Metadata for the translations of <de>.
	@override final TranslationMetadata<AppLocale, Translations> $meta;

	late final TranslationsDe _root = this; // ignore: unused_field

	@override
	TranslationsDe $copyWith({TranslationMetadata<AppLocale, Translations>? meta}) => TranslationsDe(meta: meta ?? this.$meta);

	// Translations
	@override String get addContact => 'Kontakt hinzufügen';
	@override String get addRelay => 'Relay hinzufügen';
	@override String get alreadyAdded => 'Bereits hinzugefügt';
	@override String get attach => 'Anhängen';
	@override String get back => 'Zurück';
	@override String get backgroundConnection => 'Hintergrundverbindung';
	@override String get backgroundConnectionAndroidOnly => 'Android-Vordergrunddienst; auf dieser Plattform nicht verfügbar.';
	@override String backgroundConnectionFailed({required Object error}) => 'Hintergrundverbindung fehlgeschlagen: ${error}';
	@override String get backgroundConnectionSubtitle => 'HOGNET weiter auf neue Nachrichten warten lassen, während die App im Hintergrund ist.';
	@override String get backupProfile => 'Profil sichern';
	@override String get backupIncludeMessages => 'Chats einschließen';
	@override String get backupIncludeMedia => 'Mediendateien einschließen';
	@override String get backupPassphraseHelp => 'Mit der Passphrase dieses Profils verschlüsselt.';
	@override String get backupSaved => 'Sicherung gespeichert.';
	@override String get calling => 'Anruf';
	@override String get voiceCall => 'Sprachanruf';
	@override String get connectedCall => 'Verbunden';
	@override String get incomingVoiceCall => 'Eingehender Sprachanruf';
	@override String get tryingAnotherRoute => 'Anderer Weg wird versucht';
	@override String get couldNotConnectCall => 'Anruf konnte nicht verbunden werden';
	@override String get callEnded => 'Anruf beendet';
	@override String get audioInputDevices => 'Eingabegeräte';
	@override String get audioOutputDevices => 'Ausgabegeräte';
	@override String get audioOutputUnavailable => 'Ausgabeauswahl nicht verfügbar';
	@override String get missedVoiceCall => 'Verpasster Sprachanruf';
	@override String get declinedVoiceCall => 'Abgelehnter Sprachanruf';
	@override String get outgoingVoiceCallNoAnswer => 'Keine Antwort';
	@override String get completedVoiceCall => 'Sprachanruf';
	@override String get muteCall => 'Stummschalten';
	@override String get speakerCall => 'Lautsprecher';
	@override String get hangUpCall => 'Auflegen';
	@override String get acceptCall => 'Annehmen';
	@override String get declineCall => 'Ablehnen';
	@override String get minimizeCall => 'Anruf minimieren';
	@override String get callQualityGood => 'Gute Verbindung';
	@override String get callQualityFair => 'Instabile Verbindung';
	@override String get callQualityPoor => 'Schlechte Verbindung';
	@override String get cancel => 'Abbrechen';
	@override String get clearAvatar => 'Avatar löschen';
	@override String get chatPickerSearch => 'Chats suchen';
	@override String get checking => 'Wird geprüft';
	@override String get checkingNetworkNodes => 'Netzwerkknoten werden geprüft';
	@override String get checkingRelays => 'Relays werden geprüft';
	@override String get checkStatus => 'Status prüfen';
	@override String get chooseIdentityFile => 'Profildatei auswählen';
	@override String get chooseAnotherFile => 'Andere Datei auswählen';
	@override String get chooseIdentityFileFirst => 'Wähle zuerst eine Profildatei aus';
	@override String get copy => 'Kopieren';
	@override String get createIdentity => 'Profil erstellen';
	@override String get createInvite => 'Einladung erstellen';
	@override String get createNewIdentity => 'Neues Profil erstellen';
	@override String get confirmPassphrase => 'Passphrase bestätigen';
	@override String get contact => 'Kontakt';
	@override String get displayName => 'Anzeigename';
	@override String get document => 'Dokument';
	@override String get encryptionKey => 'Verschlüsselungsschlüssel';
	@override String get english => 'English';
	@override String get spanish => 'Español';
	@override String get portuguese => 'Português';
	@override String get indonesian => 'Bahasa Indonesia';
	@override String get french => 'Français';
	@override String get german => 'Deutsch';
	@override String get turkish => 'Türkçe';
	@override String get ukrainian => 'Українська';
	@override String get chineseSimplified => '简体中文';
	@override String get expired => 'Abgelaufen';
	@override String get exportIdentity => 'Profil exportieren';
	@override String get editMessage => 'Bearbeiten';
	@override String get editingMessage => 'Nachricht wird bearbeitet';
	@override String get editedMessageMarker => 'bearbeitet';
	@override String get deleteMessage => 'Löschen';
	@override String get deleteMessageQuestion => 'Möchtest du diese Nachricht löschen?';
	@override String alsoDeleteForContact({required Object name}) => 'Auch für ${name} löschen';
	@override String get messageDeleteFailed => 'Nachricht konnte nicht gelöscht werden';
	@override String get forward => 'Weiterleiten';
	@override String get forwardFileUnavailable => 'Lade die Datei herunter, bevor du sie weiterleitest.';
	@override String get forwardTo => 'Weiterleiten an...';
	@override String forwardedFrom({required Object author}) => 'Weitergeleitet von ${author}';
	@override String get identity => 'Profil';
	@override String get identityCreated => 'Profil erstellt';
	@override String get identityFileSelected => 'Profildatei ausgewählt';
	@override String get identityRemoved => 'Profil von diesem Gerät entfernt.';
	@override String get importFromFile => 'Aus Datei importieren';
	@override String get importBackup => 'Vollständige Sicherung importieren';
	@override String get importIdentity => 'Profil importieren';
	@override String get invalid => 'Ungültig';
	@override String get invite => 'Einladung';
	@override String get inviteCode => 'Einladungscode';
	@override String get inviteSomeone => 'Jemanden einladen';
	@override String get inviteCopied => 'Einladung kopiert.';
	@override String get inviteCreated => 'Einladung erstellt.';
	@override String get inviteShared => 'Einladung geteilt.';
	@override String get inviteOrContactCode => 'Einladungs- oder Kontaktcode';
	@override String get joinHognet => 'HOGNET beitreten';
	@override String get language => 'Sprache';
	@override String lastSeenAt({required Object time}) => 'Zuletzt gesehen um ${time}';
	@override String get loadingContact => 'Kontakt wird geladen...';
	@override String get logout => 'Abmelden';
	@override String get menu => 'Menü';
	@override String get minimizeToTrayOnClose => 'Beim Schließen in den Tray minimieren';
	@override String get minimizeToTrayOnCloseSubtitle => 'HOGNET weiter ausführen, wenn das Desktopfenster geschlossen wird.';
	@override String get nightMode => 'Nachtmodus';
	@override String get noContacts => 'Keine Kontakte';
	@override String get noContactsYet => 'Noch keine Kontakte';
	@override String get noEndpoint => 'Kein Endpoint';
	@override String newMessages({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('de'))(n,
		one: '1 neue Nachricht',
		other: '${n} neue Nachrichten',
	);
	@override String get noMessagesYet => 'Noch keine Nachrichten';
	@override String get noNetworkNodesYet => 'Noch keine Netzwerkknoten';
	@override String get noRelaysYet => 'Noch keine Relays';
	@override String get offline => 'Offline';
	@override String get online => 'Online';
	@override String get passphrase => 'Passphrase';
	@override String get passphraseForExport => 'Passphrase für Export';
	@override String get passphrasesDoNotMatch => 'Passphrasen stimmen nicht überein.';
	@override String get photoOrVideo => 'Foto oder Video';
	@override String get preview => 'Vorschau';
	@override String get publicKey => 'Öffentlicher Schlüssel';
	@override String get quickUnlock => 'Schnelles Entsperren';
	@override String get quickUnlockHelp => 'Nutze Fingerabdruck, Face ID oder den Gerätecode, um dieses lokale Profil zu öffnen.';
	@override String get enableQuickUnlock => 'Schnelles Entsperren aktivieren';
	@override String get disableQuickUnlock => 'Schnelles Entsperren deaktivieren';
	@override String get openWithQuickUnlock => 'Mit schnellem Entsperren öffnen';
	@override String get quickUnlockEnabled => 'Schnelles Entsperren aktiviert.';
	@override String get quickUnlockDisabled => 'Schnelles Entsperren deaktiviert.';
	@override String get quickUnlockUnavailable => 'Schnelles Entsperren ist auf diesem Gerät nicht verfügbar.';
	@override String get quickUnlockInvalidPassphrase => 'Ungültige Passphrase.';
	@override String get quickUnlockReset => 'Schnelles Entsperren wurde zurückgesetzt. Gib deine Passphrase ein.';
	@override String get quickUnlockCanceled => 'Schnelles Entsperren abgebrochen.';
	@override String get quickUnlockEnablePromptTitle => 'Schnelles Entsperren aktivieren?';
	@override String get quickUnlockEnablePromptBody => 'HOGNET kann die Passphrase dieses Profils im sicheren Speicher dieses Geräts ablegen.';
	@override String get quickUnlockPassphraseRequired => 'Gib deine Passphrase ein, um schnelles Entsperren zu aktivieren.';
	@override String get quickUnlockAuthenticateReason => 'Authentifiziere dich, um dein HOGNET-Profil zu öffnen.';
	@override String get quickUnlockStoreReason => 'Authentifiziere dich, um schnelles Entsperren für HOGNET zu aktivieren.';
	@override String get quickUnlockPromptSubtitle => 'Nutze dieses Gerät, um dein lokales Profil zu öffnen';
	@override String get refreshRelays => 'Relays aktualisieren';
	@override String get refreshingNetworkNodes => 'Netzwerkknoten werden aktualisiert';
	@override String get refreshingRelays => 'Relays werden aktualisiert';
	@override String get removeManually => 'Manuell entfernen';
	@override String get removeAvatar => 'Avatar entfernen';
	@override String get networkConnected => 'Verbunden';
	@override String networkNodeAdded({required Object nodeId}) => 'Netzwerkknoten hinzugefügt: ${nodeId}.';
	@override String get networkNodeEndpoint => 'Netzwerkknoten-Link';
	@override String get networkNoAvailablePath => 'Keine Verbindung';
	@override String get networkNodes => 'Netzwerkknoten';
	@override String get networkRecovering => 'Wiederherstellung';
	@override String get relayEndpoint => 'Relay-Endpoint';
	@override String relayAdded({required Object relayId}) => 'Relay hinzugefügt: ${relayId}.';
	@override String get relayPool => 'Relay-Pool';
	@override String get relays => 'Relays';
	@override String get reply => 'Antworten';
	@override String get messageNotFound => 'Nachricht nicht gefunden';
	@override String reactionFailed({required Object error}) => 'Reaktion konnte nicht gesendet werden: ${error}';
	@override String get retry => 'Erneut versuchen';
	@override String get russian => 'Русский';
	@override String get saveAs => 'Speichern unter';
	@override String get saveDisplayName => 'Anzeigename speichern';
	@override String get saveExportFile => 'Profildatei speichern';
	@override String get saveToDownloads => 'In Downloads speichern';
	@override String get search => 'Suchen';
	@override String get searchMessages => 'Nachrichten suchen';
	@override String get searchAllChats => 'Alle Chats durchsuchen';
	@override String get selectAContact => 'Kontakt auswählen';
	@override String get sendTo => 'Senden an...';
	@override String get setAvatar => 'Avatar auswählen';
	@override String get security => 'Sicherheit';
	@override String get settings => 'Einstellungen';
	@override String get share => 'Teilen';
	@override String get shareContact => 'Kontakt teilen';
	@override String get shareUnsupported => 'Dieser geteilte Inhalt wird nicht unterstützt';
	@override String get contactCopied => 'Kontakt kopiert.';
	@override String get contactShared => 'Kontakt geteilt.';
	@override String get messageCopied => 'Nachricht kopiert.';
	@override String get messageEditFailed => 'Nachricht konnte nicht bearbeitet werden';
	@override String get skipForNow => 'Vorerst überspringen';
	@override String get unknown => 'Unbekannt';
	@override String get unlockIdentity => 'Profil öffnen';
	@override String get userId => 'Benutzer-ID';
	@override String get voiceLocked => 'Gesperrt';
	@override String get voiceReleaseToCancel => 'Zum Abbrechen loslassen';
	@override String get voiceSlideToCancel => 'Zum Abbrechen schieben';
	@override String get voiceSwipeUpToLock => 'Zum Sperren nach oben wischen';
	@override String get recordVideoHint => 'Zum Aufnehmen eines Videos gedrückt halten. Tippen, um zu Audio zu wechseln.';
	@override String get recordVoiceHint => 'Zum Aufnehmen von Audio gedrückt halten. Tippen, um zu Video zu wechseln.';
	@override String get writeMessage => 'Nachricht schreiben...';
	@override String get appIntro => 'Es gibt immer einen anderen Weg.';
	@override String get addContactHelp => 'Füge eine Einladung oder einen Kontaktcode ein und prüfe ihn vor dem Hinzufügen.';
	@override String get addNodeFromLinkOrQr => 'Knoten aus Link oder QR hinzufügen';
	@override String bootstrapHelp({required Object displayName}) => '${displayName}, wähle einen Weg: Nimm eine Einladung von jemandem an, dem du vertraust, oder füge einen Netzwerkknoten hinzu, den du betreibst.';
	@override String get createIdentityHelp => 'Der Profilname ist dein sichtbares Label. Die Benutzer-ID wird aus deinem öffentlichen Schlüssel erzeugt und kann nicht gewählt werden.';
	@override String get importIdentityHelp => 'Wähle eine verschlüsselte Profilsicherung und gib die beim Export verwendete Passphrase ein.';
	@override String get inviteShareHelp => 'Sende diese Einladung als Text oder QR an jemanden, dem du vertraust.';
	@override String get contactShareHelp => 'Sende diesen Kontaktcode als Text oder QR.';
	@override String get logoutTitle => 'Von diesem Gerät abmelden?';
	@override String get logoutWarning => 'Dadurch wird das lokale verschlüsselte Profil von diesem Gerät entfernt. Wenn du dieses Profil nicht exportiert hast, kannst du es nicht wiederherstellen.';
	@override String get noContactsHelp => 'Erstelle eine Einladung und sende sie als Text oder QR an jemanden, dem du vertraust.';
	@override String get noSearchResults => 'Keine Ergebnisse';
	@override String get postCreateExportHelp => 'Speichere die verschlüsselte Profilsicherung an einem sicheren Ort. Sie kann dieses Profil auf einem anderen Gerät wiederherstellen.';
	@override String get relayPoolHelp => 'Füge Relays hinzu, die du betreibst, oder erhalte sie über vertrauenswürdige Einladungen.';
	@override String get settingsIdentitySubtitle => 'Profilname, öffentlicher Schlüssel, Export';
	@override String get settingsInviteSubtitle => 'QR-Code, Einladungstext, Kopieren und Teilen';
	@override String get settingsLanguageSubtitle => '10 Sprachen';
	@override String get settingsSecuritySubtitle => 'Schnelles Entsperren auf diesem Gerät';
	@override String get settingsStorageDataSubtitle => 'Downloads und automatische Limits';
	@override String get updateAvatar => 'Avatar aktualisieren';
	@override String get unlockIdentityHelp => 'Dieses Gerät hat bereits ein verschlüsseltes Profil. Gib die Passphrase ein, um es zu öffnen.';
	@override String get storageAndData => 'Speicher und Daten';
	@override String get automaticFileDownloads => 'Automatische Dateidownloads';
	@override String get automaticFileDownloadsSubtitle => 'Fertige Dateien automatisch herunterladen, wenn sie innerhalb der Größenbegrenzung liegen.';
	@override String get maximumAutomaticDownloadSize => 'Maximale Größe für automatische Downloads';
	@override String get maximumAutomaticDownloadSizeSubtitle => 'Dateien über dieser Größe bleiben bereit, bis du sie manuell herunterlädst.';
	@override String get downloadFolder => 'Downloadordner';
	@override String get useDefaultFolder => 'Standardordner verwenden';
	@override String get megabytesShort => 'MB';
	@override String get iHaveInvite => 'Ich habe eine Einladung';
	@override String get iHaveNetworkNode => 'Ich habe einen Netzwerkknoten';
	@override String get iRunRelay => 'Ich betreibe ein Relay';
	@override String expires({required Object value}) => 'Gültig bis: ${value}';
	@override String contactShareHeading({required Object displayName}) => '${displayName} teilen';
	@override String contactAdded({required Object displayName}) => 'Kontakt hinzugefügt: ${displayName}.';
	@override String get displayNameUpdated => 'Anzeigename aktualisiert.';
	@override String get exportFileNotSaved => 'Profildatei nicht gespeichert';
	@override String get exportFileSaved => 'Profildatei gespeichert';
	@override String fileSavedTo({required Object path}) => 'Datei gespeichert unter ${path}.';
	@override String get senderUploadingFile => 'Absender lädt Datei hoch';
	@override String inviteAccepted({required Object userId, required Object relayCount}) => 'Einladung von ${userId} angenommen; ${relayCount} importiert.';
	@override String get noOtherContactsToShare => 'Keine weiteren Kontakte zum Teilen.';
	@override String get postCreateExportStatus => 'Speichere eine Profildatei, damit du sie später wiederherstellen kannst.';
	@override String sharedContactWith({required Object contact, required Object recipient}) => '${contact} mit ${recipient} geteilt.';
	@override String relayHints({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('de'))(n,
		one: '1 Relay-Hinweis',
		other: '${n} Relay-Hinweise',
	);
	@override String relayImported({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('de'))(n,
		one: '1 Relay',
		other: '${n} Relays',
	);
	@override String relaySubtitle({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('de'))(n,
		one: '1 Relay im Pool',
		other: '${n} Relays im Pool',
	);
	@override String sharedBy({required Object introducer}) => 'Geteilt von ${introducer}';
	@override String get showInFolder => 'Im Ordner anzeigen';
	@override String get typeToSearch => 'Tippen zum Suchen...';
	@override String get you => 'Du';
	@override String voiceMessagePreview({required Object duration}) => 'Sprachnachricht (${duration})';
	@override String offeredVoiceMessagePreview({required Object name, required Object duration}) => '${name} hat eine Sprachnachricht angeboten (${duration})';
	@override String videoMessagePreview({required Object duration}) => 'Videonachricht (${duration})';
	@override String offeredVideoMessagePreview({required Object name, required Object duration}) => '${name} hat eine Videonachricht angeboten (${duration})';
}
