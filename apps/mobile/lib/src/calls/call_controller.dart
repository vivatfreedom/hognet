// ignore_for_file: prefer_initializing_formals

import 'dart:async';

import 'package:flutter/foundation.dart';

import '../hognet_api.dart';
import 'call_diagnostics_log.dart';
import 'call_models.dart';
import 'call_quality_classifier.dart';
import 'call_sound_service.dart';
import 'call_webrtc_adapter.dart';

const _incomingOfferWaitTimeout = Duration(seconds: 15);

class CallController extends ChangeNotifier {
  CallController({
    required HognetApi api,
    required CallWebRtcAdapter webRtc,
    CallDiagnosticsLog? diagnosticsLog,
    CallSoundService? soundService,
  }) : _api = api,
       _webRtc = webRtc,
       _diagnosticsLog = diagnosticsLog,
       _soundService = soundService ?? const DisabledCallSoundService() {
    _localCandidateSubscription = _webRtc.localCandidates.listen(
      _sendLocalCandidate,
      onError: _handleAdapterStreamError,
    );
    _connectionStateSubscription = _webRtc.connectionStates.listen(
      _handleConnectionState,
      onError: _handleAdapterStreamError,
    );
    _qualitySubscription = _webRtc.qualitySamples.listen(
      _handleQualitySample,
      onError: _handleAdapterStreamError,
    );
  }

  final HognetApi _api;
  final CallWebRtcAdapter _webRtc;
  final CallDiagnosticsLog? _diagnosticsLog;
  final CallSoundService _soundService;
  final Map<String, BufferedCallOffer> _bufferedOffersByCallId = {};
  final List<CallIceCandidate> _pendingRemoteCandidates = [];
  final List<CallIceCandidate> _pendingLocalCandidates = [];
  late final StreamSubscription<CallIceCandidate> _localCandidateSubscription;
  late final StreamSubscription<CallConnectionState>
  _connectionStateSubscription;
  late final StreamSubscription<CallQualitySample> _qualitySubscription;
  Timer? _elapsedTimer;

  CallViewModel _viewModel = const CallViewModel.idle();
  CallViewModel get viewModel => _viewModel;

  CallFailureReason? lastFailureReason;
  CallQualitySample? latestQualitySample;
  bool _isStartingCall = false;
  int _operationGeneration = 0;
  int? _startingGeneration;
  final Set<int> _canceledStartGenerations = {};
  int _localDescriptionRevision = 0;
  _PendingAcceptedIncomingCall? _pendingAcceptedIncomingCall;
  String? _acceptedIncomingSetupCallId;
  int? _connectedAtMillis;
  bool _remoteDescriptionReady = false;
  bool _localDescriptionSent = false;
  CallQualityClass? _pendingQualityClass;
  int _pendingQualitySampleCount = 0;
  Timer? _incomingOfferWaitTimer;
  Future<void>? _routeCloseFuture;
  Future<void> _soundOperation = Future<void>.value();
  CallSoundKind? _activeSoundKind;
  bool _disposed = false;

  bool get _hasActiveCall {
    if (_isStartingCall) {
      return true;
    }

    return switch (_viewModel.state) {
      CallUiState.idle || CallUiState.ended || CallUiState.failed => false,
      _ => true,
    };
  }

  void _log(String message, [Map<String, Object?> details = const {}]) {
    final diagnosticsLog = _diagnosticsLog;
    if (diagnosticsLog == null) {
      return;
    }

    unawaited(
      diagnosticsLog.record(
        category: 'call.controller',
        message: message,
        details: details,
      ),
    );
  }

