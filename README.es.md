<p align="center">
  <img src="assets/logo.svg" alt="Logotipo de HOGNET" width="120">
</p>

<p align="center">
  <a href="README.md">English</a> | <a href="README.ru.md">Русский</a> | Español | <a href="README.zh.md">中文</a>
</p>

# HOGNET

Hybrid Overlay Gossip Network.

> Siempre hay otro camino.

HOGNET es una red de mensajería basada en invitaciones para comunicación resiliente entre contactos
de confianza. Está construida alrededor de identidades criptográficas, nodos de red reemplazables,
decisiones locales de confianza y datos cifrados de extremo a extremo.

HOGNET no es una blockchain, una criptomoneda, un proyecto Web3, una red social ni una red de
anonimato. El objetivo es más concreto: mantener la comunicación privada funcionando cuando se
pierde un servidor, host, ruta u operador.

## Capturas

<p align="center">
  <img src="assets/screenshots/desktop-chat-light.png" alt="Captura del chat de escritorio de HOGNET" width="840">
</p>

<p align="center">
  <img src="assets/screenshots/mobile-chat-light.png" alt="Captura del chat de HOGNET en Android" width="260">
</p>

## ¿Qué es HOGNET?

La mayoría de los mensajeros pregunta:

> ¿Qué servidor es dueño de este usuario?

HOGNET pregunta:

> ¿Cómo puedo alcanzar esta identidad hoy?

Los usuarios se identifican mediante identidades criptográficas, no mediante cuentas de servidor.
Los nodos de red ayudan a mover datos cifrados, pero son reemplazables. Las rutas se descubren, se
anuncian, se olvidan y se reemplazan a medida que cambia la red.

## Filosofía

HOGNET sigue unas pocas ideas simples:

- las personas son dueñas de sus identidades;
- los nodos son reemplazables;
- las rutas son reemplazables;
- la confianza es local;
- los operadores no reciben texto sin cifrar;
- la app debe funcionar de inmediato como un mensajero normal, con la complejidad de red oculta
  para los usuarios cotidianos;
- la comunicación debe sobrevivir a la pérdida de infraestructura.

La identidad pertenece a las personas. Los nodos pertenecen a la red. Las rutas pertenecen al
momento.

## Capacidades actuales

HOGNET ya soporta:

- mensajería uno a uno cifrada de extremo a extremo;
- identidades y contactos basados en invitaciones;
- nodos de red autohospedados;
- descriptores de nodo firmados y gossip de nodos;
- anuncios de rutas y entrega con respaldo;
- perfiles locales cifrados y copias de seguridad portables;
- transferencia de archivos cifrada;
- mensajes de voz y notas de video;
- llamadas de voz uno a uno en desarrollo activo;
- clientes Flutter para Linux, Windows y Android.

Aplazado intencionalmente:

- chats grupales;
- videollamadas;
- transporte peer-to-peer obligatorio;
- consenso global, DHT, blockchain o bases de datos distribuidas.

## Descargas

Las últimas compilaciones de clientes se publican en
[GitHub Releases](https://github.com/vivatfreedom/hognet/releases).

| Plataforma | Descargar |
| --- | --- |
| Windows x64 | [hognet-windows-x64.zip](https://github.com/vivatfreedom/hognet/releases/latest/download/hognet-windows-x64.zip) |
| Linux x64 | [hognet-linux-x64.tar.gz](https://github.com/vivatfreedom/hognet/releases/latest/download/hognet-linux-x64.tar.gz) |
| Android arm64/x86_64 | [hognet-android-arm64-x86_64.apk](https://github.com/vivatfreedom/hognet/releases/latest/download/hognet-android-arm64-x86_64.apk) |
| macOS | En progreso |
| iOS | En progreso |

## Idiomas

El cliente se distribuye actualmente en inglés, ruso, español, portugués, indonesio, francés,
alemán, turco, ucraniano y chino. En el primer inicio usa el idioma del sistema cuando está
soportado y recurre al inglés como fallback.

## Arquitectura

HOGNET es un monorepo de Rust y Flutter. La parte de Rust está dividida en crates pequeños para
tipos, criptografía, DTOs de protocolo, identidad, descubrimiento de rutas, almacenamiento, lógica
de dominio y el SDK orientado al cliente. El núcleo de dominio no depende de Flutter, Axum, SQLx ni
del código de UI de plataforma.

Empieza aquí:

- [Architecture](docs-site/docs/developers/architecture.md)
- [Protocol Overview](docs-site/docs/developers/protocol-overview.md)
- [Repository Layout](docs-site/docs/developers/repository-layout.md)

## Aplicaciones

### Cliente móvil/escritorio

`apps/mobile` es el cliente Flutter para móvil y escritorio. Rust se encarga de identidad,
criptografía, almacenamiento SQLite, clientes de nodos de red, sincronización de mensajes,
transferencia de archivos y señalización de llamadas. Flutter se encarga de la UI de plataforma y
las integraciones.

### Nodo de red

`apps/relay` es un nodo de red Axum desplegable. El binario todavía se llama `hognet-relay` por
compatibilidad del repositorio. Un nodo puede anunciar capacidades mailbox, relay-forwarding,
rendezvous, blob-storage y call-relay.

Los operadores de nodos solo almacenan datos cifrados. Los clientes verifican descriptores firmados
y deciden localmente qué nodos usar. Consulta [Node Quickstart](docs-site/docs/node-operator/quickstart.md),
[Deploy a Network Node](docs-site/docs/node-operator/deploy-network-node.md),
[Configuration](docs-site/docs/node-operator/configuration.md) y
[Call Relay and TURN](docs-site/docs/node-operator/call-relay-turn.md).

### CLI

`apps/cli` es actualmente un CLI de desarrollo placeholder. Todavía no es una interfaz soportada
para usuarios u operadores.

## Foco actual

El trabajo actual se centra en:

- pulir llamadas de voz uno a uno;
- mejorar la experiencia móvil y de escritorio;
- compilar, probar y publicar clientes para iOS y macOS;
- preparar documentación pública;
- avanzar hacia chats grupales;
- explorar transporte directo/P2P manteniendo la entrega mailbox como respaldo.

## Desarrollo

Comprobaciones principales:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cd apps/mobile
flutter pub get
flutter analyze
NO_PROXY=localhost,127.0.0.1 flutter test
```

`NO_PROXY` puede ser necesario cuando hay un proxy HTTP local configurado, porque las herramientas
de Flutter se comunican con `flutter_tester` y el VM service mediante WebSockets locales.

Comandos útiles:

```bash
scripts/frb_codegen.sh
cd apps/mobile
dart run slang
perl -pi -e 's/[ \t]+$//' lib/src/i18n/strings*.g.dart
```

Sitio público de documentación:

```bash
cd docs-site
python -m pip install -r requirements.txt
mkdocs serve
mkdocs build --strict
```

Para instalación del nodo, systemd, reverse proxy y notas de producción, usa la
[documentación para operadores de nodos](docs-site/docs/node-operator/deploy-network-node.md). Para
compilaciones de la app de escritorio, consulta [scripts](scripts/).

## Licencia

HOGNET Community Edition está licenciada bajo AGPL-3.0. Puede haber licenciamiento comercial para
futuras extensiones enterprise. Consulta [LICENSE](LICENSE) y [NOTICE](NOTICE).

> Siempre hay otro camino.
