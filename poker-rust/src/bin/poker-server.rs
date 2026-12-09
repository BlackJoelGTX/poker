use poker_rust::net::server::{ServerConfig, start};
use std::env;
use std::time::Duration;

fn usage() {
    println!(
        "poker-server — servidor TCP de Texas Hold'em\n\
\n\
Uso:\n\
  poker-server [opciones]\n\
\n\
Opciones:\n\
  --bind <ip>         Dirección de escucha (por defecto 0.0.0.0)\n\
  --port <puerto>     Puerto TCP (por defecto 54000)\n\
  --sb <fichas>       Ciega pequeña (10)\n\
  --bb <fichas>       Ciega grande (20)\n\
  --chips <fichas>    Fichas iniciales (1000)\n\
  --seats <2-7>       Asientos máximos (7)\n\
  --timeout <seg>     Tiempo por acción (20)\n\
  --ai-delay <ms>     Pausa de los bots por turno (120)\n\
  --pause <ms>        Pausa entre manos (900)\n\
  --seed <numero>     Semilla del reparto\n\
  --hands <n>         Detener tras n manos\n\
  --bots-only         No esperar jugadores humanos\n\
  --verbose           Mostrar eventos de red\n\
  --help              Esta ayuda"
    );
}

fn main() {
    poker_rust::console::enable_utf8();
    let mut config = ServerConfig::default();
    let args: Vec<String> = env::args().skip(1).collect();
    let mut index = 0usize;

    while index < args.len() {
        let flag = args[index].as_str();
        let mut value = || -> Option<String> {
            index += 1;
            args.get(index).cloned()
        };
        let result = match flag {
            "--bind" => value().map(|v| config.bind = v),
            "--port" => value()
                .and_then(|v| v.parse().ok())
                .map(|v| config.port = v),
            "--sb" => value()
                .and_then(|v| v.parse().ok())
                .map(|v| config.small_blind = v),
            "--bb" => value()
                .and_then(|v| v.parse().ok())
                .map(|v| config.big_blind = v),
            "--chips" => value()
                .and_then(|v| v.parse().ok())
                .map(|v| config.starting_chips = v),
            "--seats" => value()
                .and_then(|v| v.parse().ok())
                .map(|v| config.max_seats = v),
            "--timeout" => value()
                .and_then(|v| v.parse().ok())
                .map(|v| config.action_timeout = Duration::from_secs(v)),
            "--ai-delay" => value()
                .and_then(|v| v.parse().ok())
                .map(|v| config.ai_delay = Duration::from_millis(v)),
            "--pause" => value()
                .and_then(|v| v.parse().ok())
                .map(|v| config.hand_pause = Duration::from_millis(v)),
            "--seed" => value()
                .and_then(|v| v.parse().ok())
                .map(|v| config.seed = v),
            "--hands" => value()
                .and_then(|v| v.parse().ok())
                .map(|v| config.max_hands = Some(v)),
            "--bots-only" => {
                config.require_human = false;
                Some(())
            }
            "--verbose" => {
                config.verbose = true;
                Some(())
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
        };

        if result.is_none() {
            eprintln!("Valor inválido para {flag}");
            std::process::exit(2);
        }
        index += 1;
    }

    match start(config) {
        Ok(handle) => {
            println!("♠ Poker server escuchando en {}", handle.addr);
            println!(
                "  Conéctate con: cargo run --bin poker-client -- --host {} --port {} --name TuNombre",
                handle.addr.ip(),
                handle.addr.port()
            );
            println!("  Pulsa Ctrl+C para detener.");
            handle.join();
            println!("Servidor detenido.");
        }
        Err(error) => {
            eprintln!("No se pudo iniciar el servidor: {error}");
            std::process::exit(1);
        }
    }
}
