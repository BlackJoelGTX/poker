# Poker (Texas Hold'em)

Proyecto reestructurado: modelo y motor independientes de la interfaz, servidor Swing,
cliente JavaFX y tests. Todo compila con `javac` (no requiere Maven ni Gradle).

## Estructura

```
src/
  model/    Card, Deck, Player, HandEvaluator   (lógica pura, sin dependencias)
  engine/   GameEngine, ActionProvider, GameListener, AiPolicy
  server/   PokerServer (Swing + sockets), ClientHandler
  client/   PokerClient (JavaFX), CardImageCache
  demo/     Main (demo de consola con bots)
tests/      PokerTests (tests sin dependencias)
resources/  imágenes de las 52 cartas y style.css
```

Este proyecto forma parte de un repositorio junto a `poker-rust`, la
reimplementación del motor, el servidor y los bots en Rust. Consulta el
[README principal](../README.md) para la visión completa.

## Requisitos

- **JDK 24** (`javac` y `java` en el `PATH`).
- **JavaFX 23.0.2**. El SDK no se incluye en el repositorio por tamaño:
  descarga el *JavaFX SDK* para tu sistema desde
  <https://gluonhq.com/products/javafx/> y descomprímelo como
  `poker-java/javafx-sdk-23.0.2/` (debe contener `lib/`).

## Cómo ejecutar

Doble clic o desde `cmd` en esta carpeta:

- `RunTests.bat` — compila y ejecuta los tests.
- `RunDemo.bat` — cuatro bots juegan 3 manos en consola.
- `RunServer.bat` — inicia el servidor en el puerto 54000.
- `RunClient.bat` — inicia el cliente JavaFX (pedirá IP y nombre).

`build.bat` compila todo en `out/`. Los scripts usan `%~dp0`, así que funcionan
desde cualquier directorio y ya no apuntan a la ruta antigua de escritorio.

La mesa admite **máximo 7 jugadores** (contando el jugador principal). Cuando no
hay suficientes clientes conectados, el servidor **rellena automáticamente los
asientos con bots** antes de cada mano, así siempre se juega a 7. Si llega un
humano y la mesa está llena, se libera un asiento de bot; si no hay bots, se
rechaza la conexión con un aviso. El botón **↻ Rellenar mesa** fuerza el relleno.

Cada turno tiene un **límite de 15 segundos** que se ve en la barra del centro y
dentro del asiento activo; el servidor lo aplica de verdad y pasa a `FOLD` si se
agota (aviso `TIMEUP`). Los bots también muestran su turno con una pequeña pausa
de "pensamiento" para que la mesa se lea como un juego en directo.

El reparto es animado: las cartas salen del mazo y vuelan hasta su sitio, primero
las privadas de cada jugador (sólo el dueño ve su valor) y después el flop, turn
y river de una en una. En el showdown las cartas se giran con una animación de
revelado.

## Cambios principales

- **Compilable:** se unificaron los paquetes (`model`, `engine`, `server`, `client`),
  se renombró `deck.java` a `Deck.java` y se eliminaron los `.class` obsoletos.
- **Evaluador reescrito:** analiza 5–7 cartas en una pasada (sin generar las 21
  combinaciones), corrige la detección de escaleras (falso positivo A-K-5-4-3 y
  altura de la rueda A-2-3-4-5) y compara desempates de forma correcta.
- **Motor nuevo:** ciegas, orden de turnos, mínimo de subida, all-in, botes
  laterales (side pots), showdown con desempate y reparto de sobrantes. Ahora
  emite un evento por cada carta repartida (`onHoleCard`, `onCommunityCard`) para
  alimentar la animación sin acoplarse a JavaFX.
- **Desacoplamiento:** el motor emite eventos (`GameListener`) y pide acciones
  (`ActionProvider`); ni Swing, JavaFX ni los sockets están en la lógica del juego.
- **Servidor:** cola de acciones con `BlockingQueue` en lugar de sondeo con
  `sleep(500)`, nombres únicos, **temporizador de 15 s por turno** con `TIMEUP`,
  pausa breve para los bots, indicador de turno en el panel, cierre limpio y
  broadcast sincronizado.
- **Cliente (UI nueva):** mesa ovalada con fieltro degradado y rail dorado,
  asientos distribuidos alrededor (el jugador local abajo), avatares, fichas y
  apuestas por asiento, insignias D/SB/BB, resaltado del turno, **reloj por jugador**
  con barra de progreso y aviso cuando quedan ≤5 s, **reparto volador de cartas**
  desde el mazo, giro de revelado en el showdown, banner del ganador, barra de
  acciones con campo de apuesta y atajos (`F`, `C`/`Espacio`, `R`, `A`), registro
  con hora y colores, y tema oscuro pulido en `resources/style.css`.
- **Servidor (UI nueva):** cabecera con número de mano y contadores, tabla de
  jugadores (fichas, tipo y estado) y registro con colores según el tipo de evento.
- **Protocolo** (objetos `String` por `ObjectOutputStream`): `YOU nombre`,
  `BLINDS sb bb maxSeats segundos`, `FULL`, `NEW_HAND n`, `SEATS ...`,
  `DEAL_HOLE nombre id índice`, `HAND a b`, `STREET FLOP|TURN|RIVER`,
  `DEAL_BOARD id índice`, `COMMUNITY ...`, `POT n`, `TURN nombre segundos`,
  `TO_CALL n apuesta`, `BET nombre apuesta fichas retirado allin`,
  `ACTION ...`, `TIMEUP nombre`, `SHOW ...`, `WINNER ...`, `INFO ...`; el cliente
  envía `FOLD`, `CHECK`, `CALL`, `RAISE <total>` o `ALL-IN`.

El cliente también admite conexión rápida por argumentos:
`java --module-path ... --add-modules javafx.controls -cp out client.PokerClient localhost MiNombre`.

## Límite conocido

La IA es deliberadamente sencilla (heurística de fuerza de mano), no un bot
optimizado. El propósito del proyecto es la lógica del juego y la arquitectura.
