//! Mazo de 52 cartas con barajado determinista.

use crate::core::card::{Card, Rank, Suit};
use crate::core::rng::Rng;

#[derive(Clone, Debug)]
pub struct Deck {
    cards: Vec<Card>,
    cursor: usize,
    rng: Rng,
}

impl Deck {
    pub fn new() -> Self {
        Self::with_seed(0xC0FF_EE00_1234_5678)
    }

    pub fn with_seed(seed: u64) -> Self {
        let mut deck = Self {
            cards: Vec::with_capacity(52),
            cursor: 0,
            rng: Rng::new(seed),
        };
        deck.reset();
        deck
    }

    pub fn rng(&mut self) -> &mut Rng {
        &mut self.rng
    }

    pub fn reset(&mut self) {
        self.cards.clear();
        for suit in Suit::ALL {
            for rank in Rank::ALL {
                self.cards.push(Card::new(rank, suit));
            }
        }
        self.cursor = 0;
        self.shuffle();
    }

    pub fn shuffle(&mut self) {
        self.rng.shuffle(&mut self.cards);
        self.cursor = 0;
    }

    /// Extrae la carta superior. El motor garantiza que hay suficientes cartas.
    pub fn deal(&mut self) -> Card {
        let card = self
            .cards
            .get(self.cursor)
            .copied()
            .unwrap_or_else(|| panic!("no quedan cartas en el mazo"));
        self.cursor += 1;
        card
    }

    pub fn try_deal(&mut self) -> Option<Card> {
        let card = self.cards.get(self.cursor).copied()?;
        self.cursor += 1;
        Some(card)
    }

    pub fn burn(&mut self) {
        let _ = self.try_deal();
    }

    pub fn remaining(&self) -> usize {
        self.cards.len().saturating_sub(self.cursor)
    }

    pub fn dealt(&self) -> &[Card] {
        &self.cards[..self.cursor]
    }

    pub fn undealt(&self) -> &[Card] {
        &self.cards[self.cursor..]
    }

    /// Baraja todas las cartas menos las conocidas. Útil para simulaciones.
    pub fn remaining_shuffled(seed: u64, known: &[Card]) -> Vec<Card> {
        let mut rng = Rng::new(seed);
        let mut cards: Vec<Card> = (0..52)
            .filter_map(Card::from_id)
            .filter(|card| !known.contains(card))
            .collect();
        rng.shuffle(&mut cards);
        cards
    }
}

impl Default for Deck {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::Deck;

    #[test]
    fn fresh_deck_has_fifty_two_unique_cards() {
        let deck = Deck::with_seed(1);
        assert_eq!(deck.remaining(), 52);
        let mut ids: Vec<u8> = deck.undealt().iter().map(|card| card.id()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 52);
    }

    #[test]
    fn same_seed_shuffles_the_same() {
        let a = Deck::with_seed(123);
        let b = Deck::with_seed(123);
        assert_eq!(a.undealt(), b.undealt());
    }

    #[test]
    fn deals_and_burns() {
        let mut deck = Deck::with_seed(5);
        let first = deck.deal();
        deck.burn();
        assert_eq!(deck.remaining(), 50);
        assert_eq!(deck.dealt().len(), 2);
        assert_eq!(deck.dealt()[0], first);
    }

    #[test]
    fn excluded_cards_are_not_present() {
        let known = [crate::core::card::Card::parse("AS").unwrap()];
        let cards = Deck::remaining_shuffled(7, &known);
        assert_eq!(cards.len(), 51);
        assert!(!cards.contains(&known[0]));
    }
}
