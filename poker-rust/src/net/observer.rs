//! Traduce eventos del motor a mensajes del protocolo.

use crate::core::card::Card;
use crate::game::engine::{ActionRecord, EngineSnapshot, GameObserver, Showdown};
use crate::net::protocol::{SeatInfo, ServerMessage};
use crate::net::table::Table;
use std::sync::Arc;

pub struct NetworkObserver {
    table: Arc<Table>,
    names: Vec<String>,
    hand_number: u64,
    verbose: bool,
}

impl NetworkObserver {
    pub fn new(table: Arc<Table>, verbose: bool) -> Self {
        Self {
            table,
            names: Vec::new(),
            hand_number: 0,
            verbose,
        }
    }

    fn broadcast(&self, message: ServerMessage) {
        let line = message.encode();
        if self.verbose {
            println!("[red] {line}");
        }
        self.table.broadcast(&line);
    }

    fn player_name(&self, index: usize) -> String {
        self.names
            .get(index)
            .cloned()
            .unwrap_or_else(|| format!("Asiento{}", index + 1))
    }
}

impl GameObserver for NetworkObserver {
    fn on_hand_start(&mut self, snapshot: &EngineSnapshot) {
        self.hand_number = snapshot.hand_number;
        self.names = snapshot
            .players
            .iter()
            .map(|player| player.name.clone())
            .collect();

        let seats = snapshot
            .players
            .iter()
            .map(|player| SeatInfo {
                name: player.name.clone(),
                chips: player.chips,
                is_bot: player.is_bot,
                dealer: player.dealer,
                small_blind: player.small_blind,
                big_blind: player.big_blind,
            })
            .collect::<Vec<_>>();

        self.broadcast(ServerMessage::NewHand(snapshot.hand_number));
        self.broadcast(ServerMessage::Seats(seats));
    }

    fn on_hole_card(&mut self, player_index: usize, card: Card, slot: usize) {
        // Las cartas privadas sólo viajan a su dueño.
        let player = self.player_name(player_index);
        self.table.send_to(
            &player,
            &ServerMessage::DealHole {
                player: player.clone(),
                card: card.id(),
                slot,
            }
            .encode(),
        );
    }

    fn on_hole_cards(&mut self, player_index: usize, cards: [Card; 2]) {
        let player = self.player_name(player_index);
        self.table.send_to(
            &player,
            &ServerMessage::Hand {
                first: cards[0].id(),
                second: cards[1].id(),
            }
            .encode(),
        );
    }

    fn on_community_card(&mut self, card: Card, index: usize, _board: &[Card]) {
        if index == 0 {
            self.broadcast(ServerMessage::Street {
                name: "FLOP".to_string(),
            });
        } else if index == 3 {
            self.broadcast(ServerMessage::Street {
                name: "TURN".to_string(),
            });
        } else if index == 4 {
            self.broadcast(ServerMessage::Street {
                name: "RIVER".to_string(),
            });
        }
        self.broadcast(ServerMessage::DealBoard {
            card: card.id(),
            index,
        });
    }

    fn on_pot(&mut self, pot: u64) {
        self.broadcast(ServerMessage::Pot(pot));
    }

    fn on_action(&mut self, record: &ActionRecord) {
        self.broadcast(ServerMessage::Action {
            player: record.name.clone(),
            action: record.normalized.clone(),
        });
        self.broadcast(ServerMessage::Bet {
            player: record.name.clone(),
            bet: record.current_bet,
            chips: record.chips,
            folded: record.folded,
            all_in: record.all_in,
        });
    }

    fn on_showdown(&mut self, showdown: &Showdown) {
        if showdown.entries.is_empty() {
            for winner in &showdown.winners {
                self.broadcast(ServerMessage::Winner {
                    player: self.player_name(*winner),
                    amount: showdown.pot,
                });
            }
            return;
        }

        for entry in &showdown.entries {
            self.broadcast(ServerMessage::Show {
                player: entry.name.clone(),
                description: format!(
                    "{} {} {}",
                    entry.rank,
                    entry.hole_cards[0].code(),
                    entry.hole_cards[1].code()
                ),
            });
        }
        for entry in &showdown.entries {
            if entry.won > 0 {
                self.broadcast(ServerMessage::Winner {
                    player: entry.name.clone(),
                    amount: entry.won,
                });
            }
        }
    }

    fn on_message(&mut self, message: &str) {
        if self.verbose {
            println!("[mano {}] {message}", self.hand_number);
        }
        self.broadcast(ServerMessage::Info(message.to_string()));
    }
}