  Future<void> startCall({
    required String contactUserId,
    CallMediaKind mediaKind = CallMediaKind.audio,
    required int nowMillis,
  }) async {
    _log('start_call', {
      'contactUserId': contactUserId,
      'mediaKind': mediaKind.name,
    });
    if (!_phaseOneSupports(mediaKind)) {
      _log('start_rejected_unsupported_media', {'mediaKind': mediaKind.name});
      _rejectUnsupportedMedia();
      return;
    }
    if (_hasActiveCall) {
      _log('start_rejected_busy', {'state': _viewModel.state.name});
      lastFailureReason = CallFailureReason.busy;
      _notifyChanged();
      return;
    }

    _isStartingCall = true;
    final generation = _nextOperationGeneration();
    _startingGeneration = generation;
    CallSessionSummary? session;
    try {
      await _webRtc.ensureMicrophonePermission();
      if (!_isOperationCurrent(generation)) {
        return;
      }

      session = await _api.startVoiceCall(
        contactUserId: contactUserId,
        nowMillis: nowMillis,
      );
      _log('sdk_session_started', {
        'callId': session.callId,
        'contactUserId': session.contactUserId,
      });
      if (!_isOperationCurrent(generation)) {
        if (_canceledStartGenerations.remove(generation)) {
          await _terminateCanceledStart(session, nowMillis: nowMillis);
        }
        return;
      }

      _resetElapsedTracking();
      _resetRemoteSignalReadiness();
      _viewModel = CallViewModel(
        callId: session.callId,
        contactUserId: session.contactUserId,
        state: CallUiState.outgoing,
        mediaKind: mediaKind,
        startedAtMillis: session.startedAtMillis,
      );
      lastFailureReason = null;
      _notifyChanged();

      final credentials = await _api.fetchCallRelayCredentials(
        callId: session.callId,
        nowMillis: nowMillis,
      );
      _log('relay_credentials_fetched', {
        'callId': session.callId,
        'iceServerCount': credentials.iceServers.length,
      });
      if (!_isOperationCurrent(generation)) {
        if (_canceledStartGenerations.remove(generation)) {
          await _terminateCanceledStart(session, nowMillis: nowMillis);
        }
        return;
      }

      try {
        await _webRtc.initialize(iceServers: credentials.iceServers);
      } on CallMicrophoneDeniedException {
        if (!_isOperationCurrent(generation) ||
            _viewModel.callId != session.callId) {
          await _closeIfNoNewerActiveCall(session.callId);
          return;
        }

        await _api.declineCall(
          callId: session.callId,
          nowMillis: nowMillis,
          reason: 'unsupported_media_kind',
        );
        await _webRtc.close();
        _resetRemoteSignalReadiness();
        _viewModel = const CallViewModel.idle();
        lastFailureReason = CallFailureReason.microphoneDenied;
        _notifyChanged();
        return;
      }
      if (!_isOperationCurrent(generation)) {
        if (_canceledStartGenerations.remove(generation)) {
          await _terminateCanceledStart(session, nowMillis: nowMillis);
        } else {
          await _closeIfNoNewerActiveCall(session.callId);
        }
        return;
      }

      await _refreshAudioDevicesBestEffort(
        expectedCallId: session.callId,
        generation: generation,
      );

      final revision = _nextLocalDescriptionRevision();
      final offer = await _webRtc.createAudioOffer();
      if (!_isOperationCurrent(generation)) {
        if (_canceledStartGenerations.remove(generation)) {
          await _terminateCanceledStart(session, nowMillis: nowMillis);
        } else {
          await _closeIfNoNewerActiveCall(session.callId);
        }
        return;
      }

      await _api.sendCallOffer(
        callId: session.callId,
        sdp: offer,
        revision: revision,
        nowMillis: DateTime.now().millisecondsSinceEpoch,
      );
      _localDescriptionSent = true;
      _log('send_offer', {
        'callId': session.callId,
        'revision': revision,
        'descriptionLength': offer.length,
      });
      await _flushPendingLocalCandidates();
    } on CallMicrophoneDeniedException {
      _log('microphone_denied', {'phase': 'start_call'});
      await _bestEffortCloseWebRtc();
      _viewModel = const CallViewModel.idle();
      lastFailureReason = CallFailureReason.microphoneDenied;
      _notifyChanged();
    } catch (_) {
      await _handleStartSetupFailure(
        generation: generation,
        session: session,
        contactUserId: contactUserId,
        mediaKind: mediaKind,
        nowMillis: nowMillis,
      );
    } finally {
      if (_isOperationCurrent(generation)) {
        _isStartingCall = false;
        _startingGeneration = null;
      }
    }
  }

  void handleIncomingInvite(IncomingCallInvite invite, {int? nowMillis}) {
    _log('incoming_invite', {
      'callId': invite.callId,
      'contactUserId': invite.contactUserId,
      'mediaKind': invite.mediaKind.name,
    });
    if (!_phaseOneSupports(invite.mediaKind)) {
      _log('incoming_invite_rejected_unsupported_media', {
        'callId': invite.callId,
        'mediaKind': invite.mediaKind.name,
      });
      if (nowMillis != null) {
        unawaited(
          _bestEffortDeclineCall(
            callId: invite.callId,
            nowMillis: nowMillis,
            reason: 'unsupported_media_kind',
          ),
        );
      }
      _rejectUnsupportedMedia();
      return;
    }

    if (_hasActiveCall) {
      _log('incoming_invite_rejected_busy', {
        'callId': invite.callId,
        'activeCallId': _viewModel.callId,
        'state': _viewModel.state.name,
      });
      if (nowMillis != null) {
        unawaited(
          _bestEffortDeclineCall(
            callId: invite.callId,
            nowMillis: nowMillis,
            reason: 'busy',
          ),
        );
      }
      return;
    }

    _resetElapsedTracking();
    _resetRemoteSignalReadiness();
    _viewModel = CallViewModel(
      callId: invite.callId,
      contactUserId: invite.contactUserId,
      state: CallUiState.incoming,
      mediaKind: invite.mediaKind,
      startedAtMillis: invite.startedAtMillis,
    );
    lastFailureReason = null;
    _notifyChanged();
  }

  void bufferRemoteOffer(BufferedCallOffer offer) {
    _log('buffer_remote_offer', {
      'callId': offer.callId,
      'revision': offer.revision,
      'descriptionLength': offer.sdp.length,
    });
    final existing = _bufferedOffersByCallId[offer.callId];
    if (existing == null || offer.revision >= existing.revision) {
      _bufferedOffersByCallId[offer.callId] = offer;
    }

    final pending = _pendingAcceptedIncomingCall;
    if (pending != null &&
        pending.callId == offer.callId &&
        _isOperationCurrent(pending.generation)) {
      _pendingAcceptedIncomingCall = null;
      _cancelIncomingOfferWaitTimer();
      unawaited(
        _answerAcceptedIncomingCall(
          generation: pending.generation,
          callId: pending.callId,
          acceptedSession: pending.acceptedSession,
          offer: _bufferedOffersByCallId[offer.callId]!,
          nowMillis: pending.nowMillis,
        ),
      );
    }
  }

