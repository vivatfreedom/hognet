import 'call_models.dart';
import 'flutter_webrtc_platform.dart';

enum SelectedCandidateType { direct, srflx, relay }

class SelectedCandidatePairSummary {
  const SelectedCandidatePairSummary({
    required this.candidateType,
    this.relayNodeId,
    this.turnTransport,
  });

  final SelectedCandidateType candidateType;
  final String? relayNodeId;
  final String? turnTransport;

  @override
  bool operator ==(Object other) {
    return other is SelectedCandidatePairSummary &&
        other.candidateType == candidateType &&
        other.relayNodeId == relayNodeId &&
        other.turnTransport == turnTransport;
  }

  @override
  int get hashCode => Object.hash(candidateType, relayNodeId, turnTransport);

  @override
  String toString() {
    return 'SelectedCandidatePairSummary('
        'candidateType: $candidateType, '
        'relayNodeId: $relayNodeId, '
        'turnTransport: $turnTransport'
        ')';
  }
}

SelectedCandidatePairSummary? selectedCandidatePairSummaryFromStats(
  List<WebRtcStatsReport> reports,
) {
  final pair = _selectedCandidatePairReport(reports);
  if (pair == null) {
    return null;
  }

  final reportsById = {for (final report in reports) report.id: report};
  final localCandidateId = _stringValue(pair.values, const [
    'localCandidateId',
    'localCandidateID',
  ]);
  final localCandidate = localCandidateId == null
      ? null
      : reportsById[localCandidateId];
  final candidateValues = localCandidate?.values ?? pair.values;
  final candidateType = _selectedCandidateType(
    _stringValue(candidateValues, const ['candidateType', 'type']),
  );
  if (candidateType == null) {
    return null;
  }

  if (candidateType != SelectedCandidateType.relay) {
    return SelectedCandidatePairSummary(candidateType: candidateType);
  }

  return SelectedCandidatePairSummary(
    candidateType: candidateType,
    relayNodeId: _relayNodeId(candidateValues),
    turnTransport: _turnTransport(candidateValues),
  );
}

CallQualitySample? callQualitySampleFromStats(List<WebRtcStatsReport> reports) {
  final pair = _selectedCandidatePairReport(reports);
  final rttMs = pair == null ? null : _roundTripTimeMs(pair.values);
  final inboundAudio = reports
      .where((report) => _isStatsType(report, 'inbound-rtp'))
      .where((report) => _isAudioReport(report.values))
      .cast<WebRtcStatsReport?>()
      .firstOrNull;
  final jitterMs = inboundAudio == null ? null : _jitterMs(inboundAudio.values);
  final packetLossPpm = inboundAudio == null
      ? null
      : _packetLossPpm(inboundAudio.values);

  if (rttMs == null && jitterMs == null && packetLossPpm == null) {
    return null;
  }

  return CallQualitySample(
    rttMs: rttMs,
    jitterMs: jitterMs,
    packetLossPpm: packetLossPpm,
  );
}

WebRtcStatsReport? _selectedCandidatePairReport(
  List<WebRtcStatsReport> reports,
) {
  final reportsById = {for (final report in reports) report.id: report};
  for (final report in reports) {
    final selectedPairId = _stringValue(report.values, const [
      'selectedCandidatePairId',
    ]);
    if (selectedPairId == null) {
      continue;
    }

    final selectedPair = reportsById[selectedPairId];
    if (selectedPair != null && _isStatsType(selectedPair, 'candidate-pair')) {
      return selectedPair;
    }
  }

  for (final report in reports) {
    if (!_isStatsType(report, 'candidate-pair')) {
      continue;
    }
    final selected = _boolValue(report.values, const ['selected']);
    final nominated = _boolValue(report.values, const ['nominated']);
    final state = _stringValue(report.values, const ['state'])?.toLowerCase();
    if (selected == true ||
        (nominated == true && (state == null || state == 'succeeded'))) {
      return report;
    }
  }

  return null;
}

bool _isStatsType(WebRtcStatsReport report, String type) {
  return report.type.toLowerCase() == type;
}

SelectedCandidateType? _selectedCandidateType(String? rawType) {
  final normalized = rawType?.toLowerCase().replaceAll('_', '-');
  return switch (normalized) {
    'direct' ||
    'host' ||
    'prflx' ||
    'peer-reflexive' => SelectedCandidateType.direct,
    'srflx' || 'server-reflexive' => SelectedCandidateType.srflx,
    'relay' => SelectedCandidateType.relay,
    _ => null,
  };
}

