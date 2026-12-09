//! Servidor TCP autoritativo.
//!
//! Un hilo acepta conexiones, cada cliente tiene un hilo lector y otro escritor,
//! y un único hilo ejecuta las manos. Las acciones humanas se esperan con un
//! tiempo límite; si no llegan, el jugador se retira automáticamente.

use super::observer::NetworkObserver;
use super::protocol::{ClientMessage, MAX_LINE_BYTES, ServerMessage};
use super::table::{ActionSlot, Table};
use crate::core::rng::Rng;
use crate::game::ai::{AiPersonality, AiPolicy};
use crate::game::engine::{Action, ActionContext, Engine, EngineConfig};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct ServerConfig {
    pub bind: String,
    pub port: u16,
    pub small_blind: u64,
    pub big_blind: u64,
    pub starting_chips: u64,
    pub max_seats: usize,
    pub action_timeout: Duration,
    pub ai_delay: Duration,
    pub hand_pause: Duration,
    pub seed: u64,
    pub max_hands: Option<u64>,
    pub require_human: bool,
    pub verbose: bool,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            bind: "0.0.0.0".to_string(),
            port: super::protocol::DEFAULT_PORT,
            small_blind: 10,
            big_blind: 20,
            starting_chips: 1_000,
            max_seats: 7,
            action_timeout: Duration::from_secs(20),
            ai_delay: Duration::from_millis(120),
            hand_pause: Duration::from_millis(900),
            seed: 0x5EED_1234_ABCD,
            max_hands: None,
            require_human: true,
            verbose: false,
        }
    }
}

impl ServerConfig {
    pub fn validate(&self) -> Result<(), String> {
        if self.small_blind == 0 {
            return Err("la ciega pequeña debe ser mayor que cero".into());
        }
        if self.big_blind <= self.small_blind {
            return Err("la ciega grande debe ser mayor que la pequeña".into());
        }
        if self.starting_chips == 0 {
            return Err("las fichas iniciales deben ser positivas".into());
        }
        if !(2..=7).contains(&self.max_seats) {
            return Err("la mesa admite entre 2 y 7 asientos".into());
        }
        if self.action_timeout.is_zero() {
            return Err("el tiempo de acción debe ser mayor que cero".into());
        }
        Ok(())
    }
}

pub struct ServerHandle {
    pub addr: SocketAddr,
    shutdown: Arc<AtomicBool>,
    accept_thread: Option<JoinHandle<()>>,
    game_thread: Option<JoinHandle<()>>,
}

impl ServerHandle {
    /// Espera a que el servidor termine (por límite de manos o cierre).
    pub fn join(mut self) {
        if let Some(handle) = self.game_thread.take() {
            let _ = handle.join();
        }
        self.shutdown.store(true, Ordering::SeqCst);
        if let Some(handle) = self.accept_thread.take() {
            let _ = handle.join();
        }
    }

    pub fn shutdown(mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        if let Some(handle) = self.accept_thread.take() {
            let _ = handle.join();
        }
        if let Some(handle) = self.game_thread.take() {
            let _ = handle.join();
        }
    }

    pub fn is_shutting_down(&self) -> bool {
        self.shutdown.load(Ordering::SeqCst)
    }
}

/// Arranca el servidor en hilos y devuelve un manejador con la dirección real.
pub fn start(config: ServerConfig) -> Result<ServerHandle, String> {
    config.validate()?;
    let listener = TcpListener::bind((config.bind.as_str(), config.port))
        .map_err(|error| format!("no se pudo abrir el puerto {}: {error}", config.port))?;
    listener
        .set_nonblocking(true)
        .map_err(|error| format!("no se pudo configurar el listener: {error}"))?;
    let addr = listener
        .local_addr()
        .map_err(|error| format!("no se pudo obtener la dirección local: {error}"))?;

    let table = Arc::new(Table::new(config.max_seats, config.starting_chips));
    let shutdown = Arc::new(AtomicBool::new(false));

    let accept_thread = {
        let table = table.clone();
        let config = config.clone();
        let shutdown = shutdown.clone();
        thread::spawn(move || accept_loop(listener, table, config, shutdown))
    };

    let game_thread = {
        let table = table.clone();
        let shutdown = shutdown.clone();
        thread::spawn(move || game_loop(table, config, shutdown))
    };

    Ok(ServerHandle {
        addr,
        shutdown,
        accept_thread: Some(accept_thread),
        game_thread: Some(game_thread),
    })
}

