package model;

import java.util.Objects;

/**
 * Carta inmutable de una baraja estándar de 52.
 * El id (0..51) es estable: {@code rank.ordinal() * 4 + suit.ordinal()}.
 */
public final class Card {

    public enum Suit {
        CLUBS('C'), DIAMONDS('D'), HEARTS('H'), SPADES('S');

        private final char code;

        Suit(char code) { this.code = code; }

        public char code() { return code; }
    }

    public enum Rank {
        TWO(2), THREE(3), FOUR(4), FIVE(5), SIX(6), SEVEN(7), EIGHT(8),
        NINE(9), TEN(10), JACK(11), QUEEN(12), KING(13), ACE(14);

        private final int value;

        Rank(int value) { this.value = value; }

        public int value() { return value; }
        public int getValue() { return value; }

        /** Símbolo usado en los nombres de imagen: T, J, Q, K, A. */
        public String symbol() {
            return switch (this) {
                case TEN -> "T";
                case JACK -> "J";
                case QUEEN -> "Q";
                case KING -> "K";
                case ACE -> "A";
                default -> String.valueOf(value);
            };
        }

        /** Nombre legible para los logs. */
        public String label() {
            return switch (this) {
                case TWO -> "2"; case THREE -> "3"; case FOUR -> "4"; case FIVE -> "5";
                case SIX -> "6"; case SEVEN -> "7"; case EIGHT -> "8"; case NINE -> "9";
                case TEN -> "10"; case JACK -> "J"; case QUEEN -> "Q"; case KING -> "K";
                case ACE -> "A";
            };
        }
    }

    private static final Card[] ALL = createAll();

    private final Suit suit;
    private final Rank rank;

    private Card(Suit suit, Rank rank) {
        this.suit = suit;
        this.rank = rank;
    }

    private static Card[] createAll() {
        Card[] all = new Card[52];
        for (Suit suit : Suit.values()) {
            for (Rank rank : Rank.values()) {
                all[id(rank, suit)] = new Card(suit, rank);
            }
        }
        return all;
    }

    private static int id(Rank rank, Suit suit) {
        return rank.ordinal() * 4 + suit.ordinal();
    }

    public static Card of(Suit suit, Rank rank) {
        return ALL[id(Objects.requireNonNull(rank, "rank"), Objects.requireNonNull(suit, "suit"))];
    }

    public static Card fromId(int id) {
        if (id < 0 || id >= ALL.length) {
            throw new IllegalArgumentException("id de carta fuera de rango: " + id);
        }
        return ALL[id];
    }

    public Suit getSuit() { return suit; }
    public Rank getRank() { return rank; }

    public int toId() { return id(rank, suit); }

    /** Nombre del archivo de imagen, p. ej. {@code AS.png}. */
    public String imageName() { return rank.symbol() + suit.code() + ".png"; }

    @Override
    public String toString() { return rank.symbol() + suit.code(); }

    @Override
    public boolean equals(Object o) {
        return o instanceof Card other && suit == other.suit && rank == other.rank;
    }

    @Override
    public int hashCode() { return toId(); }
}