String? _relayNodeId(Map<dynamic, dynamic> values) {
  return _stringValue(values, const [
        'relayNodeId',
        'nodeId',
        'turnNodeId',
        'relayId',
      ]) ??
      _urlQueryValue(values, const ['node_id', 'nodeId', 'relay_node_id']);
}

String? _turnTransport(Map<dynamic, dynamic> values) {
  final explicitTransport = _stringValue(values, const [
    'relayProtocol',
    'turnTransport',
    'transport',
    'protocol',
  ]);
  if (explicitTransport != null) {
    return explicitTransport.toLowerCase();
  }

  final fromUrl = _urlQueryValue(values, const ['transport']);
  if (fromUrl != null) {
    return fromUrl.toLowerCase();
  }

  final candidateLine = _stringValue(values, const ['candidate']);
  final candidateParts = candidateLine?.split(RegExp(r'\s+'));
  if (candidateParts != null && candidateParts.length > 2) {
    return candidateParts[2].toLowerCase();
  }

  return null;
}

String? _urlQueryValue(Map<dynamic, dynamic> values, List<String> keys) {
  final url = _stringValue(values, const ['url']);
  if (url == null) {
    return null;
  }

  final queryIndex = url.indexOf('?');
  if (queryIndex == -1 || queryIndex == url.length - 1) {
    return null;
  }

  final query = Uri.splitQueryString(url.substring(queryIndex + 1));
  for (final key in keys) {
    final value = query[key];
    if (value != null && value.isNotEmpty) {
      return value;
    }
  }

  return null;
}

bool _isAudioReport(Map<dynamic, dynamic> values) {
  final kind = _stringValue(values, const ['kind', 'mediaType']);
  return kind == null || kind.toLowerCase() == 'audio';
}

int? _roundTripTimeMs(Map<dynamic, dynamic> values) {
  final currentRoundTripTime = _numValue(values, const [
    'currentRoundTripTime',
  ]);
  if (currentRoundTripTime != null) {
    return (currentRoundTripTime * 1000).round();
  }

  final totalRoundTripTime = _numValue(values, const ['totalRoundTripTime']);
  final responsesReceived = _numValue(values, const ['responsesReceived']);
  if (totalRoundTripTime == null ||
      responsesReceived == null ||
      responsesReceived == 0) {
    return null;
  }

  return (totalRoundTripTime / responsesReceived * 1000).round();
}

int? _jitterMs(Map<dynamic, dynamic> values) {
  final jitter = _numValue(values, const ['jitter']);
  if (jitter == null) {
    return null;
  }

  return (jitter * 1000).round();
}

int? _packetLossPpm(Map<dynamic, dynamic> values) {
  final packetsLost = _numValue(values, const ['packetsLost']);
  final packetsReceived = _numValue(values, const ['packetsReceived']);
  if (packetsLost == null ||
      packetsReceived == null ||
      packetsLost < 0 ||
      packetsReceived < 0) {
    return null;
  }

  final totalPackets = packetsLost + packetsReceived;
  if (totalPackets == 0) {
    return null;
  }

  return (packetsLost / totalPackets * 1000000).round();
}

String? _stringValue(Map<dynamic, dynamic> values, List<String> keys) {
  for (final key in keys) {
    for (final entry in values.entries) {
      if (entry.key.toString().toLowerCase() != key.toLowerCase()) {
        continue;
      }
      final value = entry.value;
      if (value == null) {
        continue;
      }
      final stringValue = value.toString();
      if (stringValue.isNotEmpty) {
        return stringValue;
      }
    }
  }

  return null;
}

bool? _boolValue(Map<dynamic, dynamic> values, List<String> keys) {
  final value = _rawValue(values, keys);
  if (value is bool) {
    return value;
  }
  if (value is String) {
    return switch (value.toLowerCase()) {
      'true' => true,
      'false' => false,
      _ => null,
    };
  }

  return null;
}

num? _numValue(Map<dynamic, dynamic> values, List<String> keys) {
  final value = _rawValue(values, keys);
  if (value is num) {
    return value;
  }
  if (value is String) {
    return num.tryParse(value);
  }

  return null;
}

Object? _rawValue(Map<dynamic, dynamic> values, List<String> keys) {
  for (final key in keys) {
    for (final entry in values.entries) {
      if (entry.key.toString().toLowerCase() == key.toLowerCase()) {
        return entry.value;
      }
    }
  }

  return null;
}
