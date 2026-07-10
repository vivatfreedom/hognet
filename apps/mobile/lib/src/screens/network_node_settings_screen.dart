import 'package:flutter/material.dart';

import '../hognet_api.dart';
import '../i18n/strings.g.dart';
import '../widgets/escape_pop_scope.dart';
import '../widgets/message_box.dart';

class NetworkNodeSettingsScreen extends StatefulWidget {
  const NetworkNodeSettingsScreen({
    super.key,
    required this.nodes,
    required this.networkState,
    required this.onCheckNodeStatus,
    required this.onRefreshNodes,
    required this.onAddNode,
    required this.onRemoveNode,
  });

  final List<NodeSummary> nodes;
  final NetworkStateSummary networkState;
  final Future<NodeStatusSummary> Function(String endpoint) onCheckNodeStatus;
  final Future<NetworkNodeSettingsSnapshot> Function() onRefreshNodes;
  final Future<NetworkNodeSettingsSnapshot> Function(String endpoint) onAddNode;
  final Future<NetworkNodeSettingsSnapshot> Function(String nodeId)
  onRemoveNode;

  @override
  State<NetworkNodeSettingsScreen> createState() =>
      _NetworkNodeSettingsScreenState();
}

class _NetworkNodeSettingsScreenState extends State<NetworkNodeSettingsScreen> {
  final TextEditingController _endpointController = TextEditingController();
  late List<NodeSummary> _nodes = List.of(widget.nodes);
  late NetworkStateSummary _networkState = widget.networkState;
  final Map<String, _NodeStatus> _statuses = {};
  bool _isRefreshing = false;
  bool _isChecking = false;
  String? _error;

  bool get _canAddNode => _endpointController.text.trim().isNotEmpty;

  bool get _canCheckNodes =>
      !_isRefreshing &&
      !_isChecking &&
      _nodes.any((node) => _primaryEndpoint(node) != null);

