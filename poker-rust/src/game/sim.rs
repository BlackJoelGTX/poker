//! Simulación Monte Carlo de equity y estimación de fuerza.
//!
//! El simulador no usa crates externos: reparte cartas con el mismo mazo
//! determinista del motor y evalúa cada showdown con el evaluador real.

use crate::core::card::Card;
use crate::core::deck::Deck;
use crate::core::evaluator::{HandCategory, HandRank, evaluate};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EquityResult {
    pub wins: u64,
    pub ties: u64,
    pub losses: u64,
    pub iterations: u64,
}

impl EquityResult {
    /// Porcentaje de victoria pura.
    pub fn win_rate(&self) -> f64 {
        self.rate(self.wins)
    }

    /// Porcentaje de empate.
    pub fn tie_rate(&self) -> f64 {
        self.rate(self.ties)
    }

    /// Porcentaje de derrota.
    pub fn loss_rate(&self) -> f64 {
        self.rate(self.losses)
    }

    /// Equity repartida: victoria completa + medio empate.
    pub fn equity(&self) -> f64 {
        if self.iterations == 0 {
            0.0
        } else {
            (self.wins as f64 + self.ties as f64 * 0.5) * 100.0 / self.iterations as f64
        }
    }

    fn rate(&self, value: u64) -> f64 {
        if self.iterations == 0 {
            0.0
        } else {
            value as f64 * 100.0 / self.iterations as f64
        }
    }
}

/// Calcula la equity de `hole` contra `opponents` rivales con cartas ocultas.
///
/// `board` puede estar vacío (preflop), tener 3 (flop), 4 (turn) o 5 (river).
/// `opponents` debe estar entre 1 y 6.
pub fn equity(
    hole: [Card; 2],
    board: &[Card],
    opponents: usize,
    iterations: u64,
    seed: u64,
) -> Result<EquityResult, String> {
    if hole[0] == hole[1] {
        return Err("las dos cartas privadas no pueden ser iguales".into());
    }
    if !matches!(board.len(), 0 | 3 | 4 | 5) {
        return Err(format!(
            "el board debe tener 0, 3, 4 o 5 cartas; tiene {}",
            board.len()
        ));
    }
    if !(1..=6).contains(&opponents) {
        return Err("el número de rivales debe estar entre 1 y 6".into());
    }
    if iterations == 0 {
        return Err("las iteraciones deben ser mayores que cero".into());
    }

    let mut known = Vec::with_capacity(2 + board.len() + opponents * 2);
    known.push(hole[0]);
    known.push(hole[1]);
    known.extend_from_slice(board);
    let mut unique = known.clone();
    unique.sort_by_key(|card| card.id());
    unique.dedup();
    if unique.len() != known.len() {
        return Err("hay cartas repetidas entre mano y board".into());
    }

    let missing_board = 5 - board.len();
    let needed = missing_board + opponents * 2;
    if known.len() + needed > 52 {
        return Err("no hay suficientes cartas para repartir".into());
    }

    let mut result = EquityResult {
        iterations,
        ..EquityResult::default()
    };
    let mut full_board = Vec::with_capacity(5);

    for iteration in 0..iterations {
        let available = Deck::remaining_shuffled(seed.wrapping_add(iteration), &known);
        let mut cursor = 0usize;

        full_board.clear();
        full_board.extend_from_slice(board);
        while full_board.len() < 5 {
            full_board.push(available[cursor]);
            cursor += 1;
        }

        let mut hero_cards = Vec::with_capacity(7);
        hero_cards.push(hole[0]);
        hero_cards.push(hole[1]);
        hero_cards.extend_from_slice(&full_board);
        let hero = evaluate(&hero_cards)
            .map_err(|error| format!("no se pudo evaluar la mano del héroe: {error}"))?;

        let mut best_opponent: Option<HandRank> = None;
        for _ in 0..opponents {
            let opponent_hole = [available[cursor], available[cursor + 1]];
            cursor += 2;
            let mut cards = Vec::with_capacity(7);
            cards.push(opponent_hole[0]);
            cards.push(opponent_hole[1]);
            cards.extend_from_slice(&full_board);
            let rank = evaluate(&cards)
                .map_err(|error| format!("no se pudo evaluar una mano rival: {error}"))?;
            if best_opponent.as_ref().is_none_or(|best| rank > *best) {
                best_opponent = Some(rank);
            }
        }

        match best_opponent {
            None => result.wins += 1,
            Some(best) if best > hero => result.losses += 1,
            Some(best) if best == hero => result.ties += 1,
            _ => result.wins += 1,
        }
    }

    Ok(result)
}

