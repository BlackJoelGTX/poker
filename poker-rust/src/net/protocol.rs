//! Protocolo de red basado en líneas de texto.
//!
//! Cada mensaje ocupa una línea terminada en `\n`. Los mensajes del cliente
//! empiezan por un verbo (`HELLO`, `ACTION`, `CHAT`, `PING`, `QUIT`) y los del
//! servidor por otro (`WELCOME`, `SEATS`, `TURN`, ...). El formato es legible a
//! simple vista, lo que facilita depurar con `telnet` o `nc`.

use crate::game::engine::Action;
use std::fmt;

pub const DEFAULT_PORT: u16 = 54_000;
pub const MAX_LINE_BYTES: usize = 8 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProtocolError {
    Empty,
    Unknown(String),
    MissingField(&'static str),
    InvalidNumber(String),
    InvalidBool(String),
    InvalidSeat(String),
    InvalidAction(String),
}

impl fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProtocolError::Empty => write!(f, "mensaje vacío"),
            ProtocolError::Unknown(verb) => write!(f, "verbo desconocido: {verb}"),
            ProtocolError::MissingField(field) => write!(f, "falta el campo {field}"),
            ProtocolError::InvalidNumber(value) => write!(f, "número inválido: {value}"),
            ProtocolError::InvalidBool(value) => write!(f, "booleano inválido: {value}"),
            ProtocolError::InvalidSeat(value) => write!(f, "asiento inválido: {value}"),
            ProtocolError::InvalidAction(value) => write!(f, "acción inválida: {value}"),
        }
    }
}

impl std::error::Error for ProtocolError {}

fn parse_u64(value: &str) -> Result<u64, ProtocolError> {
    value
        .parse::<u64>()
        .map_err(|_| ProtocolError::InvalidNumber(value.to_string()))
}

fn parse_usize(value: &str) -> Result<usize, ProtocolError> {
    value
        .parse::<usize>()
        .map_err(|_| ProtocolError::InvalidNumber(value.to_string()))
}

fn parse_bool(value: &str) -> Result<bool, ProtocolError> {
    match value {
        "0" | "false" | "no" => Ok(false),
        "1" | "true" | "si" | "sí" => Ok(true),
        _ => Err(ProtocolError::InvalidBool(value.to_string())),
    }
}

fn parse_card_id(value: &str) -> Result<u8, ProtocolError> {
    let id = value
        .parse::<u8>()
        .map_err(|_| ProtocolError::InvalidNumber(value.to_string()))?;
    if id >= 52 {
        return Err(ProtocolError::InvalidNumber(value.to_string()));
    }
    Ok(id)
}

/// Mensajes que el cliente envía al servidor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClientMessage {
    Hello { name: String },
    Action(Action),
    Chat(String),
    Ping,
    Quit,
}

impl ClientMessage {
    pub fn parse(line: &str) -> Result<ClientMessage, ProtocolError> {
        let line = line.trim();
        if line.is_empty() {
            return Err(ProtocolError::Empty);
        }
        let mut parts = line.splitn(2, char::is_whitespace);
        let verb = parts.next().unwrap_or_default().to_ascii_uppercase();
        let rest = parts.next().unwrap_or("").trim();

        match verb.as_str() {
            "HELLO" => {
                if rest.is_empty() {
                    return Err(ProtocolError::MissingField("name"));
                }
                Ok(ClientMessage::Hello {
                    name: rest.to_string(),
                })
            }
            "ACTION" => {
                if rest.is_empty() {
                    return Err(ProtocolError::MissingField("action"));
                }
                let action =
                    Action::parse(rest).ok_or_else(|| ProtocolError::InvalidAction(rest.into()))?;
                Ok(ClientMessage::Action(action))
            }
            "CHAT" | "SAY" => Ok(ClientMessage::Chat(rest.to_string())),
            "PING" => Ok(ClientMessage::Ping),
            "QUIT" | "BYE" => Ok(ClientMessage::Quit),
            other => Err(ProtocolError::Unknown(other.to_string())),
        }
    }

    pub fn encode(&self) -> String {
        match self {
            ClientMessage::Hello { name } => format!("HELLO {name}"),
            ClientMessage::Action(action) => format!("ACTION {}", encode_action(*action)),
            ClientMessage::Chat(text) => format!("CHAT {text}"),
            ClientMessage::Ping => "PING".to_string(),
            ClientMessage::Quit => "QUIT".to_string(),
        }
    }
}

