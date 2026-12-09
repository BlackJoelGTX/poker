package model;

import java.util.ArrayList;
import java.util.List;
import java.util.Objects;

/**
 * Estado de un jugador. La validez de la apuesta (mínimos, tope, botes)
 * la decide {@code engine.GameEngine}; aquí sólo hay operaciones atómicas.
 */
public final class Player {
    private final String name;
    private int chips;
    private final List<Card> holeCards = new ArrayList<>(2);
    private boolean folded;
    private boolean allIn;
    private int currentBet;      // apuesta en la ronda actual
    private int totalCommitted;  // total aportado en la mano (para botes laterales)
    private boolean dealer;
    private boolean smallBlind;
    private boolean bigBlind;
    private final boolean ai;
    private int seat;

    public Player(String name, int chips) { this(name, chips, false, -1); }

    public Player(String name, int chips, boolean ai, int seat) {
        this.name = Objects.requireNonNull(name, "name").trim();
        if (this.name.isEmpty()) throw new IllegalArgumentException("El nombre no puede estar vacío.");
        if (chips < 0) throw new IllegalArgumentException("Las fichas no pueden ser negativas.");
        this.chips = chips;
        this.ai = ai;
        this.seat = seat;
    }

    public String getName() { return name; }
    public int getChips() { return chips; }
    public List<Card> getHoleCards() { return List.copyOf(holeCards); }
    public List<Card> getHand() { return getHoleCards(); }
    public boolean isFolded() { return folded; }
    public boolean isAllIn() { return allIn; }
    public int getCurrentBet() { return currentBet; }
    public int getTotalCommitted() { return totalCommitted; }
    public boolean isDealer() { return dealer; }
    public boolean isSmallBlind() { return smallBlind; }
    public boolean isBigBlind() { return bigBlind; }
    public boolean isAI() { return ai; }
    public int getSeat() { return seat; }
    public void setSeat(int seat) { this.seat = seat; }

    public void setDealer(boolean dealer) { this.dealer = dealer; }
    public void setSmallBlind(boolean smallBlind) { this.smallBlind = smallBlind; }
    public void setBigBlind(boolean bigBlind) { this.bigBlind = bigBlind; }

    public void addCard(Card card) {
        if (holeCards.size() >= 2) {
            throw new IllegalStateException("Hold'em: máximo 2 cartas privadas.");
        }
        holeCards.add(Objects.requireNonNull(card, "card"));
    }

    public void receiveCard(Card card) { addCard(card); }

    public void clearHand() { holeCards.clear(); }

    /** Reinicia la apuesta de ronda sin tocar el total aportado. */
    public void resetCurrentBet() { currentBet = 0; }

    public void resetForNewHand() {
        holeCards.clear();
        folded = false;
        allIn = false;
        currentBet = 0;
        totalCommitted = 0;
        dealer = false;
        smallBlind = false;
        bigBlind = false;
    }

    /** Mueve fichas del stack a la apuesta. Devuelve lo realmente aportado. */
    public int commit(int amount) {
        if (amount <= 0) return 0;
        int paid = Math.min(amount, chips);
        chips -= paid;
        currentBet += paid;
        totalCommitted += paid;
        if (chips == 0) allIn = true;
        return paid;
    }

    public int postBlind(int amount) { return commit(amount); }

    /** Iguala la apuesta objetivo de la ronda. */
    public int call(int targetBet) { return commit(Math.max(0, targetBet - currentBet)); }

    /** Apuesta/iguala hasta {@code targetBet}. */
    public int raiseTo(int targetBet) { return commit(Math.max(0, targetBet - currentBet)); }

    public int bet(int amount) { return commit(amount); }

    public int goAllIn() { return commit(chips); }

    public void fold() { folded = true; }

    public void check() { /* sin efecto */ }

    public void collect(int amount) {
        if (amount > 0) chips += amount;
    }

    public void collectWinnings(int amount) { collect(amount); }

    public boolean canAct() { return !folded && !allIn && chips > 0; }
    public boolean isInHand() { return !folded; }

    @Override
    public String toString() {
        return String.format("%s(chips=%d, bet=%d, folded=%s, allIn=%s)",
                name, chips, currentBet, folded, allIn);
    }
}
