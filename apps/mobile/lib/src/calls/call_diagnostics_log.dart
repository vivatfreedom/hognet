// ignore_for_file: prefer_initializing_formals

import 'dart:convert';
import 'dart:io';

import 'package:path_provider/path_provider.dart';

const defaultCallDiagnosticsMaxEvents = 500;

class CallDiagnosticsEvent {
  const CallDiagnosticsEvent({
    required this.timestampMillis,
    required this.category,
    required this.message,
    required this.details,
  });

  final int timestampMillis;
  final String category;
  final String message;
  final Map<String, Object?> details;

  Map<String, Object?> toJson() => {
    'timestampMillis': timestampMillis,
    'category': category,
    'message': message,
    'details': details,
  };

  static CallDiagnosticsEvent? fromJson(Object? value) {
    if (value is! Map) {
      return null;
    }

    final json = Map<String, Object?>.from(value);
    final timestampMillis = json['timestampMillis'];
    final category = json['category'];
    final message = json['message'];
    final details = json['details'];

    if (timestampMillis is! int || category is! String || message is! String) {
      return null;
    }

    return CallDiagnosticsEvent(
      timestampMillis: timestampMillis,
      category: category,
      message: message,
      details: details is Map ? _safeStringKeyedMap(details) : const {},
    );
  }
}

abstract interface class CallDiagnosticsStore {
  Future<String?> readText();

  Future<void> writeText(String text);
}

class FileCallDiagnosticsStore implements CallDiagnosticsStore {
  const FileCallDiagnosticsStore();

  @override
  Future<String?> readText() async {
    final file = await _file();
    if (!file.existsSync()) {
      return null;
    }

    return file.readAsString();
  }

  @override
  Future<void> writeText(String text) async {
    final file = await _file();
    await file.parent.create(recursive: true);
    await file.writeAsString(text);
  }

  Future<File> _file() async {
    final directory = await getApplicationSupportDirectory();

    return File(
      '${directory.path}${Platform.pathSeparator}call_diagnostics.json',
    );
  }
}

class MemoryCallDiagnosticsStore implements CallDiagnosticsStore {
  String? text;

  @override
  Future<String?> readText() async => text;

  @override
  Future<void> writeText(String text) async {
    this.text = text;
  }
}

class CallDiagnosticsLog {
  CallDiagnosticsLog({
    CallDiagnosticsStore store = const FileCallDiagnosticsStore(),
    this.maxEvents = defaultCallDiagnosticsMaxEvents,
  }) : _store = store;

  final CallDiagnosticsStore _store;
  final int maxEvents;
  Future<void> _writeQueue = Future<void>.value();

  Future<void> record({
    required String category,
    required String message,
    Map<String, Object?> details = const {},
    int? timestampMillis,
  }) {
    final event = CallDiagnosticsEvent(
      timestampMillis: timestampMillis ?? DateTime.now().millisecondsSinceEpoch,
      category: category,
      message: message,
      details: _sanitizeDetails(details),
    );

    _writeQueue = _writeQueue
        .catchError((Object _) {})
        .then((_) => _append(event))
        .catchError((Object _) {});

    return _writeQueue;
  }

  Future<List<CallDiagnosticsEvent>> read() async {
    await _writeQueue.catchError((Object _) {});
    return _readEvents();
  }

  Future<void> clear() {
    _writeQueue = _writeQueue
        .catchError((Object _) {})
        .then((_) => _store.writeText('[]'))
        .catchError((Object _) {});

    return _writeQueue;
  }

  Future<String> format() async {
    final events = await read();
    return formatEvents(events);
  }

  String formatEvents(List<CallDiagnosticsEvent> events) {
    if (events.isEmpty) {
      return 'HOGNET call diagnostics\nNo call diagnostics.';
    }

    final buffer = StringBuffer('HOGNET call diagnostics');
    for (final event in events.reversed) {
      buffer
        ..writeln()
        ..writeln(
          '${_formatTimestamp(event.timestampMillis)} '
          '${event.category}: ${event.message}',
        );

      for (final entry in event.details.entries) {
        buffer.writeln('  ${entry.key}: ${_formatValue(entry.value)}');
      }
    }

    return buffer.toString();
  }

  Future<void> _append(CallDiagnosticsEvent event) async {
    final events = await _readEvents();
    events.add(event);
    final cappedEvents = events.length <= maxEvents
        ? events
        : events.sublist(events.length - maxEvents);
    await _store.writeText(
      jsonEncode([for (final event in cappedEvents) event.toJson()]),
    );
  }

  Future<List<CallDiagnosticsEvent>> _readEvents() async {
    final String? text;
    try {
      text = await _store.readText();
    } catch (_) {
      return [];
    }
    if (text == null || text.trim().isEmpty) {
      return [];
    }

    try {
      final decoded = jsonDecode(text);
      if (decoded is! List) {
        return [];
      }

      final events = <CallDiagnosticsEvent>[];
      for (final item in decoded) {
        final event = CallDiagnosticsEvent.fromJson(item);
        if (event != null) {
          events.add(event);
        }
      }

      return events;
    } catch (_) {
      return [];
    }
  }
}

Map<String, Object?> _sanitizeDetails(Map<String, Object?> details) {
  return {
    for (final entry in details.entries)
      entry.key: _isSensitiveKey(entry.key)
          ? '<redacted>'
          : _sanitizeValue(entry.value),
  };
}

Object? _sanitizeValue(Object? value) {
  if (value is Map) {
    return {
      for (final entry in value.entries)
        entry.key.toString(): _isSensitiveKey(entry.key.toString())
            ? '<redacted>'
            : _sanitizeValue(entry.value),
    };
  }
  if (value is Iterable) {
    return [for (final item in value) _sanitizeValue(item)];
  }
  if (value is String) {
    if (_looksSensitiveValue(value)) {
      return '<redacted>';
    }

    return value.length <= 512 ? value : '${value.substring(0, 512)}...';
  }

  return value;
}

bool _isSensitiveKey(String key) {
  final normalized = key.toLowerCase();
  const sensitiveParts = [
    'sdp',
    'candidate',
    'credential',
    'password',
    'token',
    'secret',
    'username',
  ];

  return sensitiveParts.any(normalized.contains);
}

bool _looksSensitiveValue(String value) {
  final trimmed = value.trimLeft();
  return trimmed.startsWith('v=0') ||
      trimmed.startsWith('candidate:') ||
      trimmed.contains('\na=candidate:') ||
      trimmed.contains('\r\na=candidate:');
}

Map<String, Object?> _safeStringKeyedMap(Map<Object?, Object?> value) {
  return {for (final entry in value.entries) entry.key.toString(): entry.value};
}

String _formatValue(Object? value) {
  if (value is Map) {
    return value.entries
        .map((entry) => '${entry.key}: ${_formatValue(entry.value)}')
        .join(', ');
  }
  if (value is Iterable) {
    return '[${value.map(_formatValue).join(', ')}]';
  }
  return value.toString();
}

String _formatTimestamp(int timestampMillis) {
  final date = DateTime.fromMillisecondsSinceEpoch(timestampMillis);
  return '${date.year.toString().padLeft(4, '0')}-'
      '${date.month.toString().padLeft(2, '0')}-'
      '${date.day.toString().padLeft(2, '0')} '
      '${date.hour.toString().padLeft(2, '0')}:'
      '${date.minute.toString().padLeft(2, '0')}:'
      '${date.second.toString().padLeft(2, '0')}.'
      '${date.millisecond.toString().padLeft(3, '0')}';
}
