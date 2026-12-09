use poker_rust::Card;
use poker_rust::game::ai::{AiPersonality, AiPolicy};
use poker_rust::game::engine::{Engine, EngineConfig, GameObserver};
use poker_rust::game::player::Player;
use std::env;

struct DemoObserver {
    names: Vec<String>,
    quiet: bool,
}

impl DemoObserver {
    fn new(quiet: bool) -> Self {
        Self {
            names: Vec::new(),
            quiet,
        }
    }
}

impl GameObserver for DemoObserver {
    fn on_hand_start(&mut self, snapshot: &poker_rust::game::engine::EngineSnapshot) {
        self.names = snapshot
            .players
            .iter()
            .map(|player| player.name.clone())
            .collect();
        if self.quiet {
            return;
        }
        println!("\n=== Mano #{} ===", snapshot.hand_number);
        for player in &snapshot.players {
            let mut tags = Vec::new();
            if player.dealer {
                tags.push("D");
            }
            if player.small_blind {
                tags.push("SB");
            }
            if player.big_blind {
                tags.push("BB");
            }
            println!(
                "  {:<16} {:>6} fichas{}",
                player.name,
                player.chips,
                if tags.is_empty() {
                    String::new()
                } else {
                    format!(" [{}]", tags.join(" "))
                }
            );
        }
    }

    fn on_hole_cards(&mut self, player_index: usize, cards: [Card; 2]) {
        if self.quiet {
            return;
        }
        if let Some(name) = self.names.get(player_index) {
            println!("  {name}: {} {}", cards[0].pretty(), cards[1].pretty());
        }
    }

    fn on_community_card(&mut self, _card: Card, index: usize, board: &[Card]) {
        if self.quiet {
            return;
        }
        let street = match (board.len(), index) {
            (3, 0) => Some("FLOP"),
            (4, 3) => Some("TURN"),
            (5, 4) => Some("RIVER"),
            _ => None,
        };
        if let Some(street) = street {
            println!("  --- {street} ---");
        }
        if board.len() >= 3 {
            println!(
                "  Board: {}",
                board
                    .iter()
                    .map(|card| card.pretty().to_string())
                    .collect::<Vec<_>>()
                    .join(" ")
            );
        }
    }

    fn on_action(&mut self, record: &poker_rust::game::engine::ActionRecord) {
        if self.quiet {
            return;
        }
        println!(
            "  {}: {} (fichas {})",
            record.name, record.normalized, record.chips
        );
    }

    fn on_showdown(&mut self, showdown: &poker_rust::game::engine::Showdown) {
        if self.quiet {
            return;
        }
        if showdown.entries.is_empty() {
            for winner in &showdown.winners {
                if let Some(name) = self.names.get(*winner) {
                    println!("  *** {name} gana {} ***", showdown.pot);
                }
            }
            return;
        }
        for entry in &showdown.entries {
            println!(
                "  {}: {} {} -> {}",
                entry.name,
                entry.hole_cards[0].pretty(),
                entry.hole_cards[1].pretty(),
                entry.rank
            );
        }
        for entry in &showdown.entries {
            if entry.won > 0 {
                println!("  *** {} gana {} ***", entry.name, entry.won);
            }
        }
    }

    fn on_message(&mut self, message: &str) {
        if !self.quiet {
            println!("  · {message}");
        }
    }
}

fn usage() {
    println!(
        "poker-demo — una mesa de bots jugando en la terminal\n\
\n\
Uso:\n\
  poker-demo [opciones]\n\
\n\
Opciones:\n\
  --hands <n>      Manos a jugar (10)\n\
  --chips <n>      Fichas iniciales (1000)\n\
  --sb <n>         Ciega pequeña (10)\n\
  --bb <n>         Ciega grande (20)\n\
  --seed <n>       Semilla del reparto\n\
  --quiet          Ocultar mensajes internos\n\
  --help           Esta ayuda"
    );
}

fn main() {
    poker_rust::console::enable_utf8();
    let mut hands = 10u64;
    let mut chips = 1_000u64;
    let mut small_blind = 10u64;
    let mut big_blind = 20u64;
    let mut seed = 42u64;
    let mut quiet = false;

    let args: Vec<String> = env::args().skip(1).collect();
    let mut index = 0usize;
    while index < args.len() {
        let value = |index: usize| args.get(index + 1).cloned();
        match args[index].as_str() {
            "--hands" => {
                if let Some(parsed) = value(index).and_then(|v| v.parse().ok()) {
                    hands = parsed;
                }
                index += 1;
            }
            "--chips" => {
                if let Some(parsed) = value(index).and_then(|v| v.parse().ok()) {
                    chips = parsed;
                }
                index += 1;
            }
            "--sb" => {
                if let Some(parsed) = value(index).and_then(|v| v.parse().ok()) {
                    small_blind = parsed;
                }
                index += 1;
            }
            "--bb" => {
                if let Some(parsed) = value(index).and_then(|v| v.parse().ok()) {
                    big_blind = parsed;
                }
                index += 1;
            }
            "--seed" => {
                if let Some(parsed) = value(index).and_then(|v| v.parse().ok()) {
                    seed = parsed;
                }
                index += 1;
            }
            "--quiet" => quiet = true,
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

    if hands == 0 {
        eprintln!("--hands debe ser mayor que cero");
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
    let config = EngineConfig {
        small_blind,
        big_blind,
        starting_chips: chips,
        max_seats: lineup.len(),
    };
    let mut rng = poker_rust::Rng::new(seed);
    let mut wins = vec![0u64; lineup.len()];
    let mut observer = DemoObserver::new(quiet);

    for hand in 1..=hands {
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
        let mut engine = match Engine::new(players, config.clone(), rng.next_u64()) {
            Ok(engine) => engine,
            Err(error) => {
                eprintln!("No se pudo iniciar la mano {hand}: {error}");
                continue;
            }
        };
        engine.set_hand_number(hand);
        engine.set_dealer((hand - 1) as usize % lineup.len());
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
                for (winner, _) in &result.winners {
                    if let Some(count) = wins.get_mut(*winner) {
                        *count += 1;
                    }
                }
                if quiet {
                    println!(
                        "Mano #{:<3} pozo {:<6} ganadores: {}",
                        hand,
                        result.pot,
                        result
                            .winners
                            .iter()
                            .map(|(index, amount)| format!(
                                "{} (+{amount})",
                                engine.players()[*index].name
                            ))
                            .collect::<Vec<_>>()
                            .join(", ")
                    );
                }
            }
            Err(error) => eprintln!("Error en la mano {hand}: {error}"),
        }
    }

    println!("\n=== Clasificación por victorias ===");
    let mut ranking: Vec<(usize, u64)> = wins.iter().copied().enumerate().collect();
    ranking.sort_by_key(|entry| std::cmp::Reverse(entry.1));
    for (seat, count) in ranking {
        let personality = lineup[seat];
        println!(
            "  {:<12} {:>4} victorias · {}",
            format!("{}-{}", personality.name(), seat + 1),
            count,
            personality.description()
        );
    }
    println!("\nPista: prueba poker-sim --hero \"AS KS\" --opponents 3 --iterations 20000");
}
