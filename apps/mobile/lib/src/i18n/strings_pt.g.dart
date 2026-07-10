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
class TranslationsPt extends Translations with BaseTranslations<AppLocale, Translations> {
	/// You can call this constructor and build your own translation instance of this locale.
	/// Constructing via the enum [AppLocale.build] is preferred.
	TranslationsPt({Map<String, Node>? overrides, PluralResolver? cardinalResolver, PluralResolver? ordinalResolver, TranslationMetadata<AppLocale, Translations>? meta})
		: assert(overrides == null, 'Set "translation_overrides: true" in order to enable this feature.'),
		  $meta = meta ?? TranslationMetadata(
		    locale: AppLocale.pt,
		    overrides: overrides ?? {},
		    cardinalResolver: cardinalResolver,
		    ordinalResolver: ordinalResolver,
		  ),
		  super(cardinalResolver: cardinalResolver, ordinalResolver: ordinalResolver);

	/// Metadata for the translations of <pt>.
	@override final TranslationMetadata<AppLocale, Translations> $meta;

	late final TranslationsPt _root = this; // ignore: unused_field

	@override
	TranslationsPt $copyWith({TranslationMetadata<AppLocale, Translations>? meta}) => TranslationsPt(meta: meta ?? this.$meta);

	// Translations
	@override String get addContact => 'Adicionar contacto';
	@override String get addRelay => 'Adicionar relay';
	@override String get alreadyAdded => 'Já adicionado';
	@override String get attach => 'Anexar';
	@override String get back => 'Voltar';
	@override String get backgroundConnection => 'Ligação em segundo plano';
	@override String get backgroundConnectionAndroidOnly => 'Serviço em primeiro plano do Android; indisponível nesta plataforma.';
	@override String backgroundConnectionFailed({required Object error}) => 'Falha na ligação em segundo plano: ${error}';
	@override String get backgroundConnectionSubtitle => 'Manter o HOGNET à espera de novas mensagens enquanto a app está em segundo plano.';
	@override String get backupProfile => 'Criar cópia de segurança do perfil';
	@override String get backupIncludeMessages => 'Incluir conversas';
	@override String get backupIncludeMedia => 'Incluir ficheiros multimédia';
	@override String get backupPassphraseHelp => 'Cifrado com a frase-passe deste perfil.';
	@override String get backupSaved => 'Cópia de segurança guardada.';
	@override String get calling => 'A chamar';
	@override String get voiceCall => 'Chamada de voz';
	@override String get connectedCall => 'Ligado';
	@override String get incomingVoiceCall => 'Chamada de voz recebida';
	@override String get tryingAnotherRoute => 'A tentar outra rota';
	@override String get couldNotConnectCall => 'Não foi possível ligar a chamada';
	@override String get callEnded => 'Chamada terminada';
	@override String get audioInputDevices => 'Dispositivos de entrada';
	@override String get audioOutputDevices => 'Dispositivos de saída';
	@override String get audioOutputUnavailable => 'Seleção de saída indisponível';
	@override String get missedVoiceCall => 'Chamada de voz perdida';
	@override String get declinedVoiceCall => 'Chamada de voz recusada';
	@override String get outgoingVoiceCallNoAnswer => 'Sem resposta';
	@override String get completedVoiceCall => 'Chamada de voz';
	@override String get muteCall => 'Silenciar';
	@override String get speakerCall => 'Altifalante';
	@override String get hangUpCall => 'Desligar';
	@override String get acceptCall => 'Atender';
	@override String get declineCall => 'Recusar';
	@override String get minimizeCall => 'Minimizar chamada';
	@override String get callQualityGood => 'Boa ligação';
	@override String get callQualityFair => 'Ligação instável';
	@override String get callQualityPoor => 'Má ligação';
	@override String get cancel => 'Cancelar';
	@override String get clearAvatar => 'Limpar avatar';
	@override String get chatPickerSearch => 'Pesquisar conversas';
	@override String get checking => 'A verificar';
	@override String get checkingNetworkNodes => 'A verificar nós de rede';
	@override String get checkingRelays => 'A verificar relays';
	@override String get checkStatus => 'Verificar estado';
	@override String get chooseIdentityFile => 'Escolher ficheiro de perfil';
	@override String get chooseAnotherFile => 'Escolher outro ficheiro';
	@override String get chooseIdentityFileFirst => 'Escolhe primeiro um ficheiro de perfil';
	@override String get copy => 'Copiar';
	@override String get createIdentity => 'Criar perfil';
	@override String get createInvite => 'Criar convite';
	@override String get createNewIdentity => 'Criar novo perfil';
	@override String get confirmPassphrase => 'Confirmar frase-passe';
	@override String get contact => 'Contacto';
	@override String get displayName => 'Nome visível';
	@override String get document => 'Documento';
	@override String get encryptionKey => 'Chave de cifragem';
	@override String get english => 'English';
	@override String get spanish => 'Español';
	@override String get portuguese => 'Português';
	@override String get indonesian => 'Bahasa Indonesia';
	@override String get french => 'Français';
	@override String get german => 'Deutsch';
	@override String get turkish => 'Türkçe';
	@override String get ukrainian => 'Українська';
	@override String get chineseSimplified => '简体中文';
	@override String get expired => 'Expirado';
	@override String get exportIdentity => 'Exportar perfil';
	@override String get editMessage => 'Editar';
	@override String get editingMessage => 'A editar mensagem';
	@override String get editedMessageMarker => 'editado';
	@override String get deleteMessage => 'Eliminar';
	@override String get deleteMessageQuestion => 'Queres eliminar esta mensagem?';
	@override String alsoDeleteForContact({required Object name}) => 'Eliminar também para ${name}';
	@override String get messageDeleteFailed => 'Não foi possível eliminar a mensagem';
	@override String get forward => 'Reencaminhar';
	@override String get forwardFileUnavailable => 'Descarrega o ficheiro antes de o reencaminhar.';
	@override String get forwardTo => 'Reencaminhar para...';
	@override String forwardedFrom({required Object author}) => 'Reencaminhado por ${author}';
	@override String get identity => 'Perfil';
	@override String get identityCreated => 'Perfil criado';
	@override String get identityFileSelected => 'Ficheiro de perfil selecionado';
	@override String get identityRemoved => 'Perfil removido deste dispositivo.';
	@override String get importFromFile => 'Importar de ficheiro';
	@override String get importBackup => 'Importar cópia completa';
	@override String get importIdentity => 'Importar perfil';
	@override String get invalid => 'Inválido';
	@override String get invite => 'Convite';
	@override String get inviteCode => 'Código de convite';
	@override String get inviteSomeone => 'Convidar alguém';
	@override String get inviteCopied => 'Convite copiado.';
	@override String get inviteCreated => 'Convite criado.';
	@override String get inviteShared => 'Convite partilhado.';
	@override String get inviteOrContactCode => 'Código de convite ou contacto';
	@override String get joinHognet => 'Entrar no HOGNET';
	@override String get language => 'Idioma';
	@override String lastSeenAt({required Object time}) => 'Visto pela última vez às ${time}';
	@override String get loadingContact => 'A carregar contacto...';
	@override String get logout => 'Terminar sessão';
	@override String get menu => 'Menu';
	@override String get minimizeToTrayOnClose => 'Minimizar para a bandeja ao fechar';
	@override String get minimizeToTrayOnCloseSubtitle => 'Manter o HOGNET em execução quando a janela de ambiente de trabalho é fechada.';
	@override String get nightMode => 'Modo noturno';
	@override String get noContacts => 'Sem contactos';
	@override String get noContactsYet => 'Ainda não há contactos';
	@override String get noEndpoint => 'Sem endpoint';
	@override String newMessages({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('pt'))(n,
		one: '1 nova mensagem',
		other: '${n} novas mensagens',
	);
	@override String get noMessagesYet => 'Ainda não há mensagens';
	@override String get noNetworkNodesYet => 'Ainda não há nós de rede';
	@override String get noRelaysYet => 'Ainda não há relays';
	@override String get offline => 'Offline';
	@override String get online => 'Online';
	@override String get passphrase => 'Frase-passe';
	@override String get passphraseForExport => 'Frase-passe para exportação';
	@override String get passphrasesDoNotMatch => 'As frases-passe não coincidem.';
	@override String get photoOrVideo => 'Foto ou vídeo';
	@override String get preview => 'Pré-visualização';
	@override String get publicKey => 'Chave pública';
	@override String get quickUnlock => 'Desbloqueio rápido';
	@override String get quickUnlockHelp => 'Usa impressão digital, Face ID ou o código do dispositivo para abrir este perfil local.';
	@override String get enableQuickUnlock => 'Ativar desbloqueio rápido';
	@override String get disableQuickUnlock => 'Desativar desbloqueio rápido';
	@override String get openWithQuickUnlock => 'Abrir com desbloqueio rápido';
	@override String get quickUnlockEnabled => 'Desbloqueio rápido ativado.';
	@override String get quickUnlockDisabled => 'Desbloqueio rápido desativado.';
	@override String get quickUnlockUnavailable => 'O desbloqueio rápido está indisponível neste dispositivo.';
	@override String get quickUnlockInvalidPassphrase => 'Frase-passe inválida.';
	@override String get quickUnlockReset => 'O desbloqueio rápido foi reposto. Introduz a tua frase-passe.';
	@override String get quickUnlockCanceled => 'Desbloqueio rápido cancelado.';
	@override String get quickUnlockEnablePromptTitle => 'Ativar desbloqueio rápido?';
	@override String get quickUnlockEnablePromptBody => 'O HOGNET pode guardar a frase-passe deste perfil em armazenamento seguro protegido por este dispositivo.';
	@override String get quickUnlockPassphraseRequired => 'Introduz a tua frase-passe para ativar o desbloqueio rápido.';
	@override String get quickUnlockAuthenticateReason => 'Autentica-te para abrir o teu perfil HOGNET.';
	@override String get quickUnlockStoreReason => 'Autentica-te para ativar o desbloqueio rápido para o HOGNET.';
	@override String get quickUnlockPromptSubtitle => 'Usa este dispositivo para abrir o teu perfil local';
	@override String get refreshRelays => 'Atualizar relays';
	@override String get refreshingNetworkNodes => 'A atualizar nós de rede';
	@override String get refreshingRelays => 'A atualizar relays';
	@override String get removeManually => 'Remover manualmente';
	@override String get removeAvatar => 'Remover avatar';
	@override String get networkConnected => 'Ligado';
	@override String networkNodeAdded({required Object nodeId}) => 'Nó de rede adicionado: ${nodeId}.';
	@override String get networkNodeEndpoint => 'Ligação do nó de rede';
	@override String get networkNoAvailablePath => 'Sem ligação';
	@override String get networkNodes => 'Nós de rede';
	@override String get networkRecovering => 'A recuperar';
	@override String get relayEndpoint => 'Endpoint do relay';
	@override String relayAdded({required Object relayId}) => 'Relay adicionado: ${relayId}.';
	@override String get relayPool => 'Pool de relays';
	@override String get relays => 'Relays';
	@override String get reply => 'Responder';
	@override String get messageNotFound => 'Mensagem não encontrada';
	@override String reactionFailed({required Object error}) => 'Não foi possível enviar a reação: ${error}';
	@override String get retry => 'Tentar novamente';
	@override String get russian => 'Русский';
	@override String get saveAs => 'Guardar como';
	@override String get saveDisplayName => 'Guardar nome visível';
	@override String get saveExportFile => 'Guardar ficheiro de perfil';
	@override String get saveToDownloads => 'Guardar em Transferências';
	@override String get search => 'Pesquisar';
	@override String get searchMessages => 'Pesquisar mensagens';
	@override String get searchAllChats => 'Pesquisar em todas as conversas';
	@override String get selectAContact => 'Seleciona um contacto';
	@override String get sendTo => 'Enviar para...';
	@override String get setAvatar => 'Escolher avatar';
	@override String get security => 'Segurança';
	@override String get settings => 'Definições';
	@override String get share => 'Partilhar';
	@override String get shareContact => 'Partilhar contacto';
	@override String get shareUnsupported => 'Este conteúdo partilhado não é suportado';
	@override String get contactCopied => 'Contacto copiado.';
	@override String get contactShared => 'Contacto partilhado.';
	@override String get messageCopied => 'Mensagem copiada.';
	@override String get messageEditFailed => 'Não foi possível editar a mensagem';
	@override String get skipForNow => 'Ignorar por agora';
	@override String get unknown => 'Desconhecido';
	@override String get unlockIdentity => 'Abrir perfil';
	@override String get userId => 'ID de utilizador';
	@override String get voiceLocked => 'Bloqueado';
	@override String get voiceReleaseToCancel => 'Solta para cancelar';
	@override String get voiceSlideToCancel => 'Desliza para cancelar';
	@override String get voiceSwipeUpToLock => 'Desliza para cima para bloquear';
	@override String get recordVideoHint => 'Mantém premido para gravar vídeo. Toca para mudar para áudio.';
	@override String get recordVoiceHint => 'Mantém premido para gravar áudio. Toca para mudar para vídeo.';
	@override String get writeMessage => 'Escreve uma mensagem...';
	@override String get appIntro => 'Há sempre outro caminho.';
	@override String get addContactHelp => 'Cola um convite ou código de contacto e revê-o antes de adicionar.';
	@override String get addNodeFromLinkOrQr => 'Adicionar nó a partir de ligação ou QR';
	@override String bootstrapHelp({required Object displayName}) => '${displayName}, escolhe uma opção: aceitar um convite de alguém de confiança ou adicionar um nó de rede que operes.';
	@override String get createIdentityHelp => 'O nome do perfil é a tua etiqueta visível. O ID de utilizador é gerado a partir da tua chave pública e não pode ser escolhido.';
	@override String get importIdentityHelp => 'Escolhe uma cópia cifrada do perfil e introduz a frase-passe usada na exportação.';
	@override String get inviteShareHelp => 'Envia este convite como texto ou QR a alguém em quem confias.';
	@override String get contactShareHelp => 'Envia este código de contacto como texto ou QR.';
	@override String get logoutTitle => 'Terminar sessão neste dispositivo?';
	@override String get logoutWarning => 'Isto remove o perfil cifrado local deste dispositivo. Se não exportaste este perfil, não o poderás restaurar.';
	@override String get noContactsHelp => 'Cria um convite e envia-o como texto ou QR a alguém em quem confias.';
	@override String get noSearchResults => 'Sem resultados';
	@override String get postCreateExportHelp => 'Guarda a cópia cifrada do perfil num local seguro. Ela pode restaurar este perfil noutro dispositivo.';
	@override String get relayPoolHelp => 'Adiciona relays que operes ou recebe-os através de convites de confiança.';
	@override String get settingsIdentitySubtitle => 'Nome do perfil, chave pública, exportação';
	@override String get settingsInviteSubtitle => 'Código QR, texto do convite, copiar e partilhar';
	@override String get settingsLanguageSubtitle => '10 idiomas';
	@override String get settingsSecuritySubtitle => 'Desbloqueio rápido neste dispositivo';
	@override String get settingsStorageDataSubtitle => 'Transferências e limites automáticos';
	@override String get updateAvatar => 'Atualizar avatar';
	@override String get unlockIdentityHelp => 'Este dispositivo já tem um perfil cifrado. Introduz a frase-passe para o abrir.';
	@override String get storageAndData => 'Armazenamento e dados';
	@override String get automaticFileDownloads => 'Transferências automáticas de ficheiros';
	@override String get automaticFileDownloadsSubtitle => 'Transferir automaticamente ficheiros prontos quando estiverem dentro do limite de tamanho.';
	@override String get maximumAutomaticDownloadSize => 'Tamanho máximo de transferência automática';
	@override String get maximumAutomaticDownloadSizeSubtitle => 'Ficheiros acima deste tamanho ficam prontos até os transferires manualmente.';
	@override String get downloadFolder => 'Pasta de transferências';
	@override String get useDefaultFolder => 'Usar pasta predefinida';
	@override String get megabytesShort => 'MB';
	@override String get iHaveInvite => 'Tenho um convite';
	@override String get iHaveNetworkNode => 'Tenho um nó de rede';
	@override String get iRunRelay => 'Opero um relay';
	@override String expires({required Object value}) => 'Válido até: ${value}';
	@override String contactShareHeading({required Object displayName}) => 'Partilhar ${displayName}';
	@override String contactAdded({required Object displayName}) => 'Contacto adicionado: ${displayName}.';
	@override String get displayNameUpdated => 'Nome visível atualizado.';
	@override String get exportFileNotSaved => 'Ficheiro de perfil não guardado';
	@override String get exportFileSaved => 'Ficheiro de perfil guardado';
	@override String fileSavedTo({required Object path}) => 'Ficheiro guardado em ${path}.';
	@override String get senderUploadingFile => 'O remetente está a carregar o ficheiro';
	@override String inviteAccepted({required Object userId, required Object relayCount}) => 'Convite aceite de ${userId}; ${relayCount} importados.';
	@override String get noOtherContactsToShare => 'Não há outros contactos para partilhar.';
	@override String get postCreateExportStatus => 'Guarda um ficheiro de exportação do perfil para o poderes restaurar mais tarde.';
	@override String sharedContactWith({required Object contact, required Object recipient}) => '${contact} partilhado com ${recipient}.';
	@override String relayHints({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('pt'))(n,
		one: '1 dica de relay',
		other: '${n} dicas de relay',
	);
	@override String relayImported({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('pt'))(n,
		one: '1 relay',
		other: '${n} relays',
	);
	@override String relaySubtitle({required num n}) => (_root.$meta.cardinalResolver ?? PluralResolvers.cardinal('pt'))(n,
		one: '1 relay na pool',
		other: '${n} relays na pool',
	);
	@override String sharedBy({required Object introducer}) => 'Partilhado por ${introducer}';
	@override String get showInFolder => 'Mostrar na pasta';
	@override String get typeToSearch => 'Escreve para pesquisar...';
	@override String get you => 'Tu';
	@override String voiceMessagePreview({required Object duration}) => 'Mensagem de voz (${duration})';
	@override String offeredVoiceMessagePreview({required Object name, required Object duration}) => '${name} enviou uma mensagem de voz (${duration})';
	@override String videoMessagePreview({required Object duration}) => 'Mensagem de vídeo (${duration})';
	@override String offeredVideoMessagePreview({required Object name, required Object duration}) => '${name} enviou uma mensagem de vídeo (${duration})';
}
