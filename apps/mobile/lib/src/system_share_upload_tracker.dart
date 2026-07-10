import 'dart:async';

import 'hognet_api.dart';

class SystemShareUploadTracker {
  SystemShareUploadTracker({
    required this.isActive,
    required this.onError,
    required this.onFinished,
  });

  final bool Function() isActive;
  final void Function(String message) onError;
  final Future<void> Function(ContactSummary target) onFinished;

  final Map<String, FileUploadTask> _tasks = {};
  final Map<String, StreamSubscription<FileUploadProgress>> _subscriptions = {};

  void track(FileUploadTask task, ContactSummary target) {
    final transferId = task.transfer.transferId;
    if (_tasks.containsKey(transferId)) {
      return;
    }

    var finishRequestedBeforeRegistration = false;
    Future<void> finish() {
      if (!_tasks.containsKey(transferId)) {
        finishRequestedBeforeRegistration = true;
        return Future.value();
      }

      return _finish(transferId, target);
    }

    late final StreamSubscription<FileUploadProgress> subscription;
    subscription = task.progress.listen(
      (progress) {
        if (!isActive() || progress.transferId != transferId) {
          return;
        }

        if (progress.status == 'failed') {
          onError(progress.error ?? 'file upload failed');
          unawaited(finish());
          return;
        }

        if (progress.status == 'canceled' || progress.status == 'completed') {
          unawaited(finish());
        }
      },
      onError: (Object error) {
        if (isActive()) {
          onError(error.toString());
        }
        unawaited(finish());
      },
      onDone: () => unawaited(finish()),
    );

    _tasks[transferId] = task;
    _subscriptions[transferId] = subscription;
    if (finishRequestedBeforeRegistration) {
      unawaited(_finish(transferId, target));
    }
  }

  Future<void> _finish(String transferId, ContactSummary target) async {
    final task = _tasks.remove(transferId);
    final subscription = _subscriptions.remove(transferId);
    if (task == null && subscription == null) {
      return;
    }

    if (!isActive()) {
      return;
    }

    await onFinished(target);
  }

  void dispose() {
    for (final subscription in _subscriptions.values) {
      unawaited(subscription.cancel());
    }
    for (final task in _tasks.values) {
      unawaited(task.cancel());
    }
    _subscriptions.clear();
    _tasks.clear();
  }
}