fn accept_loop(
    listener: TcpListener,
    table: Arc<Table>,
    config: ServerConfig,
    shutdown: Arc<AtomicBool>,
) {
    while !shutdown.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, addr)) => {
                let table = table.clone();
                let config = config.clone();
                thread::spawn(move || {
                    if let Err(error) = handle_client(stream, addr, table, config) {
                        eprintln!("[red] {addr}: {error}");
                    }
                });
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(20));
            }
            Err(error) => {
                eprintln!("[red] error aceptando conexión: {error}");
                thread::sleep(Duration::from_millis(100));
            }
        }
    }
}

fn handle_client(
    mut stream: TcpStream,
    addr: SocketAddr,
    table: Arc<Table>,
    config: ServerConfig,
) -> Result<(), String> {
    let _ = stream.set_nodelay(true);
    stream
        .set_nonblocking(false)
        .map_err(|error| format!("no se pudo poner el socket en bloqueo: {error}"))?;
    let read_stream = stream
        .try_clone()
        .map_err(|error| format!("no se pudo clonar el socket: {error}"))?;
    let mut reader = BufReader::new(read_stream);
    let mut line = String::new();

    let read = reader
        .read_line(&mut line)
        .map_err(|error| format!("error leyendo HELLO: {error}"))?;
    if read == 0 {
        return Ok(());
    }

    let requested = match ClientMessage::parse(&line) {
        Ok(ClientMessage::Hello { name }) => name,
        Ok(_) => {
            let _ = send_line(
                &mut stream,
                &ServerMessage::Error("se esperaba HELLO <nombre>".into()),
            );
            return Ok(());
        }
        Err(error) => {
            let _ = send_line(
                &mut stream,
                &ServerMessage::Error(format!("mensaje inicial inválido: {error}")),
            );
            return Ok(());
        }
    };

    let (out_tx, out_rx) = mpsc::channel::<String>();
    let action = Arc::new(ActionSlot::new());

    let name = match table.join(&requested, out_tx.clone(), action) {
        Ok(name) => name,
        Err(error) => {
            let _ = send_line(&mut stream, &ServerMessage::Error(error));
            return Ok(());
        }
    };

    let writer = {
        let mut writer = stream;
        thread::spawn(move || {
            for line in out_rx {
                if writeln!(writer, "{line}")
                    .and_then(|_| writer.flush())
                    .is_err()
                {
                    break;
                }
            }
        })
    };

    let _ = out_tx.send(ServerMessage::Welcome { name: name.clone() }.encode());
    let _ = out_tx.send(
        ServerMessage::Table {
            small_blind: config.small_blind,
            big_blind: config.big_blind,
            max_seats: config.max_seats,
            timeout_secs: config.action_timeout.as_secs(),
        }
        .encode(),
    );
    table.broadcast(&format!("INFO {name} se ha unido a la mesa"));

    println!("[red] {addr} conectado como {name}");

    loop {
        line.clear();
        let read = match reader.read_line(&mut line) {
            Ok(0) => break,
            Ok(read) => read,
            Err(error) => {
                eprintln!("[red] {name}: error de lectura: {error}");
                break;
            }
        };
        if read > MAX_LINE_BYTES {
            let _ = out_tx.send(ServerMessage::Error("línea demasiado larga".into()).encode());
            break;
        }

        match ClientMessage::parse(&line) {
            Ok(ClientMessage::Action(action)) => {
                if let Err(error) = table.submit_action(&name, action) {
                    let _ = out_tx.send(ServerMessage::Error(error).encode());
                }
            }
            Ok(ClientMessage::Chat(text)) => {
                let text = text.trim();
                if !text.is_empty() {
                    table.broadcast(&format!("INFO {name}: {text}"));
                }
            }
            Ok(ClientMessage::Ping) => {
                let _ = out_tx.send(ServerMessage::Pong.encode());
            }
            Ok(ClientMessage::Hello { .. }) => {
                let _ = out_tx
                    .send(ServerMessage::Error("ya estás registrado en la mesa".into()).encode());
            }
            Ok(ClientMessage::Quit) => break,
            Err(error) => {
                let _ = out_tx
                    .send(ServerMessage::Error(format!("mensaje inválido: {error}")).encode());
            }
        }
    }

    table.leave(&name);
    drop(out_tx);
    let _ = writer.join();
    println!("[red] {addr} desconectado ({name})");
    Ok(())
}