  Future<void> acceptIncomingCall({required int nowMillis}) async {
    if (_viewModel.state != CallUiState.incoming) {
      _log('accept_ignored_wrong_state', {'state': _viewModel.state.name});
      return;
    }

    final callId = _viewModel.callId;
    _log('accept_incoming_call', {'callId': callId});
    final generation = _nextOperationGeneration();
    var accepted = false;
    try {
      await _webRtc.ensureMicrophonePermission();
      if (!_isOperationCurrent(generation) || _viewModel.callId != callId) {
        return;
      }

      final acceptedSession = await _api.acceptCall(
        callId: callId,
        nowMillis: nowMillis,
      );
      accepted = true;
      _log('sdk_call_accepted', {
        'callId': callId,
        'answeredAtMillis': acceptedSession.answeredAtMillis,
      });
      if (!_isOperationCurrent(generation) || _viewModel.callId != callId) {
        return;
      }
      _acceptedIncomingSetupCallId = callId;

      _viewModel = _viewModel.copyWith(
        state: CallUiState.connecting,
        answeredAtMillis: acceptedSession.answeredAtMillis ?? nowMillis,
      );
      _notifyChanged();

      final offer = _bufferedOffersByCallId[callId];
      if (offer == null) {
        _log('accept_waiting_for_offer', {'callId': callId});
        _pendingAcceptedIncomingCall = _PendingAcceptedIncomingCall(
          callId: callId,
          generation: generation,
          acceptedSession: acceptedSession,
          nowMillis: nowMillis,
        );
        _startIncomingOfferWaitTimer(callId: callId, generation: generation);
        return;
      }

      await _answerAcceptedIncomingCall(
        generation: generation,
        callId: callId,
        acceptedSession: acceptedSession,
        offer: offer,
        nowMillis: nowMillis,
      );
    } on CallMicrophoneDeniedException {
      _log('microphone_denied', {'phase': 'accept_incoming_call'});
      if (!_isOperationCurrent(generation) || _viewModel.callId != callId) {
        await _closeIfNoNewerActiveCall(callId);
        return;
      }

      await _bestEffortDeclineCall(
        callId: callId,
        nowMillis: nowMillis,
        reason: 'unsupported_media_kind',
      );
      await _bestEffortCloseWebRtc();
      _resetElapsedTracking();
      _resetRemoteSignalReadiness();
      _viewModel = const CallViewModel.idle();
      lastFailureReason = CallFailureReason.microphoneDenied;
      _notifyChanged();
    } catch (_) {
      await _handleIncomingAcceptSetupFailure(
        generation: generation,
        callId: callId,
        accepted: accepted,
        nowMillis: nowMillis,
      );
    }
  }

  Future<void> declineIncomingCall({
    required int nowMillis,
    String reason = 'declined',
  }) async {
    final callId = _viewModel.callId;
    _log('decline_incoming_call', {'callId': callId, 'reason': reason});
    if (_viewModel.state != CallUiState.incoming &&
        _acceptedIncomingSetupCallId != callId) {
      _log('decline_ignored_wrong_state', {
        'callId': callId,
        'state': _viewModel.state.name,
      });
      return;
    }

    _nextOperationGeneration();
    _clearPendingAcceptedIncomingCall(callId);
    _clearAcceptedIncomingSetupCall(callId);
    await _bestEffortDeclineCall(
      callId: callId,
      nowMillis: nowMillis,
      reason: reason,
    );
    _resetElapsedTracking();
    _resetRemoteSignalReadiness();
    _viewModel = const CallViewModel.idle();
    _notifyChanged();
  }

  Future<void> hangUp({required int nowMillis}) async {
    _log('hang_up', {
      'callId': _viewModel.callId,
      'state': _viewModel.state.name,
    });
    if (_cancelPendingStartBeforeSession(notify: true)) {
      return;
    }

    if (!_hasActiveCall) {
      _log('hang_up_ignored_idle');
      return;
    }

    if (_startingGeneration != null) {
      _isStartingCall = false;
      _startingGeneration = null;
    }
    _nextOperationGeneration();
    final callId = _viewModel.callId;
    _clearPendingAcceptedIncomingCall(callId);
    _clearAcceptedIncomingSetupCall(callId);
    await _bestEffortHangUpCall(callId: callId, nowMillis: nowMillis);
    await _bestEffortCloseWebRtc();
    _stopElapsedTracking();
    _resetRemoteSignalReadiness();
    _viewModel = _viewModel.copyWith(
      state: CallUiState.ended,
      endedAtMillis: nowMillis,
      endReason: 'local_hangup',
    );
    _notifyChanged();
  }

  Future<void> endFromRemote({
    required String callId,
    required int endedAtMillis,
    required String reason,
  }) async {
    _log('remote_end', {'callId': callId, 'reason': reason});
    if (!_hasActiveCall || _viewModel.callId != callId) {
      _log('remote_end_ignored', {
        'callId': callId,
        'activeCallId': _viewModel.callId,
        'state': _viewModel.state.name,
      });
      return;
    }

    _nextOperationGeneration();
    _clearPendingAcceptedIncomingCall(callId);
    _clearAcceptedIncomingSetupCall(callId);
    await _bestEffortCloseWebRtc();
    _stopElapsedTracking();
    _resetRemoteSignalReadiness();
    _viewModel = _viewModel.copyWith(
      state: CallUiState.ended,
      endedAtMillis: endedAtMillis,
      endReason: reason,
    );
    _notifyChanged();
  }

  Future<void> endForRouteClose({required int nowMillis}) {
    final pending = _routeCloseFuture;
    if (pending != null) {
      return pending;
    }

    final future = _endForRouteClose(
      nowMillis: nowMillis,
    ).catchError((Object _, StackTrace _) {});
    _routeCloseFuture = future;
    return future;
  }

  Future<void> setMuted(bool muted) async {
    await _webRtc.setMuted(muted);
    _viewModel = _viewModel.copyWith(isMuted: muted);
    _log('set_muted', {'callId': _viewModel.callId, 'muted': muted});
    _notifyChanged();
  }

