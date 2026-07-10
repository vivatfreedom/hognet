import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/hognet_api.dart';
import 'package:hognet_mobile/src/i18n/strings.g.dart';
import 'package:hognet_mobile/src/i18n/strings_ru.g.dart';
import 'package:hognet_mobile/src/screens/network_node_settings_screen.dart';

import 'support/hognet_test_harness.dart';

void main() {
  const seedNode = NodeSummary(
    nodeId: 'node:seed',
    endpointCount: 1,
    endpoints: [
      NodeEndpointSummary(
        endpointId: 'endpoint:seed',
        transport: 'https',
        address: 'https://node.seed',
        priority: 0,
        declaredCost: 20,
        score: NodeStatusSummary(status: 'unknown'),
        lastEffectiveCost: null,
      ),
    ],
    capabilities: ['mailbox'],
    issuedAtMillis: 1000,
    expiresAtMillis: 4000000000000,
    sources: ['manual'],
    status: NodeStatusSummary(status: 'unknown'),
  );

  setUp(() {
    LocaleSettings.setLocaleSync(AppLocale.en);
  });

  Widget buildSubject({
    List<NodeSummary> nodes = const [seedNode],
    NetworkStateSummary networkState = const NetworkStateSummary(
      state: 'connected',
    ),
    Future<NodeStatusSummary> Function(String endpoint)? onCheckNodeStatus,
    Future<NetworkNodeSettingsSnapshot> Function()? onRefreshNodes,
    Future<NetworkNodeSettingsSnapshot> Function(String endpoint)? onAddNode,
    Future<NetworkNodeSettingsSnapshot> Function(String nodeId)? onRemoveNode,
  }) {
    return TranslationProvider(
      child: MaterialApp(
        home: NetworkNodeSettingsScreen(
          nodes: nodes,
          networkState: networkState,
          onCheckNodeStatus:
              onCheckNodeStatus ??
              (_) async => const NodeStatusSummary(status: 'online'),
          onRefreshNodes:
              onRefreshNodes ??
              () async => NetworkNodeSettingsSnapshot(
                nodes: nodes,
                networkState: networkState,
              ),
          onAddNode:
              onAddNode ??
              (endpoint) async => NetworkNodeSettingsSnapshot(
                nodes: [
                  ...nodes,
                  NodeSummary(
                    nodeId: 'node:new',
                    endpointCount: 1,
                    endpoints: [
                      NodeEndpointSummary(
                        endpointId: 'endpoint:new',
                        transport: 'https',
                        address: endpoint,
                        priority: 0,
                        declaredCost: 20,
                        score: const NodeStatusSummary(status: 'online'),
                        lastEffectiveCost: null,
                      ),
                    ],
                    capabilities: const ['mailbox'],
                    issuedAtMillis: 1100,
                    expiresAtMillis: 4000000000000,
                    sources: const ['manual'],
                    status: const NodeStatusSummary(status: 'online'),
                  ),
                ],
                networkState: const NetworkStateSummary(state: 'connected'),
              ),
          onRemoveNode:
              onRemoveNode ??
              (nodeId) async {
                final remainingNodes = nodes
                    .where((node) => node.nodeId != nodeId)
                    .toList(growable: false);
                return NetworkNodeSettingsSnapshot(
                  nodes: remainingNodes,
                  networkState: NetworkStateSummary(
                    state: remainingNodes.isEmpty
                        ? 'no_available_path'
                        : networkState.state,
                  ),
                );
              },
        ),
      ),
    );
  }

  testWidgets('shows only product network state wording', (tester) async {
    await tester.pumpWidget(buildSubject());

    expect(
      find.byKey(const Key('network-node-settings-screen')),
      findsOneWidget,
    );
    expect(find.text('Network nodes'), findsWidgets);
    expect(find.text('Connected'), findsOneWidget);
    expect(find.text('NodeDescriptor'), findsNothing);
    expect(find.text('RouteCandidate'), findsNothing);
    expect(find.text('Transport'), findsNothing);
    expect(find.text('Capability'), findsNothing);
    expect(find.text('PreferredRouteAdvertisement'), findsNothing);
  });

  test('localizes network state wording in Russian', () {
    final l10n = TranslationsRu();

    expect(l10n.networkConnected, 'Подключено');
    expect(l10n.networkRecovering, 'Восстановление');
    expect(l10n.networkNoAvailablePath, 'Подключение отсутствует');
  });

  testWidgets('adds node from link and checks status', (tester) async {
    String? addedEndpoint;
    String? checkedEndpoint;

    await tester.pumpWidget(
      buildSubject(
        nodes: const [],
        networkState: const NetworkStateSummary(state: 'recovering'),
        onAddNode: (endpoint) async {
          addedEndpoint = endpoint;
          return NetworkNodeSettingsSnapshot(
            nodes: [_addedNode(endpoint)],
            networkState: const NetworkStateSummary(state: 'connected'),
          );
        },
        onCheckNodeStatus: (endpoint) async {
          checkedEndpoint = endpoint;
          return const NodeStatusSummary(status: 'online');
        },
      ),
    );

    expect(find.text('Recovering'), findsOneWidget);
    expect(find.text('Add node from link or QR'), findsOneWidget);

    await tester.enterText(
      find.byKey(const Key('settings-node-endpoint')),
      'https://node.example',
    );
    await tester.pump();
    await tester.tap(find.byKey(const Key('settings-add-node')));
    await tester.pumpAndSettle();

    expect(addedEndpoint, 'https://node.example');
    expect(find.text('https://node.example'), findsWidgets);

    await tester.tap(find.byKey(const Key('settings-check-nodes')));
    await tester.pumpAndSettle();

    expect(checkedEndpoint, 'https://node.example');
    expect(find.text('Online'), findsOneWidget);
  });

  testWidgets('updates network state label after adding a node', (
    tester,
  ) async {
    await tester.pumpWidget(
      buildSubject(
        nodes: const [],
        networkState: const NetworkStateSummary(state: 'recovering'),
        onAddNode: (endpoint) async {
          return NetworkNodeSettingsSnapshot(
            nodes: [_addedNode(endpoint)],
            networkState: const NetworkStateSummary(state: 'connected'),
          );
        },
      ),
    );

    expect(find.text('Recovering'), findsOneWidget);

    await tester.enterText(
      find.byKey(const Key('settings-node-endpoint')),
      'https://node.example',
    );
    await tester.pump();
    await tester.tap(find.byKey(const Key('settings-add-node')));
    await tester.pumpAndSettle();

    expect(find.text('Connected'), findsOneWidget);
    expect(find.text('Recovering'), findsNothing);
  });

  testWidgets('updates network state label after removing a node', (
    tester,
  ) async {
    await tester.pumpWidget(
      buildSubject(
        networkState: const NetworkStateSummary(state: 'connected'),
        onRemoveNode: (_) async => const NetworkNodeSettingsSnapshot(
          nodes: [],
          networkState: NetworkStateSummary(state: 'no_available_path'),
        ),
      ),
    );

    expect(find.text('Connected'), findsOneWidget);

    await tester.tap(find.byKey(const Key('settings-remove-node-node:seed')));
    await tester.pumpAndSettle();

    expect(find.text('No connection'), findsOneWidget);
    expect(find.text('Connected'), findsNothing);
  });

  testWidgets('keeps legacy relay-only recovering state after refresh', (
    tester,
  ) async {
    await tester.pumpWidget(
      buildSubject(
        networkState: const NetworkStateSummary(state: 'recovering'),
        onRefreshNodes: () async => const NetworkNodeSettingsSnapshot(
          nodes: [seedNode],
          networkState: NetworkStateSummary(state: 'recovering'),
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('Recovering'), findsOneWidget);
    expect(find.text('Connected'), findsNothing);
  });

  testWidgets('keeps refresh error visible when status checks would succeed', (
    tester,
  ) async {
    var checked = false;

    await tester.pumpWidget(
      buildSubject(
        onRefreshNodes: () async {
          throw StateError('refresh failed');
        },
        onCheckNodeStatus: (_) async {
          checked = true;
          return const NodeStatusSummary(status: 'online');
        },
      ),
    );
    await tester.pumpAndSettle();

    expect(checked, isFalse);
    expect(find.textContaining('refresh failed'), findsOneWidget);
    expect(find.text('Online'), findsNothing);
  });

  testWidgets('manual removal persists after refresh or reopen', (
    tester,
  ) async {
    var storedNodes = const [seedNode];

    Widget subject() {
      return buildSubject(
        nodes: storedNodes,
        onRefreshNodes: () async => NetworkNodeSettingsSnapshot(
          nodes: storedNodes,
          networkState: NetworkStateSummary(
            state: storedNodes.isEmpty ? 'no_available_path' : 'connected',
          ),
        ),
        onRemoveNode: (nodeId) async {
          storedNodes = storedNodes
              .where((node) => node.nodeId != nodeId)
              .toList(growable: false);
          return NetworkNodeSettingsSnapshot(
            nodes: storedNodes,
            networkState: NetworkStateSummary(
              state: storedNodes.isEmpty ? 'no_available_path' : 'connected',
            ),
          );
        },
      );
    }

    await tester.pumpWidget(subject());

    expect(find.text('https://node.seed'), findsOneWidget);

    await tester.tap(find.byKey(const Key('settings-remove-node-node:seed')));
    await tester.pumpAndSettle();

    await tester.pumpWidget(subject());
    await tester.pumpAndSettle();

    expect(find.text('https://node.seed'), findsNothing);
    expect(find.text('No network nodes yet'), findsOneWidget);
  });

  test(
    'fake api exposes network node methods alongside relay compatibility',
    () async {
      final api = FakeHognetApi(hasIdentityVault: true);

      await api.addNode(endpoint: 'https://node.example', nowMillis: 1000);
      await api.checkNodeStatus(
        endpoint: 'https://node.example',
        nowMillis: 1001,
      );
      await api.refreshNodes(nowMillis: 1002);
      final nodes = await api.listNodes();
      final state = await api.networkState(nowMillis: 1003);

      expect(api.addedNodeEndpoint, 'https://node.example');
      expect(api.checkedNodeEndpoint, 'https://node.example');
      expect(api.refreshNodesCount, 1);
      expect(nodes.single.endpoints.single.address, 'https://node.example');
      expect(state.state, 'connected');

      await api.removeNode(nodeId: nodes.single.nodeId);
      expect(await api.listNodes(), isEmpty);

      await api.addRelay(endpoint: 'https://relay.example', nowMillis: 1004);
      await api.checkRelayStatus(
        endpoint: 'https://relay.example',
        nowMillis: 1005,
      );
      await api.refreshRelays(nowMillis: 1006);

      expect(api.addedRelayEndpoint, 'https://relay.example');
      expect(api.checkedRelayEndpoint, 'https://relay.example');
      expect(api.refreshRelaysCount, 1);
    },
  );
}

NodeSummary _addedNode(String endpoint) {
  return NodeSummary(
    nodeId: 'node:added',
    endpointCount: 1,
    endpoints: [
      NodeEndpointSummary(
        endpointId: 'endpoint:added',
        transport: 'https',
        address: endpoint,
        priority: 0,
        declaredCost: 20,
        score: const NodeStatusSummary(status: 'online'),
        lastEffectiveCost: null,
      ),
    ],
    capabilities: const ['mailbox'],
    issuedAtMillis: 1000,
    expiresAtMillis: 4000000000000,
    sources: const ['manual'],
    status: const NodeStatusSummary(status: 'online'),
  );
}
