# poker-rust

Motor de **Texas Hold'em**, servidor TCP, cliente de terminal, bots y simulador
Monte Carlo escritos en Rust **sin dependencias externas** (solo `std`).

```bash
cargo run --release --bin poker-demo -- --hands 5
cargo test
```

## Módulos

| Ruta | Contenido |
|---|---|
| `src/core/card.rs` | `Card`, `Rank`, `Suit`; parseo tolerante (`AS`, `A♠`, `10H`, `TD`) |
| `src/core/deck.rs` | Mazo, barajado Fisher–Yates con semilla, descarte/burn |
| `src/core/rng.rs` | `Rng` xorshift determinista y reproducible |
| `src/core/evaluator.rs` | Evaluación de 5–7 cartas en una pasada y desempates |
| `src/game/player.rs` | Fichas, cartas privadas, estado y estadísticas |
| `src/game/engine.rs` | Ciegas, turnos, subidas mínimas, all-in, side pots, showdown |
| `src/game/ai.rs` | 6 personalidades con perfiles de agresividad y farol |
| `src/game/sim.rs` | Equity Monte Carlo y estimación rápida de fuerza |
| `src/net/protocol.rs` | Mensajes de cliente/servidor y parseo de texto |
| `src/net/table.rs` | Asientos, canales de salida y sincronización |
| `src/net/observer.rs` | Traduce eventos del motor a mensajes de red |
| `src/net/server.rs` | Servidor TCP autoritativo, timeouts y bucle de juego |

## Binarios

### `poker-server`

```bash
poker-server --port 54000 --seats 7 --sb 10 --bb 20 --chips 1000 --timeout 20
poker-server --bots-only --hands 20 --seed 99 --ai-delay 0
```

| Opción | Defecto | Descripción |
|---|---|---|
| `--bind` | `0.0.0.0` | Dirección de escucha |
| `--port` | `54000` | Puerto TCP |
| `--sb` / `--bb` | `10` / `20` | Ciegas |
| `--chips` | `1000` | Fichas iniciales |
| `--seats` | `7` | Asientos máximos (2–7) |
| `--timeout` | `20` | Segundos por acción |
| `--ai-delay` | `120` | Pausa de los bots por turno (ms) |
| `--pause` | `900` | Pausa entre manos (ms) |
| `--seed` | aleatoria | Semilla del reparto |
| `--hands` | sin límite | Detener tras N manos |
| `--bots-only` | — | No esperar humanos |
| `--verbose` | — | Mostrar eventos de red |

El servidor es la autoridad: un hilo de juego reparte y valida; un hilo por
conexión lee acciones. Las cartas privadas solo se envían a su dueño. Si un
humano no actúa a tiempo, se retira (`TIMEUP`).

### `poker-client`

```bash
poker-client --host 127.0.0.1 --port 54000 --name Ana
```

Comandos: `f`/`fold`, `c`/`check`/`call`, `r <n>`/`raise <n>`, `a`/`allin`,
`s <texto>`, `q`/`quit`.

### `poker-demo`

```bash
poker-demo --hands 20 --chips 1000 --sb 10 --bb 20 --seed 42
poker-demo --quiet
```

Siete bots con personalidades distintas juegan en la terminal y al final se
muestra la clasificación por victorias.

### `poker-sim`

```bash
# Equity de una mano (preflop)
poker-sim --hero "AS KS" --opponents 3 --iterations 20000

# Equity en el flop
poker-sim --hero "AH AD" --board "AS 7C 2D" --opponents 2 --iterations 50000

# Torneo de personalidades
poker-sim --tournament 500 --seed 7
```

| Opción | Defecto | Descripción |
|---|---|---|
| `--hero` | — | Dos cartas propias (`AS KS`, `10H 10D`, `A♠ K♥`) |
| `--board` | vacío | 0, 3, 4 o 5 cartas comunitarias |
| `--opponents` | `3` | Rivales con cartas ocultas (1–6) |
| `--iterations` | `20000` | Manos simuladas |
| `--seed` | `1` | Semilla reproducible |
| `--tournament` | — | N manos entre las 6 personalidades |

## API

```rust
use poker_rust::{equity, evaluate, Card};

let hero = [Card::parse("AS").unwrap(), Card::parse("KS").unwrap()];
let board = Card::parse_many("QS JS 2D").unwrap();
let result = equity(hero, &board, 3, 20_000, 42).unwrap();
println!("equity: {:.2}%", result.equity());

let rank = evaluate(&Card::parse_many("AS AH AD KC KD 2S 3H").unwrap()).unwrap();
println!("{rank}"); // Full house [A,K]
```

Crear una mesa y jugar una mano con bots:

```rust
use poker_rust::game::ai::{AiPersonality, AiPolicy};
use poker_rust::game::engine::{Engine, EngineConfig, GameObserver};
use poker_rust::game::player::Player;

struct Silent;
impl GameObserver for Silent {}

let players = (0..7)
    .map(|seat| Player::new(format!("Bot {seat}"), 1_000, true, seat))
    .collect();
let mut engine = Engine::new(
    players,
    EngineConfig { small_blind: 10, big_blind: 20, starting_chips: 1_000, max_seats: 7 },
    42,
)?;

let mut policies = (0..7)
    .map(|seat| AiPolicy::new(AiPersonality::ALL[seat % 6], seat as u64))
    .collect::<Vec<_>>();
let mut decide = |ctx: &poker_rust::ActionContext<'_>| {
    policies[ctx.player_index].decide(ctx)
};
let result = engine.play_hand(&mut Silent, &mut decide)?;
```

`GameObserver` permite conectar la consola, la red o una futura GUI sin tocar el
motor. `ActionProvider` es un `FnMut(&ActionContext) -> Action`, así que los bots
y los humanos usan el mismo camino.

## Formato de cartas

- Rangos: `2 3 4 5 6 7 8 9 10 J Q K A` (también `T`).
- Palos: `S H D C` o `♠ ♥ ♦ ♣`.
- Se aceptan `AS`, `A♠`, `10H`, `TH`, `As`, separados por espacios, comas,
  puntos y coma, guiones bajos o barras.

## Tests

```bash
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --all --check
```

- 43 tests unitarios: cartas, mazo, evaluador, motor, side pots, IA, protocolo.
- 4 tests de integración: conservación de fichas en 200 manos, all-ins con side
  pots, empate forzado al 50 % y un servidor real con cliente TCP.

## Notas de compilación en Windows

En Windows el *host* por defecto es `x86_64-pc-windows-msvc` y necesita el
enlazador de Visual Studio. Si no está instalado, usa el toolchain GNU:

```bash
rustup toolchain install stable-x86_64-pc-windows-gnu
rustup override set stable-x86_64-pc-windows-gnu
rustup component add rustfmt clippy
```

El proyecto no usa `unsafe` salvo el ajuste de página de códigos UTF-8 de la
consola en `src/console.rs`.