  Future<void> setSpeakerEnabled(bool enabled) async {
    await _webRtc.setSpeakerEnabled(enabled);
    _viewModel = _viewModel.copyWith(isSpeakerEnabled: enabled);
    _log('set_speaker_enabled', {
      'callId': _viewModel.callId,
      'enabled': enabled,
    });
    _notifyChanged();
  }

  Future<void> refreshAudioDevices() {
    return _refreshAudioDevicesBestEffort();
  }

  Future<void> selectAudioInput(String deviceId) async {
    if (!_hasActiveCall) {
      _log('select_audio_input_ignored_idle', {'deviceId': deviceId});
      return;
    }

    final callId = _viewModel.callId;
    try {
      await _webRtc.selectAudioInput(deviceId);
      if (!_hasActiveCall || _viewModel.callId != callId) {
        return;
      }

      _log('audio_input_selected', {'callId': callId, 'deviceId': deviceId});
      await _refreshAudioDevicesBestEffort(expectedCallId: callId);
    } catch (error) {
      _log('audio_input_selection_failed', {
        'callId': callId,
        'deviceId': deviceId,
        'errorType': error.runtimeType.toString(),
      });
    }
  }

  Future<void> selectAudioOutput(String deviceId) async {
    if (!_hasActiveCall) {
      _log('select_audio_output_ignored_idle', {'deviceId': deviceId});
      return;
    }

    final callId = _viewModel.callId;
    try {
      await _webRtc.selectAudioOutput(deviceId);
      if (!_hasActiveCall || _viewModel.callId != callId) {
        return;
      }

      _log('audio_output_selected', {'callId': callId, 'deviceId': deviceId});
      await _refreshAudioDevicesBestEffort(expectedCallId: callId);
    } catch (error) {
      _log('audio_output_selection_failed', {
        'callId': callId,
        'deviceId': deviceId,
        'errorType': error.runtimeType.toString(),
      });
    }
  }

  void _handleQualitySample(CallQualitySample sample) {
    latestQualitySample = sample;
    final nextClass = classifyCallQuality(sample);
    final currentClass = _viewModel.qualityClass;

    if (nextClass == currentClass) {
      _pendingQualityClass = null;
      _pendingQualitySampleCount = 0;
      _notifyChanged();
      return;
    }

    if (_pendingQualityClass == nextClass) {
      _pendingQualitySampleCount += 1;
    } else {
      _pendingQualityClass = nextClass;
      _pendingQualitySampleCount = 1;
    }

    if (_pendingQualitySampleCount < 2) {
      _notifyChanged();
      return;
    }

    _pendingQualityClass = null;
    _pendingQualitySampleCount = 0;
    _viewModel = _viewModel.copyWith(qualityClass: nextClass);
    _log('quality_changed', {
      'callId': _viewModel.callId,
      'qualityClass': nextClass.name,
      'rttMs': sample.rttMs,
      'jitterMs': sample.jitterMs,
      'packetLossPpm': sample.packetLossPpm,
    });
    _notifyChanged();
  }

  Future<void> applyRemoteAnswer({
    required String callId,
    required String sdp,
  }) async {
    _log('apply_remote_answer', {
      'callId': callId,
      'descriptionLength': sdp.length,
    });
    if (!_hasActiveCall || _viewModel.callId != callId) {
      _log('apply_remote_answer_ignored', {
        'callId': callId,
        'activeCallId': _viewModel.callId,
        'state': _viewModel.state.name,
      });
      return;
    }

    await _webRtc.applyRemoteAnswer(sdp);
    _remoteDescriptionReady = true;
    await _flushPendingRemoteCandidates();
  }

  Future<void> addRemoteCandidate(CallIceCandidate candidate) async {
    final candidateCallId = candidate.callId;
    _log('add_remote_candidate', {
      'callId': candidateCallId,
      'activeCallId': _viewModel.callId,
      'revision': candidate.revision,
      'iceLength': candidate.candidate.length,
    });
    if (!_hasActiveCall ||
        (candidateCallId != null && candidateCallId != _viewModel.callId)) {
      _log('add_remote_candidate_ignored', {
        'callId': candidateCallId,
        'activeCallId': _viewModel.callId,
        'state': _viewModel.state.name,
      });
      return;
    }

    if (!_remoteDescriptionReady) {
      _pendingRemoteCandidates.add(candidate);
      _log('buffer_remote_candidate', {
        'callId': candidateCallId,
        'pendingCount': _pendingRemoteCandidates.length,
        'revision': candidate.revision,
        'iceLength': candidate.candidate.length,
      });
      return;
    }

    await _addRemoteCandidateToAdapter(candidate);
  }

