//! Evaluador de manos de Texas Hold'em.
//!
//! Analiza 5, 6 o 7 cartas en una sola pasada, sin generar las 21
//! combinaciones posibles. La categoría y los desempates se guardan en
//! `HandRank`, que implementa `Ord` para comparar manos directamente.

use crate::core::card::{Card, Rank};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HandCategory {
    HighCard = 0,
    OnePair,
    TwoPair,
    ThreeOfAKind,
    Straight,
    Flush,
    FullHouse,
    FourOfAKind,
    StraightFlush,
    RoyalFlush,
}

impl HandCategory {
    pub const ALL: [HandCategory; 10] = [
        HandCategory::HighCard,
        HandCategory::OnePair,
        HandCategory::TwoPair,
        HandCategory::ThreeOfAKind,
        HandCategory::Straight,
        HandCategory::Flush,
        HandCategory::FullHouse,
        HandCategory::FourOfAKind,
        HandCategory::StraightFlush,
        HandCategory::RoyalFlush,
    ];

    pub const fn name_es(self) -> &'static str {
        match self {
            HandCategory::HighCard => "Carta alta",
            HandCategory::OnePair => "Pareja",
            HandCategory::TwoPair => "Doble pareja",
            HandCategory::ThreeOfAKind => "Trío",
            HandCategory::Straight => "Escalera",
            HandCategory::Flush => "Color",
            HandCategory::FullHouse => "Full house",
            HandCategory::FourOfAKind => "Póker",
            HandCategory::StraightFlush => "Escalera de color",
            HandCategory::RoyalFlush => "Escalera real",
        }
    }

    pub const fn name_en(self) -> &'static str {
        match self {
            HandCategory::HighCard => "High card",
            HandCategory::OnePair => "One pair",
            HandCategory::TwoPair => "Two pair",
            HandCategory::ThreeOfAKind => "Three of a kind",
            HandCategory::Straight => "Straight",
            HandCategory::Flush => "Flush",
            HandCategory::FullHouse => "Full house",
            HandCategory::FourOfAKind => "Four of a kind",
            HandCategory::StraightFlush => "Straight flush",
            HandCategory::RoyalFlush => "Royal flush",
        }
    }
}

/// Categoría + desempates ordenados de mayor a menor relevancia.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HandRank {
    category: HandCategory,
    tiebreakers: Vec<u8>,
}

impl HandRank {
    pub fn new(category: HandCategory, tiebreakers: impl Into<Vec<u8>>) -> Self {
        Self {
            category,
            tiebreakers: tiebreakers.into(),
        }
    }

    pub const fn category(&self) -> HandCategory {
        self.category
    }

    pub fn tiebreakers(&self) -> &[u8] {
        &self.tiebreakers
    }

    /// Puntuación numérica para logs y comparaciones rápidas informales.
    pub fn score(&self) -> u64 {
        let mut score = self.category as u64;
        for value in &self.tiebreakers {
            score = score * 15 + u64::from(*value);
        }
        score
    }
}

impl fmt::Display for HandRank {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.category.name_en())?;
        if !self.tiebreakers.is_empty() {
            write!(f, " [")?;
            for (index, value) in self.tiebreakers.iter().enumerate() {
                if index > 0 {
                    write!(f, ",")?;
                }
                write!(f, "{}", rank_name(*value))?;
            }
            write!(f, "]")?;
        }
        Ok(())
    }
}

fn rank_name(value: u8) -> String {
    match value {
        14 => "A".to_string(),
        13 => "K".to_string(),
        12 => "Q".to_string(),
        11 => "J".to_string(),
        10 => "T".to_string(),
        other => other.to_string(),
    }
}

const MIN_RANK: usize = 2;
const ACE: usize = 14;
const SIZE: usize = ACE + 1;

