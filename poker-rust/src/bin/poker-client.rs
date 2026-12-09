use poker_rust::net::protocol::{ClientMessage, ServerMessage};
use poker_rust::{Action, Card};
use std::env;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

fn usage() {
    println!(
        "poker-client — cliente de terminal\n\
\n\
Uso:\n\
  poker-client [--host <ip>] [--port <puerto>] [--name <nombre>]\n\
\n\
Comandos durante la partida:\n\
  f, fold             Retirarse\n\
  c, check, call      Pasar o igualar\n\
  r <n>, raise <n>    Subir hasta n fichas\n\
  a, allin            Ir con todo\n\
  s <texto>           Enviar un mensaje a la mesa\n\
  q, quit             Salir"
    );
}

fn main() {
    poker_rust::console::enable_utf8();
    let mut host = "127.0.0.1".to_string();
    let mut port = poker_rust::net::DEFAULT_PORT;
    let mut name = "Jugador".to_string();
    let args: Vec<String> = env::args().skip(1).collect();
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--host" => {
                index += 1;
                if let Some(value) = args.get(index) {
                    host = value.clone();
                }
            }
            "--port" => {
                index += 1;
                if let Some(value) = args.get(index).and_then(|value| value.parse().ok()) {
                    port = value;
                }
            }
            "--name" => {
                index += 1;
                if let Some(value) = args.get(index) {
                    name = value.clone();
                }
            }
            "--help" | "-h" => {
                usage();
                return;
            }
            other => {
                eprintln!("Opción desconocida: {other}");
                usage();
                std::process::exit(2);
            }
        }
        index += 1;
    }

    let address = format!("{host}:{port}");
    let stream = match TcpStream::connect(&address) {
        Ok(stream) => stream,
        Err(error) => {
            eprintln!("No se pudo conectar a {address}: {error}");
            std::process::exit(1);
        }
    };
    let _ = stream.set_nodelay(true);
    let read_stream = match stream.try_clone() {
        Ok(stream) => stream,
        Err(error) => {
            eprintln!("No se pudo clonar la conexión: {error}");
            std::process::exit(1);
        }
    };
    let mut writer = stream;

    let hello = ClientMessage::Hello { name: name.clone() };
    if writeln!(writer, "{}", hello.encode())
        .and_then(|_| writer.flush())
        .is_err()
    {
        eprintln!("No se pudo enviar el saludo inicial");
        std::process::exit(1);
    }

    let closed = Arc::new(AtomicBool::new(false));
    let closed_reader = closed.clone();
    let my_name = name.clone();
    thread::spawn(move || {
        let reader = BufReader::new(read_stream);
        let mut board: Vec<Card> = Vec::new();
        let mut to_call = 0u64;
        for line in reader.lines() {
            let line = match line {
                Ok(line) => line,
                Err(_) => break,
            };
            match ServerMessage::parse(&line) {
                Ok(message) => print_message(&message, &my_name, &mut board, &mut to_call),
                Err(_) => println!("<< {line}"),
            }
        }
        closed_reader.store(true, Ordering::SeqCst);
        println!("\n[conexión cerrada]");
    });

    println!("Conectado a {address}. Escribe 'f', 'c', 'r <n>', 'a' o 'q'.");
    let stdin = std::io::stdin();
    for line in stdin.lock().lines() {
        if closed.load(Ordering::SeqCst) {
            break;
        }
        let line = match line {
            Ok(line) => line,
            Err(_) => break,
        };
        let command = line.trim().to_string();
        if command.is_empty() {
            continue;
        }
        let lowercase = command.to_ascii_lowercase();
        let message = if matches!(lowercase.as_str(), "q" | "quit" | "salir" | "exit") {
            let _ = writeln!(writer, "{}", ClientMessage::Quit.encode());
            let _ = writer.flush();
            break;
        } else if matches!(lowercase.as_str(), "f" | "fold" | "retirarse") {
            ClientMessage::Action(Action::Fold)
        } else if matches!(
            lowercase.as_str(),
            "c" | "check" | "call" | "pasar" | "igualar"
        ) {
            ClientMessage::Action(Action::Call)
        } else if matches!(lowercase.as_str(), "a" | "allin" | "all-in" | "todo") {
            ClientMessage::Action(Action::AllIn)
        } else if let Some(rest) = lowercase
            .strip_prefix("raise ")
            .or_else(|| lowercase.strip_prefix("r "))
            .or_else(|| lowercase.strip_prefix("subir "))
        {
            match rest.trim().parse::<u64>() {
                Ok(target) => ClientMessage::Action(Action::Raise(target)),
                Err(_) => {
                    eprintln!("Cantidad inválida: {rest}");
                    continue;
                }
            }
        } else if let Some(rest) = command
            .strip_prefix("s ")
            .or_else(|| command.strip_prefix("say "))
        {
            ClientMessage::Chat(rest.to_string())
        } else {
            eprintln!("Comando no reconocido: {command}");
            eprintln!("Usa f, c, r <n>, a, s <texto> o q.");
            continue;
        };

        if writeln!(writer, "{}", message.encode())
            .and_then(|_| writer.flush())
            .is_err()
        {
            eprintln!("Se perdió la conexión con el servidor");
            break;
        }
    }
}