pub fn encode_action(action: Action) -> String {
    match action {
        Action::Fold => "FOLD".to_string(),
        Action::Check => "CHECK".to_string(),
        Action::Call => "CALL".to_string(),
        Action::Raise(target) => format!("RAISE {target}"),
        Action::AllIn => "ALL-IN".to_string(),
    }
}

/// Asiento enviado dentro de un mensaje `SEATS`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeatInfo {
    pub name: String,
    pub chips: u64,
    pub is_bot: bool,
    pub dealer: bool,
    pub small_blind: bool,
    pub big_blind: bool,
}

impl SeatInfo {
    fn encode(&self) -> String {
        format!(
            "{}:{}:{}:{}:{}:{}",
            self.name,
            self.chips,
            u8::from(self.is_bot),
            u8::from(self.dealer),
            u8::from(self.small_blind),
            u8::from(self.big_blind)
        )
    }

    fn parse(token: &str) -> Result<SeatInfo, ProtocolError> {
        let fields: Vec<&str> = token.split(':').collect();
        if fields.len() != 6 {
            return Err(ProtocolError::InvalidSeat(token.to_string()));
        }
        let name = fields[0].trim();
        if name.is_empty() {
            return Err(ProtocolError::InvalidSeat(token.to_string()));
        }
        Ok(SeatInfo {
            name: name.to_string(),
            chips: parse_u64(fields[1])?,
            is_bot: parse_bool(fields[2])?,
            dealer: parse_bool(fields[3])?,
            small_blind: parse_bool(fields[4])?,
            big_blind: parse_bool(fields[5])?,
        })
    }
}

/// Mensajes que el servidor envía a los clientes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ServerMessage {
    Welcome {
        name: String,
    },
    Table {
        small_blind: u64,
        big_blind: u64,
        max_seats: usize,
        timeout_secs: u64,
    },
    Seats(Vec<SeatInfo>),
    NewHand(u64),
    Hand {
        first: u8,
        second: u8,
    },
    DealHole {
        player: String,
        card: u8,
        slot: usize,
    },
    Street {
        name: String,
    },
    DealBoard {
        card: u8,
        index: usize,
    },
    Pot(u64),
    ToCall {
        to_call: u64,
        current_bet: u64,
    },
    Turn {
        player: String,
        seconds: u64,
    },
    TimeUp {
        player: String,
    },
    Action {
        player: String,
        action: String,
    },
    Bet {
        player: String,
        bet: u64,
        chips: u64,
        folded: bool,
        all_in: bool,
    },
    Show {
        player: String,
        description: String,
    },
    Winner {
        player: String,
        amount: u64,
    },
    Info(String),
    Error(String),
    Pong,
}

impl ServerMessage {
    pub fn encode(&self) -> String {
        match self {
            ServerMessage::Welcome { name } => format!("WELCOME {name}"),
            ServerMessage::Table {
                small_blind,
                big_blind,
                max_seats,
                timeout_secs,
            } => format!("TABLE {small_blind} {big_blind} {max_seats} {timeout_secs}"),
            ServerMessage::Seats(seats) => {
                let mut line = String::from("SEATS");
                for seat in seats {
                    line.push(' ');
                    line.push_str(&seat.encode());
                }
                line
            }
            ServerMessage::NewHand(number) => format!("NEW_HAND {number}"),
            ServerMessage::Hand { first, second } => format!("HAND {first} {second}"),
            ServerMessage::DealHole { player, card, slot } => {
                format!("DEAL_HOLE {player} {card} {slot}")
            }
            ServerMessage::Street { name } => format!("STREET {name}"),
            ServerMessage::DealBoard { card, index } => format!("DEAL_BOARD {card} {index}"),
            ServerMessage::Pot(pot) => format!("POT {pot}"),
            ServerMessage::ToCall {
                to_call,
                current_bet,
            } => format!("TO_CALL {to_call} {current_bet}"),
            ServerMessage::Turn { player, seconds } => format!("TURN {player} {seconds}"),
            ServerMessage::TimeUp { player } => format!("TIMEUP {player}"),
            ServerMessage::Action { player, action } => format!("ACTION {player} {action}"),
            ServerMessage::Bet {
                player,
                bet,
                chips,
                folded,
                all_in,
            } => format!(
                "BET {player} {bet} {chips} {} {}",
                u8::from(*folded),
                u8::from(*all_in)
            ),
            ServerMessage::Show {
                player,
                description,
            } => format!("SHOW {player} {description}"),
            ServerMessage::Winner { player, amount } => format!("WINNER {player} {amount}"),
            ServerMessage::Info(text) => format!("INFO {text}"),
            ServerMessage::Error(text) => format!("ERROR {text}"),
            ServerMessage::Pong => "PONG".to_string(),
        }
    }

