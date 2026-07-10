import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/widgets/video_note_preview_visibility.dart';

void main() {
  testWidgets('visibility builder updates from viewport revision', (
    tester,
  ) async {
    final revision = ValueNotifier<int>(0);
    final scrollController = ScrollController();
    final visibleStates = <bool>[];
    addTearDown(revision.dispose);
    addTearDown(scrollController.dispose);
    tester.view.devicePixelRatio = 1;
    tester.view.physicalSize = const Size(300, 300);
    addTearDown(tester.view.reset);

    await tester.pumpWidget(
      MaterialApp(
        home: SizedBox(
          width: 300,
          height: 300,
          child: VideoNotePreviewVisibilityScope(
            revision: revision,
            child: SingleChildScrollView(
              controller: scrollController,
              child: Column(
                children: [
                  const SizedBox(height: 500),
                  VideoNotePreviewVisibilityBuilder(
                    builder: (context, visible) {
                      visibleStates.add(visible);
                      return const SizedBox(
                        key: Key('video-note-preview-visibility-target'),
                        width: 100,
                        height: 100,
                      );
                    },
                  ),
                  const SizedBox(height: 500),
                ],
              ),
            ),
          ),
        ),
      ),
    );
    await tester.pump();

    expect(visibleStates.last, isFalse);

    scrollController.jumpTo(430);
    revision.value += 1;
    await tester.pump();
    await tester.pump();

    expect(visibleStates.last, isTrue);
  });

  testWidgets('visibility builder suppresses previews while scrolling', (
    tester,
  ) async {
    final revision = ValueNotifier<int>(0);
    final scrolling = ValueNotifier<bool>(false);
    final visibleStates = <bool>[];
    addTearDown(revision.dispose);
    addTearDown(scrolling.dispose);
    tester.view.devicePixelRatio = 1;
    tester.view.physicalSize = const Size(300, 300);
    addTearDown(tester.view.reset);

    await tester.pumpWidget(
      MaterialApp(
        home: SizedBox(
          width: 300,
          height: 300,
          child: VideoNotePreviewVisibilityScope(
            revision: revision,
            scrolling: scrolling,
            child: VideoNotePreviewVisibilityBuilder(
              builder: (context, visible) {
                visibleStates.add(visible);
                return const SizedBox(
                  key: Key('video-note-preview-visibility-target'),
                  width: 100,
                  height: 100,
                );
              },
            ),
          ),
        ),
      ),
    );
    await tester.pump();
    await tester.pump();

    expect(visibleStates.last, isTrue);

    scrolling.value = true;
    await tester.pump();

    expect(visibleStates.last, isFalse);

    scrolling.value = false;
    await tester.pump();

    expect(visibleStates.last, isTrue);
  });
}
