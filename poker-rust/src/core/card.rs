//! Cartas de una baraja estándar de 52.
//!
//! El identificador es estable: `rank.index() * 4 + suit.index()`.
//! Se mantiene igual que en la versión Java para que el arte de las cartas
//! (`AS.png`, `10H.png`, ...) y los protocolos sean compatibles.

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Suit {
    Clubs,
    Diamonds,
    Hearts,
    Spades,
}

impl Suit {
    pub const ALL: [Suit; 4] = [Suit::Clubs, Suit::Diamonds, Suit::Hearts, Suit::Spades];

    pub const fn index(self) -> u8 {
        match self {
            Suit::Clubs => 0,
            Suit::Diamonds => 1,
            Suit::Hearts => 2,
            Suit::Spades => 3,
        }
    }

    pub fn from_index(index: u8) -> Option<Suit> {
        match index {
            0 => Some(Suit::Clubs),
            1 => Some(Suit::Diamonds),
            2 => Some(Suit::Hearts),
            3 => Some(Suit::Spades),
            _ => None,
        }
    }

    pub const fn code(self) -> char {
        match self {
            Suit::Clubs => 'C',
            Suit::Diamonds => 'D',
            Suit::Hearts => 'H',
            Suit::Spades => 'S',
        }
    }

    pub fn symbol(self) -> char {
        match self {
            Suit::Clubs => '♣',
            Suit::Diamonds => '♦',
            Suit::Hearts => '♥',
            Suit::Spades => '♠',
        }
    }

    pub const fn is_red(self) -> bool {
        matches!(self, Suit::Diamonds | Suit::Hearts)
    }