  Future<void> _answerAcceptedIncomingCall({
    required int generation,
    required String callId,
    required CallSessionSummary acceptedSession,
    required BufferedCallOffer offer,
    required int nowMillis,
  }) async {
    _log('answer_accepted_incoming_call', {
      'callId': callId,
      'offerRevision': offer.revision,
      'offerSdpLength': offer.sdp.length,
    });
    if (!_isOperationCurrent(generation) || _viewModel.callId != callId) {
      _log('answer_accepted_incoming_call_stale', {'callId': callId});
      await _closeIfNoNewerActiveCall(callId);
      return;
    }

    try {
      final credentials = await _api.fetchCallRelayCredentials(
        callId: callId,
        nowMillis: nowMillis,
      );
      _log('relay_credentials_fetched', {
        'callId': callId,
        'iceServerCount': credentials.iceServers.length,
      });
      if (!_isOperationCurrent(generation) || _viewModel.callId != callId) {
        await _closeIfNoNewerActiveCall(callId);
        return;
      }

      await _webRtc.initialize(iceServers: credentials.iceServers);
      if (!_isOperationCurrent(generation) || _viewModel.callId != callId) {
        await _closeIfNoNewerActiveCall(callId);
        return;
      }

      await _refreshAudioDevicesBestEffort(
        expectedCallId: callId,
        generation: generation,
      );

      final revision = _nextLocalDescriptionRevision();
      final answer = await _webRtc.createAudioAnswer(offer.sdp);
      if (!_isOperationCurrent(generation) || _viewModel.callId != callId) {
        await _closeIfNoNewerActiveCall(callId);
        return;
      }
      _remoteDescriptionReady = true;

      _viewModel = _viewModel.copyWith(
        state: CallUiState.connecting,
        answeredAtMillis: acceptedSession.answeredAtMillis ?? nowMillis,
      );
      _notifyChanged();

      await _api.sendCallAnswer(
        callId: callId,
        sdp: answer,
        revision: revision,
        nowMillis: DateTime.now().millisecondsSinceEpoch,
      );
      _localDescriptionSent = true;
      _log('send_answer', {
        'callId': callId,
        'revision': revision,
        'descriptionLength': answer.length,
      });
      await _flushPendingLocalCandidates();
      await _flushPendingRemoteCandidates();
      _clearAcceptedIncomingSetupCall(callId);
    } on CallMicrophoneDeniedException {
      _log('microphone_denied', {'phase': 'answer_accepted_incoming_call'});
      if (!_isOperationCurrent(generation) || _viewModel.callId != callId) {
        await _closeIfNoNewerActiveCall(callId);
        return;
      }

      await _bestEffortDeclineCall(
        callId: callId,
        nowMillis: nowMillis,
        reason: 'unsupported_media_kind',
      );
      _clearAcceptedIncomingSetupCall(callId);
      await _bestEffortCloseWebRtc();
      _viewModel = const CallViewModel.idle();
      lastFailureReason = CallFailureReason.microphoneDenied;
      _notifyChanged();
    } catch (_) {
      await _handleIncomingAcceptSetupFailure(
        generation: generation,
        callId: callId,
        accepted: true,
        nowMillis: nowMillis,
      );
    }
  }

  Future<void> _sendLocalCandidate(CallIceCandidate candidate) async {
    if (!_hasActiveCall) {
      _log('send_local_candidate_ignored_idle', {
        'iceLength': candidate.candidate.length,
      });
      return;
    }
    final candidateCallId = candidate.callId;
    if (candidateCallId != null && candidateCallId != _viewModel.callId) {
      _log('send_local_candidate_ignored_call_mismatch', {
        'callId': candidateCallId,
        'activeCallId': _viewModel.callId,
      });
      return;
    }

    if (!_localDescriptionSent) {
      _pendingLocalCandidates.add(candidate);
      _log('buffer_local_candidate', {
        'callId': candidateCallId,
        'activeCallId': _viewModel.callId,
        'pendingCount': _pendingLocalCandidates.length,
        'iceLength': candidate.candidate.length,
      });
      return;
    }

    await _sendLocalCandidateToApi(candidate);
  }

  Future<void> _sendLocalCandidateToApi(CallIceCandidate candidate) async {
    if (!_hasActiveCall) {
      _log('send_local_candidate_ignored_idle', {
        'iceLength': candidate.candidate.length,
      });
      return;
    }
    final candidateCallId = candidate.callId;
    if (candidateCallId != null && candidateCallId != _viewModel.callId) {
      _log('send_local_candidate_ignored_call_mismatch', {
        'callId': candidateCallId,
        'activeCallId': _viewModel.callId,
      });
      return;
    }

    final revision = candidate.revision ?? _localDescriptionRevision;
    try {
      await _api.sendCallIceCandidate(
        callId: _viewModel.callId,
        candidate: candidate.candidate,
        sdpMid: candidate.sdpMid,
        sdpMLineIndex: candidate.sdpMLineIndex,
        revision: revision,
        nowMillis: DateTime.now().millisecondsSinceEpoch,
      );
      _log('send_local_candidate', {
        'callId': _viewModel.callId,
        'revision': revision,
        'iceLength': candidate.candidate.length,
        'mLineIndex': candidate.sdpMLineIndex,
      });
    } catch (error) {
      _log('send_local_candidate_failed', {
        'callId': _viewModel.callId,
        'revision': revision,
        'errorType': error.runtimeType.toString(),
      });
    }
  }

  Future<void> _addRemoteCandidateToAdapter(CallIceCandidate candidate) async {
    try {
      await _webRtc.addRemoteCandidate(candidate);
    } catch (error) {
      _log('add_remote_candidate_failed', {
        'callId': candidate.callId,
        'revision': candidate.revision,
        'errorType': error.runtimeType.toString(),
      });
    }
  }

  Future<void> _refreshAudioDevicesBestEffort({
    String? expectedCallId,
    int? generation,
  }) async {
    try {
      final audioDevices = await _webRtc.listAudioDevices();
      if (_disposed) {
        return;
      }
      if (generation != null && !_isOperationCurrent(generation)) {
        return;
      }
      if (expectedCallId != null && _viewModel.callId != expectedCallId) {
        return;
      }
      if (!_hasActiveCall) {
        return;
      }

      _viewModel = _viewModel.copyWith(audioDevices: audioDevices);
      _log('audio_devices_refreshed', {
        'callId': _viewModel.callId,
        'inputCount': audioDevices.inputs.length,
        'outputCount': audioDevices.outputs.length,
        'outputSelectionSupported': audioDevices.outputSelectionSupported,
      });
      _notifyChanged();
    } catch (error) {
      _log('audio_devices_refresh_failed', {
        'callId': expectedCallId ?? _viewModel.callId,
        'errorType': error.runtimeType.toString(),
      });
    }
  }

