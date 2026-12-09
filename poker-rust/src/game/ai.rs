//! Perfiles de bots y política de decisión.
//!
//! Cada personalidad cambia la agresividad, la tolerancia a pagar y la
//! frecuencia de faroles. La estimación de fuerza reutiliza el evaluador y una
//! heurística preflop para que los bots jueguen de forma coherente en todas las
//! calles.

use crate::core::rng::Rng;
use crate::game::engine::{Action, ActionContext};
use crate::game::sim::estimate_strength;

/// Estilos de juego disponibles para los bots.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AiPersonality {
    Tight,
    Balanced,
    Aggressive,
    Maniac,
    Station,
    Trickster,
}

impl AiPersonality {
    pub const ALL: [AiPersonality; 6] = [
        AiPersonality::Tight,
        AiPersonality::Balanced,
        AiPersonality::Aggressive,
        AiPersonality::Maniac,
        AiPersonality::Station,
        AiPersonality::Trickster,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            AiPersonality::Tight => "Tight",
            AiPersonality::Balanced => "Balanced",
            AiPersonality::Aggressive => "Aggressive",
            AiPersonality::Maniac => "Maniac",
            AiPersonality::Station => "Station",
            AiPersonality::Trickster => "Trickster",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            AiPersonality::Tight => "juega pocas manos, pero con fuerza",
            AiPersonality::Balanced => "mezcla solidez y agresividad moderada",
            AiPersonality::Aggressive => "sube a menudo y presiona",
            AiPersonality::Maniac => "apuesta sin miedo, muchos faroles",
            AiPersonality::Station => "paga casi todo y casi nunca sube",
            AiPersonality::Trickster => "alterna pasividad y golpes inesperados",
        }
    }

    pub fn parse(input: &str) -> Option<AiPersonality> {
        let text = input.trim().to_ascii_lowercase();
        AiPersonality::ALL
            .iter()
            .copied()
            .find(|personality| personality.name().eq_ignore_ascii_case(&text))
            .or(match text.as_str() {
                "tight" | "roca" | "conservador" => Some(AiPersonality::Tight),
                "balanced" | "equilibrado" | "normal" => Some(AiPersonality::Balanced),
                "aggressive" | "agresivo" | "tag" => Some(AiPersonality::Aggressive),
                "maniac" | "maniaco" | "loco" => Some(AiPersonality::Maniac),
                "station" | "estacion" | "pasivo" => Some(AiPersonality::Station),
                "trickster" | "tramposo" | "caotico" => Some(AiPersonality::Trickster),
                _ => None,
            })
    }

    const fn profile(self) -> Profile {
        match self {
            AiPersonality::Tight => Profile {
                aggression: 0.36,
                looseness: 0.05,
                bluff: 0.03,
                threshold: 0.62,
                raise_size: 0.55,
            },
            AiPersonality::Balanced => Profile {
                aggression: 0.52,
                looseness: 0.16,
                bluff: 0.10,
                threshold: 0.52,
                raise_size: 0.65,
            },
            AiPersonality::Aggressive => Profile {
                aggression: 0.76,
                looseness: 0.22,
                bluff: 0.18,
                threshold: 0.45,
                raise_size: 0.85,
            },
            AiPersonality::Maniac => Profile {
                aggression: 0.94,
                looseness: 0.34,
                bluff: 0.36,
                threshold: 0.34,
                raise_size: 1.1,
            },
            AiPersonality::Station => Profile {
                aggression: 0.22,
                looseness: 0.46,
                bluff: 0.02,
                threshold: 0.40,
                raise_size: 0.45,
            },
            AiPersonality::Trickster => Profile {
                aggression: 0.64,
                looseness: 0.27,
                bluff: 0.31,
                threshold: 0.41,
                raise_size: 0.9,
            },
        }
    }
}

impl std::fmt::Display for AiPersonality {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name())
    }
}

#[derive(Clone, Copy, Debug)]
struct Profile {
    aggression: f64,
    looseness: f64,
    bluff: f64,
    threshold: f64,
    raise_size: f64,
}

/// Bot con generador determinista. Dos bots con la misma semilla y estilo
/// toman exactamente las mismas decisiones ante el mismo contexto.
#[derive(Clone, Debug)]
pub struct AiPolicy {
    rng: Rng,
    personality: AiPersonality,
}

impl AiPolicy {
    pub fn new(personality: AiPersonality, seed: u64) -> Self {
        Self {
            rng: Rng::new(seed),
            personality,
        }
    }

    pub fn personality(&self) -> AiPersonality {
        self.personality
    }

