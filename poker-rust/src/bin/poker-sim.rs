use poker_rust::game::ai::{AiPersonality, AiPolicy};
use poker_rust::game::engine::{Engine, EngineConfig, GameObserver};
use poker_rust::game::player::Player;
use poker_rust::{Card, equity};
use std::env;
use std::time::Instant;

fn usage() {
    println!(
        "poker-sim — simulador Monte Carlo de equity y torneo de bots\n\
\n\
Uso:\n\
  poker-sim --hero \"AS KS\" [--board \"QS JS 2D\"] [--opponents 3] [--iterations 20000]\n\
  poker-sim --tournament 500 [--seed 42]\n\
\n\
Opciones:\n\
  --hero <cartas>        Tus dos cartas (AS KS, 10H 10D, ...)\n\
  --board <cartas>       0, 3, 4 o 5 cartas comunitarias\n\
  --opponents <1-6>      Rivales con cartas ocultas (3)\n\
  --iterations <n>       Manos simuladas (20000)\n\
  --seed <n>             Semilla (1)\n\
  --tournament <n>       Enfrenta las personalidades de bots durante n manos\n\
  --help                 Esta ayuda"
    );
}

struct Silent;

impl GameObserver for Silent {}

fn main() {
    poker_rust::console::enable_utf8();
    let args: Vec<String> = env::args().skip(1).collect();
    let mut hero_text = String::new();
    let mut board_text = String::new();
    let mut opponents = 3usize;
    let mut iterations = 20_000u64;
    let mut seed = 1u64;
    let mut tournament: Option<u64> = None;

    let mut index = 0usize;
    while index < args.len() {
        let next = || args.get(index + 1).cloned();
        match args[index].as_str() {
            "--hero" => {
                if let Some(value) = next() {
                    hero_text = value;
                }
                index += 1;
            }
            "--board" => {
                if let Some(value) = next() {
                    board_text = value;
                }
                index += 1;
            }
            "--opponents" => {
                if let Some(value) = next().and_then(|v| v.parse().ok()) {
                    opponents = value;
                }
                index += 1;
            }
            "--iterations" => {
                if let Some(value) = next().and_then(|v| v.parse().ok()) {
                    iterations = value;
                }
                index += 1;
            }
            "--seed" => {
                if let Some(value) = next().and_then(|v| v.parse().ok()) {
                    seed = value;
                }
                index += 1;
            }
            "--tournament" => {
                if let Some(value) = next().and_then(|v| v.parse().ok()) {
                    tournament = Some(value);
                }
                index += 1;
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

    if let Some(hands) = tournament {
        run_tournament(hands, seed);
        return;
    }

    if hero_text.trim().is_empty() {
        eprintln!("Falta --hero \"AS KS\"");
        usage();
        std::process::exit(2);
    }

    let hero = match Card::parse_many(&hero_text) {
        Ok(cards) if cards.len() == 2 => [cards[0], cards[1]],
        Ok(cards) => {
            eprintln!(
                "--hero requiere exactamente 2 cartas, recibidas {}",
                cards.len()
            );
            std::process::exit(2);
        }
        Err(error) => {
            eprintln!("Cartas del héroe inválidas: {error}");
            std::process::exit(2);
        }
    };
    let board = if board_text.trim().is_empty() {
        Vec::new()
    } else {
        match Card::parse_many(&board_text) {
            Ok(cards) => cards,
            Err(error) => {
                eprintln!("Board inválido: {error}");
                std::process::exit(2);
            }
        }
    };

    let started = Instant::now();
    let result = match equity(hero, &board, opponents, iterations, seed) {
        Ok(result) => result,
        Err(error) => {
            eprintln!("No se pudo simular: {error}");
            std::process::exit(1);
        }
    };
    let elapsed = started.elapsed();

    println!(
        "Héroe: {} {} | Board: {} | Rivales: {} | Iteraciones: {}",
        hero[0].pretty(),
        hero[1].pretty(),
        if board.is_empty() {
            "(preflop)".to_string()
        } else {
            board
                .iter()
                .map(|card| card.pretty().to_string())
                .collect::<Vec<_>>()
                .join(" ")
        },
        opponents,
        iterations
    );
    println!("  victorias {:>8}  {:6.2}%", result.wins, result.win_rate());
    println!("  empates   {:>8}  {:6.2}%", result.ties, result.tie_rate());
    println!(
        "  derrotas  {:>8}  {:6.2}%",
        result.losses,
        result.loss_rate()
    );
    println!(
        "  equity    {:>8.2}%  {}",
        result.equity(),
        bar(result.equity())
    );
    println!("  tiempo    {:?}", elapsed);
}

fn bar(percent: f64) -> String {
    let width = 32usize;
    let filled = ((percent.clamp(0.0, 100.0) / 100.0) * width as f64).round() as usize;
    format!(
        "[{}{}]",
        "#".repeat(filled.min(width)),
        "-".repeat(width.saturating_sub(filled))
    )
}

fn run_tournament(hands: u64, seed: u64) {
    if hands == 0 {
        eprintln!("--tournament requiere al menos 1 mano");
        std::process::exit(2);
    }
    let lineup = [
        AiPersonality::Tight,
        AiPersonality::Balanced,
        AiPersonality::Aggressive,
        AiPersonality::Maniac,
        AiPersonality::Station,
        AiPersonality::Trickster,
        AiPersonality::Balanced,
    ];
    let chips = 1_000u64;
    let mut wins = vec![0u64; lineup.len()];
    let mut pots = vec![0u64; lineup.len()];
    let mut rng = poker_rust::Rng::new(seed);
    let mut observer = Silent;

    for hand in 0..hands {
        let players = lineup
            .iter()
            .enumerate()
            .map(|(seat, personality)| {
                Player::new(
                    format!("{}-{}", personality.name(), seat + 1),
                    chips,
                    true,
                    seat,
                )
            })
            .collect::<Vec<_>>();
        let mut engine = match Engine::new(
            players,
            EngineConfig {
                small_blind: 10,
                big_blind: 20,
                starting_chips: chips,
                max_seats: lineup.len(),
            },
            rng.next_u64(),
        ) {
            Ok(engine) => engine,
            Err(error) => {
                eprintln!("No se pudo iniciar una mano: {error}");
                continue;
            }
        };
        engine.set_dealer(hand as usize % lineup.len());
        let mut policies = lineup
            .iter()
            .enumerate()
            .map(|(seat, personality)| AiPolicy::new(*personality, rng.next_u64() ^ seat as u64))
            .collect::<Vec<_>>();
        let mut decide = |context: &poker_rust::game::engine::ActionContext<'_>| {
            policies[context.player_index].decide(context)
        };
        match engine.play_hand(&mut observer, &mut decide) {
            Ok(result) => {
                for (winner, amount) in &result.winners {
                    if let Some(count) = wins.get_mut(*winner) {
                        *count += 1;
                    }
                    if let Some(total) = pots.get_mut(*winner) {
                        *total += amount;
                    }
                }
            }
            Err(error) => eprintln!("Error en la simulación: {error}"),
        }
    }

    println!("=== Torneo de {hands} manos ({seed} como semilla) ===");
    println!(
        "{:<12} {:>8} {:>9} {:>12}",
        "Estilo", "Victorias", "%", "Fichas ganadas"
    );
    let mut ranking: Vec<(usize, u64, u64)> = wins
        .iter()
        .copied()
        .enumerate()
        .map(|(seat, count)| (seat, count, pots[seat]))
        .collect();
    ranking.sort_by_key(|entry| std::cmp::Reverse(entry.1));
    for (seat, count, won) in ranking {
        println!(
            "{:<12} {:>8} {:>8.2}% {:>12}",
            format!("{}-{}", lineup[seat].name(), seat + 1),
            count,
            count as f64 * 100.0 / hands as f64,
            won
        );
    }
}