  @override
  void initState() {
    super.initState();
    _endpointController.addListener(_refresh);
    for (final node in _nodes) {
      _statuses[node.nodeId] = _NodeStatus.fromApi(node.status.status);
    }
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted && _nodes.isNotEmpty) {
        _refreshAndCheckNodes();
      }
    });
  }

  @override
  void dispose() {
    _endpointController.dispose();
    super.dispose();
  }

  void _refresh() {
    if (mounted) {
      setState(() {});
    }
  }

  Future<void> _addNode() async {
    if (!_canAddNode) {
      return;
    }

    final endpoint = _endpointController.text.trim();

    try {
      final snapshot = await widget.onAddNode(endpoint);

      if (!mounted) {
        return;
      }

      setState(() {
        _nodes = snapshot.nodes;
        _networkState = snapshot.networkState;
        _markEndpointOnline(endpoint, snapshot.nodes);
        _endpointController.clear();
        _error = null;
      });
    } catch (error) {
      if (mounted) {
        setState(() => _error = error.toString());
      }
    }
  }

  void _markEndpointOnline(String endpoint, List<NodeSummary> nodes) {
    for (final node in nodes) {
      if (node.endpoints.any(
        (nodeEndpoint) => nodeEndpoint.address == endpoint,
      )) {
        _statuses[node.nodeId] = _NodeStatus.online;
      }
    }
  }

  Future<void> _refreshAndCheckNodes() async {
    if (_isRefreshing || _isChecking) {
      return;
    }

    setState(() {
      _isRefreshing = true;
      _error = null;
    });

    var refreshed = false;

    try {
      final snapshot = await widget.onRefreshNodes();

      if (!mounted) {
        return;
      }

      setState(() {
        _nodes = snapshot.nodes;
        _networkState = snapshot.networkState;
        _error = null;
      });
      refreshed = true;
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

    if (refreshed) {
      await _checkNodes();
    }
  }

  Future<void> _checkNodes() async {
    if (!_canCheckNodes) {
      return;
    }

    setState(() {
      _isChecking = true;
      _error = null;
      for (final node in _nodes) {
        if (_primaryEndpoint(node) != null) {
          _statuses[node.nodeId] = _NodeStatus.checking;
        }
      }
    });

    for (final node in _nodes) {
      final endpoint = _primaryEndpoint(node);
      if (endpoint == null) {
        continue;
      }

      try {
        final status = await widget.onCheckNodeStatus(endpoint);

        if (!mounted) {
          return;
        }

        setState(() {
          _statuses[node.nodeId] = _NodeStatus.fromApi(status.status);
        });
      } catch (error) {
        if (!mounted) {
          return;
        }

        setState(() {
          _statuses[node.nodeId] = _NodeStatus.offline;
          _error = error.toString();
        });
      }
    }

    if (mounted) {
      setState(() => _isChecking = false);
    }
  }

  Future<void> _removeNode(NodeSummary node) async {
    try {
      final snapshot = await widget.onRemoveNode(node.nodeId);

      if (!mounted) {
        return;
      }

      setState(() {
        _nodes = snapshot.nodes;
        _networkState = snapshot.networkState;
        _statuses.remove(node.nodeId);
        _error = null;
      });
    } catch (error) {
      if (mounted) {
        setState(() => _error = error.toString());
      }
    }
  }

  _NodeStatus _statusFor(NodeSummary node) {
    final status = _statuses[node.nodeId];
    if (status == _NodeStatus.checking) {
      return status!;
    }

    if (node.endpoints.isEmpty) {
      return _NodeStatus.invalid;
    }

    return status ?? _NodeStatus.fromApi(node.status.status);
  }

  @override
  Widget build(BuildContext context) {
    final l10n = context.t;

    return EscapePopScope(
      child: Scaffold(
        key: const Key('network-node-settings-screen'),
        appBar: AppBar(title: Text(l10n.networkNodes)),
        body: SafeArea(
          child: Center(
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 620),
              child: ListView(
                padding: const EdgeInsets.all(20),
                children: [
                  Text(
                    l10n.networkNodes,
                    style: Theme.of(context).textTheme.headlineSmall?.copyWith(
                      fontWeight: FontWeight.w800,
                    ),
                  ),
                  const SizedBox(height: 6),
                  Text(
                    _networkStateLabel(context, _networkState.state),
                    key: const Key('network-state-label'),
                    style: Theme.of(context).textTheme.titleMedium?.copyWith(
                      fontWeight: FontWeight.w700,
                    ),
                  ),
                  const SizedBox(height: 14),
                  Align(
                    alignment: Alignment.centerLeft,
                    child: OutlinedButton.icon(
                      key: const Key('settings-check-nodes'),
                      onPressed: _canCheckNodes ? _checkNodes : null,
                      icon: Icon(
                        _isRefreshing || _isChecking
                            ? Icons.sync_outlined
                            : Icons.refresh_outlined,
                      ),
                      label: Text(
                        _isRefreshing
                            ? l10n.refreshingNetworkNodes
                            : _isChecking
                            ? l10n.checkingNetworkNodes
                            : l10n.checkStatus,
                      ),
                    ),
                  ),
                  const SizedBox(height: 18),
                  if (_error case final error?) ...[
                    ErrorMessage(message: error),
                    const SizedBox(height: 12),
                  ],
                  for (final node in _nodes)
                    _NetworkNodeTile(
                      node: node,
                      status: _statusFor(node),
                      onRemove: () => _removeNode(node),
                    ),
                  if (_nodes.isEmpty) ...[
                    const _EmptyNetworkNodeState(),
                    const SizedBox(height: 12),
                  ],
                  TextField(
                    key: const Key('settings-node-endpoint'),
                    controller: _endpointController,
                    textInputAction: TextInputAction.done,
                    onSubmitted: (_) {
                      if (_canAddNode) {
                        _addNode();
                      }
                    },
                    decoration: InputDecoration(
                      labelText: l10n.networkNodeEndpoint,
                      hintText: 'https://node.example',
                      prefixIcon: const Icon(Icons.add_link_outlined),
                    ),
                  ),
                  const SizedBox(height: 10),
                  FilledButton.icon(
                    key: const Key('settings-add-node'),
                    onPressed: _canAddNode ? _addNode : null,
                    icon: const Icon(Icons.qr_code_2_outlined),
                    label: Text(l10n.addNodeFromLinkOrQr),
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

class _NetworkNodeTile extends StatelessWidget {
  const _NetworkNodeTile({
    required this.node,
    required this.status,
    required this.onRemove,
  });

  final NodeSummary node;
  final _NodeStatus status;
  final VoidCallback onRemove;

  @override
  Widget build(BuildContext context) {
    final endpoint = _primaryEndpoint(node) ?? context.t.noEndpoint;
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
                      endpoint,
                      style: Theme.of(context).textTheme.titleMedium?.copyWith(
                        fontWeight: FontWeight.w700,
                      ),
                    ),
                  ),
                  _NodeStatusChip(status: status),
                ],
              ),
              const SizedBox(height: 8),
              Text(
                _shortNodeId(node.nodeId),
                style: Theme.of(context).textTheme.bodySmall?.copyWith(
                  color: colorScheme.onSurfaceVariant,
                ),
              ),
              const SizedBox(height: 10),
              Align(
                alignment: Alignment.centerLeft,
                child: TextButton.icon(
                  key: Key('settings-remove-node-${node.nodeId}'),
                  onPressed: onRemove,
                  icon: const Icon(Icons.delete_outline),
                  label: Text(context.t.removeManually),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _NodeStatusChip extends StatelessWidget {
  const _NodeStatusChip({required this.status});

  final _NodeStatus status;

  @override
  Widget build(BuildContext context) {
    final style = _NodeStatusStyle.fromStatus(status, context.t);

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

class _EmptyNetworkNodeState extends StatelessWidget {
  const _EmptyNetworkNodeState();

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
        child: Text(context.t.noNetworkNodesYet),
      ),
    );
  }
}

String? _primaryEndpoint(NodeSummary node) {
  if (node.endpoints.isEmpty) {
    return null;
  }

  return node.endpoints.first.address;
}

String _shortNodeId(String nodeId) {
  if (nodeId.length <= 22) {
    return nodeId;
  }

  return '${nodeId.substring(0, 14)}...${nodeId.substring(nodeId.length - 4)}';
}

String _networkStateLabel(BuildContext context, String state) {
  final l10n = context.t;
  return switch (state) {
    'connected' => l10n.networkConnected,
    'recovering' => l10n.networkRecovering,
    'no_available_path' => l10n.networkNoAvailablePath,
    _ => l10n.networkNoAvailablePath,
  };
}

enum _NodeStatus {
  unknown,
  checking,
  online,
  offline,
  invalid;

  static _NodeStatus fromApi(String status) {
    return switch (status) {
      'online' || 'reachable' => _NodeStatus.online,
      'offline' || 'unreachable' => _NodeStatus.offline,
      'invalid' => _NodeStatus.invalid,
      _ => _NodeStatus.unknown,
    };
  }
}

class _NodeStatusStyle {
  const _NodeStatusStyle({
    required this.label,
    required this.color,
    required this.backgroundColor,
  });

  final String label;
  final Color color;
  final Color backgroundColor;

  static _NodeStatusStyle fromStatus(_NodeStatus status, Translations l10n) {
    return switch (status) {
      _NodeStatus.online => _NodeStatusStyle(
        label: l10n.online,
        color: Color(0xFF0F766E),
        backgroundColor: Color(0xFFE6F4F1),
      ),
      _NodeStatus.offline => _NodeStatusStyle(
        label: l10n.offline,
        color: Color(0xFFB42318),
        backgroundColor: Color(0xFFFFE8E6),
      ),
      _NodeStatus.invalid => _NodeStatusStyle(
        label: l10n.invalid,
        color: Color(0xFFB45309),
        backgroundColor: Color(0xFFFFF4D6),
      ),
      _NodeStatus.checking => _NodeStatusStyle(
        label: l10n.checking,
        color: Color(0xFF2563EB),
        backgroundColor: Color(0xFFEFF6FF),
      ),
      _NodeStatus.unknown => _NodeStatusStyle(
        label: l10n.unknown,
        color: Color(0xFF475569),
        backgroundColor: Color(0xFFEFF3F1),
      ),
    };
  }
}
