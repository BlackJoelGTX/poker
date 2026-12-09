package model;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Objects;
import java.util.Random;

/** Mazo estándar de 52 cartas con cursor de extracción. */
public final class Deck {
    private final Random random;
    private final List<Card> cards = new ArrayList<>(52);
    private int cursor;

    public Deck() { this(new Random()); }

    /** Constructor con semilla: permite reproducir manos en tests. */
    public Deck(Random random) {
        this.random = Objects.requireNonNull(random, "random");
        reset();
    }

    /** Reconstruye el mazo completo, lo baraja y lo deja listo para repartir. */
    public final void reset() {
        cards.clear();
        for (Card.Suit suit : Card.Suit.values()) {
            for (Card.Rank rank : Card.Rank.values()) {
                cards.add(Card.of(suit, rank));
            }
        }
        shuffle();
    }

    /** Baraja el mazo completo y reinicia el cursor. */
    public void shuffle() {
        Collections.shuffle(cards, random);
        cursor = 0;
    }

    public Card deal() {
        if (cursor >= cards.size()) {
            throw new IllegalStateException("No quedan cartas en el mazo.");
        }
        return cards.get(cursor++);
    }

    public Card dealCard() { return deal(); }

    /** Quema (descarta) la carta superior. */
    public void burn() { deal(); }

    public int remaining() { return cards.size() - cursor; }
    public int remainingCards() { return remaining(); }

    public List<Card> dealtCards() { return List.copyOf(cards.subList(0, cursor)); }
    public List<Card> undealtCards() { return List.copyOf(cards.subList(cursor, cards.size())); }
}
