import 'package:flutter/material.dart';

import '../hognet_api.dart';
import '../i18n/strings.g.dart';
import '../widgets/escape_pop_scope.dart';
import '../widgets/message_box.dart';

class RelaySettingsScreen extends StatefulWidget {
  const RelaySettingsScreen({
    super.key,
    required this.relays,
    required this.onCheckRelayStatus,
    required this.onRefreshRelays,
    required this.onAddRelay,
  });

  final List<RelaySummary> relays;
  final Future<RelayStatusSummary> Function(String endpoint) onCheckRelayStatus;
  final Future<List<RelaySummary>> Function() onRefreshRelays;
  final Future<List<RelaySummary>> Function(String endpoint) onAddRelay;

  @override
  State<RelaySettingsScreen> createState() => _RelaySettingsScreenState();
}

class _RelaySettingsScreenState extends State<RelaySettingsScreen> {
  final TextEditingController _relayEndpointController =
      TextEditingController();
  late List<RelaySummary> _relays = List.of(widget.relays);
  final Map<String, _RelayStatus> _statuses = {};
  bool _isRefreshing = false;
  bool _isChecking = false;
  String? _error;

  bool get _canAddRelay => _relayEndpointController.text.trim().isNotEmpty;

  bool get _canRefreshRelays =>
      !_isRefreshing &&
      !_isChecking &&
      _relays.any((relay) => relay.endpoints.isNotEmpty);

  bool get _canCheckRelays =>
      !_isRefreshing &&
      !_isChecking &&
      _relays.any((relay) => _canCheckRelay(relay));

