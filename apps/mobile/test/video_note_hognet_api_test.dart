import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/hognet_api.dart';

void main() {
  test('video note transfer input carries metadata and thumbnail', () {
    final input = FileTransferInput(
      path: '/tmp/video-note.mp4',
      fileName: 'video-note.mp4',
      mimeType: 'video/mp4',
      presentation: 'video_note',
      videoNote: const VideoNoteMessageMetadata(
        durationMillis: 4200,
        width: 480,
        height: 480,
      ),
      videoNoteThumbnail: FileTransferThumbnailInput(
        mimeType: 'image/jpeg',
        width: 128,
        height: 128,
        bytes: Uint8List.fromList([1, 2, 3]),
      ),
    );

    expect(input.presentation, 'video_note');
    expect(input.videoNote?.width, 480);
    expect(input.videoNoteThumbnail?.bytes, [1, 2, 3]);
  });

  test('call signal apply summary exposes bridge fields', () {
    const summary = CallSignalApplySummary(
      callId: 'call:bridge',
      status: 'connecting',
      changed: true,
      buffered: false,
      appliedBufferedEvents: 2,
      ignoredReason: null,
    );

    expect(summary.callId, 'call:bridge');
    expect(summary.status, 'connecting');
    expect(summary.changed, isTrue);
    expect(summary.buffered, isFalse);
    expect(summary.appliedBufferedEvents, 2);
    expect(summary.ignoredReason, isNull);
  });

  test('mailbox sync summary carries call signal applications', () {
    const summary = MailboxSyncSummary(
      receivedMessages: 0,
      joinAcks: 0,
      acknowledgedMessages: 1,
      callSignalApplications: [
        CallSignalApplySummary(
          callId: 'call:mailbox-bridge',
          status: 'incoming_ringing',
          changed: true,
          buffered: false,
          appliedBufferedEvents: 0,
        ),
      ],
    );

    expect(summary.callSignalApplications, hasLength(1));
    expect(summary.callSignalApplications.single.callId, 'call:mailbox-bridge');
    expect(summary.callSignalApplications.single.changed, isTrue);
  });
}
