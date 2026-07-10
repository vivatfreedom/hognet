<p align="center">
  <img src="assets/logo.svg" alt="HOGNET 标志" width="120">
</p>

<p align="center">
  <a href="README.md">English</a> | <a href="README.ru.md">Русский</a> | <a href="README.es.md">Español</a> | 中文
</p>

# HOGNET

Hybrid Overlay Gossip Network.

> 总有另一条路。

HOGNET 是一个以邀请为入口的消息网络，用于可信联系人之间的韧性通信。它围绕加密身份、
可替换的网络节点、本地信任决策以及端到端加密的数据而构建。

HOGNET 不是区块链、加密货币、Web3 项目、社交网络或匿名网络。它的目标更具体：当某个
服务器、主机、路由或运营者失效时，私密通信仍然能够继续工作。

## 截图

<p align="center">
  <img src="assets/screenshots/desktop-chat-light.png" alt="HOGNET 桌面聊天截图" width="840">
</p>

<p align="center">
  <img src="assets/screenshots/mobile-chat-light.png" alt="HOGNET Android 聊天截图" width="260">
</p>

## 什么是 HOGNET？

大多数消息应用会问：

> 哪台服务器拥有这个用户？

HOGNET 会问：

> 今天怎样才能到达这个身份？

用户由加密身份标识，而不是由服务器账户标识。网络节点帮助传递加密数据，但节点本身是
可替换的。随着网络变化，路由会被发现、发布、遗忘并替换。

## 理念

HOGNET 遵循几条简单原则：

- 身份属于人；
- 节点可以替换；
- 路由可以替换；
- 信任是本地的；
- 运营者不能看到明文；
- 应用应当开箱即用，像普通消息应用一样工作，并把网络复杂性隐藏在日常用户看不到的地方；
- 通信应当能够承受基础设施丢失。

身份属于人。节点属于网络。路由属于当下。

## 当前能力

HOGNET 目前已经支持：

- 端到端加密的一对一消息；
- 以邀请为入口的身份和联系人交换；
- 自托管网络节点；
- 签名节点描述符和节点 gossip；
- 路由公告和备用投递；
- 加密本地资料和可迁移备份；
- 加密文件传输；
- 语音消息和视频便笺；
- 正在积极开发的一对一语音通话；
- Linux、Windows 和 Android Flutter 客户端。

有意暂缓：

- 群组聊天；
- 视频通话；
- 强制 peer-to-peer 传输；
- 全局共识、DHT、区块链或分布式数据库。

## 下载

最新客户端构建通过
[GitHub Releases](https://github.com/vivatfreedom/hognet/releases) 发布。

| 平台 | 下载 |
| --- | --- |
| Windows x64 | [hognet-windows-x64.zip](https://github.com/vivatfreedom/hognet/releases/latest/download/hognet-windows-x64.zip) |
| Linux x64 | [hognet-linux-x64.tar.gz](https://github.com/vivatfreedom/hognet/releases/latest/download/hognet-linux-x64.tar.gz) |
| Android arm64/x86_64 | [hognet-android-arm64-x86_64.apk](https://github.com/vivatfreedom/hognet/releases/latest/download/hognet-android-arm64-x86_64.apk) |
| macOS | 开发中 |
| iOS | 开发中 |

## 语言

客户端目前提供英语、俄语、西班牙语、葡萄牙语、印度尼西亚语、法语、德语、土耳其语、
乌克兰语和中文。首次启动时会在支持的情况下使用系统语言，否则回退到英语。

## 架构

HOGNET 是一个 Rust 和 Flutter monorepo。Rust 部分拆分为多个小 crate，分别负责类型、
加密、协议 DTO、身份、路由发现、存储、领域逻辑以及面向客户端的 SDK。领域核心不依赖
Flutter、Axum、SQLx 或平台 UI 代码。

从这里开始：

- [Architecture](docs-site/docs/developers/architecture.md)
- [Protocol Overview](docs-site/docs/developers/protocol-overview.md)
- [Repository Layout](docs-site/docs/developers/repository-layout.md)

## 应用

### 移动/桌面客户端

`apps/mobile` 是面向移动端和桌面的 Flutter 客户端。Rust 负责身份、加密、SQLite 存储、
网络节点客户端、消息同步、文件传输和通话信令。Flutter 负责平台 UI 和集成。

### 网络节点

`apps/relay` 是一个可部署的 Axum 网络节点。为了仓库兼容性，二进制文件仍然命名为
`hognet-relay`。节点可以公告 mailbox、relay-forwarding、rendezvous、blob-storage 和
call-relay 等能力。

节点运营者只存储加密数据。客户端验证签名描述符，并在本地决定使用哪些节点。参见
[Node Quickstart](docs-site/docs/node-operator/quickstart.md)、
[Deploy a Network Node](docs-site/docs/node-operator/deploy-network-node.md)、
[Configuration](docs-site/docs/node-operator/configuration.md) 和
[Call Relay and TURN](docs-site/docs/node-operator/call-relay-turn.md)。

### CLI

`apps/cli` 目前是开发用 CLI 占位实现，还不是受支持的用户或运营者界面。

## 当前重点

当前工作重点：

- 打磨一对一语音通话；
- 改进移动端和桌面端 UX；
- 构建、测试并发布 iOS 和 macOS 客户端；
- 准备公开文档；
- 向群组聊天推进；
- 探索 direct/P2P 传输，同时保留 mailbox 投递作为备用路径。

## 开发

主要检查：

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cd apps/mobile
flutter pub get
flutter analyze
NO_PROXY=localhost,127.0.0.1 flutter test
```

如果配置了本地 HTTP proxy，可能需要 `NO_PROXY`，因为 Flutter 工具会通过本地 WebSocket
连接到 `flutter_tester` 和 VM service。

常用命令：

```bash
scripts/frb_codegen.sh
cd apps/mobile
dart run slang
perl -pi -e 's/[ \t]+$//' lib/src/i18n/strings*.g.dart
```

公开文档站点：

```bash
cd docs-site
python -m pip install -r requirements.txt
mkdocs serve
mkdocs build --strict
```

节点安装、systemd、reverse proxy 配置以及生产环境说明见
[节点运营文档](docs-site/docs/node-operator/deploy-network-node.md)。桌面应用构建见
[scripts](scripts/)。

## 许可证

HOGNET Community Edition 使用 AGPL-3.0 许可证。未来的 enterprise 扩展可能提供商业许可。
参见 [LICENSE](LICENSE) 和 [NOTICE](NOTICE)。

> 总有另一条路。