    pub fn parse(line: &str) -> Result<ServerMessage, ProtocolError> {
        let line = line.trim();
        if line.is_empty() {
            return Err(ProtocolError::Empty);
        }
        let (verb, remainder) = match line.find(char::is_whitespace) {
            Some(index) => (&line[..index], line[index..].trim()),
            None => (line, ""),
        };
        let verb = verb.to_ascii_uppercase();
        let fields: Vec<&str> = remainder.split_whitespace().collect();

        match verb.as_str() {
            "WELCOME" => {
                if remainder.is_empty() {
                    return Err(ProtocolError::MissingField("name"));
                }
                Ok(ServerMessage::Welcome {
                    name: remainder.to_string(),
                })
            }
            "TABLE" => {
                if fields.len() != 4 {
                    return Err(ProtocolError::MissingField("table"));
                }
                Ok(ServerMessage::Table {
                    small_blind: parse_u64(fields[0])?,
                    big_blind: parse_u64(fields[1])?,
                    max_seats: parse_usize(fields[2])?,
                    timeout_secs: parse_u64(fields[3])?,
                })
            }
            "SEATS" => {
                let seats = fields
                    .iter()
                    .map(|token| SeatInfo::parse(token))
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(ServerMessage::Seats(seats))
            }
            "NEW_HAND" => Ok(ServerMessage::NewHand(parse_u64(
                fields
                    .first()
                    .copied()
                    .ok_or(ProtocolError::MissingField("number"))?,
            )?)),
            "HAND" => {
                if fields.len() != 2 {
                    return Err(ProtocolError::MissingField("cards"));
                }
                Ok(ServerMessage::Hand {
                    first: parse_card_id(fields[0])?,
                    second: parse_card_id(fields[1])?,
                })
            }
            "DEAL_HOLE" => {
                if fields.len() != 3 {
                    return Err(ProtocolError::MissingField("deal_hole"));
                }
                Ok(ServerMessage::DealHole {
                    player: fields[0].to_string(),
                    card: parse_card_id(fields[1])?,
                    slot: parse_usize(fields[2])?,
                })
            }
            "STREET" => Ok(ServerMessage::Street {
                name: fields.first().copied().unwrap_or("").to_string(),
            }),
            "DEAL_BOARD" => {
                if fields.len() != 2 {
                    return Err(ProtocolError::MissingField("deal_board"));
                }
                Ok(ServerMessage::DealBoard {
                    card: parse_card_id(fields[0])?,
                    index: parse_usize(fields[1])?,
                })
            }
            "POT" => Ok(ServerMessage::Pot(parse_u64(
                fields
                    .first()
                    .copied()
                    .ok_or(ProtocolError::MissingField("pot"))?,
            )?)),
            "TO_CALL" => {
                if fields.len() != 2 {
                    return Err(ProtocolError::MissingField("to_call"));
                }
                Ok(ServerMessage::ToCall {
                    to_call: parse_u64(fields[0])?,
                    current_bet: parse_u64(fields[1])?,
                })
            }
            "TURN" => {
                if fields.len() != 2 {
                    return Err(ProtocolError::MissingField("turn"));
                }
                Ok(ServerMessage::Turn {
                    player: fields[0].to_string(),
                    seconds: parse_u64(fields[1])?,
                })
            }
            "TIMEUP" => Ok(ServerMessage::TimeUp {
                player: fields.first().copied().unwrap_or("").to_string(),
            }),
            "ACTION" => {
                if fields.len() < 2 {
                    return Err(ProtocolError::MissingField("action"));
                }
                let player = fields[0].to_string();
                let action = remainder[player.len()..].trim().to_string();
                Ok(ServerMessage::Action { player, action })
            }
            "BET" => {
                if fields.len() != 5 {
                    return Err(ProtocolError::MissingField("bet"));
                }
                Ok(ServerMessage::Bet {
                    player: fields[0].to_string(),
                    bet: parse_u64(fields[1])?,
                    chips: parse_u64(fields[2])?,
                    folded: parse_bool(fields[3])?,
                    all_in: parse_bool(fields[4])?,
                })
            }
            "SHOW" => {
                if fields.is_empty() {
                    return Err(ProtocolError::MissingField("player"));
                }
                let player = fields[0].to_string();
                let description = remainder[player.len()..].trim().to_string();
                Ok(ServerMessage::Show {
                    player,
                    description,
                })
            }
            "WINNER" => {
                if fields.len() != 2 {
                    return Err(ProtocolError::MissingField("winner"));
                }
                Ok(ServerMessage::Winner {
                    player: fields[0].to_string(),
                    amount: parse_u64(fields[1])?,
                })
            }
            "INFO" => Ok(ServerMessage::Info(remainder.to_string())),
            "ERROR" => Ok(ServerMessage::Error(remainder.to_string())),
            "PONG" => Ok(ServerMessage::Pong),
            other => Err(ProtocolError::Unknown(other.to_string())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ClientMessage, SeatInfo, ServerMessage};
    use crate::game::engine::Action;

    #[test]
    fn client_messages_round_trip() {
        let samples = [
            ClientMessage::Hello { name: "Ana".into() },
            ClientMessage::Action(Action::Fold),
            ClientMessage::Action(Action::Raise(120)),
            ClientMessage::Action(Action::AllIn),
            ClientMessage::Chat("hola mesa".into()),
            ClientMessage::Ping,
            ClientMessage::Quit,
        ];
        for sample in samples {
            let line = sample.encode();
            let parsed = ClientMessage::parse(&line).expect("parse");
            assert_eq!(parsed, sample, "línea: {line}");
        }
    }

    #[test]
    fn server_messages_round_trip() {
        let seats = vec![
            SeatInfo {
                name: "Ana".into(),
                chips: 990,
                is_bot: false,
                dealer: true,
                small_blind: false,
                big_blind: false,
            },
            SeatInfo {
                name: "Bot-2".into(),
                chips: 1_010,
                is_bot: true,
                dealer: false,
                small_blind: true,
                big_blind: true,
            },
        ];
        let samples = [
            ServerMessage::Welcome { name: "Ana".into() },
            ServerMessage::Table {
                small_blind: 10,
                big_blind: 20,
                max_seats: 7,
                timeout_secs: 15,
            },
            ServerMessage::Seats(seats),
            ServerMessage::NewHand(3),
            ServerMessage::Hand {
                first: 0,
                second: 51,
            },
            ServerMessage::DealHole {
                player: "Ana".into(),
                card: 12,
                slot: 1,
            },
            ServerMessage::Street {
                name: "FLOP".into(),
            },
            ServerMessage::DealBoard { card: 7, index: 2 },
            ServerMessage::Pot(340),
            ServerMessage::ToCall {
                to_call: 40,
                current_bet: 80,
            },
            ServerMessage::Turn {
                player: "Ana".into(),
                seconds: 15,
            },
            ServerMessage::TimeUp {
                player: "Ana".into(),
            },
            ServerMessage::Action {
                player: "Ana".into(),
                action: "RAISE 80".into(),
            },
            ServerMessage::Bet {
                player: "Ana".into(),
                bet: 80,
                chips: 920,
                folded: false,
                all_in: false,
            },
            ServerMessage::Show {
                player: "Ana".into(),
                description: "Straight [A] AS KS".into(),
            },
            ServerMessage::Winner {
                player: "Ana".into(),
                amount: 340,
            },
            ServerMessage::Info("Ana gana 340".into()),
            ServerMessage::Error("acción inválida".into()),
            ServerMessage::Pong,
        ];
        for sample in samples {
            let line = sample.encode();
            let parsed = ServerMessage::parse(&line).expect("parse");
            assert_eq!(parsed, sample, "línea: {line}");
        }
    }

    #[test]
    fn malformed_lines_are_rejected() {
        assert!(ClientMessage::parse("NOPE").is_err());
        assert!(ClientMessage::parse("ACTION").is_err());
        assert!(ServerMessage::parse("SEATS roto").is_err());
        assert!(ServerMessage::parse("DEAL_BOARD 99 0").is_err());
    }

    #[test]
    fn names_with_spaces_survive_hello() {
        let message = ClientMessage::parse("HELLO Sr. Pérez").unwrap();
        assert_eq!(
            message,
            ClientMessage::Hello {
                name: "Sr. Pérez".into()
            }
        );
    }
}