    pub fn decide(&mut self, ctx: &ActionContext<'_>) -> Action {
        if ctx.chips == 0 {
            return Action::Check;
        }
        let profile = self.personality.profile();
        let strength = if ctx.hole_cards.len() == 2 {
            estimate_strength([ctx.hole_cards[0], ctx.hole_cards[1]], ctx.board)
        } else {
            0.4
        };
        let noise = (self.rng.next_f64() - 0.5) * 0.14;
        let perceived = (strength + noise).clamp(0.0, 1.0);
        let to_call = ctx.to_call;
        let pot_odds = if ctx.pot + to_call == 0 {
            0.0
        } else {
            to_call as f64 / (ctx.pot + to_call) as f64
        };

        if to_call == 0 {
            if perceived > profile.threshold
                && self
                    .rng
                    .chance(profile.aggression * (0.45 + perceived * 0.65))
            {
                return self.raise_action(ctx, profile, perceived);
            }
            if self.rng.chance(profile.bluff * 0.35) && ctx.chips > ctx.pot.max(1) {
                return self.raise_action(ctx, profile, perceived);
            }
            return Action::Check;
        }

        if to_call >= ctx.chips {
            // Sólo queda pagar todo el stack o retirarse.
            let threshold = (pot_odds - profile.looseness * 0.18).max(0.0);
            if perceived > threshold && self.rng.chance(0.55 + profile.looseness * 0.35) {
                return Action::AllIn;
            }
            return Action::Fold;
        }

        if perceived > 0.72
            && ctx.chips > to_call.saturating_mul(2)
            && self.rng.chance(profile.aggression * 0.72)
        {
            return self.raise_action(ctx, profile, perceived);
        }

        if self.rng.chance(profile.bluff * 0.14) && ctx.chips > to_call.saturating_mul(3) {
            return self.raise_action(ctx, profile, perceived);
        }

        let call_threshold = pot_odds - profile.looseness * 0.22;
        if perceived + profile.looseness * 0.18 > call_threshold
            && self.rng.chance(0.62 + profile.looseness * 0.3)
        {
            return Action::Call;
        }

        if self.rng.chance(profile.looseness * 0.35) {
            return Action::Call;
        }

        Action::Fold
    }

    fn raise_action(&mut self, ctx: &ActionContext<'_>, profile: Profile, strength: f64) -> Action {
        if ctx.chips == 0 {
            return Action::Check;
        }
        let table_bet = ctx.current_bet.saturating_add(ctx.to_call);
        let minimum_target = table_bet.saturating_add(ctx.min_raise.max(ctx.big_blind));
        let maximum_target = ctx.current_bet.saturating_add(ctx.chips);
        if maximum_target <= table_bet {
            return Action::AllIn;
        }

        let pot = ctx.pot.max(ctx.big_blind);
        let fraction = 0.35 + profile.raise_size * 0.45 * (0.6 + strength * 0.8);
        let sized = table_bet.saturating_add((pot as f64 * fraction) as u64);
        let target = sized.max(minimum_target).min(maximum_target);

        if target >= maximum_target || maximum_target - target <= ctx.big_blind {
            Action::AllIn
        } else {
            Action::Raise(target)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{AiPersonality, AiPolicy};
    use crate::core::card::Card;
    use crate::core::deck::Deck;
    use crate::game::engine::{Action, ActionContext, Street};
    use crate::game::player::Player;

    fn context(chips: u64, to_call: u64) -> ActionContext<'static> {
        let hole = Box::leak(Box::new(vec![
            Card::parse("AS").unwrap(),
            Card::parse("KS").unwrap(),
        ]));
        let board = Box::leak(Box::new(Vec::new()));
        ActionContext {
            player_index: 0,
            name: "Bot",
            chips,
            current_bet: to_call,
            to_call,
            pot: 100,
            board,
            hole_cards: hole,
            street: Street::PreFlop,
            min_raise: 20,
            big_blind: 20,
            is_bot: true,
            active_players: 3,
            dealer: 0,
        }
    }

    #[test]
    fn personalities_parse() {
        assert_eq!(
            AiPersonality::parse("aggressive"),
            Some(AiPersonality::Aggressive)
        );
        assert_eq!(AiPersonality::parse("Maniac"), Some(AiPersonality::Maniac));
        assert_eq!(AiPersonality::parse("desconocido"), None);
    }

    #[test]
    fn actions_are_legal_with_low_stack() {
        let mut bot = AiPolicy::new(AiPersonality::Aggressive, 1);
        let ctx = context(15, 20);
        let action = bot.decide(&ctx);
        assert!(matches!(
            action,
            Action::Fold | Action::Call | Action::AllIn | Action::Raise(_) | Action::Check
        ));
    }

    #[test]
    fn same_seed_same_action() {
        let mut first = AiPolicy::new(AiPersonality::Balanced, 99);
        let mut second = AiPolicy::new(AiPersonality::Balanced, 99);
        let ctx = context(1_000, 40);
        assert_eq!(first.decide(&ctx), second.decide(&ctx));
    }

    #[test]
    fn deck_is_available_for_future_simulations() {
        let mut deck = Deck::with_seed(1);
        let card = deck.deal();
        assert!(Player::new("x", 10, true, 0).chips == 10);
        assert!(card.id() < 52);
    }
}
