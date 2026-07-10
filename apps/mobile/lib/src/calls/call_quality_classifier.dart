import 'call_models.dart';

const _goodRttMs = 150;
const _goodJitterMs = 30;
const _goodPacketLossPpm = 10000;
const _fairRttMs = 300;
const _fairJitterMs = 60;
const _fairPacketLossPpm = 50000;

CallQualityClass classifyCallQuality(CallQualitySample sample) {
  final rttMs = sample.rttMs;
  final jitterMs = sample.jitterMs;
  final packetLossPpm = sample.packetLossPpm;

  if (rttMs == null && jitterMs == null && packetLossPpm == null) {
    return CallQualityClass.poor;
  }

  if (_under(rttMs, _goodRttMs) &&
      _under(jitterMs, _goodJitterMs) &&
      _under(packetLossPpm, _goodPacketLossPpm)) {
    return CallQualityClass.good;
  }

  if (_under(rttMs, _fairRttMs) &&
      _under(jitterMs, _fairJitterMs) &&
      _under(packetLossPpm, _fairPacketLossPpm)) {
    return CallQualityClass.fair;
  }

  return CallQualityClass.poor;
}

bool _under(int? value, int threshold) {
  return value == null || value < threshold;
}
