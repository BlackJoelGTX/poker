//! Motor de póker Texas Hold'em, servidor TCP, cliente de terminal y simulador.
//!
//! La biblioteca no depende de crates externos: todo se apoya en la biblioteca
//! estándar para que el proyecto compile con un `cargo build` limpio.

pub mod console;
pub mod core;
pub mod game;
pub mod net;

pub use core::card::{Card, Rank, Suit};
pub use core::deck::Deck;
pub use core::evaluator::{HandCategory, HandRank, evaluate};
pub use core::rng::Rng;
pub use game::ai::{AiPersonality, AiPolicy};
pub use game::engine::{
    Action, ActionContext, ActionRecord, Engine, EngineConfig, EngineError, GameObserver,
    HandResult, Showdown, ShowdownEntry, Street,
};
pub use game::player::{ActionKind, Player, PlayerStats};
pub use game::sim::{EquityResult, equity, estimate_strength};
pub use net::protocol::{ClientMessage, ProtocolError, SeatInfo, ServerMessage};
pub use net::server::{ServerConfig, ServerHandle, start};
pub use net::table::Table;
