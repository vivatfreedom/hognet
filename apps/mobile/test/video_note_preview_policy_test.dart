import 'package:flutter/foundation.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/widgets/video_note_preview_policy.dart';

void main() {
  test(
    'idle autoplay previews are enabled only on mobile playback targets',
    () {
      expect(
        shouldAutoplayVideoNotePreviews(
          playbackAvailable: true,
          platform: TargetPlatform.android,
        ),
        isTrue,
      );
      expect(
        shouldAutoplayVideoNotePreviews(
          playbackAvailable: true,
          platform: TargetPlatform.iOS,
        ),
        isTrue,
      );
      expect(
        shouldAutoplayVideoNotePreviews(
          playbackAvailable: true,
          platform: TargetPlatform.linux,
        ),
        isFalse,
      );
      expect(
        shouldAutoplayVideoNotePreviews(
          playbackAvailable: true,
          platform: TargetPlatform.macOS,
        ),
        isFalse,
      );
      expect(
        shouldAutoplayVideoNotePreviews(
          playbackAvailable: true,
          platform: TargetPlatform.windows,
        ),
        isFalse,
      );
    },
  );

  test('idle autoplay previews stay disabled when playback is unavailable', () {
    expect(
      shouldAutoplayVideoNotePreviews(
        playbackAvailable: false,
        platform: TargetPlatform.android,
      ),
      isFalse,
    );
  });
}