  Future<void> _flushPendingRemoteCandidates() async {
    if (!_remoteDescriptionReady || _pendingRemoteCandidates.isEmpty) {
      return;
    }

    final candidates = List<CallIceCandidate>.from(_pendingRemoteCandidates);
    _pendingRemoteCandidates.clear();
    _log('flush_remote_candidates', {
      'callId': _viewModel.callId,
      'count': candidates.length,
    });
    for (final candidate in candidates) {
      await _addRemoteCandidateToAdapter(candidate);
    }
  }

  Future<void> _flushPendingLocalCandidates() async {
    if (!_localDescriptionSent || _pendingLocalCandidates.isEmpty) {
      return;
    }

    final candidates = List<CallIceCandidate>.from(_pendingLocalCandidates);
    _pendingLocalCandidates.clear();
    _log('flush_local_candidates', {
      'callId': _viewModel.callId,
      'count': candidates.length,
    });
    for (final candidate in candidates) {
      await _sendLocalCandidateToApi(candidate);
    }
  }

  int _nextLocalDescriptionRevision() {
    _localDescriptionRevision += 1;
    return _localDescriptionRevision;
  }

  void _handleConnectionState(CallConnectionState state) {
    _log('connection_state', {
      'callId': _viewModel.callId,
      'state': state.name,
    });
    final uiState = switch (state) {
      CallConnectionState.connected => CallUiState.connected,
      CallConnectionState.disconnected => CallUiState.reconnecting,
      CallConnectionState.failed => CallUiState.failed,
      CallConnectionState.closed => CallUiState.ended,
      _ => null,
    };
    if (uiState == null || !_hasActiveCall) {
      return;
    }

    if (uiState == CallUiState.connected) {
      _startElapsedTracking();
    } else if (uiState == CallUiState.failed || uiState == CallUiState.ended) {
      _stopElapsedTracking();
      _resetRemoteSignalReadiness();
    }

    _viewModel = _viewModel.copyWith(
      state: uiState,
      elapsedMillis: _viewModel.elapsedMillis,
    );
    _notifyChanged();
  }

  bool _phaseOneSupports(CallMediaKind mediaKind) {
    return mediaKind == CallMediaKind.audio;
  }

  void _rejectUnsupportedMedia() {
    _log('unsupported_media_rejected');
    _resetElapsedTracking();
    _resetRemoteSignalReadiness();
    _viewModel = const CallViewModel.idle();
    lastFailureReason = CallFailureReason.unsupportedMediaKind;
    _notifyChanged();
  }

  void _handleAdapterStreamError(Object error, StackTrace stackTrace) {
    if (_disposed) {
      return;
    }

    _log('adapter_stream_error', {'errorType': error.runtimeType.toString()});
    lastFailureReason = CallFailureReason.failed;
    _stopElapsedTracking();
    _resetRemoteSignalReadiness();
    _viewModel = _viewModel.copyWith(state: CallUiState.failed);
    _notifyChanged();
  }

  void _startElapsedTracking() {
    _connectedAtMillis ??= DateTime.now().millisecondsSinceEpoch;
    _elapsedTimer ??= Timer.periodic(const Duration(seconds: 1), (_) {
      if (_disposed || _connectedAtMillis == null) {
        return;
      }

      if (_viewModel.state != CallUiState.connected &&
          _viewModel.state != CallUiState.reconnecting) {
        return;
      }

      _viewModel = _viewModel.copyWith(
        elapsedMillis: _viewModel.elapsedMillis + 1000,
      );
      _notifyChanged();
    });
  }

  void _stopElapsedTracking() {
    _elapsedTimer?.cancel();
    _elapsedTimer = null;
  }

  void _resetElapsedTracking() {
    _stopElapsedTracking();
    _connectedAtMillis = null;
  }

  void _resetRemoteSignalReadiness() {
    _remoteDescriptionReady = false;
    _pendingRemoteCandidates.clear();
    _localDescriptionSent = false;
    _pendingLocalCandidates.clear();
    _pendingQualityClass = null;
    _pendingQualitySampleCount = 0;
    _cancelIncomingOfferWaitTimer();
  }

  void _startIncomingOfferWaitTimer({
    required String callId,
    required int generation,
  }) {
    _cancelIncomingOfferWaitTimer();
    _incomingOfferWaitTimer = Timer(_incomingOfferWaitTimeout, () {
      unawaited(
        _handleIncomingOfferWaitTimeout(callId: callId, generation: generation),
      );
    });
  }

  Future<void> _handleIncomingOfferWaitTimeout({
    required String callId,
    required int generation,
  }) async {
    if (!_isOperationCurrent(generation) ||
        _viewModel.callId != callId ||
        _pendingAcceptedIncomingCall?.callId != callId) {
      return;
    }

    _log('incoming_offer_wait_timeout', {
      'callId': callId,
      'timeoutMillis': _incomingOfferWaitTimeout.inMilliseconds,
    });
    _pendingAcceptedIncomingCall = null;
    _clearAcceptedIncomingSetupCall(callId);
    await _bestEffortHangUpCall(
      callId: callId,
      nowMillis: DateTime.now().millisecondsSinceEpoch,
    );
    await _bestEffortCloseWebRtc();
    _stopElapsedTracking();
    _resetRemoteSignalReadiness();
    _viewModel = _viewModel.copyWith(
      state: CallUiState.failed,
      endedAtMillis: DateTime.now().millisecondsSinceEpoch,
      endReason: 'missing_offer',
    );
    lastFailureReason = CallFailureReason.failed;
    _notifyChanged();
  }

