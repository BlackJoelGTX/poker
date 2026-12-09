use poker_rust::game::ai::{AiPersonality, AiPolicy};
use poker_rust::game::engine::{Engine, EngineConfig, GameObserver};
use poker_rust::game::player::Player;
use poker_rust::net::protocol::{ClientMessage, ServerMessage};
use poker_rust::net::server::{ServerConfig, start};
use poker_rust::{Card, Rng, equity};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::time::Duration;

struct Silent;

impl GameObserver for Silent {}

fn lineup(count: usize, chips: u64) -> Vec<Player> {
    (0..count)
        .map(|seat| {
            let personality = AiPersonality::ALL[seat % AiPersonality::ALL.len()];
            Player::new(
                format!("{}-{}", personality.name(), seat + 1),
                chips,
                true,
                seat,
            )
        })
        .collect()
}

#[test]
fn chips_and_pot_are_conserved_across_many_hands() {
    let mut rng = Rng::new(0xC0DE);
    let mut observer = Silent;
    for hand in 0..200 {
        let seats = 2 + (hand % 6);
        let chips = 1_000u64;
        let players = lineup(seats, chips);
        let mut engine = Engine::new(
            players,
            EngineConfig {
                small_blind: 10,
                big_blind: 20,
                starting_chips: chips,
                max_seats: seats,
            },
            rng.next_u64(),
        )
        .expect("mesa válida");
        let mut policies = (0..seats)
            .map(|seat| {
                let personality = AiPersonality::ALL[seat % AiPersonality::ALL.len()];
                AiPolicy::new(personality, rng.next_u64())
            })
            .collect::<Vec<_>>();
        let mut decide = |context: &poker_rust::ActionContext<'_>| {
            policies[context.player_index].decide(context)
        };
        let result = engine
            .play_hand(&mut observer, &mut decide)
            .expect("la mano debe completarse");

        let total: u64 = engine.players().iter().map(|player| player.chips).sum();
        assert_eq!(
            total,
            seats as u64 * chips,
            "las fichas se perdieron en la mano {}",
            result.hand_number
        );
        let payouts: u64 = result.winners.iter().map(|(_, amount)| *amount).sum();
        assert_eq!(payouts, result.pot, "el pozo no se repartió entero");
        assert!(result.pot > 0);
    }
}

#[test]
fn all_in_side_pots_never_create_or_destroy_chips() {
    let mut rng = Rng::new(0xBEEF);
    let mut observer = Silent;
    for hand in 0..120 {
        let players = lineup(4, 300);
        let mut engine = Engine::new(
            players,
            EngineConfig {
                small_blind: 10,
                big_blind: 20,
                starting_chips: 300,
                max_seats: 4,
            },
            rng.next_u64(),
        )
        .expect("mesa válida");
        let mut policies = (0..4)
            .map(|seat| {
                AiPolicy::new(
                    AiPersonality::ALL[seat % AiPersonality::ALL.len()],
                    rng.next_u64() ^ hand,
                )
            })
            .collect::<Vec<_>>();
        let mut decide = |context: &poker_rust::ActionContext<'_>| {
            let policy = &mut policies[context.player_index];
            if context.to_call >= context.chips / 2 {
                poker_rust::Action::AllIn
            } else {
                policy.decide(context)
            }
        };
        let result = engine
            .play_hand(&mut observer, &mut decide)
            .expect("la mano debe completarse");
        let total: u64 = engine.players().iter().map(|player| player.chips).sum();
        assert_eq!(total, 1_200, "mano {}", result.hand_number);
        let payouts: u64 = result.winners.iter().map(|(_, amount)| *amount).sum();
        assert_eq!(payouts, result.pot);
        for entry in result
            .showdown
            .iter()
            .flat_map(|showdown| &showdown.entries)
        {
            assert!(entry.won <= result.pot);
        }
    }
}

#[test]
fn forced_tie_board_returns_half_equity() {
    let hole = [Card::parse("2C").unwrap(), Card::parse("3D").unwrap()];
    let board = Card::parse_many("AS KS QS JS TS").unwrap();
    let result = equity(hole, &board, 1, 200, 5).expect("simulación válida");
    assert_eq!(result.wins, 0);
    assert_eq!(result.losses, 0);
    assert_eq!(result.ties, 200);
    assert!((result.equity() - 50.0).abs() < f64::EPSILON);
}

#[test]
fn server_accepts_a_client_and_plays_one_hand() {
    let config = ServerConfig {
        bind: "127.0.0.1".into(),
        port: 0,
        max_seats: 4,
        starting_chips: 1_000,
        action_timeout: Duration::from_secs(3),
        ai_delay: Duration::ZERO,
        hand_pause: Duration::from_millis(10),
        seed: 123,
        max_hands: Some(1),
        require_human: true,
        verbose: false,
        ..ServerConfig::default()
    };
    let handle = start(config).expect("el servidor arranca");
    let addr = handle.addr;

    let mut stream = TcpStream::connect(addr).expect("conexión");
    stream
        .set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    writeln!(
        stream,
        "{}",
        ClientMessage::Hello {
            name: "Test".into()
        }
        .encode()
    )
    .unwrap();
    stream.flush().unwrap();

    let read_stream = stream.try_clone().unwrap();
    let reader = BufReader::new(read_stream);
    let mut saw_welcome = false;
    let mut saw_hand = false;
    let mut saw_winner = false;
    let mut saw_action = false;

    for line in reader.lines() {
        let line = match line {
            Ok(line) => line,
            Err(error) => panic!("error leyendo del servidor: {error}"),
        };
        let message = match ServerMessage::parse(&line) {
            Ok(message) => message,
            Err(error) => panic!("mensaje inválido {line:?}: {error}"),
        };
        match message {
            ServerMessage::Welcome { name } => {
                assert_eq!(name, "Test");
                saw_welcome = true;
            }
            ServerMessage::NewHand(_) => saw_hand = true,
            ServerMessage::Turn { player, .. } if player == "Test" => {
                let action = ClientMessage::Action(poker_rust::Action::Fold);
                writeln!(stream, "{}", action.encode()).unwrap();
                stream.flush().unwrap();
            }
            ServerMessage::Action { .. } => saw_action = true,
            ServerMessage::Winner { .. } => {
                saw_winner = true;
                break;
            }
            _ => {}
        }
    }

    handle.join();
    assert!(saw_welcome, "faltó WELCOME");
    assert!(saw_hand, "faltó NEW_HAND");
    assert!(saw_action, "faltó ACTION");
    assert!(saw_winner, "faltó WINNER");
}
