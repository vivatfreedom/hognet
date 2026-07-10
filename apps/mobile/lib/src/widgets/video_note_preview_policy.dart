import 'package:flutter/foundation.dart';

bool shouldAutoplayVideoNotePreviews({
  required bool playbackAvailable,
  required TargetPlatform platform,
}) {
  if (!playbackAvailable) {
    return false;
  }
  return switch (platform) {
    TargetPlatform.android || TargetPlatform.iOS => true,
    TargetPlatform.fuchsia ||
    TargetPlatform.linux ||
    TargetPlatform.macOS ||
    TargetPlatform.windows => false,
  };
}