  void _cancelIncomingOfferWaitTimer() {
    _incomingOfferWaitTimer?.cancel();
    _incomingOfferWaitTimer = null;
  }

  int _nextOperationGeneration() {
    _operationGeneration += 1;
    return _operationGeneration;
  }

  bool _isOperationCurrent(int generation) {
    return !_disposed && generation == _operationGeneration;
  }

  Future<void> _terminateCanceledStart(
    CallSessionSummary session, {
    required int nowMillis,
  }) async {
    _log('terminate_canceled_start', {'callId': session.callId});
    await _bestEffortDeclineCall(
      callId: session.callId,
      nowMillis: nowMillis,
      reason: 'failed',
    );
    await _closeIfNoNewerActiveCall(session.callId);
    if (_viewModel.callId.isEmpty || _viewModel.callId == session.callId) {
      _viewModel = const CallViewModel.idle();
      _notifyChanged();
    }
  }

  Future<void> _closeIfNoNewerActiveCall(String expectedCallId) async {
    if (_hasActiveCall && _viewModel.callId != expectedCallId) {
      return;
    }

    await _bestEffortCloseWebRtc();
  }

  Future<void> _endForRouteClose({required int nowMillis}) async {
    if (_disposed) {
      return;
    }

    _log('route_close', {
      'callId': _viewModel.callId,
      'state': _viewModel.state.name,
    });
    if (_cancelPendingStartBeforeSession(notify: true)) {
      return;
    }

    if (_viewModel.state == CallUiState.incoming) {
      final callId = _viewModel.callId;
      _nextOperationGeneration();
      await _bestEffortDeclineCall(
        callId: callId,
        nowMillis: nowMillis,
        reason: 'declined',
      );
      await _bestEffortCloseWebRtc();
      _resetElapsedTracking();
      _resetRemoteSignalReadiness();
      _viewModel = const CallViewModel.idle();
      _notifyChanged();
      return;
    }

    if (_hasActiveCall) {
      if (_startingGeneration != null) {
        _isStartingCall = false;
        _startingGeneration = null;
      }
      _nextOperationGeneration();
      final callId = _viewModel.callId;
      if (callId.isNotEmpty) {
        await _bestEffortHangUpCall(callId: callId, nowMillis: nowMillis);
      }
      await _bestEffortCloseWebRtc();
      _stopElapsedTracking();
      _resetRemoteSignalReadiness();
      _viewModel = _viewModel.copyWith(
        state: CallUiState.ended,
        endedAtMillis: nowMillis,
        endReason: 'local_hangup',
      );
      _notifyChanged();
      return;
    }
  }

  Future<void> _handleStartSetupFailure({
    required int generation,
    required CallSessionSummary? session,
    required String contactUserId,
    required CallMediaKind mediaKind,
    required int nowMillis,
  }) async {
    _log('start_setup_failed', {
      'callId': session?.callId,
      'contactUserId': contactUserId,
      'mediaKind': mediaKind.name,
    });
    if (!_isOperationCurrent(generation)) {
      if (session != null && _canceledStartGenerations.remove(generation)) {
        await _terminateCanceledStart(session, nowMillis: nowMillis);
      }
      return;
    }

    if (session != null) {
      await _bestEffortDeclineCall(
        callId: session.callId,
        nowMillis: nowMillis,
        reason: 'failed',
      );
    }
    await _bestEffortCloseWebRtc();

    _stopElapsedTracking();
    _resetRemoteSignalReadiness();
    _viewModel = CallViewModel(
      callId: session?.callId ?? '',
      contactUserId: session?.contactUserId ?? contactUserId,
      state: CallUiState.failed,
      mediaKind: mediaKind,
      startedAtMillis: session?.startedAtMillis,
      endedAtMillis: nowMillis,
      endReason: 'failed',
    );
    lastFailureReason = CallFailureReason.failed;
    _notifyChanged();
  }

  Future<void> _handleIncomingAcceptSetupFailure({
    required int generation,
    required String callId,
    required bool accepted,
    required int nowMillis,
  }) async {
    _log('incoming_accept_setup_failed', {
      'callId': callId,
      'accepted': accepted,
    });
    if (!_isOperationCurrent(generation) || _viewModel.callId != callId) {
      await _closeIfNoNewerActiveCall(callId);
      return;
    }

    if (accepted) {
      await _bestEffortHangUpCall(callId: callId, nowMillis: nowMillis);
    } else {
      await _bestEffortDeclineCall(
        callId: callId,
        nowMillis: nowMillis,
        reason: 'failed',
      );
    }
    _clearAcceptedIncomingSetupCall(callId);
    await _bestEffortCloseWebRtc();

    _stopElapsedTracking();
    _resetRemoteSignalReadiness();
    _viewModel = _viewModel.copyWith(
      state: CallUiState.failed,
      endedAtMillis: nowMillis,
      endReason: 'failed',
    );
    lastFailureReason = CallFailureReason.failed;
    _notifyChanged();
  }

