//! Motor de una mano de Texas Hold'em.
//!
//! El motor no conoce sockets ni interfaces: recibe una función que decide las
//! acciones y notifica los eventos a un `GameObserver`. Eso permite reutilizarlo
//! en el servidor, en la demo, en el cliente de terminal y en el simulador.

use crate::core::card::Card;
use crate::core::deck::Deck;
use crate::core::evaluator::{HandRank, evaluate};
use crate::game::player::{ActionKind, Player};
use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

pub const MAX_SEATS: usize = 7;

#[derive(Clone, Debug)]
pub struct EngineConfig {
    pub small_blind: u64,
    pub big_blind: u64,
    pub starting_chips: u64,
    pub max_seats: usize,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            small_blind: 10,
            big_blind: 20,
            starting_chips: 1_000,
            max_seats: MAX_SEATS,
        }
    }
}

impl EngineConfig {
    pub fn new(small_blind: u64, big_blind: u64) -> Self {
        Self {
            small_blind,
            big_blind,
            ..Self::default()
        }
    }

    pub fn validate(&self) -> Result<(), EngineError> {
        if self.small_blind == 0 {
            return Err(EngineError::InvalidBlinds(
                "la ciega pequeña debe ser mayor que cero".into(),
            ));
        }
        if self.big_blind <= self.small_blind {
            return Err(EngineError::InvalidBlinds(
                "la ciega grande debe ser mayor que la pequeña".into(),
            ));
        }
        if self.starting_chips == 0 {
            return Err(EngineError::InvalidChips);
        }
        if self.max_seats < 2 {
            return Err(EngineError::InvalidSeats(
                "se necesitan al menos 2 asientos".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Street {
    PreFlop,
    Flop,
    Turn,
    River,
    Showdown,
}

impl Street {
    pub const fn name(self) -> &'static str {
        match self {
            Street::PreFlop => "preflop",
            Street::Flop => "flop",
            Street::Turn => "turn",
            Street::River => "river",
            Street::Showdown => "showdown",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Fold,
    Check,
    Call,
    Raise(u64),
    AllIn,
}

impl Action {
    pub fn parse(input: &str) -> Option<Action> {
        let text = input.trim().to_ascii_uppercase();
        let mut parts = text.split_whitespace();
        let first = parts.next()?;
        match first {
            "F" | "FOLD" => Some(Action::Fold),
            "C" | "CHECK" => Some(Action::Check),
            "L" | "CALL" => Some(Action::Call),
            "A" | "ALLIN" | "ALL-IN" => Some(Action::AllIn),
            "R" | "RAISE" | "BET" => {
                let target = parts.next()?.parse::<u64>().ok()?;
                Some(Action::Raise(target))
            }
            _ => None,
        }
    }

    pub fn label(self) -> String {
        match self {
            Action::Fold => "FOLD".to_string(),
            Action::Check => "CHECK".to_string(),
            Action::Call => "CALL".to_string(),
            Action::Raise(target) => format!("RAISE {target}"),
            Action::AllIn => "ALL-IN".to_string(),
        }
    }

    pub fn is_aggressive(self) -> bool {
        matches!(self, Action::Raise(_) | Action::AllIn)
    }

    pub fn kind(self) -> ActionKind {
        match self {
            Action::Fold => ActionKind::Fold,
            Action::Check => ActionKind::Check,
            Action::Call => ActionKind::Call,
            Action::Raise(_) => ActionKind::Raise,
            Action::AllIn => ActionKind::AllIn,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ActionContext<'a> {
    pub player_index: usize,
    pub name: &'a str,
    pub chips: u64,
    pub current_bet: u64,
    pub to_call: u64,
    pub pot: u64,
    pub board: &'a [Card],
    pub hole_cards: &'a [Card],
    pub street: Street,
    pub min_raise: u64,
    pub big_blind: u64,
    pub is_bot: bool,
    pub active_players: usize,
    pub dealer: usize,
}

#[derive(Clone, Debug)]
pub struct ActionRecord {
    pub player_index: usize,
    pub name: String,
    pub action: Action,
    pub normalized: String,
    pub paid: u64,
    pub pot: u64,
    pub chips: u64,
    pub current_bet: u64,
    pub folded: bool,
    pub all_in: bool,
}

#[derive(Clone, Debug)]
pub struct PlayerSnapshot {
    pub index: usize,
    pub name: String,
    pub chips: u64,
    pub current_bet: u64,
    pub total_committed: u64,
    pub folded: bool,
    pub all_in: bool,
    pub dealer: bool,
    pub small_blind: bool,
    pub big_blind: bool,
    pub is_bot: bool,
}

#[derive(Clone, Debug)]
pub struct EngineSnapshot {
    pub hand_number: u64,
    pub dealer: usize,
    pub small_blind: u64,
    pub big_blind: u64,
    pub pot: u64,
    pub street: Street,
    pub board: Vec<Card>,
    pub players: Vec<PlayerSnapshot>,
}

#[derive(Clone, Debug)]
pub struct ShowdownEntry {
    pub player_index: usize,
    pub name: String,
    pub hole_cards: [Card; 2],
    pub rank: HandRank,
    pub won: u64,
}

#[derive(Clone, Debug)]
pub struct Showdown {
    pub entries: Vec<ShowdownEntry>,
    pub winners: Vec<usize>,
    pub pot: u64,
    pub board: Vec<Card>,
}

#[derive(Clone, Debug)]
pub struct HandResult {
    pub hand_number: u64,
    pub pot: u64,
    pub board: Vec<Card>,
    pub winners: Vec<(usize, u64)>,
    pub showdown: Option<Showdown>,
}

/// Eventos que el motor emite durante una mano.
pub trait GameObserver {
    fn on_hand_start(&mut self, _snapshot: &EngineSnapshot) {}
    fn on_hole_card(&mut self, _player_index: usize, _card: Card, _slot: usize) {}
    fn on_hole_cards(&mut self, _player_index: usize, _cards: [Card; 2]) {}
    fn on_community_card(&mut self, _card: Card, _index: usize, _board: &[Card]) {}
    fn on_board(&mut self, _board: &[Card]) {}
    fn on_pot(&mut self, _pot: u64) {}
    fn on_action(&mut self, _record: &ActionRecord) {}
    fn on_showdown(&mut self, _showdown: &Showdown) {}
    fn on_message(&mut self, _message: &str) {}
}

#[derive(Debug)]
pub enum EngineError {
    NotEnoughPlayers(usize),
    TooManyPlayers { players: usize, max: usize },
    InvalidBlinds(String),
    InvalidChips,
    InvalidSeats(String),
    InvalidAction(String),
    Evaluation(String),
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EngineError::NotEnoughPlayers(count) => {
                write!(f, "se requieren al menos 2 jugadores, hay {count}")
            }
            EngineError::TooManyPlayers { players, max } => {
                write!(f, "hay {players} jugadores y el máximo es {max}")
            }
            EngineError::InvalidBlinds(message) => write!(f, "ciegas inválidas: {message}"),
            EngineError::InvalidChips => write!(f, "las fichas iniciales deben ser positivas"),
            EngineError::InvalidSeats(message) => write!(f, "asientos inválidos: {message}"),
            EngineError::InvalidAction(message) => write!(f, "acción inválida: {message}"),
            EngineError::Evaluation(message) => write!(f, "error evaluando la mano: {message}"),
        }
    }
}

impl Error for EngineError {}

pub struct Engine {
    players: Vec<Player>,
    board: Vec<Card>,
    pot: u64,
    current_bet: u64,
    min_raise: u64,
    dealer: usize,
    config: EngineConfig,
    deck: Deck,
    hand_number: u64,
    street: Street,
}

impl Engine {
    pub fn new(players: Vec<Player>, config: EngineConfig, seed: u64) -> Result<Self, EngineError> {
        config.validate()?;
        if players.len() < 2 {
            return Err(EngineError::NotEnoughPlayers(players.len()));
        }
        if players.len() > config.max_seats {
            return Err(EngineError::TooManyPlayers {
                players: players.len(),
                max: config.max_seats,
            });
        }
        if players.iter().any(|player| player.chips == 0) {
            return Err(EngineError::InvalidChips);
        }

        let max_seats = config.max_seats;
        let engine = Self {
            players,
            board: Vec::with_capacity(5),
            pot: 0,
            current_bet: 0,
            min_raise: config.big_blind,
            dealer: 0,
            config,
            deck: Deck::with_seed(seed),
            hand_number: 0,
            street: Street::PreFlop,
        };
        debug_assert!(engine.players.len() <= max_seats);
        Ok(engine)
    }

    pub fn config(&self) -> &EngineConfig {
        &self.config
    }

    pub fn players(&self) -> &[Player] {
        &self.players
    }

    pub fn board(&self) -> &[Card] {
        &self.board
    }

    pub fn pot(&self) -> u64 {
        self.pot
    }

    pub fn hand_number(&self) -> u64 {
        self.hand_number
    }

    /// Fija el número que tendrá la próxima mano (útil para demos y torneos que
    /// recrean el motor en cada reparto).
    pub fn set_hand_number(&mut self, number: u64) {
        self.hand_number = number.saturating_sub(1);
    }

    pub fn dealer(&self) -> usize {
        self.dealer
    }

    pub fn set_dealer(&mut self, dealer: usize) {
        if !self.players.is_empty() {
            self.dealer = dealer % self.players.len();
        }
    }

    pub fn current_bet(&self) -> u64 {
        self.current_bet
    }

    pub fn min_raise(&self) -> u64 {
        self.min_raise
    }

    /// Juega una mano completa. `decide` se invoca en cada turno.
    pub fn play_hand<F>(
        &mut self,
        observer: &mut dyn GameObserver,
        decide: &mut F,
    ) -> Result<HandResult, EngineError>
    where
        F: FnMut(&ActionContext<'_>) -> Action,
    {
        self.start_hand(observer);
        self.post_blinds(observer);
        self.deal_hole_cards(observer);

        for round in 0..4 {
            if self.count_in_hand() < 2 {
                break;
            }
            self.street = match round {
                0 => Street::PreFlop,
                1 => Street::Flop,
                2 => Street::Turn,
                _ => Street::River,
            };
            if round > 0 {
                self.reset_round_bets();
                self.current_bet = 0;
                self.min_raise = self.config.big_blind;
                if round == 1 {
                    self.deal_community(3, observer);
                } else {
                    self.deal_community(1, observer);
                }
            }
            self.run_betting_round(round, observer, decide);
        }

        let result = self.finish_hand(observer)?;
        self.dealer = (self.dealer + 1) % self.players.len();
        Ok(result)
    }

    fn start_hand(&mut self, observer: &mut dyn GameObserver) {
        self.board.clear();
        self.pot = 0;
        self.current_bet = 0;
        self.min_raise = self.config.big_blind;
        self.street = Street::PreFlop;
        self.deck.reset();
        self.hand_number += 1;

        for player in &mut self.players {
            player.reset_for_new_hand();
        }

        let count = self.players.len();
        let dealer = self.dealer % count;
        let small = self.blind_index(0);
        let big = self.blind_index(1);
        self.players[dealer].dealer = true;
        self.players[small].small_blind = true;
        self.players[big].big_blind = true;

        observer.on_message(&format!(
            "--- Mano #{} | dealer: {} | SB: {} | BB: {} ---",
            self.hand_number,
            self.players[dealer].name,
            self.players[small].name,
            self.players[big].name
        ));
    }

    fn post_blinds(&mut self, observer: &mut dyn GameObserver) {
        let small = self.blind_index(0);
        let big = self.blind_index(1);
        let small_posted = self.commit_player(small, self.config.small_blind, observer);
        let big_posted = self.commit_player(big, self.config.big_blind, observer);
        observer.on_message(&format!(
            "Ciegas: {} {}, {} {}",
            self.players[small].name, small_posted, self.players[big].name, big_posted
        ));
        observer.on_hand_start(&self.snapshot());
    }

    fn deal_hole_cards(&mut self, observer: &mut dyn GameObserver) {
        for slot in 0..2 {
            for index in 0..self.players.len() {
                let card = self.deck.deal();
                self.players[index].add_card(card);
                observer.on_hole_card(index, card, slot);
            }
        }
        for (index, player) in self.players.iter().enumerate() {
            let cards = &player.hole_cards;
            if cards.len() == 2 {
                observer.on_hole_cards(index, [cards[0], cards[1]]);
            }
        }
        observer.on_board(&self.board);
    }

    fn deal_community(&mut self, count: usize, observer: &mut dyn GameObserver) {
        self.deck.burn();
        for _ in 0..count {
            let card = self.deck.deal();
            self.board.push(card);
            observer.on_community_card(card, self.board.len() - 1, &self.board);
        }
        observer.on_board(&self.board);
        observer.on_message(&format!("{}: {}", self.street.name(), self.board_pretty()));
    }

    fn reset_round_bets(&mut self) {
        for player in &mut self.players {
            player.reset_current_bet();
        }
    }

    fn run_betting_round<F>(
        &mut self,
        round: usize,
        observer: &mut dyn GameObserver,
        decide: &mut F,
    ) where
        F: FnMut(&ActionContext<'_>) -> Action,
    {
        let count = self.players.len();
        let start = if round == 0 {
            self.first_to_act_preflop()
        } else {
            (self.dealer + 1) % count
        };
        let mut acted = vec![false; count];
        let mut guard = 0usize;
        let guard_limit = count * 16;

        while self.has_pending_action(&acted) && guard < guard_limit {
            guard += 1;
            let mut progressed = false;
            for step in 0..count {
                if !self.has_pending_action(&acted) {
                    break;
                }
                let index = (start + step) % count;
                if !self.players[index].can_act() {
                    continue;
                }
                let to_call = self.players[index].to_call(self.current_bet);
                if acted[index] && to_call == 0 {
                    continue;
                }

                let action = self.request_action(index, round, decide);
                let record = self.apply_action(index, action, round, observer);
                acted[index] = true;
                if record.action.is_aggressive() {
                    acted.fill(false);
                    acted[index] = true;
                }
                progressed = true;
                if self.count_in_hand() < 2 {
                    return;
                }
            }
            if !progressed {
                break;
            }
        }
    }

    fn request_action<F>(&self, index: usize, _round: usize, decide: &mut F) -> Action
    where
        F: FnMut(&ActionContext<'_>) -> Action,
    {
        let player = &self.players[index];
        let hole_cards = player.hole_cards.clone();
        let context = ActionContext {
            player_index: index,
            name: &player.name,
            chips: player.chips,
            current_bet: player.current_bet,
            to_call: player.to_call(self.current_bet),
            pot: self.pot,
            board: &self.board,
            hole_cards: &hole_cards,
            street: self.street,
            min_raise: self.min_raise,
            big_blind: self.config.big_blind,
            is_bot: player.is_bot,
            active_players: self.count_in_hand(),
            dealer: self.dealer,
        };
        let action = decide(&context);
        if matches!(action, Action::Raise(target) if target == 0) {
            Action::Check
        } else {
            action
        }
    }

    fn apply_action(
        &mut self,
        index: usize,
        action: Action,
        round: usize,
        observer: &mut dyn GameObserver,
    ) -> ActionRecord {
        let to_call = self.players[index].to_call(self.current_bet);
        let previous_bet = self.current_bet;
        let mut applied = action;
        let normalized;
        let mut paid = 0u64;

        match action {
            Action::Fold => {
                self.players[index].fold();
                normalized = "FOLD".to_string();
            }
            Action::Check if to_call > 0 => {
                paid = self.commit_player(index, to_call, observer);
                applied = Action::Call;
                normalized = if paid < to_call {
                    format!("ALL-IN {paid}")
                } else {
                    format!("CALL {paid}")
                };
            }
            Action::Check => {
                normalized = "CHECK".to_string();
            }
            Action::Call => {
                paid = self.commit_player(index, to_call, observer);
                applied = Action::Call;
                normalized = if paid < to_call {
                    format!("ALL-IN {paid}")
                } else if paid == 0 {
                    "CHECK".to_string()
                } else {
                    format!("CALL {paid}")
                };
            }
            Action::Raise(target) => {
                let player_bet = self.players[index].current_bet;
                let minimum_target = previous_bet.saturating_add(self.min_raise);
                let maximum_target = player_bet.saturating_add(self.players[index].chips);
                let target = target
                    .max(minimum_target)
                    .min(maximum_target)
                    .max(player_bet);

                if target <= previous_bet {
                    paid = self.commit_player(index, to_call, observer);
                    applied = Action::Call;
                    normalized = if paid < to_call {
                        format!("ALL-IN {paid}")
                    } else if paid == 0 {
                        "CHECK".to_string()
                    } else {
                        format!("CALL {paid}")
                    };
                } else {
                    paid = self.commit_player(index, target - player_bet, observer);
                    let new_bet = self.players[index].current_bet;
                    let raise_size = new_bet.saturating_sub(previous_bet);
                    if raise_size >= self.min_raise {
                        self.min_raise = raise_size;
                    }
                    normalized = if self.players[index].all_in {
                        format!("RAISE {new_bet} (ALL-IN)")
                    } else {
                        format!("RAISE {new_bet}")
                    };
                }
            }
            Action::AllIn => {
                let stack = self.players[index].chips;
                paid = self.commit_player(index, stack, observer);
                applied = Action::AllIn;
                normalized = if paid == 0 {
                    "CHECK".to_string()
                } else {
                    format!("ALL-IN {paid}")
                };
            }
        }

        let voluntary = round == 0
            && matches!(applied, Action::Call | Action::Raise(_) | Action::AllIn)
            && self.players[index].mark_vpip();
        self.players[index]
            .stats
            .record_action(applied.kind(), voluntary);

        let record = ActionRecord {
            player_index: index,
            name: self.players[index].name.clone(),
            action: applied,
            normalized: normalized.clone(),
            paid,
            pot: self.pot,
            chips: self.players[index].chips,
            current_bet: self.players[index].current_bet,
            folded: self.players[index].folded,
            all_in: self.players[index].all_in,
        };
        observer.on_action(&record);
        observer.on_message(&format!(
            "{}: {} -> {}",
            self.street.name(),
            record.name,
            normalized
        ));
        record
    }

    fn commit_player(&mut self, index: usize, amount: u64, observer: &mut dyn GameObserver) -> u64 {
        let paid = self.players[index].commit(amount);
        if paid > 0 {
            self.pot = self.pot.saturating_add(paid);
            if self.players[index].current_bet > self.current_bet {
                self.current_bet = self.players[index].current_bet;
            }
            observer.on_pot(self.pot);
        }
        paid
    }

    fn has_pending_action(&self, acted: &[bool]) -> bool {
        self.players.iter().enumerate().any(|(index, player)| {
            player.can_act() && (!acted[index] || player.current_bet < self.current_bet)
        })
    }

    fn count_in_hand(&self) -> usize {
        self.players
            .iter()
            .filter(|player| player.is_in_hand())
            .count()
    }

    fn blind_index(&self, offset: usize) -> usize {
        let count = self.players.len();
        let dealer = self.dealer % count;
        if count == 2 {
            (dealer + offset) % count
        } else {
            (dealer + 1 + offset) % count
        }
    }

    fn first_to_act_preflop(&self) -> usize {
        let count = self.players.len();
        let dealer = self.dealer % count;
        if count == 2 {
            dealer
        } else {
            (dealer + 3) % count
        }
    }

    fn finish_hand(&mut self, observer: &mut dyn GameObserver) -> Result<HandResult, EngineError> {
        let contenders: Vec<usize> = self
            .players
            .iter()
            .enumerate()
            .filter(|(_, player)| player.is_in_hand())
            .map(|(index, _)| index)
            .collect();
        let pot = self.pot;

        if contenders.len() == 1 {
            let winner = contenders[0];
            self.players[winner].collect(pot);
            self.players[winner].stats.record_result(pot, false, pot);
            observer.on_message(&format!(
                "{} gana {} (todos se retiraron)",
                self.players[winner].name, pot
            ));
            let showdown = Showdown {
                entries: Vec::new(),
                winners: vec![winner],
                pot,
                board: self.board.clone(),
            };
            observer.on_showdown(&showdown);
            self.pot = 0;
            observer.on_pot(0);
            return Ok(HandResult {
                hand_number: self.hand_number,
                pot,
                board: self.board.clone(),
                winners: vec![(winner, pot)],
                showdown: Some(showdown),
            });
        }

        while self.board.len() < 5 {
            self.street = match self.board.len() {
                0 => Street::Flop,
                3 => Street::Turn,
                _ => Street::River,
            };
            let count = if self.board.is_empty() { 3 } else { 1 };
            self.deal_community(count, observer);
        }
        self.street = Street::Showdown;

        let mut ranks: Vec<Option<HandRank>> = vec![None; self.players.len()];
        for &index in &contenders {
            let mut cards = self.players[index].hole_cards.clone();
            cards.extend_from_slice(&self.board);
            let rank = evaluate(&cards).map_err(EngineError::Evaluation)?;
            observer.on_message(&format!("{} -> {}", self.players[index].name, rank));
            ranks[index] = Some(rank);
        }

        let mut payouts = vec![0u64; self.players.len()];
        let mut winners: Vec<usize> = Vec::new();

        let levels: BTreeSet<u64> = self
            .players
            .iter()
            .filter(|player| player.total_committed > 0)
            .map(|player| player.total_committed)
            .collect();

        let mut previous = 0u64;
        for level in levels {
            let mut slice = 0u64;
            for player in &self.players {
                if player.total_committed > previous {
                    slice += player.total_committed.min(level) - previous;
                }
            }
            let eligible: Vec<usize> = contenders
                .iter()
                .copied()
                .filter(|index| self.players[*index].total_committed >= level)
                .collect();
            if slice > 0 && !eligible.is_empty() {
                let best = eligible
                    .iter()
                    .filter_map(|index| ranks[*index].as_ref())
                    .max()
                    .cloned();
                if let Some(best) = best {
                    let round_winners: Vec<usize> = eligible
                        .iter()
                        .copied()
                        .filter(|index| ranks[*index].as_ref() == Some(&best))
                        .collect();
                    let share = slice / round_winners.len() as u64;
                    let remainder = slice % round_winners.len() as u64;
                    for (position, index) in round_winners.iter().enumerate() {
                        let prize = share + u64::from((position as u64) < remainder);
                        payouts[*index] = payouts[*index].saturating_add(prize);
                        if !winners.contains(index) {
                            winners.push(*index);
                        }
                    }
                    observer.on_message(&format!(
                        "Pozo {} -> {} ({})",
                        slice,
                        round_winners
                            .iter()
                            .map(|index| self.players[*index].name.as_str())
                            .collect::<Vec<_>>()
                            .join(", "),
                        best
                    ));
                }
            }
            previous = level;
        }

        winners.sort_unstable();
        for &index in &contenders {
            let won = payouts[index];
            self.players[index].collect(won);
            self.players[index].stats.record_result(won, true, pot);
        }

        let entries = contenders
            .iter()
            .map(|index| {
                let hole = &self.players[*index].hole_cards;
                ShowdownEntry {
                    player_index: *index,
                    name: self.players[*index].name.clone(),
                    hole_cards: [
                        hole.first()
                            .copied()
                            .unwrap_or(Card::parse("2C").expect("carta")),
                        hole.get(1)
                            .copied()
                            .unwrap_or(Card::parse("3C").expect("carta")),
                    ],
                    rank: ranks[*index].clone().expect("mano evaluada"),
                    won: payouts[*index],
                }
            })
            .collect::<Vec<_>>();

        let showdown = Showdown {
            entries,
            winners: winners.clone(),
            pot,
            board: self.board.clone(),
        };
        observer.on_showdown(&showdown);
        self.pot = 0;
        observer.on_pot(0);

        Ok(HandResult {
            hand_number: self.hand_number,
            pot,
            board: self.board.clone(),
            winners: winners
                .into_iter()
                .map(|index| (index, payouts[index]))
                .collect(),
            showdown: Some(showdown),
        })
    }

    fn snapshot(&self) -> EngineSnapshot {
        EngineSnapshot {
            hand_number: self.hand_number,
            dealer: self.dealer,
            small_blind: self.config.small_blind,
            big_blind: self.config.big_blind,
            pot: self.pot,
            street: self.street,
            board: self.board.clone(),
            players: self
                .players
                .iter()
                .enumerate()
                .map(|(index, player)| PlayerSnapshot {
                    index,
                    name: player.name.clone(),
                    chips: player.chips,
                    current_bet: player.current_bet,
                    total_committed: player.total_committed,
                    folded: player.folded,
                    all_in: player.all_in,
                    dealer: player.dealer,
                    small_blind: player.small_blind,
                    big_blind: player.big_blind,
                    is_bot: player.is_bot,
                })
                .collect(),
        }
    }

    fn board_pretty(&self) -> String {
        self.board
            .iter()
            .map(|card| card.pretty())
            .collect::<Vec<_>>()
            .join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::{Action, ActionContext, Engine, EngineConfig, GameObserver};
    use crate::game::player::Player;

    struct Silent;

    impl GameObserver for Silent {}

    fn players(count: usize, chips: u64) -> Vec<Player> {
        (0..count)
            .map(|index| Player::new(format!("P{index}"), chips, false, index))
            .collect()
    }

    fn call_or_check(_: &ActionContext<'_>) -> Action {
        Action::Call
    }

    #[test]
    fn chips_are_conserved_in_a_hand() {
        let config = EngineConfig::new(10, 20);
        let players = players(4, 1_000);
        let mut engine = Engine::new(players, config, 7).unwrap();
        let mut observer = Silent;
        let mut decide = call_or_check;
        let result = engine.play_hand(&mut observer, &mut decide).unwrap();
        let total: u64 = engine.players().iter().map(|player| player.chips).sum();
        assert_eq!(total + engine.pot(), 4_000);
        assert!(result.pot > 0);
    }

    #[test]
    fn last_player_standing_wins_without_showdown() {
        let config = EngineConfig::new(10, 20);
        let players = players(3, 1_000);
        let mut engine = Engine::new(players, config, 11).unwrap();
        let mut observer = Silent;
        let mut decisions = vec![Action::Fold, Action::Fold, Action::Fold]
            .into_iter()
            .cycle();
        let mut decide = |_: &ActionContext<'_>| decisions.next().unwrap();
        let result = engine.play_hand(&mut observer, &mut decide).unwrap();
        assert_eq!(result.winners.len(), 1);
        assert!(result.showdown.is_some());
    }

    #[test]
    fn dealer_rotates() {
        let config = EngineConfig::new(10, 20);
        let mut engine = Engine::new(players(3, 1_000), config, 3).unwrap();
        let mut observer = Silent;
        let mut decide = call_or_check;
        engine.play_hand(&mut observer, &mut decide).unwrap();
        assert_eq!(engine.dealer(), 1);
    }
}
