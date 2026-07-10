<p align="center">
  <img src="assets/logo.svg" alt="Логотип HOGNET" width="120">
</p>

<p align="center">
  <a href="README.md">English</a> | Русский | <a href="README.es.md">Español</a> | <a href="README.zh.md">中文</a>
</p>

# HOGNET

Hybrid Overlay Gossip Network.

> Всегда есть другой путь.

HOGNET — это мессенджер с доступом по приглашениям для устойчивой связи между доверенными
контактами. Он построен вокруг криптографических идентичностей, заменяемых сетевых узлов,
локальных решений о доверии и сквозного шифрования данных.

HOGNET не является блокчейном, криптовалютой, Web3-проектом, социальной сетью или сетью
анонимности. Основная цель: сохранить приватную связь, когда отдельный сервер, хост, маршрут или
оператор перестает быть доступен.

## Скриншоты

<p align="center">
  <img src="assets/screenshots/desktop-chat-light.png" alt="Скриншот десктопного чата HOGNET" width="840">
</p>

<p align="center">
  <img src="assets/screenshots/mobile-chat-light.png" alt="Скриншот Android-чата HOGNET" width="260">
</p>

## Что такое HOGNET?

Большинство мессенджеров спрашивает:

> Какому серверу принадлежит этот пользователь?

HOGNET спрашивает:

> Как сегодня достучаться до этой идентичности?

Пользователи определяются криптографическими идентичностями, а не серверными аккаунтами. Сетевые
узлы помогают передавать зашифрованные данные, но сами узлы заменяемы. Маршруты обнаруживаются,
объявляются, забываются и заменяются по мере изменения сети.

## Философия

HOGNET следует нескольким простым идеям:

- идентичности принадлежат людям;
- узлы заменяемы;
- маршруты заменяемы;
- доверие локально;
- операторы не получают открытый текст;
- приложение должно работать из коробки как обычный нормальный мессенджер, а сетевая сложность
  должна оставаться под капотом для обычных пользователей;
- связь должна переживать потерю инфраструктуры.

Идентичность принадлежит людям. Узлы принадлежат сети. Маршруты принадлежат моменту.

## Текущие возможности

Сегодня HOGNET уже поддерживает:

- сквозное шифрование личных сообщений;
- идентичности и обмен контактами через приглашения;
- самостоятельный хостинг сетевых узлов;
- подписанные дескрипторы узлов и gossip-обмен узлами;
- объявления маршрутов и резервную доставку;
- зашифрованные локальные профили и переносимые резервные копии;
- зашифрованную передачу файлов;
- голосовые сообщения и видеокружки;
- личные голосовые звонки в активной разработке;
- Flutter-клиенты для Linux, Windows и Android.

Сознательно отложено:

- групповые чаты;
- видеозвонки;
- обязательный peer-to-peer транспорт;
- глобальный консенсус, DHT, блокчейн или распределенные базы данных.

## Скачать

Последние сборки клиентов публикуются в
[GitHub Releases](https://github.com/vivatfreedom/hognet/releases).

| Платформа | Скачать |
| --- | --- |
| Windows x64 | [hognet-windows-x64.zip](https://github.com/vivatfreedom/hognet/releases/latest/download/hognet-windows-x64.zip) |
| Linux x64 | [hognet-linux-x64.tar.gz](https://github.com/vivatfreedom/hognet/releases/latest/download/hognet-linux-x64.tar.gz) |
| Android arm64/x86_64 | [hognet-android-arm64-x86_64.apk](https://github.com/vivatfreedom/hognet/releases/latest/download/hognet-android-arm64-x86_64.apk) |
| macOS | В работе |
| iOS | В работе |

## Языки

Клиент сейчас поставляется на английском, русском, испанском, португальском, индонезийском,
французском, немецком, турецком, украинском и китайском языках. При первом запуске он использует
системный язык, если он поддерживается, иначе переключается на английский.

## Архитектура

HOGNET — это Rust- и Flutter-монорепозиторий. Rust-часть разделена на небольшие crates для типов,
криптографии, protocol DTO, идентичности, обнаружения маршрутов, хранения, доменной логики и
клиентского SDK. Доменное ядро не зависит от Flutter, Axum, SQLx или платформенного UI-кода.

Начать отсюда:

- [Architecture](docs-site/docs/developers/architecture.md)
- [Protocol Overview](docs-site/docs/developers/protocol-overview.md)
- [Repository Layout](docs-site/docs/developers/repository-layout.md)

## Приложения

### Мобильный/десктопный клиент

`apps/mobile` — Flutter-клиент для мобильных и десктопных платформ. Rust отвечает за идентичность,
криптографию, SQLite-хранилище, клиенты сетевых узлов, синхронизацию сообщений, передачу файлов и
сигналинг звонков. Flutter отвечает за платформенный UI и интеграции.

### Сетевой узел

`apps/relay` — один разворачиваемый сетевой узел на Axum. Бинарь все еще называется
`hognet-relay` для совместимости репозитория. Узел может объявлять возможности mailbox,
relay-forwarding, rendezvous, blob-storage и call-relay.

Операторы узлов хранят только зашифрованные данные. Клиенты проверяют подписанные дескрипторы и
локально решают, какие узлы использовать. См. [Node Quickstart](docs-site/docs/node-operator/quickstart.md),
[Deploy a Network Node](docs-site/docs/node-operator/deploy-network-node.md),
[Configuration](docs-site/docs/node-operator/configuration.md) и
[Call Relay and TURN](docs-site/docs/node-operator/call-relay-turn.md).

### CLI

`apps/cli` сейчас является заготовкой CLI для разработки. Это пока не поддерживаемый пользовательский
или операторский интерфейс.

## Текущий фокус

Сейчас работа сфокусирована на:

- полировке личных голосовых звонков;
- улучшении мобильного и десктопного UX;
- сборке, тестировании и публикации клиентов для iOS и macOS;
- подготовке публичной документации;
- движении к групповым чатам;
- исследовании direct/P2P транспорта при сохранении mailbox-доставки как резервного пути.

## Разработка

Основные проверки:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cd apps/mobile
flutter pub get
flutter analyze
NO_PROXY=localhost,127.0.0.1 flutter test
```

`NO_PROXY` может понадобиться, если настроен локальный HTTP proxy: Flutter tooling общается с
`flutter_tester` и VM service через локальные WebSocket-соединения.

Полезные команды:

```bash
scripts/frb_codegen.sh
cd apps/mobile
dart run slang
perl -pi -e 's/[ \t]+$//' lib/src/i18n/strings*.g.dart
```

Публичный сайт документации:

```bash
cd docs-site
python -m pip install -r requirements.txt
mkdocs serve
mkdocs build --strict
```

Для установки узла, настройки systemd, reverse proxy и production-заметок используйте
[документацию оператора узла](docs-site/docs/node-operator/deploy-network-node.md). Для сборки
десктопного приложения см. [scripts](scripts/).

## Лицензия

HOGNET Community Edition распространяется под AGPL-3.0. Коммерческое лицензирование может быть
доступно для будущих enterprise-расширений. См. [LICENSE](LICENSE) и [NOTICE](NOTICE).

> Всегда есть другой путь.
