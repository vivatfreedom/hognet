import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../calls/call_diagnostics_log.dart';
import '../widgets/escape_pop_scope.dart';

class CallDiagnosticsScreen extends StatefulWidget {
  const CallDiagnosticsScreen({super.key, required this.diagnosticsLog});

  final CallDiagnosticsLog diagnosticsLog;

  @override
  State<CallDiagnosticsScreen> createState() => _CallDiagnosticsScreenState();
}

class _CallDiagnosticsScreenState extends State<CallDiagnosticsScreen> {
  late Future<List<CallDiagnosticsEvent>> _events = widget.diagnosticsLog
      .read();

  void _refresh() {
    setState(() {
      _events = widget.diagnosticsLog.read();
    });
  }

  Future<void> _copy() async {
    final text = await widget.diagnosticsLog.format();
    await Clipboard.setData(ClipboardData(text: text));
    if (!mounted) {
      return;
    }

    ScaffoldMessenger.of(
      context,
    ).showSnackBar(const SnackBar(content: Text('Copied')));
  }

  Future<void> _clear() async {
    await widget.diagnosticsLog.clear();
    if (mounted) {
      _refresh();
    }
  }

  @override
  Widget build(BuildContext context) {
    return EscapePopScope(
      child: Scaffold(
        key: const Key('call-diagnostics-screen'),
        appBar: AppBar(
          title: const Text('Call diagnostics'),
          actions: [
            IconButton(
              key: const Key('call-diagnostics-refresh'),
              tooltip: 'Refresh',
              onPressed: _refresh,
              icon: const Icon(Icons.refresh),
            ),
            IconButton(
              key: const Key('call-diagnostics-copy'),
              tooltip: 'Copy',
              onPressed: _copy,
              icon: const Icon(Icons.copy),
            ),
            IconButton(
              key: const Key('call-diagnostics-clear'),
              tooltip: 'Clear',
              onPressed: _clear,
              icon: const Icon(Icons.delete_outline),
            ),
          ],
        ),
        body: SafeArea(
          child: FutureBuilder<List<CallDiagnosticsEvent>>(
            future: _events,
            builder: (context, snapshot) {
              final events = snapshot.data;
              if (events == null) {
                return const Center(child: CircularProgressIndicator());
              }
              if (events.isEmpty) {
                return const Center(child: Text('No call diagnostics'));
              }

              final newestFirst = events.reversed.toList(growable: false);
              return ListView.separated(
                padding: const EdgeInsets.all(16),
                itemCount: newestFirst.length,
                separatorBuilder: (context, index) => const Divider(height: 1),
                itemBuilder: (context, index) {
                  final event = newestFirst[index];
                  return ListTile(
                    title: Text(
                      '${_timeOfDay(event.timestampMillis)} '
                      '${event.category}: ${event.message}',
                    ),
                    subtitle: event.details.isEmpty
                        ? null
                        : Text(_formatDetails(event.details)),
                  );
                },
              );
            },
          ),
        ),
      ),
    );
  }
}

String _formatDetails(Map<String, Object?> details) {
  return details.entries
      .map((entry) => '${entry.key}: ${_formatValue(entry.value)}')
      .join('\n');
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

String _timeOfDay(int timestampMillis) {
  final date = DateTime.fromMillisecondsSinceEpoch(timestampMillis);
  return '${date.hour.toString().padLeft(2, '0')}:'
      '${date.minute.toString().padLeft(2, '0')}:'
      '${date.second.toString().padLeft(2, '0')}';
}
