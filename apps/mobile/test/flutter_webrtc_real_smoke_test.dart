import 'package:flutter_test/flutter_test.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  test(
    'real flutter_webrtc smoke hook runs only as an integration test',
    () async {
      fail(
        'Use integration_test/flutter_webrtc_real_smoke_test.dart with flutter test on a device.',
      );
    },
    tags: ['webrtc-smoke'],
    skip:
        'Native flutter_webrtc smoke runs from integration_test/flutter_webrtc_real_smoke_test.dart.',
  );
}