  @override
  void initState() {
    super.initState();
    _relayEndpointController.addListener(_refresh);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) {
        _refreshAndCheckRelays();
      }
    });
  }

  @override
  void dispose() {
    _relayEndpointController.dispose();
    super.dispose();
  }

  void _refresh() {
    if (mounted) {
      setState(() {});
    }
  }

  Future<void> _addRelay() async {
    if (!_canAddRelay) {
      return;
    }

    final endpoint = _relayEndpointController.text.trim();

    try {
      final relays = await widget.onAddRelay(endpoint);

      if (!mounted) {
        return;
      }

      setState(() {
        _relays = relays;
        _markEndpointOnline(endpoint, relays);
        _relayEndpointController.clear();
        _error = null;
      });
    } catch (error) {
      if (mounted) {
        setState(() => _error = error.toString());
      }
    }
  }

  void _markEndpointOnline(String endpoint, List<RelaySummary> relays) {
    for (final relay in relays) {
      if (relay.endpoints.contains(endpoint)) {
        _statuses[relay.relayId] = _RelayStatus.online;
      }
    }
  }

  Future<void> _checkRelays() async {
    if (!_canCheckRelays) {
      return;
    }

    setState(() {
      _isChecking = true;
      _error = null;
      for (final relay in _relays) {
        if (_canCheckRelay(relay)) {
          _statuses[relay.relayId] = _RelayStatus.checking;
        }
      }
    });

    for (final relay in _relays) {
      if (!_canCheckRelay(relay)) {
        continue;
      }

      final endpoint = relay.endpoints.first;

      try {
        final status = await widget.onCheckRelayStatus(endpoint);

        if (!mounted) {
          return;
        }

        setState(() {
          _statuses[relay.relayId] = _RelayStatus.fromApi(status.status);
        });
      } catch (error) {
        if (!mounted) {
          return;
        }

        setState(() {
          _statuses[relay.relayId] = _RelayStatus.offline;
          _error = error.toString();
        });
      }
    }

    if (mounted) {
      setState(() => _isChecking = false);
    }
  }

  Future<void> _refreshAndCheckRelays() async {
    if (_canRefreshRelays) {
      setState(() {
        _isRefreshing = true;
        _error = null;
        for (final relay in _relays) {
          if (relay.endpoints.isNotEmpty) {
            _statuses[relay.relayId] = _RelayStatus.checking;
          }
        }
      });

      try {
        final relays = await widget.onRefreshRelays();

        if (!mounted) {
          return;
        }

        setState(() {
          _relays = relays;
          _error = null;
        });
      } catch (error) {
        if (!mounted) {
          return;
        }

        setState(() => _error = error.toString());
      } finally {
        if (mounted) {
          setState(() => _isRefreshing = false);
        }
      }
    }

    await _checkRelays();
  }

  bool _canCheckRelay(RelaySummary relay) {
    return !_isExpired(relay) && relay.endpoints.isNotEmpty;
  }

  bool _isExpired(RelaySummary relay) {
    return relay.expiresAtMillis <= DateTime.now().millisecondsSinceEpoch;
  }

  _RelayStatus _statusFor(RelaySummary relay) {
    final status = _statuses[relay.relayId];

    if (status == _RelayStatus.checking) {
      return status!;
    }

    if (_isExpired(relay)) {
      return _RelayStatus.expired;
    }

    if (relay.endpoints.isEmpty) {
      return _RelayStatus.invalid;
    }

    return status ?? _RelayStatus.unknown;
  }

  @override
  Widget build(BuildContext context) {
    final l10n = context.t;

    return EscapePopScope(
      child: Scaffold(
        key: const Key('relay-settings-screen'),
        appBar: AppBar(title: Text(l10n.relays)),
        body: SafeArea(
          child: Center(
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 620),
              child: ListView(
                padding: const EdgeInsets.all(20),
                children: [
                  Text(
                    l10n.relayPool,
                    style: Theme.of(context).textTheme.headlineSmall?.copyWith(
                      fontWeight: FontWeight.w800,
                    ),
                  ),
                  const SizedBox(height: 6),
                  Text(
                    l10n.relayPoolHelp,
                    style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                      color: Theme.of(context).colorScheme.onSurfaceVariant,
                    ),
                  ),
                  const SizedBox(height: 14),
                  Align(
                    alignment: Alignment.centerLeft,
                    child: OutlinedButton.icon(
                      key: const Key('settings-check-relays'),
                      onPressed: _canRefreshRelays
                          ? _refreshAndCheckRelays
                          : null,
                      icon: Icon(
                        _isRefreshing || _isChecking
                            ? Icons.sync_outlined
                            : Icons.refresh_outlined,
                      ),
                      label: Text(
                        _isRefreshing
                            ? l10n.refreshingRelays
                            : _isChecking
                            ? l10n.checkingRelays
                            : l10n.refreshRelays,
                      ),
                    ),
                  ),
                  const SizedBox(height: 18),
                  if (_error case final error?) ...[
                    ErrorMessage(message: error),
                    const SizedBox(height: 12),
                  ],
                  for (final relay in _relays)
                    _RelayTile(relay: relay, status: _statusFor(relay)),
                  if (_relays.isEmpty) ...[
                    const _EmptyRelayState(),
                    const SizedBox(height: 12),
                  ],
                  TextField(
                    key: const Key('settings-relay-endpoint'),
                    controller: _relayEndpointController,
                    textInputAction: TextInputAction.done,
                    onSubmitted: (_) {
                      if (_canAddRelay) {
                        _addRelay();
                      }
                    },
                    decoration: InputDecoration(
                      labelText: l10n.relayEndpoint,
                      hintText: 'http://127.0.0.1:8080',
                      prefixIcon: const Icon(Icons.dns_outlined),
                    ),
                  ),
                  const SizedBox(height: 10),
                  FilledButton.icon(
                    key: const Key('settings-add-relay'),
                    onPressed: _canAddRelay ? _addRelay : null,
                    icon: const Icon(Icons.add_link_outlined),
                    label: Text(l10n.addRelay),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _RelayTile extends StatelessWidget {
  const _RelayTile({required this.relay, required this.status});

  final RelaySummary relay;
  final _RelayStatus status;

  @override
  Widget build(BuildContext context) {
    final endpoint = relay.endpoints.isEmpty
        ? context.t.noEndpoint
        : relay.endpoints.first;
    final colorScheme = Theme.of(context).colorScheme;

    return Padding(
      padding: const EdgeInsets.only(bottom: 10),
      child: DecoratedBox(
        decoration: BoxDecoration(
          color: colorScheme.surface,
          border: Border.all(color: Theme.of(context).dividerColor),
          borderRadius: BorderRadius.circular(8),
        ),
        child: Padding(
          padding: const EdgeInsets.all(14),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                children: [
                  Expanded(
                    child: Text(
                      relay.relayId,
                      style: Theme.of(context).textTheme.titleMedium?.copyWith(
                        fontWeight: FontWeight.w700,
                      ),
                    ),
                  ),
                  _RelayStatusChip(status: status),
                ],
              ),
              const SizedBox(height: 6),
              Text(endpoint),
              const SizedBox(height: 6),
              Text(
                context.t.expires(
                  value: _formatRelayExpiry(context, relay.expiresAtMillis),
                ),
                style: Theme.of(context).textTheme.bodySmall?.copyWith(
                  color: colorScheme.onSurfaceVariant,
                ),
              ),
              const SizedBox(height: 4),
              Text(
                relay.capabilities.join(', '),
                style: Theme.of(context).textTheme.bodySmall,
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _RelayStatusChip extends StatelessWidget {
  const _RelayStatusChip({required this.status});

  final _RelayStatus status;

  @override
  Widget build(BuildContext context) {
    final style = _RelayStatusStyle.fromStatus(status, context.t);

    return DecoratedBox(
      decoration: BoxDecoration(
        color: style.backgroundColor,
        borderRadius: BorderRadius.circular(8),
      ),
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 4),
        child: Text(style.label, style: TextStyle(color: style.color)),
      ),
    );
  }
}

class _EmptyRelayState extends StatelessWidget {
  const _EmptyRelayState();

  @override
  Widget build(BuildContext context) {
    final colorScheme = Theme.of(context).colorScheme;

    return DecoratedBox(
      decoration: BoxDecoration(
        color: colorScheme.surface,
        border: Border.all(color: Theme.of(context).dividerColor),
        borderRadius: BorderRadius.circular(8),
      ),
      child: Padding(
        padding: const EdgeInsets.all(14),
        child: Text(context.t.noRelaysYet),
      ),
    );
  }
}

String _formatRelayExpiry(BuildContext context, int expiresAtMillis) {
  final value = DateTime.fromMillisecondsSinceEpoch(expiresAtMillis).toLocal();
  final locale = Localizations.localeOf(context).languageCode;

  final year = value.year.toString().padLeft(4, '0');
  final month = value.month.toString().padLeft(2, '0');
  final day = value.day.toString().padLeft(2, '0');
  final hour = value.hour.toString().padLeft(2, '0');
  final minute = value.minute.toString().padLeft(2, '0');

  if (locale == 'ru') {
    return '$day.$month.$year $hour:$minute';
  }

  return '$year-$month-$day $hour:$minute';
}

enum _RelayStatus {
  unknown,
  checking,
  online,
  offline,
  invalid,
  expired;

  static _RelayStatus fromApi(String status) {
    return switch (status) {
      'online' => _RelayStatus.online,
      'offline' => _RelayStatus.offline,
      'invalid' => _RelayStatus.invalid,
      'expired' => _RelayStatus.expired,
      _ => _RelayStatus.unknown,
    };
  }
}

class _RelayStatusStyle {
  const _RelayStatusStyle({
    required this.label,
    required this.color,
    required this.backgroundColor,
  });

  final String label;
  final Color color;
  final Color backgroundColor;

  static _RelayStatusStyle fromStatus(_RelayStatus status, Translations l10n) {
    return switch (status) {
      _RelayStatus.online => _RelayStatusStyle(
        label: l10n.online,
        color: Color(0xFF0F766E),
        backgroundColor: Color(0xFFE6F4F1),
      ),
      _RelayStatus.offline => _RelayStatusStyle(
        label: l10n.offline,
        color: Color(0xFFB42318),
        backgroundColor: Color(0xFFFFE8E6),
      ),
      _RelayStatus.invalid => _RelayStatusStyle(
        label: l10n.invalid,
        color: Color(0xFFB45309),
        backgroundColor: Color(0xFFFFF4D6),
      ),
      _RelayStatus.expired => _RelayStatusStyle(
        label: l10n.expired,
        color: Color(0xFF6B7280),
        backgroundColor: Color(0xFFE5E7EB),
      ),
      _RelayStatus.checking => _RelayStatusStyle(
        label: l10n.checking,
        color: Color(0xFF2563EB),
        backgroundColor: Color(0xFFEFF6FF),
      ),
      _RelayStatus.unknown => _RelayStatusStyle(
        label: l10n.unknown,
        color: Color(0xFF475569),
        backgroundColor: Color(0xFFEFF3F1),
      ),
    };
  }
}