/// Estimación rápida 0..1 de la fuerza de una mano.
///
/// Preflop usa una fórmula tipo Chen simplificada; con flop, turn o river se
/// apoya en la categoría real de la mano y su carta de desempate principal.
pub fn estimate_strength(hole: [Card; 2], board: &[Card]) -> f64 {
    if board.len() >= 3 {
        let mut cards = Vec::with_capacity(2 + board.len());
        cards.push(hole[0]);
        cards.push(hole[1]);
        cards.extend_from_slice(board);
        if let Ok(rank) = evaluate(&cards) {
            let category = rank.category() as u8 as f64 / HandCategory::RoyalFlush as u8 as f64;
            let tiebreak = rank.tiebreakers().first().copied().unwrap_or(2) as f64 / 14.0;
            return (0.12 + category * 0.78 + tiebreak * 0.08).clamp(0.05, 0.98);
        }
    }
    preflop_strength(hole)
}

fn preflop_strength(hole: [Card; 2]) -> f64 {
    let first = hole[0].rank().value() as f64;
    let second = hole[1].rank().value() as f64;
    let high = first.max(second);
    let low = first.min(second);
    let gap = high - low;

    let mut score = if (high - low).abs() < f64::EPSILON {
        0.50 + (high - 2.0) / 12.0 * 0.26
    } else {
        (high - 2.0) / 12.0 * 0.36 + (low - 2.0) / 12.0 * 0.14
    };

    if hole[0].suit() == hole[1].suit() {
        score += 0.06;
    }
    if high == 14.0 {
        score += 0.05;
        if low >= 10.0 {
            score += 0.04;
        }
    }
    if gap <= 2.0 {
        score += 0.04;
    } else if gap >= 6.0 {
        score -= 0.05;
    }
    score.clamp(0.05, 0.95)
}

#[cfg(test)]
mod tests {
    use super::{equity, estimate_strength};
    use crate::core::card::Card;

    fn cards(text: &str) -> Vec<Card> {
        Card::parse_many(text).expect("cartas válidas")
    }

    #[test]
    fn pocket_aces_are_a_big_favorite() {
        let hole = [Card::parse("AS").unwrap(), Card::parse("AH").unwrap()];
        let result = equity(hole, &[], 1, 2_000, 7).unwrap();
        assert!(result.wins + result.ties + result.losses == 2_000);
        assert!(
            result.equity() > 78.0,
            "equity de ases: {}",
            result.equity()
        );
    }

    #[test]
    fn seven_deuce_is_usually_behind() {
        let hole = [Card::parse("7S").unwrap(), Card::parse("2H").unwrap()];
        let result = equity(hole, &cards("AS KD QC"), 4, 2_000, 11).unwrap();
        assert!(result.equity() < 35.0, "equity de 72o: {}", result.equity());
    }

    #[test]
    fn made_straight_flush_wins_always() {
        let hole = [Card::parse("AS").unwrap(), Card::parse("KS").unwrap()];
        let board = cards("QS JS TS 2D 3C");
        let result = equity(hole, &board, 3, 50, 3).unwrap();
        assert_eq!(result.wins, 50);
    }

    #[test]
    fn invalid_inputs_are_rejected() {
        let hole = [Card::parse("AS").unwrap(), Card::parse("AH").unwrap()];
        assert!(equity(hole, &[], 0, 10, 1).is_err());
        assert!(equity(hole, &[], 2, 0, 1).is_err());
        assert!(equity(hole, &cards("AS"), 2, 10, 1).is_err());
    }

    #[test]
    fn strength_moves_with_the_board() {
        let hole = [Card::parse("AS").unwrap(), Card::parse("KS").unwrap()];
        let dry = estimate_strength(hole, &[]);
        let royal = estimate_strength(hole, &cards("QS JS TS 2D 3C"));
        assert!(royal > dry);
        assert!((0.0..=1.0).contains(&royal));
    }
}
