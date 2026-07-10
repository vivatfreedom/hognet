import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/calls/call_models.dart';
import 'package:hognet_mobile/src/calls/call_quality_classifier.dart';

void main() {
  test('classifies representative call quality samples', () {
    expect(
      classifyCallQuality(
        const CallQualitySample(rttMs: 80, jitterMs: 10, packetLossPpm: 0),
      ),
      CallQualityClass.good,
    );
    expect(
      classifyCallQuality(
        const CallQualitySample(rttMs: 180, jitterMs: 20, packetLossPpm: 0),
      ),
      CallQualityClass.fair,
    );
    expect(
      classifyCallQuality(
        const CallQualitySample(rttMs: 350, jitterMs: 20, packetLossPpm: 0),
      ),
      CallQualityClass.poor,
    );
    expect(
      classifyCallQuality(
        const CallQualitySample(rttMs: 90, jitterMs: 80, packetLossPpm: 0),
      ),
      CallQualityClass.poor,
    );
    expect(
      classifyCallQuality(
        const CallQualitySample(rttMs: 90, jitterMs: 10, packetLossPpm: 60000),
      ),
      CallQualityClass.poor,
    );
  });

  test('missing sample metrics are poor after connection', () {
    expect(
      classifyCallQuality(const CallQualitySample()),
      CallQualityClass.poor,
    );
  });
}
