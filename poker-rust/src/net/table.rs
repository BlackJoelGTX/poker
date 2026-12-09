//! Mesa compartida entre el bucle de juego y los hilos de red.

use crate::game::engine::{Action, Engine};
use crate::game::player::{Player, PlayerStats};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

/// Buzón de acciones de un jugador humano.
pub struct ActionSlot {
    value: Mutex<Option<Action>>,
    ready: Condvar,
}

impl ActionSlot {
    pub fn new() -> Self {
        Self {
            value: Mutex::new(None),
            ready: Condvar::new(),
        }
    }

    pub fn submit(&self, action: Action) {
        let mut guard = lock(&self.value);
        *guard = Some(action);
        self.ready.notify_all();
    }

    pub fn clear(&self) {
        let mut guard = lock(&self.value);
        *guard = None;
    }

    /// Espera hasta `timeout`. Devuelve `None` si el jugador no actuó.
    pub fn wait(&self, timeout: Duration) -> Option<Action> {
        let guard = lock(&self.value);
        let (mut guard, _) = self
            .ready
            .wait_timeout_while(guard, timeout, |value| value.is_none())
            .unwrap_or_else(|poison| poison.into_inner());
        guard.take()
    }
}

impl Default for ActionSlot {
    fn default() -> Self {
        Self::new()
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poison| poison.into_inner())
}

struct Seat {
    name: String,
    chips: u64,
    is_bot: bool,
    stats: PlayerStats,
    out: Option<Sender<String>>,
    action: Option<Arc<ActionSlot>>,
}

impl Seat {
    fn player(&self, index: usize) -> Player {
        let mut player = Player::new(self.name.clone(), self.chips, self.is_bot, index);
        player.stats = self.stats.clone();
        player
    }
}

struct TableData {
    seats: Vec<Seat>,
    current_turn: Option<String>,
}

/// Mesa con asientos, canales de salida y buzones de acción.
pub struct Table {
    max_seats: usize,
    starting_chips: u64,
    data: Mutex<TableData>,
}

impl Table {
    pub fn new(max_seats: usize, starting_chips: u64) -> Self {
        Self {
            max_seats: max_seats.clamp(2, 7),
            starting_chips: starting_chips.max(1),
            data: Mutex::new(TableData {
                seats: Vec::new(),
                current_turn: None,
            }),
        }
    }

    pub fn max_seats(&self) -> usize {
        self.max_seats
    }

    pub fn starting_chips(&self) -> u64 {
        self.starting_chips
    }

    pub fn seat_count(&self) -> usize {
        lock(&self.data).seats.len()
    }

    pub fn human_count(&self) -> usize {
        lock(&self.data)
            .seats
            .iter()
            .filter(|seat| !seat.is_bot)
            .count()
    }

    pub fn names(&self) -> Vec<String> {
        lock(&self.data)
            .seats
            .iter()
            .map(|seat| seat.name.clone())
            .collect()
    }

    pub fn chips(&self, name: &str) -> Option<u64> {
        lock(&self.data)
            .seats
            .iter()
            .find(|seat| seat.name == name)
            .map(|seat| seat.chips)
    }

    /// Registra un humano. Si la mesa está llena, libera el último bot.
    pub fn join(
        &self,
        requested_name: &str,
        out: Sender<String>,
        action: Arc<ActionSlot>,
    ) -> Result<String, String> {
        let base = sanitize_name(requested_name);
        let mut data = lock(&self.data);

        if data.seats.len() >= self.max_seats {
            match data.seats.iter().rposition(|seat| seat.is_bot) {
                Some(index) => {
                    data.seats.remove(index);
                }
                None => return Err("la mesa está llena".to_string()),
            }
        }

        let name = unique_name(&data.seats, &base);
        data.seats.push(Seat {
            name: name.clone(),
            chips: self.starting_chips,
            is_bot: false,
            stats: PlayerStats::default(),
            out: Some(out),
            action: Some(action),
        });
        Ok(name)
    }

    pub fn leave(&self, name: &str) -> bool {
        let mut data = lock(&self.data);
        let before = data.seats.len();
        data.seats.retain(|seat| seat.name != name);
        if data.current_turn.as_deref() == Some(name) {
            data.current_turn = None;
        }
        let removed = data.seats.len() != before;
        if removed {
            broadcast_locked(&data, &format!("INFO {name} se ha desconectado"));
        }
        removed
    }

    /// Completa la mesa con bots. Devuelve cuántos asientos se añadieron.
    pub fn fill_bots(&self) -> usize {
        let mut data = lock(&self.data);
        let mut added = 0;
        while data.seats.len() < self.max_seats {
            let name = unique_name(&data.seats, "Bot");
            data.seats.push(Seat {
                name,
                chips: self.starting_chips,
                is_bot: true,
                stats: PlayerStats::default(),
                out: None,
                action: None,
            });
            added += 1;
        }
        added
    }

    /// Copia la mesa a jugadores del motor para iniciar una mano.
    pub fn snapshot_players(&self) -> Vec<Player> {
        lock(&self.data)
            .seats
            .iter()
            .enumerate()
            .map(|(index, seat)| seat.player(index))
            .collect()
    }