/// Evalúa la mejor mano de 5, 6 o 7 cartas.
pub fn evaluate(cards: &[Card]) -> Result<HandRank, String> {
    if !(5..=7).contains(&cards.len()) {
        return Err(format!(
            "se requieren entre 5 y 7 cartas, recibidas {}",
            cards.len()
        ));
    }

    let mut counts = [0u8; SIZE];
    let mut by_suit = [[false; SIZE]; 4];
    for card in cards {
        let value = card.rank().value() as usize;
        counts[value] += 1;
        by_suit[card.suit().index() as usize][value] = true;
    }

    // 1. Escalera de color / escalera real.
    for suit_ranks in &by_suit {
        let high = highest_straight(suit_ranks);
        if high > 0 {
            let category = if high == ACE as u8 {
                HandCategory::RoyalFlush
            } else {
                HandCategory::StraightFlush
            };
            return Ok(HandRank::new(category, [high]));
        }
    }

    // 2. Póker.
    if let Some(quad) = highest_with_count(&counts, 4) {
        let kicker = top_ranks(&counts, 1, &[quad])[0];
        return Ok(HandRank::new(HandCategory::FourOfAKind, [quad, kicker]));
    }

    // 3. Full house. Con dos tríos, el más alto es el trío.
    let trips = ranks_with_at_least(&counts, 3);
    let pairs = ranks_with_at_least(&counts, 2);
    if let Some(&trip) = trips.first()
        && let Some(&pair) = pairs.iter().find(|pair| **pair != trip)
    {
        return Ok(HandRank::new(HandCategory::FullHouse, [trip, pair]));
    }

    // 4. Color (las cinco cartas más altas del palo).
    for suit_ranks in &by_suit {
        if count_suit(suit_ranks) >= 5 {
            let top = top_ranks_by_suit(suit_ranks, 5);
            return Ok(HandRank::new(HandCategory::Flush, top));
        }
    }

    // 5. Escalera.
    let present = presence(&counts);
    let straight_high = highest_straight(&present);
    if straight_high > 0 {
        return Ok(HandRank::new(HandCategory::Straight, [straight_high]));
    }

    // 6. Trío.
    if let Some(&trip) = trips.first() {
        let mut tiebreakers = vec![trip];
        tiebreakers.extend(top_ranks(&counts, 2, &[trip]));
        return Ok(HandRank::new(HandCategory::ThreeOfAKind, tiebreakers));
    }

    // 7. Doble pareja.
    if pairs.len() >= 2 {
        let first = pairs[0];
        let second = pairs[1];
        let mut tiebreakers = vec![first, second];
        tiebreakers.extend(top_ranks(&counts, 1, &[first, second]));
        return Ok(HandRank::new(HandCategory::TwoPair, tiebreakers));
    }

    // 8. Pareja.
    if let Some(&pair) = pairs.first() {
        let mut tiebreakers = vec![pair];
        tiebreakers.extend(top_ranks(&counts, 3, &[pair]));
        return Ok(HandRank::new(HandCategory::OnePair, tiebreakers));
    }

    // 9. Carta alta.
    Ok(HandRank::new(
        HandCategory::HighCard,
        top_ranks(&counts, 5, &[]),
    ))
}

fn presence(counts: &[u8; SIZE]) -> [bool; SIZE] {
    let mut present = [false; SIZE];
    for value in MIN_RANK..=ACE {
        present[value] = counts[value] > 0;
    }
    present
}

/// Carta alta de la mejor escalera presente, o 0 si no hay.
fn highest_straight(present: &[bool; SIZE]) -> u8 {
    for high in (6..=ACE).rev() {
        if (0..5).all(|offset| present[high - offset]) {
            return high as u8;
        }
    }
    // Rueda A-2-3-4-5: la carta alta es el 5.
    if present[ACE] && present[5] && present[4] && present[3] && present[2] {
        return 5;
    }
    0
}

fn highest_with_count(counts: &[u8; SIZE], count: u8) -> Option<u8> {
    (MIN_RANK..=ACE)
        .rev()
        .find(|value| counts[*value] == count)
        .map(|value| value as u8)
}

fn ranks_with_at_least(counts: &[u8; SIZE], count: u8) -> Vec<u8> {
    (MIN_RANK..=ACE)
        .rev()
        .filter(|value| counts[*value] >= count)
        .map(|value| value as u8)
        .collect()
}

fn count_suit(suit_ranks: &[bool; SIZE]) -> usize {
    suit_ranks.iter().filter(|present| **present).count()
}

fn top_ranks_by_suit(suit_ranks: &[bool; SIZE], count: usize) -> Vec<u8> {
    (MIN_RANK..=ACE)
        .rev()
        .filter(|value| suit_ranks[*value])
        .take(count)
        .map(|value| value as u8)
        .collect()
}

