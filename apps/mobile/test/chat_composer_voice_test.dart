import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:flutter_chat_core/flutter_chat_core.dart' as chat_core;
import 'package:flutter_chat_ui/flutter_chat_ui.dart' as chat_ui;
import 'package:hognet_mobile/src/app_settings.dart';
import 'package:hognet_mobile/src/i18n/strings.g.dart';
import 'package:hognet_mobile/src/widgets/chat_composer_bar.dart';
import 'package:provider/provider.dart';

void main() {
  Widget buildSubject({
    bool voiceAvailable = true,
    bool voiceRecordingInProgress = false,
    int voiceElapsedMillis = 0,
    List<int> voiceWaveform = const [],
    ComposerRecordMode preferredRecordMode = ComposerRecordMode.voice,
    Future<void> Function(ComposerRecordMode mode)?
    onPreferredRecordModeChanged,
    bool videoAvailable = false,
    bool videoRecordingInProgress = false,
    int videoElapsedMillis = 0,
    required Future<void> Function() onStart,
    required Future<void> Function() onStop,
    required Future<void> Function() onCancel,
    Future<void> Function()? onStartVideo,
    Future<void> Function()? onStopVideo,
    Future<void> Function()? onCancelVideo,
  }) {
    return TranslationProvider(
      child: MaterialApp(
        home: MultiProvider(
          providers: [
            Provider<chat_core.ChatTheme>(
              create: (_) => chat_core.ChatTheme.fromThemeData(ThemeData()),
            ),
            ChangeNotifierProvider(
              create: (_) => chat_ui.ComposerHeightNotifier(),
            ),
          ],
          child: Scaffold(
            body: Stack(
              children: [
                ChatComposerBar(
                  onPickAttachment: (_) async {},
                  onPasteAttachments: () async {},
                  onShareContact: () {},
                  pendingAttachments: const [],
                  onRemovePendingAttachment: (_) {},
                  onOpenPendingAttachment: (_) {},
                  onSubmit: (_) {},
                  preferredRecordMode: preferredRecordMode,
                  onPreferredRecordModeChanged: onPreferredRecordModeChanged,
                  voiceRecordingAvailable: voiceAvailable,
                  voiceRecordingInProgress: voiceRecordingInProgress,
                  voiceElapsedMillis: voiceElapsedMillis,
                  voiceWaveform: voiceWaveform,
                  onStartVoiceRecording: onStart,
                  onStopVoiceRecording: onStop,
                  onCancelVoiceRecording: onCancel,
                  videoRecordingAvailable: videoAvailable,
                  videoRecordingInProgress: videoRecordingInProgress,
                  videoElapsedMillis: videoElapsedMillis,
                  onStartVideoRecording: onStartVideo,
                  onStopVideoRecording: onStopVideo,
                  onCancelVideoRecording: onCancelVideo,
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }

  testWidgets('empty composer shows microphone when voice is available', (
    tester,
  ) async {
    await tester.pumpWidget(
      buildSubject(
        onStart: () async {},
        onStop: () async {},
        onCancel: () async {},
      ),
    );

    expect(find.byKey(const Key('chat-voice-button')), findsOneWidget);
    expect(find.byKey(const Key('chat-record-button')), findsOneWidget);
    expect(find.byKey(const Key('chat-send-button')), findsNothing);
  });

  testWidgets('empty composer hides microphone when voice is unavailable', (
    tester,
  ) async {
    await tester.pumpWidget(
      buildSubject(
        voiceAvailable: false,
        onStart: () async {},
        onStop: () async {},
        onCancel: () async {},
      ),
    );

    expect(find.byKey(const Key('chat-voice-button')), findsNothing);
    expect(find.byKey(const Key('chat-send-button')), findsOneWidget);
  });

  testWidgets('press and release microphone starts and stops recording', (
    tester,
  ) async {
    var started = 0;
    var stopped = 0;

    await tester.pumpWidget(
      buildSubject(
        onStart: () async => started += 1,
        onStop: () async => stopped += 1,
        onCancel: () async {},
      ),
    );

    final center = tester.getCenter(find.byKey(const Key('chat-voice-button')));
    final gesture = await tester.startGesture(center);
    await tester.pump();
    await gesture.up();
    await tester.pump();

    expect(started, 1);
    expect(stopped, 1);
  });

  testWidgets('small microphone drag still sends recording on release', (
    tester,
  ) async {
    var started = 0;
    var stopped = 0;
    var canceled = 0;

    await tester.pumpWidget(
      buildSubject(
        onStart: () async => started += 1,
        onStop: () async => stopped += 1,
        onCancel: () async => canceled += 1,
      ),
    );

    final center = tester.getCenter(find.byKey(const Key('chat-voice-button')));
    final gesture = await tester.startGesture(center);
    await tester.pump();
    await gesture.moveBy(const Offset(-18, -10));
    await tester.pump();
    await gesture.up();
    await tester.pump();

    expect(started, 1);
    expect(stopped, 1);
    expect(canceled, 0);
  });

  testWidgets('left microphone drag cancels recording on release', (
    tester,
  ) async {
    var started = 0;
    var stopped = 0;
    var canceled = 0;

    await tester.pumpWidget(
      buildSubject(
        onStart: () async => started += 1,
        onStop: () async => stopped += 1,
        onCancel: () async => canceled += 1,
      ),
    );

    final center = tester.getCenter(find.byKey(const Key('chat-voice-button')));
    final gesture = await tester.startGesture(center);
    await tester.pump();
    await gesture.moveBy(const Offset(-112, 0));
    await tester.pump();

    expect(
      find.byKey(const Key('voice-recording-gesture-hint')),
      findsOneWidget,
    );

    await gesture.up();
    await tester.pump();

    expect(started, 1);
    expect(stopped, 0);
    expect(canceled, 1);
  });

  testWidgets('up microphone drag locks recording until send is pressed', (
    tester,
  ) async {
    var started = 0;
    var stopped = 0;
    var canceled = 0;

    await tester.pumpWidget(
      buildSubject(
        onStart: () async => started += 1,
        onStop: () async => stopped += 1,
        onCancel: () async => canceled += 1,
      ),
    );

    final center = tester.getCenter(find.byKey(const Key('chat-voice-button')));
    final gesture = await tester.startGesture(center);
    await tester.pump();
    await gesture.moveBy(const Offset(0, -96));
    await tester.pump();

    expect(find.byKey(const Key('chat-send-voice-button')), findsOneWidget);
    expect(find.byKey(const Key('voice-recording-lock-hint')), findsOneWidget);
    expect(
      find.byKey(const Key('voice-recording-cancel-locked')),
      findsOneWidget,
    );
    expect(find.byKey(const Key('chat-composer-field')), findsNothing);
    expect(find.text('Cancel'), findsOneWidget);
    expect(find.byIcon(Icons.delete_outline), findsNothing);

    await gesture.up();
    await tester.pump();

    expect(stopped, 0);
    expect(canceled, 0);

    await tester.tap(find.byKey(const Key('chat-send-voice-button')));
    await tester.pump();

    expect(started, 1);
    expect(stopped, 1);
    expect(canceled, 0);
  });

  testWidgets('voice lock keeps composer controls at the same size', (
    tester,
  ) async {
    await tester.pumpWidget(
      buildSubject(
        onStart: () async {},
        onStop: () async {},
        onCancel: () async {},
      ),
    );

    final center = tester.getCenter(find.byKey(const Key('chat-voice-button')));
    final gesture = await tester.startGesture(center);
    await tester.pump();

    final holdingStripSize = tester.getSize(
      find.byKey(const Key('voice-recording-strip')),
    );
    final holdingLockHintSize = tester.getSize(
      find.byKey(const Key('voice-recording-lock-hint')),
    );
    final holdingActionSize = tester.getSize(
      find.byKey(const Key('chat-voice-button')),
    );

    await gesture.moveBy(const Offset(0, -96));
    await tester.pump();

    expect(
      tester.getSize(find.byKey(const Key('voice-recording-strip'))),
      holdingStripSize,
    );
    expect(
      tester.getSize(find.byKey(const Key('voice-recording-lock-hint'))),
      holdingLockHintSize,
    );
    expect(
      tester.getSize(find.byKey(const Key('chat-send-voice-button'))),
      holdingActionSize,
    );
  });

  testWidgets('locked recording can be canceled explicitly', (tester) async {
    var started = 0;
    var stopped = 0;
    var canceled = 0;

    await tester.pumpWidget(
      buildSubject(
        onStart: () async => started += 1,
        onStop: () async => stopped += 1,
        onCancel: () async => canceled += 1,
      ),
    );

    final center = tester.getCenter(find.byKey(const Key('chat-voice-button')));
    final gesture = await tester.startGesture(center);
    await tester.pump();
    await gesture.moveBy(const Offset(0, -96));
    await tester.pump();
    await gesture.up();
    await tester.pump();

    await tester.tap(find.byKey(const Key('voice-recording-cancel-locked')));
    await tester.pump();

    expect(started, 1);
    expect(stopped, 0);
    expect(canceled, 1);
  });

  testWidgets('recording strip shows elapsed time and gesture hint', (
    tester,
  ) async {
    await tester.pumpWidget(
      buildSubject(
        voiceRecordingInProgress: true,
        voiceElapsedMillis: 12_300,
        voiceWaveform: const [0, 128, 255],
        onStart: () async {},
        onStop: () async {},
        onCancel: () async {},
      ),
    );

    expect(find.byKey(const Key('voice-recording-strip')), findsOneWidget);
    expect(find.byKey(const Key('chat-composer-field')), findsNothing);
    expect(find.byKey(const Key('voice-recording-pulse-dot')), findsOneWidget);
    expect(
      find.byKey(const Key('voice-recording-gesture-hint')),
      findsOneWidget,
    );
    expect(find.byKey(const Key('voice-recording-waveform')), findsNothing);
    expect(find.text('0:12'), findsOneWidget);
  });

  testWidgets(
    'empty composer uses voice record action when both modes are available and preference is voice',
    (tester) async {
      await tester.pumpWidget(
        buildSubject(
          videoAvailable: true,
          preferredRecordMode: ComposerRecordMode.voice,
          onStart: () async {},
          onStop: () async {},
          onCancel: () async {},
          onStartVideo: () async {},
          onStopVideo: () async {},
          onCancelVideo: () async {},
        ),
      );

      expect(find.byKey(const Key('chat-record-button')), findsOneWidget);
      expect(find.byKey(const Key('chat-voice-button')), findsOneWidget);
      expect(find.byKey(const Key('chat-video-button')), findsNothing);
      expect(find.byIcon(Icons.mic), findsOneWidget);
    },
  );

  testWidgets('voice record action does not expose mode hint as tooltip', (
    tester,
  ) async {
    await tester.pumpWidget(
      buildSubject(
        videoAvailable: true,
        preferredRecordMode: ComposerRecordMode.voice,
        onStart: () async {},
        onStop: () async {},
        onCancel: () async {},
        onStartVideo: () async {},
        onStopVideo: () async {},
        onCancelVideo: () async {},
      ),
    );

    expect(
      find.byTooltip('Hold to record audio. Tap to switch to video.'),
      findsNothing,
    );
  });

  testWidgets('tap microphone stores video and renders camera after rebuild', (
    tester,
  ) async {
    var preferredRecordMode = ComposerRecordMode.voice;

    Widget subject() => buildSubject(
      videoAvailable: true,
      preferredRecordMode: preferredRecordMode,
      onPreferredRecordModeChanged: (mode) async {
        preferredRecordMode = mode;
      },
      onStart: () async {},
      onStop: () async {},
      onCancel: () async {},
      onStartVideo: () async {},
      onStopVideo: () async {},
      onCancelVideo: () async {},
    );

    await tester.pumpWidget(subject());
    await tester.tap(find.byKey(const Key('chat-voice-button')));
    await tester.pump();

    expect(
      find.text('Hold to record video. Tap to switch to audio.'),
      findsOneWidget,
    );

    await tester.pump(const Duration(seconds: 2));
    await tester.pump(const Duration(milliseconds: 250));

    expect(
      find.text('Hold to record video. Tap to switch to audio.'),
      findsNothing,
    );

    await tester.pumpWidget(subject());

    expect(preferredRecordMode, ComposerRecordMode.video);
    expect(find.byKey(const Key('chat-video-button')), findsOneWidget);
    expect(find.byKey(const Key('chat-voice-button')), findsNothing);
    expect(find.byIcon(Icons.videocam), findsOneWidget);
  });

  testWidgets('video record action does not expose mode hint as tooltip', (
    tester,
  ) async {
    await tester.pumpWidget(
      buildSubject(
        videoAvailable: true,
        preferredRecordMode: ComposerRecordMode.video,
        onStart: () async {},
        onStop: () async {},
        onCancel: () async {},
        onStartVideo: () async {},
        onStopVideo: () async {},
        onCancelVideo: () async {},
      ),
    );

    expect(
      find.byTooltip('Hold to record video. Tap to switch to audio.'),
      findsNothing,
    );
  });

  testWidgets('tap camera stores voice and renders microphone after rebuild', (
    tester,
  ) async {
    var preferredRecordMode = ComposerRecordMode.video;

    Widget subject() => buildSubject(
      videoAvailable: true,
      preferredRecordMode: preferredRecordMode,
      onPreferredRecordModeChanged: (mode) async {
        preferredRecordMode = mode;
      },
      onStart: () async {},
      onStop: () async {},
      onCancel: () async {},
      onStartVideo: () async {},
      onStopVideo: () async {},
      onCancelVideo: () async {},
    );

    await tester.pumpWidget(subject());
    await tester.tap(find.byKey(const Key('chat-video-button')));
    await tester.pump();
    await tester.pumpWidget(subject());

    expect(preferredRecordMode, ComposerRecordMode.voice);
    expect(find.byKey(const Key('chat-voice-button')), findsOneWidget);
    expect(find.byKey(const Key('chat-video-button')), findsNothing);
    expect(find.byIcon(Icons.mic), findsOneWidget);
  });

  testWidgets(
    'stored video falls back to microphone when video unavailable without overwriting preference',
    (tester) async {
      var preferenceChanges = 0;
      var preferredRecordMode = ComposerRecordMode.video;

      await tester.pumpWidget(
        buildSubject(
          preferredRecordMode: preferredRecordMode,
          onPreferredRecordModeChanged: (mode) async {
            preferenceChanges += 1;
            preferredRecordMode = mode;
          },
          videoAvailable: false,
          onStart: () async {},
          onStop: () async {},
          onCancel: () async {},
          onStartVideo: () async {},
          onStopVideo: () async {},
          onCancelVideo: () async {},
        ),
      );

      expect(preferredRecordMode, ComposerRecordMode.video);
      expect(preferenceChanges, 0);
      expect(find.byKey(const Key('chat-voice-button')), findsOneWidget);
      expect(find.byKey(const Key('chat-video-button')), findsNothing);
      expect(find.byIcon(Icons.mic), findsOneWidget);
    },
  );

  testWidgets('holding camera starts and stops video callbacks only', (
    tester,
  ) async {
    var voiceStarted = 0;
    var voiceStopped = 0;
    var videoStarted = 0;
    var videoStopped = 0;

    await tester.pumpWidget(
      buildSubject(
        videoAvailable: true,
        preferredRecordMode: ComposerRecordMode.video,
        onStart: () async => voiceStarted += 1,
        onStop: () async => voiceStopped += 1,
        onCancel: () async {},
        onStartVideo: () async => videoStarted += 1,
        onStopVideo: () async => videoStopped += 1,
        onCancelVideo: () async {},
      ),
    );

    final center = tester.getCenter(find.byKey(const Key('chat-video-button')));
    final gesture = await tester.startGesture(center);
    await tester.pump(const Duration(milliseconds: 200));
    await gesture.up();
    await tester.pump();

    expect(voiceStarted, 0);
    expect(voiceStopped, 0);
    expect(videoStarted, 1);
    expect(videoStopped, 1);
  });

  testWidgets(
    'short hold with both modes available toggles instead of recording',
    (tester) async {
      var preferredRecordMode = ComposerRecordMode.voice;
      var voiceStarted = 0;
      var voiceStopped = 0;

      await tester.pumpWidget(
        buildSubject(
          videoAvailable: true,
          preferredRecordMode: preferredRecordMode,
          onPreferredRecordModeChanged: (mode) async {
            preferredRecordMode = mode;
          },
          onStart: () async => voiceStarted += 1,
          onStop: () async => voiceStopped += 1,
          onCancel: () async {},
          onStartVideo: () async {},
          onStopVideo: () async {},
          onCancelVideo: () async {},
        ),
      );

      final center = tester.getCenter(
        find.byKey(const Key('chat-voice-button')),
      );
      final gesture = await tester.startGesture(center);
      await tester.pump(const Duration(milliseconds: 16));
      await gesture.up();
      await tester.pump();

      expect(preferredRecordMode, ComposerRecordMode.video);
      expect(voiceStarted, 0);
      expect(voiceStopped, 0);
    },
  );

  testWidgets('available mode without start callback shows disabled send', (
    tester,
  ) async {
    await tester.pumpWidget(
      buildSubject(
        voiceAvailable: false,
        videoAvailable: true,
        preferredRecordMode: ComposerRecordMode.video,
        onStart: () async {},
        onStop: () async {},
        onCancel: () async {},
      ),
    );

    expect(find.byKey(const Key('chat-record-button')), findsNothing);
    expect(find.byKey(const Key('chat-video-button')), findsNothing);
    expect(find.byKey(const Key('chat-send-button')), findsOneWidget);
    final sendButton = tester.widget<IconButton>(
      find.byKey(const Key('chat-send-button')),
    );
    expect(sendButton.onPressed, isNull);
  });

  testWidgets('quick voice-only gesture starts and stops recording', (
    tester,
  ) async {
    var preferenceChanges = 0;
    var started = 0;
    var stopped = 0;

    await tester.pumpWidget(
      buildSubject(
        onPreferredRecordModeChanged: (_) async => preferenceChanges += 1,
        onStart: () async => started += 1,
        onStop: () async => stopped += 1,
        onCancel: () async {},
      ),
    );

    final center = tester.getCenter(find.byKey(const Key('chat-voice-button')));
    final gesture = await tester.startGesture(center);
    await gesture.up();
    await tester.pump();

    expect(preferenceChanges, 0);
    expect(started, 1);
    expect(stopped, 1);
  });

  testWidgets('preference persistence errors do not surface from tap toggle', (
    tester,
  ) async {
    await tester.pumpWidget(
      buildSubject(
        videoAvailable: true,
        onPreferredRecordModeChanged: (_) async {
          throw StateError('settings unavailable');
        },
        onStart: () async {},
        onStop: () async {},
        onCancel: () async {},
        onStartVideo: () async {},
        onStopVideo: () async {},
        onCancelVideo: () async {},
      ),
    );

    await tester.tap(find.byKey(const Key('chat-voice-button')));
    await tester.pump();

    expect(tester.takeException(), isNull);
  });
}