fn send_line(stream: &mut TcpStream, message: &ServerMessage) -> std::io::Result<()> {
    writeln!(stream, "{}", message.encode())?;
    stream.flush()
}

fn game_loop(table: Arc<Table>, config: ServerConfig, shutdown: Arc<AtomicBool>) {
    let mut rng = Rng::new(config.seed);
    let mut hand_number = 0u64;
    let mut policies: HashMap<usize, AiPolicy> = HashMap::new();

    while !shutdown.load(Ordering::Relaxed) {
        if config.require_human && table.human_count() == 0 {
            thread::sleep(Duration::from_millis(80));
            continue;
        }

        table.fill_bots();
        let players = table.snapshot_players();
        if players.len() < 2 {
            thread::sleep(Duration::from_millis(80));
            continue;
        }

        let engine_config = EngineConfig {
            small_blind: config.small_blind,
            big_blind: config.big_blind,
            starting_chips: config.starting_chips,
            max_seats: config.max_seats,
        };
        let seed = rng.next_u64();
        let mut engine = match Engine::new(players, engine_config, seed) {
            Ok(engine) => engine,
            Err(error) => {
                eprintln!("[motor] no se pudo iniciar la mano: {error}");
                thread::sleep(Duration::from_millis(200));
                continue;
            }
        };
        engine.set_hand_number(hand_number + 1);
        let seats = engine.players().len();
        engine.set_dealer(hand_number as usize % seats.max(1));

        let mut observer = NetworkObserver::new(table.clone(), config.verbose);
        let table_for_turn = table.clone();

        let mut decide = |ctx: &ActionContext<'_>| -> Action {
            let name = ctx.name.to_string();
            table_for_turn.begin_turn(&name);
            table_for_turn.broadcast(
                &ServerMessage::ToCall {
                    to_call: ctx.to_call,
                    current_bet: ctx.current_bet.saturating_add(ctx.to_call),
                }
                .encode(),
            );
            table_for_turn.broadcast(
                &ServerMessage::Turn {
                    player: name.clone(),
                    seconds: config.action_timeout.as_secs(),
                }
                .encode(),
            );

            let action = if ctx.is_bot {
                if !config.ai_delay.is_zero() {
                    thread::sleep(config.ai_delay);
                }
                let policy = policies.entry(ctx.player_index).or_insert_with(|| {
                    let personality =
                        AiPersonality::ALL[ctx.player_index % AiPersonality::ALL.len()];
                    AiPolicy::new(
                        personality,
                        seed ^ (ctx.player_index as u64 + 1).wrapping_mul(0x9E37_79B9),
                    )
                });
                policy.decide(ctx)
            } else {
                match table_for_turn.wait_action(&name, config.action_timeout) {
                    Some(action) => action,
                    None => {
                        table_for_turn.broadcast(
                            &ServerMessage::TimeUp {
                                player: name.clone(),
                            }
                            .encode(),
                        );
                        Action::Fold
                    }
                }
            };

            table_for_turn.end_turn(&name);
            action
        };

        match engine.play_hand(&mut observer, &mut decide) {
            Ok(result) => {
                let winners = result
                    .winners
                    .iter()
                    .map(|(index, amount)| format!("{} +{}", engine.players()[*index].name, amount))
                    .collect::<Vec<_>>()
                    .join(", ");
                println!(
                    "[mano {}] pozo {} | {}",
                    result.hand_number, result.pot, winners
                );
            }
            Err(error) => eprintln!("[motor] error jugando la mano: {error}"),
        }

        table.sync_engine(&engine);
        hand_number += 1;

        if let Some(max) = config.max_hands
            && hand_number >= max
        {
            println!("[servidor] límite de {max} manos alcanzado");
            shutdown.store(true, Ordering::SeqCst);
            break;
        }

        if !config.hand_pause.is_zero() {
            thread::sleep(config.hand_pause);
        }
    }
}