  Future<void> _bestEffortDeclineCall({
    required String callId,
    required int nowMillis,
    required String reason,
  }) async {
    try {
      await _api.declineCall(
        callId: callId,
        nowMillis: nowMillis,
        reason: reason,
      );
      _log('decline_sent', {'callId': callId, 'reason': reason});
    } catch (error) {
      _log('decline_failed', {
        'callId': callId,
        'reason': reason,
        'errorType': error.runtimeType.toString(),
      });
    }
  }

  Future<void> _bestEffortHangUpCall({
    required String callId,
    required int nowMillis,
  }) async {
    try {
      await _api.hangUpCall(callId: callId, nowMillis: nowMillis);
      _log('hangup_sent', {'callId': callId});
    } catch (error) {
      _log('hangup_failed', {
        'callId': callId,
        'errorType': error.runtimeType.toString(),
      });
    }
  }

  Future<void> _bestEffortCloseWebRtc() async {
    try {
      await _webRtc.close();
      _log('webrtc_closed', {'callId': _viewModel.callId});
    } catch (error) {
      _log('webrtc_close_failed', {
        'callId': _viewModel.callId,
        'errorType': error.runtimeType.toString(),
      });
    }
  }

  bool _cancelPendingStartBeforeSession({required bool notify}) {
    if (!_isStartingCall || _viewModel.callId.isNotEmpty) {
      return false;
    }

    final generation = _startingGeneration;
    if (generation != null) {
      _canceledStartGenerations.add(generation);
    }
    _nextOperationGeneration();
    _isStartingCall = false;
    _startingGeneration = null;
    _viewModel = const CallViewModel.idle();
    _log('pending_start_canceled_before_session');
    _resetElapsedTracking();
    _resetRemoteSignalReadiness();
    if (notify) {
      _notifyChanged();
    }
    return true;
  }

  void _clearPendingAcceptedIncomingCall(String callId) {
    if (_pendingAcceptedIncomingCall?.callId == callId) {
      _pendingAcceptedIncomingCall = null;
      _cancelIncomingOfferWaitTimer();
    }
  }

  void _clearAcceptedIncomingSetupCall(String callId) {
    if (_acceptedIncomingSetupCallId == callId) {
      _acceptedIncomingSetupCallId = null;
    }
  }

  void _notifyChanged() {
    _syncCallSound();
    if (!_disposed) {
      notifyListeners();
    }
  }

  void _syncCallSound() {
    final nextKind = _soundKindFor(_viewModel.state);
    if (nextKind == _activeSoundKind) {
      return;
    }

    _activeSoundKind = nextKind;
    if (nextKind == null) {
      _log('sound_stop', {'callId': _viewModel.callId});
      _enqueueSoundOperation(
        action: 'stop',
        soundKind: null,
        operation: _soundService.stop,
      );
      return;
    }

    _log('sound_play', {
      'callId': _viewModel.callId,
      'soundKind': nextKind.name,
    });
    _enqueueSoundOperation(
      action: 'play',
      soundKind: nextKind,
      operation: () => _soundService.play(nextKind),
    );
  }

  void _enqueueSoundOperation({
    required String action,
    required CallSoundKind? soundKind,
    required Future<void> Function() operation,
  }) {
    final next = _soundOperation
        .catchError((Object _, StackTrace _) {})
        .then((_) => operation())
        .catchError((Object error, StackTrace _) {
          _log('sound_failed', {
            'callId': _viewModel.callId,
            'action': action,
            'soundKind': soundKind?.name,
            'errorType': error.runtimeType.toString(),
          });
        });
    _soundOperation = next;
    unawaited(next);
  }

  @override
  void dispose() {
    _log('dispose', {
      'callId': _viewModel.callId,
      'state': _viewModel.state.name,
    });
    if (_routeCloseFuture == null) {
      if (_cancelPendingStartBeforeSession(notify: false)) {
        // The pending start will decline the SDK session if one appears later.
      } else if (_viewModel.state == CallUiState.incoming) {
        unawaited(
          _bestEffortDeclineCall(
            callId: _viewModel.callId,
            nowMillis: DateTime.now().millisecondsSinceEpoch,
            reason: 'declined',
          ),
        );
      } else if (_hasActiveCall && _viewModel.callId.isNotEmpty) {
        unawaited(
          _bestEffortHangUpCall(
            callId: _viewModel.callId,
            nowMillis: DateTime.now().millisecondsSinceEpoch,
          ),
        );
      }
    }
    _disposed = true;
    _stopElapsedTracking();
    _resetRemoteSignalReadiness();
    _activeSoundKind = null;
    _enqueueSoundOperation(
      action: 'stop',
      soundKind: null,
      operation: _soundService.stop,
    );
    _nextOperationGeneration();
    unawaited(_localCandidateSubscription.cancel());
    unawaited(_connectionStateSubscription.cancel());
    unawaited(_qualitySubscription.cancel());
    unawaited(_webRtc.close().catchError((Object _, StackTrace _) {}));
    super.dispose();
  }
}

class _PendingAcceptedIncomingCall {
  const _PendingAcceptedIncomingCall({
    required this.callId,
    required this.generation,
    required this.acceptedSession,
    required this.nowMillis,
  });

  final String callId;
  final int generation;
  final CallSessionSummary acceptedSession;
  final int nowMillis;
}

CallSoundKind? _soundKindFor(CallUiState state) {
  return switch (state) {
    CallUiState.outgoing => CallSoundKind.ringback,
    CallUiState.incoming => CallSoundKind.incomingRingtone,
    CallUiState.idle ||
    CallUiState.connecting ||
    CallUiState.connected ||
    CallUiState.reconnecting ||
    CallUiState.ended ||
    CallUiState.failed => null,
  };
}
