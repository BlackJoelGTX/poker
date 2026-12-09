//! Estado y estadísticas de un jugador.

use crate::core::card::Card;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionKind {
    Fold,
    Check,
    Call,
    Raise,
    AllIn,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlayerStats {
    pub hands_played: u64,
    pub hands_won: u64,
    pub showdowns: u64,
    pub showdown_wins: u64,
    pub chips_won: u64,
    pub biggest_pot: u64,
    pub folds: u64,
    pub checks: u64,
    pub calls: u64,
    pub raises: u64,
    pub all_ins: u64,
    pub vpip_hands: u64,
    pub voluntary_actions: u64,
}

impl PlayerStats {
    /// Porcentaje de manos en las que el jugador puso dinero voluntariamente
    /// antes del flop (VPIP).
    pub fn vpip(&self) -> f64 {
        if self.hands_played == 0 {
            0.0
        } else {
            self.vpip_hands as f64 * 100.0 / self.hands_played as f64
        }
    }

    /// Agresividad: subidas y all-ins por cada call.
    pub fn aggression(&self) -> f64 {
        let aggressive = self.raises + self.all_ins;
        aggressive as f64 / self.calls.max(1) as f64
    }

    pub fn win_rate(&self) -> f64 {
        if self.hands_played == 0 {
            0.0
        } else {
            self.hands_won as f64 * 100.0 / self.hands_played as f64
        }
    }

    pub fn record_hand_start(&mut self) {
        self.hands_played += 1;
    }

    pub fn record_action(&mut self, kind: ActionKind, voluntary_preflop: bool) {
        match kind {
            ActionKind::Fold => self.folds += 1,
            ActionKind::Check => self.checks += 1,
            ActionKind::Call => {
                self.calls += 1;
                if voluntary_preflop {
                    self.vpip_hands += 1;
                }
            }
            ActionKind::Raise => {
                self.raises += 1;
                if voluntary_preflop {
                    self.vpip_hands += 1;
                }
            }
            ActionKind::AllIn => {
                self.all_ins += 1;
                if voluntary_preflop {
                    self.vpip_hands += 1;
                }
            }
        }
        if kind != ActionKind::Fold {
            self.voluntary_actions += 1;
        }
    }

    pub fn record_result(&mut self, won: u64, showdown: bool, pot: u64) {
        if won > 0 {
            self.hands_won += 1;
            self.chips_won = self.chips_won.saturating_add(won);
            self.biggest_pot = self.biggest_pot.max(pot);
        }
        if showdown {
            self.showdowns += 1;
            if won > 0 {
                self.showdown_wins += 1;
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct Player {
    pub name: String,
    pub chips: u64,
    pub hole_cards: Vec<Card>,
    pub folded: bool,
    pub all_in: bool,
    pub current_bet: u64,
    pub total_committed: u64,
    pub dealer: bool,
    pub small_blind: bool,
    pub big_blind: bool,
    pub is_bot: bool,
    pub seat: usize,
    pub stats: PlayerStats,
    vpip_marked: bool,
}

impl Player {
    pub fn new(name: impl Into<String>, chips: u64, is_bot: bool, seat: usize) -> Self {
        let name = name.into().trim().to_string();
        let name = if name.is_empty() {
            format!("Jugador {}", seat + 1)
        } else {
            name
        };
        Self {
            name,
            chips,
            hole_cards: Vec::with_capacity(2),
            folded: false,
            all_in: false,
            current_bet: 0,
            total_committed: 0,
            dealer: false,
            small_blind: false,
            big_blind: false,
            is_bot,
            seat,
            stats: PlayerStats::default(),
            vpip_marked: false,
        }
    }

    /// Marca una participación voluntaria preflop una sola vez por mano.
    pub fn mark_vpip(&mut self) -> bool {
        if self.vpip_marked {
            false
        } else {
            self.vpip_marked = true;
            true
        }
    }

    pub fn add_card(&mut self, card: Card) {
        assert!(
            self.hole_cards.len() < 2,
            "Hold'em: máximo 2 cartas privadas"
        );
        self.hole_cards.push(card);
    }

    pub fn clear_hand(&mut self) {
        self.hole_cards.clear();
    }

    pub fn reset_for_new_hand(&mut self) {
        self.hole_cards.clear();
        self.folded = false;
        self.all_in = false;
        self.current_bet = 0;
        self.total_committed = 0;
        self.dealer = false;
        self.small_blind = false;
        self.big_blind = false;
        self.vpip_marked = false;
        self.stats.record_hand_start();
    }

    pub fn reset_current_bet(&mut self) {
        self.current_bet = 0;
    }

    /// Mueve fichas del stack a la apuesta. Devuelve lo realmente aportado.
    pub fn commit(&mut self, amount: u64) -> u64 {
        if amount == 0 {
            return 0;
        }
        let paid = amount.min(self.chips);
        self.chips -= paid;
        self.current_bet = self.current_bet.saturating_add(paid);
        self.total_committed = self.total_committed.saturating_add(paid);
        if self.chips == 0 {
            self.all_in = true;
        }
        paid
    }

    pub fn post_blind(&mut self, amount: u64) -> u64 {
        self.commit(amount)
    }

    pub fn call(&mut self, target_bet: u64) -> u64 {
        self.commit(target_bet.saturating_sub(self.current_bet))
    }

    pub fn raise_to(&mut self, target_bet: u64) -> u64 {
        self.commit(target_bet.saturating_sub(self.current_bet))
    }

    pub fn bet(&mut self, amount: u64) -> u64 {
        self.commit(amount)
    }

    pub fn go_all_in(&mut self) -> u64 {
        self.commit(self.chips)
    }

    pub fn fold(&mut self) {
        self.folded = true;
    }

    pub fn check(&mut self) {
        // Sin efecto: se conserva por simetría con la API Java.
    }

    pub fn collect(&mut self, amount: u64) {
        self.chips = self.chips.saturating_add(amount);
    }

    pub fn can_act(&self) -> bool {
        !self.folded && !self.all_in && self.chips > 0
    }

    pub fn is_in_hand(&self) -> bool {
        !self.folded
    }

    pub fn to_call(&self, current_bet: u64) -> u64 {
        current_bet.saturating_sub(self.current_bet)
    }

    pub fn stack_after_call(&self, current_bet: u64) -> u64 {
        self.chips.saturating_sub(self.to_call(current_bet))
    }
}

impl std::fmt::Display for Player {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} (fichas={}, apuesta={}, folded={}, allin={})",
            self.name, self.chips, self.current_bet, self.folded, self.all_in
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{ActionKind, Player, PlayerStats};

    #[test]
    fn commit_moves_chips_and_marks_all_in() {
        let mut player = Player::new("Ana", 100, false, 0);
        assert_eq!(player.commit(30), 30);
        assert_eq!(player.chips, 70);
        assert_eq!(player.current_bet, 30);
        assert_eq!(player.total_committed, 30);
        assert_eq!(player.commit(200), 70);
        assert!(player.all_in);
        assert_eq!(player.chips, 0);
    }

    #[test]
    fn reset_keeps_chips_and_stats() {
        let mut player = Player::new("Beto", 500, false, 1);
        player.commit(100);
        player.stats.record_hand_start();
        player.reset_for_new_hand();
        assert_eq!(player.chips, 400);
        assert_eq!(player.current_bet, 0);
        assert_eq!(player.total_committed, 0);
        assert_eq!(player.stats.hands_played, 2);
    }

    #[test]
    fn stats_track_vpip_and_aggression() {
        let mut stats = PlayerStats::default();
        stats.record_hand_start();
        stats.record_action(ActionKind::Call, true);
        stats.record_action(ActionKind::Raise, true);
        stats.record_action(ActionKind::Fold, false);
        assert_eq!(stats.vpip_hands, 2);
        assert_eq!(stats.vpip(), 200.0);
        assert_eq!(stats.aggression(), 1.0);
    }
}