fn top_ranks(counts: &[u8; SIZE], count: usize, excluded: &[u8]) -> Vec<u8> {
    (MIN_RANK..=ACE)
        .rev()
        .filter(|value| counts[*value] > 0)
        .filter(|value| !excluded.contains(&(*value as u8)))
        .take(count)
        .map(|value| value as u8)
        .collect()
}

/// Describe una mano para mostrar en la mesa.
pub fn describe(cards: &[Card]) -> String {
    match evaluate(cards) {
        Ok(rank) => rank.to_string(),
        Err(error) => format!("sin evaluar ({error})"),
    }
}

/// Devuelve el valor de la carta más alta de la mano, útil para desempates
/// simples en la interfaz.
pub fn high_card(cards: &[Card]) -> Option<Rank> {
    cards.iter().map(|card| card.rank()).max()
}

#[cfg(test)]
mod tests {
    use super::{HandCategory, evaluate};
    use crate::core::card::Card;

    fn hand(cards: &str) -> Vec<Card> {
        Card::parse_many(cards).expect("cartas válidas")
    }

    #[test]
    fn royal_flush_beats_straight_flush() {
        let royal = evaluate(&hand("AS KS QS JS TS 2D 3C")).unwrap();
        let straight_flush = evaluate(&hand("9H 8H 7H 6H 5H 2D 3C")).unwrap();
        assert_eq!(royal.category(), HandCategory::RoyalFlush);
        assert!(royal > straight_flush);
    }

    #[test]
    fn wheel_is_a_five_high_straight() {
        let wheel = evaluate(&hand("AS 2D 3C 4H 5S KD QC")).unwrap();
        assert_eq!(wheel.category(), HandCategory::Straight);
        assert_eq!(wheel.tiebreakers(), &[5]);
    }

    #[test]
    fn no_false_straight_with_ace_king_five() {
        let result = evaluate(&hand("AS KD 5C 4H 3S 9D 8C")).unwrap();
        assert_eq!(result.category(), HandCategory::HighCard);
    }

    #[test]
    fn full_house_with_two_trips_uses_higher_trip() {
        let result = evaluate(&hand("KS KH KC 7D 7S 7H 2C")).unwrap();
        assert_eq!(result.category(), HandCategory::FullHouse);
        assert_eq!(result.tiebreakers(), &[13, 7]);
    }

    #[test]
    fn flush_takes_top_five() {
        let result = evaluate(&hand("AS JS 9S 5S 2S KD QH")).unwrap();
        assert_eq!(result.category(), HandCategory::Flush);
        assert_eq!(result.tiebreakers(), &[14, 11, 9, 5, 2]);
    }

    #[test]
    fn four_of_a_kind_kicker() {
        let result = evaluate(&hand("9S 9H 9D 9C AS 2D 3H")).unwrap();
        assert_eq!(result.category(), HandCategory::FourOfAKind);
        assert_eq!(result.tiebreakers(), &[9, 14]);
    }

    #[test]
    fn two_pair_kicker() {
        let result = evaluate(&hand("AS AH 7D 7C KS 2D 3H")).unwrap();
        assert_eq!(result.category(), HandCategory::TwoPair);
        assert_eq!(result.tiebreakers(), &[14, 7, 13]);
    }

    #[test]
    fn one_pair_kickers() {
        let result = evaluate(&hand("QS QH AS 9D 4C 2H 3S")).unwrap();
        assert_eq!(result.category(), HandCategory::OnePair);
        assert_eq!(result.tiebreakers(), &[12, 14, 9, 4]);
    }

    #[test]
    fn invalid_card_counts_are_rejected() {
        assert!(evaluate(&hand("AS KS QS JS")).is_err());
        assert!(evaluate(&hand("AS KS QS JS TS 9S 8S 7S")).is_err());
    }

    #[test]
    fn comparisons_follow_category_then_kickers() {
        let pair_aces = evaluate(&hand("AS AH 7D 6C 3S 2D 4H")).unwrap();
        let pair_kings = evaluate(&hand("KS KH AD 6C 3S 2D 4H")).unwrap();
        assert_eq!(pair_aces.category(), HandCategory::OnePair);
        assert_eq!(pair_kings.category(), HandCategory::OnePair);
        assert!(pair_aces > pair_kings);
    }
}
