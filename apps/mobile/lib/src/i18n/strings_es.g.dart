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
class TranslationsEs extends Translations with BaseTranslations<AppLocale, Translations> {
	/// You can call this constructor and build your own translation instance of this locale.
	/// Constructing via the enum [AppLocale.build] is preferred.
	TranslationsEs({Map<String, Node>? overrides, PluralResolver? cardinalResolver, PluralResolver? ordinalResolver, TranslationMetadata<AppLocale, Translations>? meta})
		: assert(overrides == null, 'Set "translation_overrides: true" in order to enable this feature.'),
		  $meta = meta ?? TranslationMetadata(
		    locale: AppLocale.es,
		    overrides: overrides ?? {},
		    cardinalResolver: cardinalResolver,
		    ordinalResolver: ordinalResolver,
		  ),
		  super(cardinalResolver: cardinalResolver, ordinalResolver: ordinalResolver);

	/// Metadata for the translations of <es>.
	@override final TranslationMetadata<AppLocale, Translations> $meta;

	late final TranslationsEs _root = this; // ignore: unused_field

	@override
	TranslationsEs $copyWith({TranslationMetadata<AppLocale, Translations>? meta}) => TranslationsEs(meta: meta ?? this.$meta);

	// Translations
	@override String get addContact => 'Añadir contacto';
	@override String get addRelay => 'Añadir relay';
	@override String get alreadyAdded => 'Ya añadido';
	@override String get attach => 'Adjuntar';
	@override String get back => 'Atrás';
	@override String get backgroundConnection => 'Conexión en segundo plano';
	@override String get backgroundConnectionAndroidOnly => 'Servicio en primer plano de Android; no disponible en esta plataforma.';
	@override String backgroundConnectionFailed({required Object error}) => 'Error en la conexión en segundo plano: ${error}';
	@override String get backgroundConnectionSubtitle => 'Mantener HOGNET esperando mensajes nuevos mientras la app está en segundo plano.';
	@override String get backupProfile => 'Crear copia de seguridad del perfil';
	@override String get backupIncludeMessages => 'Incluir chats';
	@override String get backupIncludeMedia => 'Incluir archivos multimedia';
	@override String get backupPassphraseHelp => 'Cifrado con la frase de acceso de este perfil.';
	@override String get backupSaved => 'Copia de seguridad guardada.';
	@override String get calling => 'Llamando';
	@override String get voiceCall => 'Llamada de voz';
	@override String get connectedCall => 'Conectado';
	@override String get incomingVoiceCall => 'Llamada de voz entrante';
	@override String get tryingAnotherRoute => 'Probando otra ruta';
	@override String get couldNotConnectCall => 'No se pudo conectar la llamada';
	@override String get callEnded => 'Llamada finalizada';
	@override String get audioInputDevices => 'Dispositivos de entrada';
	@override String get audioOutputDevices => 'Dispositivos de salida';
	@override String get audioOutputUnavailable => 'Selección de salida no disponible';
	@override String get missedVoiceCall => 'Llamada de voz perdida';
	@override String get declinedVoiceCall => 'Llamada de voz rechazada';
	@override String get outgoingVoiceCallNoAnswer => 'Sin respuesta';
	@override String get completedVoiceCall => 'Llamada de voz';
	@override String get muteCall => 'Silenciar';
	@override String get speakerCall => 'Altavoz';
	@override String get hangUpCall => 'Colgar';
	@override String get acceptCall => 'Aceptar';
	@override String get declineCall => 'Rechazar';
	@override String get minimizeCall => 'Minimizar llamada';
	@override String get callQualityGood => 'Buena conexión';
	@override String get callQualityFair => 'Conexión inestable';
	@override String get callQualityPoor => 'Mala conexión';
	@override String get cancel => 'Cancelar';
	@override String get clearAvatar => 'Borrar avatar';
	@override String get chatPickerSearch => 'Buscar chats';
	@override String get checking => 'Comprobando';
	@override String get checkingNetworkNodes => 'Comprobando nodos de red';
	@override String get checkingRelays => 'Comprobando relays';
	@override String get checkStatus => 'Comprobar estado';
	@override String get chooseIdentityFile => 'Elegir archivo de perfil';
	@override String get chooseAnotherFile => 'Elegir otro archivo';
	@override String get chooseIdentityFileFirst => 'Elige primero un archivo de perfil';
	@override String get copy => 'Copiar';
	@override String get createIdentity => 'Crear perfil';
	@override String get createInvite => 'Crear invitación';
	@override String get createNewIdentity => 'Crear perfil nuevo';
	@override String get confirmPassphrase => 'Confirmar frase de acceso';
	@override String get contact => 'Contacto';
	@override String get displayName => 'Nombre visible';
	@override String get document => 'Documento';
	@override String get encryptionKey => 'Clave de cifrado';
	@override String get english => 'English';
	@override String get spanish => 'Español';
	@override String get portuguese => 'Português';
	@override String get indonesian => 'Bahasa Indonesia';
	@override String get french => 'Français';
	@override String get german => 'Deutsch';
	@override String get turkish => 'Türkçe';
	@override String get ukrainian => 'Українська';
	@override String get chineseSimplified => '简体中文';
	@override String get expired => 'Caducado';
	@override String get exportIdentity => 'Exportar perfil';
	@override String get editMessage => 'Editar';
	@override String get editingMessage => 'Editando mensaje';
	@override String get editedMessageMarker => 'editado';
	@override String get deleteMessage => 'Eliminar';
	@override String get deleteMessageQuestion => '¿Quieres eliminar este mensaje?';
	@override String alsoDeleteForContact({required Object name}) => 'Eliminar también para ${name}';
	@override String get messageDeleteFailed => 'No se pudo eliminar el mensaje';
	@override String get forward => 'Reenviar';
	@override String get forwardFileUnavailable => 'Descarga el archivo antes de reenviarlo.';
	@override String get forwardTo => 'Reenviar a...';
	@override String forwardedFrom({required Object author}) => 'Reenviado por ${author}';
	@override String get identity => 'Perfil';
	@override String get identityCreated => 'Perfil creado';
	@override String get identityFileSelected => 'Archivo de perfil seleccionado';
	@override String get identityRemoved => 'Perfil eliminado de este dispositivo.';
	@override String get importFromFile => 'Importar desde archivo';
	@override String get importBackup => 'Importar copia completa';
	@override String get importIdentity => 'Importar perfil';
	@override String get invalid => 'No válido';
	@override String get invite => 'Invitación';
	@override String get inviteCode => 'Código de invitación';
	@override String get inviteSomeone => 'Invitar a alguien';
	@override String get inviteCopied => 'Invitación copiada.';
	@override String get inviteCreated => 'Invitación creada.';
	@override String get inviteShared => 'Invitación compartida.';
	@override String get inviteOrContactCode => 'Código de invitación o contacto';
	@override String get joinHognet => 'Unirse a HOGNET';
	@override String get language => 'Idioma';
	@override String lastSeenAt({required Object time}) => 'Visto por última vez a las ${time}';
	@override String get loadingContact => 'Cargando contacto...';
	@override String get logout => 'Cerrar sesión';
	@override String get menu => 'Menú';
	@override String get minimizeToTrayOnClose => 'Minimizar a la bandeja al cerrar';
	@override String get minimizeToTrayOnCloseSubtitle => 'Mantener HOGNET en ejecución cuando se cierra la ventana de escritorio.';
	@override String get nightMode => 'Modo nocturno';
	@override String get noContacts => 'Sin contactos';
	@override String get noContactsYet => 'Aún no hay contactos';
	@override String get noEndpoint => 'Sin endpoint';
	@override String newMessages({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('es'))(n,
		one: '1 mensaje nuevo',
		other: '${n} mensajes nuevos',
	);
	@override String get noMessagesYet => 'Aún no hay mensajes';
	@override String get noNetworkNodesYet => 'Aún no hay nodos de red';
	@override String get noRelaysYet => 'Aún no hay relays';
	@override String get offline => 'Sin conexión';
	@override String get online => 'En línea';
	@override String get passphrase => 'Frase de acceso';
	@override String get passphraseForExport => 'Frase de acceso para exportar';
	@override String get passphrasesDoNotMatch => 'Las frases de acceso no coinciden.';
	@override String get photoOrVideo => 'Foto o video';
	@override String get preview => 'Vista previa';
	@override String get publicKey => 'Clave pública';
	@override String get quickUnlock => 'Desbloqueo rápido';
	@override String get quickUnlockHelp => 'Usa la huella, Face ID o el código del dispositivo para abrir este perfil local.';
	@override String get enableQuickUnlock => 'Activar desbloqueo rápido';
	@override String get disableQuickUnlock => 'Desactivar desbloqueo rápido';
	@override String get openWithQuickUnlock => 'Abrir con desbloqueo rápido';
	@override String get quickUnlockEnabled => 'Desbloqueo rápido activado.';
	@override String get quickUnlockDisabled => 'Desbloqueo rápido desactivado.';
	@override String get quickUnlockUnavailable => 'El desbloqueo rápido no está disponible en este dispositivo.';
	@override String get quickUnlockInvalidPassphrase => 'Frase de acceso no válida.';
	@override String get quickUnlockReset => 'El desbloqueo rápido se restableció. Introduce tu frase de acceso.';
	@override String get quickUnlockCanceled => 'Desbloqueo rápido cancelado.';
	@override String get quickUnlockEnablePromptTitle => '¿Activar desbloqueo rápido?';
	@override String get quickUnlockEnablePromptBody => 'HOGNET puede guardar la frase de acceso de este perfil en el almacenamiento seguro protegido por este dispositivo.';
	@override String get quickUnlockPassphraseRequired => 'Introduce tu frase de acceso para activar el desbloqueo rápido.';
	@override String get quickUnlockAuthenticateReason => 'Autentícate para abrir tu perfil de HOGNET.';
	@override String get quickUnlockStoreReason => 'Autentícate para activar el desbloqueo rápido para HOGNET.';
	@override String get quickUnlockPromptSubtitle => 'Usa este dispositivo para abrir tu perfil local';
	@override String get refreshRelays => 'Actualizar relays';
	@override String get refreshingNetworkNodes => 'Actualizando nodos de red';
	@override String get refreshingRelays => 'Actualizando relays';
	@override String get removeManually => 'Eliminar manualmente';
	@override String get removeAvatar => 'Eliminar avatar';
	@override String get networkConnected => 'Conectado';
	@override String networkNodeAdded({required Object nodeId}) => 'Nodo de red añadido: ${nodeId}.';
	@override String get networkNodeEndpoint => 'Enlace de nodo de red';
	@override String get networkNoAvailablePath => 'Sin conexión';
	@override String get networkNodes => 'Nodos de red';
	@override String get networkRecovering => 'Recuperando';
	@override String get relayEndpoint => 'Endpoint del relay';
	@override String relayAdded({required Object relayId}) => 'Relay añadido: ${relayId}.';
	@override String get relayPool => 'Pool de relays';
	@override String get relays => 'Relays';
	@override String get reply => 'Responder';
	@override String get messageNotFound => 'Mensaje no encontrado';
	@override String reactionFailed({required Object error}) => 'No se pudo enviar la reacción: ${error}';
	@override String get retry => 'Reintentar';
	@override String get russian => 'Русский';
	@override String get saveAs => 'Guardar como';
	@override String get saveDisplayName => 'Guardar nombre visible';
	@override String get saveExportFile => 'Guardar archivo de perfil';
	@override String get saveToDownloads => 'Guardar en Descargas';
	@override String get search => 'Buscar';
	@override String get searchMessages => 'Buscar mensajes';
	@override String get searchAllChats => 'Buscar en todos los chats';
	@override String get selectAContact => 'Selecciona un contacto';
	@override String get sendTo => 'Enviar a...';
	@override String get setAvatar => 'Elegir avatar';
	@override String get security => 'Seguridad';
	@override String get settings => 'Ajustes';
	@override String get share => 'Compartir';
	@override String get shareContact => 'Compartir contacto';
	@override String get shareUnsupported => 'Este contenido compartido no es compatible';
	@override String get contactCopied => 'Contacto copiado.';
	@override String get contactShared => 'Contacto compartido.';
	@override String get messageCopied => 'Mensaje copiado.';
	@override String get messageEditFailed => 'No se pudo editar el mensaje';
	@override String get skipForNow => 'Omitir por ahora';
	@override String get unknown => 'Desconocido';
	@override String get unlockIdentity => 'Abrir perfil';
	@override String get userId => 'ID de usuario';
	@override String get voiceLocked => 'Bloqueado';
	@override String get voiceReleaseToCancel => 'Suelta para cancelar';
	@override String get voiceSlideToCancel => 'Desliza para cancelar';
	@override String get voiceSwipeUpToLock => 'Desliza hacia arriba para bloquear';
	@override String get recordVideoHint => 'Mantén pulsado para grabar video. Toca para cambiar a audio.';
	@override String get recordVoiceHint => 'Mantén pulsado para grabar audio. Toca para cambiar a video.';
	@override String get writeMessage => 'Escribe un mensaje...';
	@override String get appIntro => 'Siempre hay otro camino.';
	@override String get addContactHelp => 'Pega una invitación o código de contacto y revísalo antes de añadirlo.';
	@override String get addNodeFromLinkOrQr => 'Añadir nodo desde enlace o QR';
	@override String bootstrapHelp({required Object displayName}) => '${displayName}, elige una opción: aceptar una invitación de alguien de confianza o añadir un nodo de red que operes.';
	@override String get createIdentityHelp => 'El nombre de perfil es tu etiqueta visible. El ID de usuario se genera desde tu clave pública y no se puede elegir.';
	@override String get importIdentityHelp => 'Elige una copia de seguridad cifrada del perfil e introduce la frase de acceso usada para exportarla.';
	@override String get inviteShareHelp => 'Envía esta invitación como texto o QR a alguien de confianza.';
	@override String get contactShareHelp => 'Envía este código de contacto como texto o QR.';
	@override String get logoutTitle => '¿Cerrar sesión en este dispositivo?';
	@override String get logoutWarning => 'Esto elimina el perfil cifrado local de este dispositivo. Si no has exportado este perfil, no podrás restaurarlo.';
	@override String get noContactsHelp => 'Crea una invitación y envíala como texto o QR a alguien de confianza.';
	@override String get noSearchResults => 'Sin resultados';
	@override String get postCreateExportHelp => 'Guarda la copia de seguridad cifrada del perfil en un lugar seguro. Puede restaurar este perfil en otro dispositivo.';
	@override String get relayPoolHelp => 'Añade relays que operes o recíbelos mediante invitaciones de confianza.';
	@override String get settingsIdentitySubtitle => 'Nombre de perfil, clave pública, exportación';
	@override String get settingsInviteSubtitle => 'Código QR, texto de invitación, copiar y compartir';
	@override String get settingsLanguageSubtitle => '10 idiomas';
	@override String get settingsSecuritySubtitle => 'Desbloqueo rápido en este dispositivo';
	@override String get settingsStorageDataSubtitle => 'Descargas y límites automáticos';
	@override String get updateAvatar => 'Actualizar avatar';
	@override String get unlockIdentityHelp => 'Este dispositivo ya tiene un perfil cifrado. Introduce la frase de acceso para abrirlo.';
	@override String get storageAndData => 'Almacenamiento y datos';
	@override String get automaticFileDownloads => 'Descargas automáticas de archivos';
	@override String get automaticFileDownloadsSubtitle => 'Descargar automáticamente los archivos listos cuando estén dentro del límite de tamaño.';
	@override String get maximumAutomaticDownloadSize => 'Tamaño máximo de descarga automática';
	@override String get maximumAutomaticDownloadSizeSubtitle => 'Los archivos por encima de este tamaño quedan listos hasta que los descargues manualmente.';
	@override String get downloadFolder => 'Carpeta de descarga';
	@override String get useDefaultFolder => 'Usar carpeta predeterminada';
	@override String get megabytesShort => 'MB';
	@override String get iHaveInvite => 'Tengo una invitación';
	@override String get iHaveNetworkNode => 'Tengo un nodo de red';
	@override String get iRunRelay => 'Opero un relay';
	@override String expires({required Object value}) => 'Válido hasta: ${value}';
	@override String contactShareHeading({required Object displayName}) => 'Compartir ${displayName}';
	@override String contactAdded({required Object displayName}) => 'Contacto añadido: ${displayName}.';
	@override String get displayNameUpdated => 'Nombre visible actualizado.';
	@override String get exportFileNotSaved => 'Archivo de perfil no guardado';
	@override String get exportFileSaved => 'Archivo de perfil guardado';
	@override String fileSavedTo({required Object path}) => 'Archivo guardado en ${path}.';
	@override String get senderUploadingFile => 'El remitente está subiendo el archivo';
	@override String inviteAccepted({required Object userId, required Object relayCount}) => 'Invitación aceptada de ${userId}; ${relayCount} importados.';
	@override String get noOtherContactsToShare => 'No hay otros contactos para compartir.';
	@override String get postCreateExportStatus => 'Guarda un archivo de exportación del perfil para poder restaurarlo más tarde.';
	@override String sharedContactWith({required Object contact, required Object recipient}) => '${contact} compartido con ${recipient}.';
	@override String relayHints({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('es'))(n,
		one: '1 pista de relay',
		other: '${n} pistas de relay',
	);
	@override String relayImported({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('es'))(n,
		one: '1 relay',
		other: '${n} relays',
	);
	@override String relaySubtitle({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('es'))(n,
		one: '1 relay en el pool',
		other: '${n} relays en el pool',
	);
	@override String sharedBy({required Object introducer}) => 'Compartido por ${introducer}';
	@override String get showInFolder => 'Mostrar en carpeta';
	@override String get typeToSearch => 'Escribe para buscar...';
	@override String get you => 'Tú';
	@override String voiceMessagePreview({required Object duration}) => 'Mensaje de voz (${duration})';
	@override String offeredVoiceMessagePreview({required Object name, required Object duration}) => '${name} ofreció un mensaje de voz (${duration})';
	@override String videoMessagePreview({required Object duration}) => 'Mensaje de video (${duration})';
	@override String offeredVideoMessagePreview({required Object name, required Object duration}) => '${name} ofreció un mensaje de video (${duration})';
}