    pub fn from_char(ch: char) -> Option<Suit> {
        match ch.to_ascii_uppercase() {
            'C' | '♣' => Some(Suit::Clubs),
            'D' | '♦' => Some(Suit::Diamonds),
            'H' | '♥' => Some(Suit::Hearts),
            'S' | '♠' => Some(Suit::Spades),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Rank {
    Two = 2,
    Three = 3,
    Four = 4,
    Five = 5,
    Six = 6,
    Seven = 7,
    Eight = 8,
    Nine = 9,
    Ten = 10,
    Jack = 11,
    Queen = 12,
    King = 13,
    Ace = 14,
}

impl Rank {
    pub const ALL: [Rank; 13] = [
        Rank::Two,
        Rank::Three,
        Rank::Four,
        Rank::Five,
        Rank::Six,
        Rank::Seven,
        Rank::Eight,
        Rank::Nine,
        Rank::Ten,
        Rank::Jack,
        Rank::Queen,
        Rank::King,
        Rank::Ace,
    ];

    pub const fn value(self) -> u8 {
        self as u8
    }

    /// Índice 0..12 (el As es 12).
    pub const fn index(self) -> u8 {
        (self as u8) - 2
    }

    pub fn from_index(index: u8) -> Option<Rank> {
        Rank::ALL.get(index as usize).copied()
    }

    pub fn from_value(value: u8) -> Option<Rank> {
        Rank::ALL.iter().copied().find(|rank| rank.value() == value)
    }

    /// Símbolo usado en nombres de archivo: T, J, Q, K, A.
    pub const fn symbol(self) -> &'static str {
        match self {
            Rank::Two => "2",
            Rank::Three => "3",
            Rank::Four => "4",
            Rank::Five => "5",
            Rank::Six => "6",
            Rank::Seven => "7",
            Rank::Eight => "8",
            Rank::Nine => "9",
            Rank::Ten => "T",
            Rank::Jack => "J",
            Rank::Queen => "Q",
            Rank::King => "K",
            Rank::Ace => "A",
        }
    }

    /// Etiqueta legible: 10 en lugar de T.
    pub const fn label(self) -> &'static str {
        match self {
            Rank::Ten => "10",
            other => other.symbol(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Card {
    rank: Rank,
    suit: Suit,
}

impl Card {
    pub const fn new(rank: Rank, suit: Suit) -> Card {
        Card { rank, suit }
    }

    pub fn of(suit: Suit, rank: Rank) -> Card {
        Card { rank, suit }
    }

    pub const fn rank(self) -> Rank {
        self.rank
    }

    pub const fn suit(self) -> Suit {
        self.suit
    }

    pub const fn id(self) -> u8 {
        self.rank.index() * 4 + self.suit.index()
    }

    pub fn from_id(id: u8) -> Option<Card> {
        if id >= 52 {
            return None;
        }
        let rank = Rank::from_index(id / 4)?;
        let suit = Suit::from_index(id % 4)?;
        Some(Card { rank, suit })
    }

    /// Nombre usado por las imágenes: `AS`, `10H`, `TD` también se acepta al parsear.
    pub fn image_name(self) -> String {
        format!("{}{}.png", self.rank.label(), self.suit.code())
    }

    /// Código compacto de dos o tres caracteres: `AS`, `10H`, `TD`.
    pub fn code(self) -> String {
        format!("{}{}", self.rank.symbol(), self.suit.code())
    }

    pub fn pretty(self) -> String {
        format!("{}{}", self.rank.label(), self.suit.symbol())
    }

    /// Parsea `AS`, `10H`, `TD`, `A♠`, etc.
    pub fn parse(input: &str) -> Option<Card> {
        let text = input.trim();
        if text.len() < 2 {
            return None;
        }
        let mut chars: Vec<char> = text.chars().collect();
        let suit = Suit::from_char(chars.pop()?)?;
        let rank_text: String = chars.into_iter().collect();
        let rank = match rank_text.to_ascii_uppercase().as_str() {
            "2" => Rank::Two,
            "3" => Rank::Three,
            "4" => Rank::Four,
            "5" => Rank::Five,
            "6" => Rank::Six,
            "7" => Rank::Seven,
            "8" => Rank::Eight,
            "9" => Rank::Nine,
            "10" | "T" => Rank::Ten,
            "J" => Rank::Jack,
            "Q" => Rank::Queen,
            "K" => Rank::King,
            "A" => Rank::Ace,
            _ => return None,
        };
        Some(Card { rank, suit })
    }

    pub fn parse_many(input: &str) -> Result<Vec<Card>, String> {
        let mut cards = Vec::new();
        for token in input
            .split([',', ' ', ';', '_', '|'])
            .filter(|token| !token.is_empty())
        {
            let card = Card::parse(token).ok_or_else(|| format!("carta inválida: {token}"))?;
            cards.push(card);
        }
        Ok(cards)
    }
}

impl fmt::Display for Card {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.rank.symbol(), self.suit.code())
    }
}

#[cfg(test)]
mod tests {
    use super::{Card, Rank, Suit};

    #[test]
    fn ids_round_trip() {
        for id in 0..52 {
            let card = Card::from_id(id).expect("id válido");
            assert_eq!(card.id(), id);
        }
        assert!(Card::from_id(52).is_none());
    }

    #[test]
    fn parses_common_formats() {
        assert_eq!(Card::parse("AS"), Some(Card::new(Rank::Ace, Suit::Spades)));
        assert_eq!(Card::parse("10h"), Some(Card::new(Rank::Ten, Suit::Hearts)));
        assert_eq!(
            Card::parse("TD"),
            Some(Card::new(Rank::Ten, Suit::Diamonds))
        );
        assert_eq!(
            Card::parse("A♠").map(|card| card.id()),
            Card::parse("AS").map(|card| card.id())
        );
        assert!(Card::parse("1X").is_none());
    }

    #[test]
    fn image_names_match_java_assets() {
        assert_eq!(Card::new(Rank::Ace, Suit::Spades).image_name(), "AS.png");
        assert_eq!(Card::new(Rank::Ten, Suit::Hearts).image_name(), "10H.png");
    }

    #[test]
    fn ten_sorts_above_nine() {
        assert!(Rank::Ten > Rank::Nine);
        assert!(Rank::Ace > Rank::King);
    }
}
