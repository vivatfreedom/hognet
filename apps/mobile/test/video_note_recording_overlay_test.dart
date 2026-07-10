import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/video_note/video_note_recording_service.dart';
import 'package:hognet_mobile/src/widgets/video_note_recording_overlay.dart';

void main() {
  Widget buildSubject({
    bool canSwitchCamera = true,
    double previewAspectRatio = 1,
    Widget? preview,
    Future<void> Function()? onSwitchCamera,
    Future<void> Function(bool enabled)? onScreenLightChanged,
  }) {
    return MaterialApp(
      home: Scaffold(
        body: VideoNoteRecordingOverlay(
          preview:
              preview ??
              const VideoNotePreviewWidget(
                child: ColoredBox(color: Colors.green),
              ),
          previewAspectRatio: previewAspectRatio,
          elapsedMillis: 12_300,
          maxDurationMillis: maxVideoNoteDurationMillis,
          canSwitchCamera: canSwitchCamera,
          onSwitchCamera: onSwitchCamera ?? () async {},
          onScreenLightChanged: onScreenLightChanged ?? (_) async {},
          onCancel: () async {},
          onSend: () async {},
        ),
      ),
    );
  }

  testWidgets('renders required recording overlay controls', (tester) async {
    await tester.pumpWidget(buildSubject());

    expect(
      find.byKey(const Key('video-note-recording-overlay')),
      findsOneWidget,
    );
    expect(find.byKey(const Key('video-note-preview-circle')), findsOneWidget);
    expect(find.byKey(const Key('video-note-progress-arc')), findsOneWidget);
    expect(find.byKey(const Key('video-note-switch-camera')), findsOneWidget);
    expect(find.byKey(const Key('video-note-screen-light')), findsOneWidget);
    expect(find.byKey(const Key('video-note-cancel-locked')), findsOneWidget);
    expect(find.byKey(const Key('video-note-send-locked')), findsOneWidget);
    expect(find.text('0:12'), findsOneWidget);
  });

  testWidgets('screen light toggle whites out area outside preview', (
    tester,
  ) async {
    final toggles = <bool>[];
    await tester.pumpWidget(
      buildSubject(
        onScreenLightChanged: (enabled) async {
          toggles.add(enabled);
        },
      ),
    );

    expect(find.byKey(const Key('video-note-screen-light-fill')), findsNothing);

    await tester.tap(find.byKey(const Key('video-note-screen-light')));
    await tester.pump();

    expect(toggles, [true]);
    expect(
      find.byKey(const Key('video-note-screen-light-fill')),
      findsOneWidget,
    );
  });

  testWidgets('hides switch camera button when unsupported', (tester) async {
    await tester.pumpWidget(buildSubject(canSwitchCamera: false));

    expect(find.byKey(const Key('video-note-switch-camera')), findsNothing);
  });

  testWidgets('preserves portrait preview aspect ratio inside circular crop', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(390, 844);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);

    await tester.pumpWidget(
      buildSubject(
        previewAspectRatio: 16 / 9,
        preview: const ColoredBox(color: Colors.green),
      ),
    );

    final circleSize = tester.getSize(
      find.byKey(const Key('video-note-preview-circle')),
    );
    final frameSize = tester.getSize(
      find.byKey(const Key('video-note-preview-aspect-frame')),
    );

    expect(frameSize.width, moreOrLessEquals(circleSize.width));
    expect(frameSize.height, greaterThan(circleSize.height));
    expect(frameSize.height / frameSize.width, moreOrLessEquals(16 / 9));
  });
}