fn print_message(message: &ServerMessage, my_name: &str, board: &mut Vec<Card>, to_call: &mut u64) {
    match message {
        ServerMessage::Welcome { name } => println!("Conectado como {name}"),
        ServerMessage::Table {
            small_blind,
            big_blind,
            max_seats,
            timeout_secs,
        } => println!(
            "Mesa: ciegas {small_blind}/{big_blind} · máximo {max_seats} asientos · {timeout_secs}s por acción"
        ),
        ServerMessage::Seats(seats) => {
            println!("Asientos:");
            for seat in seats {
                let mut tags = Vec::new();
                if seat.dealer {
                    tags.push("D");
                }
                if seat.small_blind {
                    tags.push("SB");
                }
                if seat.big_blind {
                    tags.push("BB");
                }
                if seat.is_bot {
                    tags.push("BOT");
                }
                let tag = if tags.is_empty() {
                    String::new()
                } else {
                    format!(" [{}]", tags.join(" "))
                };
                let marker = if seat.name == my_name { " <- tú" } else { "" };
                println!(
                    "  {:<16} {:>7} fichas{}{}",
                    seat.name, seat.chips, tag, marker
                );
            }
        }
        ServerMessage::NewHand(number) => {
            board.clear();
            *to_call = 0;
            println!("\n=== Mano #{number} ===");
        }
        ServerMessage::Hand { first, second } => {
            let cards = [*first, *second]
                .iter()
                .filter_map(|id| Card::from_id(*id))
                .map(|card| format!("[{}]", card.pretty()))
                .collect::<Vec<_>>()
                .join(" ");
            println!("Tus cartas: {cards}");
        }
        ServerMessage::DealHole { .. } => {}
        ServerMessage::Street { name } => println!("--- {name} ---"),
        ServerMessage::DealBoard { card, index } => {
            if let Some(card) = Card::from_id(*card) {
                while board.len() < *index {
                    board.push(Card::parse("2C").expect("carta"));
                }
                if *index < board.len() {
                    board[*index] = card;
                } else {
                    board.push(card);
                }
                println!(
                    "Board: {}",
                    board
                        .iter()
                        .map(|card| card.pretty().to_string())
                        .collect::<Vec<_>>()
                        .join(" ")
                );
            }
        }
        ServerMessage::Pot(pot) => println!("Pozo: {pot}"),
        ServerMessage::ToCall { to_call: call, .. } => {
            *to_call = *call;
        }
        ServerMessage::Turn { player, seconds } => {
            if player == my_name {
                println!(
                    ">>> TU TURNO ({seconds}s) — f: retirarse · c: pasar/igualar (te faltan {to_call}) · r <n>: subir · a: all-in"
                );
            } else {
                println!("Turno de {player} ({seconds}s)");
            }
        }
        ServerMessage::TimeUp { player } => println!("{player} agotó el tiempo y se retira"),
        ServerMessage::Action { player, action } => println!("{player}: {action}"),
        ServerMessage::Bet {
            player,
            bet,
            chips,
            folded,
            all_in,
        } => {
            let state = if *folded {
                "retirado".to_string()
            } else if *all_in {
                "all-in".to_string()
            } else {
                format!("{chips} fichas")
            };
            println!("  {player} apuesta {bet} · {state}");
        }
        ServerMessage::Show {
            player,
            description,
        } => {
            println!("Muestra {player}: {description}");
        }
        ServerMessage::Winner { player, amount } => {
            println!("*** {player} gana {amount} ***");
        }
        ServerMessage::Info(text) => println!("· {text}"),
        ServerMessage::Error(text) => eprintln!("! {text}"),
        ServerMessage::Pong => {}
    }
}
