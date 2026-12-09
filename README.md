# ♠ Póker Texas Hold'em — Java + Rust

[![Rust CI](https://github.com/BlackJoelGTX/poker/actions/workflows/rust.yml/badge.svg)](https://github.com/BlackJoelGTX/poker/actions/workflows/rust.yml)
[![Java CI](https://github.com/BlackJoelGTX/poker/actions/workflows/java.yml/badge.svg)](https://github.com/BlackJoelGTX/poker/actions/workflows/java.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Dos implementaciones completas del mismo juego, pensadas para comparar y aprender:

| | **Rust** (`poker-rust`) | **Java** (`poker-java`) |
|---|---|---|
| Motor de juego | ✅ Biblioteca + binarios | ✅ Biblioteca |
| Servidor multijugador | ✅ TCP, texto por líneas | ✅ TCP, objetos Java |
| Cliente | ✅ Terminal interactiva | ✅ JavaFX con mesa animada |
| Bots | ✅ 6 personalidades | ✅ Heurística de fuerza |
| Simulador / Monte Carlo | ✅ Equity + torneo de bots | ✅ Demo de consola |
| Interfaz gráfica | ❌ (cliente de terminal) | ✅ Swing (servidor) + JavaFX (cliente) |
| Dependencias externas | **Ninguna** (solo `std`) | JavaFX 23 |
| Tests | 47 (43 unitarios + 4 de integración) | 55 |

El proyecto Java se conserva como **referencia funcional y visual**. Rust reescribe
el motor, la IA, el protocolo, el servidor y las herramientas; la GUI JavaFX no se
porta porque no tiene equivalente directo en la biblioteca estándar de Rust.

---

## Contenido del repositorio

```
poker/
├── README.md                 ← este archivo
├── LICENSE                   ← MIT
├── .gitignore
├── poker-rust/               ← implementación principal, sin dependencias
│   ├── Cargo.toml
│   ├── src/
│   │   ├── core/             cartas, mazo, RNG determinista, evaluador 5–7
│   │   ├── game/             jugador, motor, side pots, IA, Monte Carlo
│   │   ├── net/              protocolo, mesa, observador, servidor TCP
│   │   └── bin/              poker-server, poker-client, poker-demo, poker-sim
│   └── tests/integration.rs  conservación de fichas, side pots, protocolo
└── poker-java/               ← referencia completa con UI
    ├── src/model|engine|server|client|demo
    ├── tests/PokerTests.java
    ├── resources/            52 cartas PNG + style.css
    └── build.bat / Run*.bat
```

---

## Inicio rápido — Rust

Requiere Rust estable (probado con 1.100). No hay dependencias que descargar.

```bash
cd poker-rust

# Una mesa de bots en la terminal, 5 manos
cargo run --release --bin poker-demo -- --hands 5 --seed 42

# Servidor TCP (puerto 54000) con 7 asientos
cargo run --release --bin poker-server

# En otra terminal: cliente de terminal
cargo run --release --bin poker-client -- --name Ana

# Equity de una mano concreta (Monte Carlo)
cargo run --release --bin poker-sim -- --hero "AS KS" --opponents 3 --iterations 20000

# Torneo de 500 manos entre las 6 personalidades de bots
cargo run --release --bin poker-sim -- --tournament 500 --seed 7
```

### Binarios Rust

| Binario | Para qué sirve | Ejemplo |
|---|---|---|
| `poker-server` | Servidor TCP autoritativo, timeouts y bots de relleno | `poker-server --port 54000 --seats 7 --timeout 20` |
| `poker-client` | Cliente interactivo (`f`, `c`, `r <n>`, `a`, `s <texto>`, `q`) | `poker-client --host 127.0.0.1 --name Ana` |
| `poker-demo` | Mesa de bots jugando en la consola, con clasificación | `poker-demo --hands 10 --chips 1000` |
| `poker-sim` | Equity Monte Carlo o torneo entre personalidades | `poker-sim --hero "AH AD" --board "AS 7C 2D"` |

Todos aceptan `--help`. El servidor también admite `--bots-only`, `--hands N`,
`--seed`, `--sb`, `--bb`, `--chips`, `--ai-delay` y `--pause`.

### Comandos del cliente

```
f, fold              Retirarse
c, check, call       Pasar o igualar
r <n>, raise <n>     Subir hasta n fichas (total de la calle)
a, allin             Ir con todo
s <texto>            Enviar un mensaje a la mesa
q, quit              Salir
```

---

## Inicio rápido — Java

Requiere **JDK 24** y **JavaFX 23.0.2**. El SDK de JavaFX no se versiona por tamaño;
descárgalo y colócalo en `poker-java/javafx-sdk-23.0.2/`.

```bash
cd poker-java

build.bat       # compila todo en out/
RunTests.bat    # 55 tests
RunDemo.bat     # 4 bots, 3 manos en consola
RunServer.bat   # servidor con panel Swing, puerto 54000
RunClient.bat   # cliente JavaFX (pide IP y nombre)
```

El cliente también acepta argumentos:

```bash
java --module-path javafx-sdk-23.0.2/lib --add-modules javafx.controls \
     -cp out client.PokerClient localhost Ana
```

---

## Características del motor

- **Texas Hold'em** para 2–7 jugadores, ciega pequeña/grande y dealer rotatorio.
- **Evaluador 5–7 cartas** en una pasada: escalera real, escalera de color, póker,
  full, color, escalera, trío, doble pareja, pareja y carta alta, con desempates
  correctos (incluida la rueda `A-2-3-4-5`).
- **All-in y side pots**: cada jugador solo puede ganar lo que aportó; los
  sobrantes vuelven al dueño. Los tests verifican que las fichas se conservan.
- **Timeouts**: si un humano no actúa en el tiempo configurado, se retira
  automáticamente (`TIMEUP`).
- **Bots de relleno**: el servidor ocupa los asientos libres; los humanos sin
  fichas reciben recarga y los bots sin fichas se eliminan.
- **RNG determinista** con semilla: las partidas y simulaciones son reproducibles.
- **Cartas privadas solo para su dueño**; el resto de la mesa recibe únicamente
  la información pública.
- **Protocolo de texto por líneas**, fácil de depurar con `telnet` o `nc`.

### Protocolo (Rust)

Cliente → servidor:

```
HELLO <nombre>
ACTION FOLD|CHECK|CALL|RAISE <total>|ALLIN
CHAT <texto>          PING          QUIT
```

Servidor → cliente:

```
WELCOME <nombre>      TABLE <sb> <bb> <asientos> <segundos>
SEATS ...             NEW_HAND <n>          HAND <c1> <c2>
DEAL_HOLE ...         STREET <FLOP|TURN|RIVER>   DEAL_BOARD <carta> <índice>
POT <n>               TO_CALL <n> <apuesta>        TURN <nombre> <segundos>
TIMEUP <nombre>       ACTION <nombre> <acción>     BET <nombre> <apuesta> <fichas> <retirado> <allin>
SHOW <nombre> <mano>  WINNER <nombre> <n>          INFO <texto>   ERROR <texto>   PONG
```

Consulta `poker-rust/src/net/protocol.rs` para el formato exacto.

---

## Tests y calidad

```bash
cd poker-rust
cargo test                 # 43 unitarios + 4 de integración
cargo clippy --all-targets -- -D warnings
cargo fmt --all --check
```

```bash
cd poker-java
RunTests.bat               # 55/55
```

Los tests de integración cubren:

1. Conservación de fichas durante 200 manos con 2–7 jugadores.
2. Side pots con all-ins repetidos sin crear ni destruir fichas.
3. Equity en un board de empate forzado (50 %).
4. Servidor real: conexión, reparto, acción del jugador y ganador.

GitHub Actions ejecuta en cada push `cargo fmt --check`, `cargo clippy -D warnings`,
`cargo test --all-targets`, los binarios y los 55 tests de Java con JavaFX real.

---

## Cómo funciona el servidor

```
        ┌──────────────┐
        │  poker-server │  hilo de juego (autoritativo)
        └──────┬───────┘
               │ canal de eventos
   ┌───────────┼────────────┐
   ▼           ▼            ▼
cliente A   cliente B    bots (relleno)
   │           │
   └── TCP ────┘  texto por líneas
```

Un hilo atiende cada conexión; el bucle de juego reparte, pide acciones, aplica
timeouts y difunde solo la información pública. El motor no conoce sockets ni
hilos: recibe un `ActionProvider` y emite eventos a un `GameObserver`.

---

## Licencia

MIT. Consulta [`LICENSE`](LICENSE).