    /// Sincroniza fichas y estadísticas desde el motor. Los bots sin fichas
    /// abandonan la mesa; los humanos reciben una recarga de fichas.
    pub fn sync_engine(&self, engine: &Engine) {
        let mut rebuys = Vec::new();
        let mut busted = Vec::new();
        {
            let mut data = lock(&self.data);
            for player in engine.players() {
                let Some(seat) = data.seats.iter_mut().find(|seat| seat.name == player.name) else {
                    continue;
                };
                seat.chips = player.chips;
                seat.stats = player.stats.clone();
                if player.chips == 0 {
                    if seat.is_bot {
                        busted.push(seat.name.clone());
                    } else {
                        seat.chips = self.starting_chips;
                        rebuys.push(seat.name.clone());
                    }
                }
            }
            if !busted.is_empty() {
                data.seats.retain(|seat| !busted.contains(&seat.name));
            }
        }
        for name in rebuys {
            self.broadcast(&format!(
                "INFO {name} se queda sin fichas: recarga automática a {}",
                self.starting_chips
            ));
        }
        for name in busted {
            self.broadcast(&format!("INFO {name} queda eliminado de la mesa"));
        }
    }

    pub fn begin_turn(&self, name: &str) {
        let mut data = lock(&self.data);
        data.current_turn = Some(name.to_string());
        if let Some(seat) = data.seats.iter().find(|seat| seat.name == name)
            && let Some(slot) = &seat.action
        {
            slot.clear();
        }
    }

    pub fn end_turn(&self, name: &str) {
        let mut data = lock(&self.data);
        if data.current_turn.as_deref() == Some(name) {
            data.current_turn = None;
        }
        if let Some(seat) = data.seats.iter().find(|seat| seat.name == name)
            && let Some(slot) = &seat.action
        {
            slot.clear();
        }
    }

    pub fn submit_action(&self, name: &str, action: Action) -> Result<(), String> {
        let slot = {
            let data = lock(&self.data);
            if data.current_turn.as_deref() != Some(name) {
                return Err("no es tu turno".to_string());
            }
            let seat = data
                .seats
                .iter()
                .find(|seat| seat.name == name)
                .ok_or_else(|| "tu asiento ya no está en la mesa".to_string())?;
            seat.action
                .clone()
                .ok_or_else(|| "el asiento no acepta acciones".to_string())?
        };
        slot.submit(action);
        Ok(())
    }

    pub fn wait_action(&self, name: &str, timeout: Duration) -> Option<Action> {
        let slot = {
            let data = lock(&self.data);
            data.seats
                .iter()
                .find(|seat| seat.name == name)
                .and_then(|seat| seat.action.clone())
        };
        slot.and_then(|slot| slot.wait(timeout))
    }

    pub fn broadcast(&self, line: &str) {
        let data = lock(&self.data);
        broadcast_locked(&data, line);
    }

    pub fn send_to(&self, name: &str, line: &str) {
        let data = lock(&self.data);
        if let Some(seat) = data.seats.iter().find(|seat| seat.name == name)
            && let Some(out) = &seat.out
        {
            let _ = out.send(line.to_string());
        }
    }
}

fn broadcast_locked(data: &TableData, line: &str) {
    for seat in &data.seats {
        if let Some(out) = &seat.out {
            let _ = out.send(line.to_string());
        }
    }
}

fn sanitize_name(raw: &str) -> String {
    let mut name = String::new();
    for ch in raw.trim().chars() {
        if ch.is_alphanumeric() || matches!(ch, '_' | '-' | '.') {
            name.push(ch);
        } else if ch.is_whitespace() {
            name.push('_');
        }
        if name.chars().count() >= 16 {
            break;
        }
    }
    let name = name.trim_matches('_').to_string();
    if name.is_empty() {
        "Jugador".to_string()
    } else {
        name
    }
}

fn unique_name(seats: &[Seat], base: &str) -> String {
    let taken = |candidate: &str| {
        seats
            .iter()
            .any(|seat| seat.name.eq_ignore_ascii_case(candidate))
    };
    if !taken(base) {
        return base.to_string();
    }
    for suffix in 2..10_000 {
        let candidate = format!("{base}{suffix}");
        if !taken(&candidate) {
            return candidate;
        }
    }
    format!("{base}-{}", std::process::id())
}

#[cfg(test)]
mod tests {
    use super::Table;
    use crate::game::engine::Action;
    use std::sync::Arc;
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn joins_get_unique_names_and_channels() {
        let table = Table::new(3, 1_000);
        let (tx, _rx) = mpsc::channel();
        let first = table
            .join("Ana", tx.clone(), Arc::new(super::ActionSlot::new()))
            .unwrap();
        let second = table
            .join("ana", tx, Arc::new(super::ActionSlot::new()))
            .unwrap();
        assert_eq!(first, "Ana");
        assert_eq!(second, "ana2");
        assert_eq!(table.seat_count(), 2);
    }

    #[test]
    fn bots_fill_the_table_and_humans_replace_one() {
        let table = Table::new(3, 1_000);
        assert_eq!(table.fill_bots(), 3);
        let (tx, _rx) = mpsc::channel();
        let name = table
            .join("Hero", tx, Arc::new(super::ActionSlot::new()))
            .unwrap();
        assert_eq!(name, "Hero");
        assert_eq!(table.seat_count(), 3);
        assert_eq!(table.human_count(), 1);
    }

    #[test]
    fn only_the_current_turn_accepts_actions() {
        let table = Table::new(2, 1_000);
        let (tx, _rx) = mpsc::channel();
        let name = table
            .join("Ana", tx, Arc::new(super::ActionSlot::new()))
            .unwrap();
        assert!(table.submit_action(&name, Action::Call).is_err());
        table.begin_turn(&name);
        assert!(table.submit_action(&name, Action::Call).is_ok());
        assert_eq!(
            table.wait_action(&name, Duration::from_millis(50)),
            Some(Action::Call)
        );
        table.end_turn(&name);
    }
}
