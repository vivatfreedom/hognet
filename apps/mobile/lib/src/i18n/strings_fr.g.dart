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
class TranslationsFr extends Translations with BaseTranslations<AppLocale, Translations> {
	/// You can call this constructor and build your own translation instance of this locale.
	/// Constructing via the enum [AppLocale.build] is preferred.
	TranslationsFr({Map<String, Node>? overrides, PluralResolver? cardinalResolver, PluralResolver? ordinalResolver, TranslationMetadata<AppLocale, Translations>? meta})
		: assert(overrides == null, 'Set "translation_overrides: true" in order to enable this feature.'),
		  $meta = meta ?? TranslationMetadata(
		    locale: AppLocale.fr,
		    overrides: overrides ?? {},
		    cardinalResolver: cardinalResolver,
		    ordinalResolver: ordinalResolver,
		  ),
		  super(cardinalResolver: cardinalResolver, ordinalResolver: ordinalResolver);

	/// Metadata for the translations of <fr>.
	@override final TranslationMetadata<AppLocale, Translations> $meta;

	late final TranslationsFr _root = this; // ignore: unused_field

	@override
	TranslationsFr $copyWith({TranslationMetadata<AppLocale, Translations>? meta}) => TranslationsFr(meta: meta ?? this.$meta);

	// Translations
	@override String get addContact => 'Ajouter un contact';
	@override String get addRelay => 'Ajouter un relais';
	@override String get alreadyAdded => 'Déjà ajouté';
	@override String get attach => 'Joindre';
	@override String get back => 'Retour';
	@override String get backgroundConnection => 'Connexion en arrière-plan';
	@override String get backgroundConnectionAndroidOnly => 'Service de premier plan Android ; indisponible sur cette plateforme.';
	@override String backgroundConnectionFailed({required Object error}) => 'Échec de la connexion en arrière-plan : ${error}';
	@override String get backgroundConnectionSubtitle => 'Garder HOGNET en attente de nouveaux messages lorsque l\'application est en arrière-plan.';
	@override String get backupProfile => 'Sauvegarder le profil';
	@override String get backupIncludeMessages => 'Inclure les discussions';
	@override String get backupIncludeMedia => 'Inclure les fichiers multimédias';
	@override String get backupPassphraseHelp => 'Chiffré avec la phrase secrète de ce profil.';
	@override String get backupSaved => 'Sauvegarde enregistrée.';
	@override String get calling => 'Appel';
	@override String get voiceCall => 'Appel vocal';
	@override String get connectedCall => 'Connecté';
	@override String get incomingVoiceCall => 'Appel vocal entrant';
	@override String get tryingAnotherRoute => 'Essai d\'un autre chemin';
	@override String get couldNotConnectCall => 'Impossible de connecter l\'appel';
	@override String get callEnded => 'Appel terminé';
	@override String get audioInputDevices => 'Périphériques d\'entrée';
	@override String get audioOutputDevices => 'Périphériques de sortie';
	@override String get audioOutputUnavailable => 'Sélection de sortie indisponible';
	@override String get missedVoiceCall => 'Appel vocal manqué';
	@override String get declinedVoiceCall => 'Appel vocal refusé';
	@override String get outgoingVoiceCallNoAnswer => 'Pas de réponse';
	@override String get completedVoiceCall => 'Appel vocal';
	@override String get muteCall => 'Couper le micro';
	@override String get speakerCall => 'Haut-parleur';
	@override String get hangUpCall => 'Raccrocher';
	@override String get acceptCall => 'Accepter';
	@override String get declineCall => 'Refuser';
	@override String get minimizeCall => 'Réduire l\'appel';
	@override String get callQualityGood => 'Bonne connexion';
	@override String get callQualityFair => 'Connexion instable';
	@override String get callQualityPoor => 'Mauvaise connexion';
	@override String get cancel => 'Annuler';
	@override String get clearAvatar => 'Effacer l\'avatar';
	@override String get chatPickerSearch => 'Rechercher des discussions';
	@override String get checking => 'Vérification';
	@override String get checkingNetworkNodes => 'Vérification des nœuds réseau';
	@override String get checkingRelays => 'Vérification des relais';
	@override String get checkStatus => 'Vérifier l\'état';
	@override String get chooseIdentityFile => 'Choisir le fichier de profil';
	@override String get chooseAnotherFile => 'Choisir un autre fichier';
	@override String get chooseIdentityFileFirst => 'Choisissez d\'abord un fichier de profil';
	@override String get copy => 'Copier';
	@override String get createIdentity => 'Créer un profil';
	@override String get createInvite => 'Créer une invitation';
	@override String get createNewIdentity => 'Créer un nouveau profil';
	@override String get confirmPassphrase => 'Confirmer la phrase secrète';
	@override String get contact => 'Contact';
	@override String get displayName => 'Nom affiché';
	@override String get document => 'Document';
	@override String get encryptionKey => 'Clé de chiffrement';
	@override String get english => 'English';
	@override String get spanish => 'Español';
	@override String get portuguese => 'Português';
	@override String get indonesian => 'Bahasa Indonesia';
	@override String get french => 'Français';
	@override String get german => 'Deutsch';
	@override String get turkish => 'Türkçe';
	@override String get ukrainian => 'Українська';
	@override String get chineseSimplified => '简体中文';
	@override String get expired => 'Expiré';
	@override String get exportIdentity => 'Exporter le profil';
	@override String get editMessage => 'Modifier';
	@override String get editingMessage => 'Modification du message';
	@override String get editedMessageMarker => 'modifié';
	@override String get deleteMessage => 'Supprimer';
	@override String get deleteMessageQuestion => 'Voulez-vous supprimer ce message ?';
	@override String alsoDeleteForContact({required Object name}) => 'Supprimer aussi pour ${name}';
	@override String get messageDeleteFailed => 'Impossible de supprimer le message';
	@override String get forward => 'Transférer';
	@override String get forwardFileUnavailable => 'Téléchargez le fichier avant de le transférer.';
	@override String get forwardTo => 'Transférer vers...';
	@override String forwardedFrom({required Object author}) => 'Transféré par ${author}';
	@override String get identity => 'Profil';
	@override String get identityCreated => 'Profil créé';
	@override String get identityFileSelected => 'Fichier de profil sélectionné';
	@override String get identityRemoved => 'Profil supprimé de cet appareil.';
	@override String get importFromFile => 'Importer depuis un fichier';
	@override String get importBackup => 'Importer une sauvegarde complète';
	@override String get importIdentity => 'Importer un profil';
	@override String get invalid => 'Invalide';
	@override String get invite => 'Invitation';
	@override String get inviteCode => 'Code d\'invitation';
	@override String get inviteSomeone => 'Inviter quelqu\'un';
	@override String get inviteCopied => 'Invitation copiée.';
	@override String get inviteCreated => 'Invitation créée.';
	@override String get inviteShared => 'Invitation partagée.';
	@override String get inviteOrContactCode => 'Code d\'invitation ou de contact';
	@override String get joinHognet => 'Rejoindre HOGNET';
	@override String get language => 'Langue';
	@override String lastSeenAt({required Object time}) => 'Vu pour la dernière fois à ${time}';
	@override String get loadingContact => 'Chargement du contact...';
	@override String get logout => 'Se déconnecter';
	@override String get menu => 'Menu';
	@override String get minimizeToTrayOnClose => 'Réduire dans la zone de notification à la fermeture';
	@override String get minimizeToTrayOnCloseSubtitle => 'Garder HOGNET en cours d\'exécution quand la fenêtre de bureau est fermée.';
	@override String get nightMode => 'Mode nuit';
	@override String get noContacts => 'Aucun contact';
	@override String get noContactsYet => 'Aucun contact pour l\'instant';
	@override String get noEndpoint => 'Aucun endpoint';
	@override String newMessages({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('fr'))(n,
		one: '1 nouveau message',
		other: '${n} nouveaux messages',
	);
	@override String get noMessagesYet => 'Aucun message pour l\'instant';
	@override String get noNetworkNodesYet => 'Aucun nœud réseau pour l\'instant';
	@override String get noRelaysYet => 'Aucun relais pour l\'instant';
	@override String get offline => 'Hors ligne';
	@override String get online => 'En ligne';
	@override String get passphrase => 'Phrase secrète';
	@override String get passphraseForExport => 'Phrase secrète pour l\'exportation';
	@override String get passphrasesDoNotMatch => 'Les phrases secrètes ne correspondent pas.';
	@override String get photoOrVideo => 'Photo ou vidéo';
	@override String get preview => 'Aperçu';
	@override String get publicKey => 'Clé publique';
	@override String get quickUnlock => 'Déverrouillage rapide';
	@override String get quickUnlockHelp => 'Utilisez l\'empreinte digitale, Face ID ou le code de l\'appareil pour ouvrir ce profil local.';
	@override String get enableQuickUnlock => 'Activer le déverrouillage rapide';
	@override String get disableQuickUnlock => 'Désactiver le déverrouillage rapide';
	@override String get openWithQuickUnlock => 'Ouvrir avec le déverrouillage rapide';
	@override String get quickUnlockEnabled => 'Déverrouillage rapide activé.';
	@override String get quickUnlockDisabled => 'Déverrouillage rapide désactivé.';
	@override String get quickUnlockUnavailable => 'Le déverrouillage rapide est indisponible sur cet appareil.';
	@override String get quickUnlockInvalidPassphrase => 'Phrase secrète invalide.';
	@override String get quickUnlockReset => 'Le déverrouillage rapide a été réinitialisé. Saisissez votre phrase secrète.';
	@override String get quickUnlockCanceled => 'Déverrouillage rapide annulé.';
	@override String get quickUnlockEnablePromptTitle => 'Activer le déverrouillage rapide ?';
	@override String get quickUnlockEnablePromptBody => 'HOGNET peut stocker la phrase secrète de ce profil dans le stockage sécurisé protégé par cet appareil.';
	@override String get quickUnlockPassphraseRequired => 'Saisissez votre phrase secrète pour activer le déverrouillage rapide.';
	@override String get quickUnlockAuthenticateReason => 'Authentifiez-vous pour ouvrir votre profil HOGNET.';
	@override String get quickUnlockStoreReason => 'Authentifiez-vous pour activer le déverrouillage rapide pour HOGNET.';
	@override String get quickUnlockPromptSubtitle => 'Utilisez cet appareil pour ouvrir votre profil local';
	@override String get refreshRelays => 'Actualiser les relais';
	@override String get refreshingNetworkNodes => 'Actualisation des nœuds réseau';
	@override String get refreshingRelays => 'Actualisation des relais';
	@override String get removeManually => 'Supprimer manuellement';
	@override String get removeAvatar => 'Supprimer l\'avatar';
	@override String get networkConnected => 'Connecté';
	@override String networkNodeAdded({required Object nodeId}) => 'Nœud réseau ajouté : ${nodeId}.';
	@override String get networkNodeEndpoint => 'Lien du nœud réseau';
	@override String get networkNoAvailablePath => 'Aucune connexion';
	@override String get networkNodes => 'Nœuds réseau';
	@override String get networkRecovering => 'Récupération';
	@override String get relayEndpoint => 'Endpoint du relais';
	@override String relayAdded({required Object relayId}) => 'Relais ajouté : ${relayId}.';
	@override String get relayPool => 'Pool de relais';
	@override String get relays => 'Relais';
	@override String get reply => 'Répondre';
	@override String get messageNotFound => 'Message introuvable';
	@override String reactionFailed({required Object error}) => 'Impossible d\'envoyer la réaction : ${error}';
	@override String get retry => 'Réessayer';
	@override String get russian => 'Русский';
	@override String get saveAs => 'Enregistrer sous';
	@override String get saveDisplayName => 'Enregistrer le nom affiché';
	@override String get saveExportFile => 'Enregistrer le fichier de profil';
	@override String get saveToDownloads => 'Enregistrer dans Téléchargements';
	@override String get search => 'Rechercher';
	@override String get searchMessages => 'Rechercher des messages';
	@override String get searchAllChats => 'Rechercher dans toutes les discussions';
	@override String get selectAContact => 'Sélectionnez un contact';
	@override String get sendTo => 'Envoyer à...';
	@override String get setAvatar => 'Choisir un avatar';
	@override String get security => 'Sécurité';
	@override String get settings => 'Paramètres';
	@override String get share => 'Partager';
	@override String get shareContact => 'Partager le contact';
	@override String get shareUnsupported => 'Ce contenu partagé n\'est pas pris en charge';
	@override String get contactCopied => 'Contact copié.';
	@override String get contactShared => 'Contact partagé.';
	@override String get messageCopied => 'Message copié.';
	@override String get messageEditFailed => 'Impossible de modifier le message';
	@override String get skipForNow => 'Ignorer pour l\'instant';
	@override String get unknown => 'Inconnu';
	@override String get unlockIdentity => 'Ouvrir le profil';
	@override String get userId => 'ID utilisateur';
	@override String get voiceLocked => 'Verrouillé';
	@override String get voiceReleaseToCancel => 'Relâchez pour annuler';
	@override String get voiceSlideToCancel => 'Faites glisser pour annuler';
	@override String get voiceSwipeUpToLock => 'Faites glisser vers le haut pour verrouiller';
	@override String get recordVideoHint => 'Maintenez pour enregistrer une vidéo. Touchez pour passer à l\'audio.';
	@override String get recordVoiceHint => 'Maintenez pour enregistrer un audio. Touchez pour passer à la vidéo.';
	@override String get writeMessage => 'Écrire un message...';
	@override String get appIntro => 'Il y a toujours un autre chemin.';
	@override String get addContactHelp => 'Collez une invitation ou un code de contact et vérifiez-le avant l\'ajout.';
	@override String get addNodeFromLinkOrQr => 'Ajouter un nœud depuis un lien ou un QR';
	@override String bootstrapHelp({required Object displayName}) => '${displayName}, choisissez une option : accepter une invitation d\'une personne de confiance ou ajouter un nœud réseau que vous exploitez.';
	@override String get createIdentityHelp => 'Le nom du profil est votre libellé visible. L\'ID utilisateur est généré depuis votre clé publique et ne peut pas être choisi.';
	@override String get importIdentityHelp => 'Choisissez une sauvegarde chiffrée du profil et saisissez la phrase secrète utilisée pour l\'exportation.';
	@override String get inviteShareHelp => 'Envoyez cette invitation sous forme de texte ou de QR à une personne de confiance.';
	@override String get contactShareHelp => 'Envoyez ce code de contact sous forme de texte ou de QR.';
	@override String get logoutTitle => 'Se déconnecter de cet appareil ?';
	@override String get logoutWarning => 'Cela supprime le profil chiffré local de cet appareil. Si vous n\'avez pas exporté ce profil, vous ne pourrez pas le restaurer.';
	@override String get noContactsHelp => 'Créez une invitation et envoyez-la sous forme de texte ou de QR à une personne de confiance.';
	@override String get noSearchResults => 'Aucun résultat';
	@override String get postCreateExportHelp => 'Enregistrez la sauvegarde chiffrée du profil dans un endroit sûr. Elle peut restaurer ce profil sur un autre appareil.';
	@override String get relayPoolHelp => 'Ajoutez des relais que vous exploitez ou recevez-les via des invitations de confiance.';
	@override String get settingsIdentitySubtitle => 'Nom du profil, clé publique, exportation';
	@override String get settingsInviteSubtitle => 'Code QR, texte d\'invitation, copier et partager';
	@override String get settingsLanguageSubtitle => '10 langues';
	@override String get settingsSecuritySubtitle => 'Déverrouillage rapide sur cet appareil';
	@override String get settingsStorageDataSubtitle => 'Téléchargements et limites automatiques';
	@override String get updateAvatar => 'Mettre à jour l\'avatar';
	@override String get unlockIdentityHelp => 'Cet appareil possède déjà un profil chiffré. Saisissez la phrase secrète pour l\'ouvrir.';
	@override String get storageAndData => 'Stockage et données';
	@override String get automaticFileDownloads => 'Téléchargements automatiques de fichiers';
	@override String get automaticFileDownloadsSubtitle => 'Télécharger automatiquement les fichiers prêts lorsqu\'ils respectent la limite de taille.';
	@override String get maximumAutomaticDownloadSize => 'Taille maximale de téléchargement automatique';
	@override String get maximumAutomaticDownloadSizeSubtitle => 'Les fichiers au-dessus de cette taille restent prêts jusqu\'à leur téléchargement manuel.';
	@override String get downloadFolder => 'Dossier de téléchargement';
	@override String get useDefaultFolder => 'Utiliser le dossier par défaut';
	@override String get megabytesShort => 'Mo';
	@override String get iHaveInvite => 'J\'ai une invitation';
	@override String get iHaveNetworkNode => 'J\'ai un nœud réseau';
	@override String get iRunRelay => 'J\'exploite un relais';
	@override String expires({required Object value}) => 'Valide jusqu\'au : ${value}';
	@override String contactShareHeading({required Object displayName}) => 'Partager ${displayName}';
	@override String contactAdded({required Object displayName}) => 'Contact ajouté : ${displayName}.';
	@override String get displayNameUpdated => 'Nom affiché mis à jour.';
	@override String get exportFileNotSaved => 'Fichier de profil non enregistré';
	@override String get exportFileSaved => 'Fichier de profil enregistré';
	@override String fileSavedTo({required Object path}) => 'Fichier enregistré dans ${path}.';
	@override String get senderUploadingFile => 'L\'expéditeur téléverse le fichier';
	@override String inviteAccepted({required Object userId, required Object relayCount}) => 'Invitation acceptée de ${userId} ; ${relayCount} importés.';
	@override String get noOtherContactsToShare => 'Aucun autre contact à partager.';
	@override String get postCreateExportStatus => 'Enregistrez un fichier d\'exportation du profil pour pouvoir le restaurer plus tard.';
	@override String sharedContactWith({required Object contact, required Object recipient}) => '${contact} partagé avec ${recipient}.';
	@override String relayHints({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('fr'))(n,
		one: '1 indice de relais',
		other: '${n} indices de relais',
	);
	@override String relayImported({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('fr'))(n,
		one: '1 relais',
		other: '${n} relais',
	);
	@override String relaySubtitle({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('fr'))(n,
		one: '1 relais dans le pool',
		other: '${n} relais dans le pool',
	);
	@override String sharedBy({required Object introducer}) => 'Partagé par ${introducer}';
	@override String get showInFolder => 'Afficher dans le dossier';
	@override String get typeToSearch => 'Tapez pour rechercher...';
	@override String get you => 'Vous';
	@override String voiceMessagePreview({required Object duration}) => 'Message vocal (${duration})';
	@override String offeredVoiceMessagePreview({required Object name, required Object duration}) => '${name} a proposé un message vocal (${duration})';
	@override String videoMessagePreview({required Object duration}) => 'Message vidéo (${duration})';
	@override String offeredVideoMessagePreview({required Object name, required Object duration}) => '${name} a proposé un message vidéo (${duration})';
}
