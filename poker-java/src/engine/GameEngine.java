package engine;

import model.Card;
import model.Deck;
import model.HandEvaluator;
import model.HandEvaluator.HandRank;
import model.Player;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Objects;
import java.util.Random;
import java.util.Set;
import java.util.TreeSet;

/**
 * Motor de una mano de Texas Hold'em: ciegas, cuatro rondas de apuestas,
 * botes laterales y showdown. No depende de ninguna tecnología de interfaz.
 */
public final class GameEngine {
    private static final int ROUNDS = 4;
    private static final String[] ROUND_NAMES = {"preflop", "flop", "turn", "river"};

    private final List<Player> players;
    private final Deck deck;
    private final ActionProvider actions;
    private final GameListener listener;
    private final int smallBlind;
    private final int bigBlind;

    private int dealerButton;
    private int pot;
    private int currentBet;
    private int minimumRaise;
    private final List<Card> board = new ArrayList<>(5);

    public GameEngine(List<Player> players, ActionProvider actions, GameListener listener,
                      int smallBlind, int bigBlind, Random random) {
        if (players == null || players.size() < 2) {
            throw new IllegalArgumentException("Se requieren al menos 2 jugadores.");
        }
        if (smallBlind <= 0 || bigBlind <= smallBlind) {
            throw new IllegalArgumentException("Ciegas inválidas.");
        }
        this.players = List.copyOf(players);
        this.actions = Objects.requireNonNull(actions, "actions");
        this.listener = Objects.requireNonNull(listener, "listener");
        this.smallBlind = smallBlind;
        this.bigBlind = bigBlind;
        this.deck = new Deck(random == null ? new Random() : random);
    }

    public List<Player> getPlayers() { return players; }
    public List<Card> getBoard() { return List.copyOf(board); }
    public int getPot() { return pot; }
    public int getDealerButton() { return dealerButton; }

    /** Juega una mano completa y mueve el botón del dealer. */
    public void playHand() {
        startHand();
        postBlinds();
        dealHoleCards();

        for (int round = 0; round < ROUNDS; round++) {
            if (countInHand() < 2) break;
            if (round > 0) {
                resetRoundBets();
                currentBet = 0;
                minimumRaise = bigBlind;
            }
            runBettingRound(round);
            if (countInHand() < 2) break;
            if (round < ROUNDS - 1) dealCommunity(round == 0 ? 3 : 1);
        }

        showdown();
        dealerButton = (dealerButton + 1) % players.size();
    }

    public void playHands(int count) {
        for (int i = 0; i < count; i++) playHand();
    }

    private void startHand() {
        board.clear();
        pot = 0;
        currentBet = 0;
        minimumRaise = bigBlind;
        deck.reset();

        for (Player player : players) {
            player.resetForNewHand();
            player.setDealer(false);
            player.setSmallBlind(false);
            player.setBigBlind(false);
        }

        int dealer = dealerButton % players.size();
        int small = blindIndex(0);
        int big = blindIndex(1);
        players.get(dealer).setDealer(true);
        players.get(small).setSmallBlind(true);
        players.get(big).setBigBlind(true);
        listener.onHandStart(List.copyOf(players));
        listener.onMessage(String.format("--- Mano nueva | dealer: %s | SB: %s | BB: %s ---",
                players.get(dealer).getName(),
                players.get(small).getName(),
                players.get(big).getName()));
    }

    /** 0 = pequeña ciega, 1 = gran ciega. En heads-up el dealer es la SB. */
    private int blindIndex(int offset) {
        int dealer = dealerButton % players.size();
        return players.size() == 2 ? (dealer + offset) % players.size()
                                   : (dealer + 1 + offset) % players.size();
    }

    private void postBlinds() {
        int small = blindIndex(0);
        int big = blindIndex(1);
        int postedSmall = commit(players.get(small), smallBlind);
        int postedBig = commit(players.get(big), bigBlind);
        listener.onMessage(String.format("Ciegas: %s %d, %s %d",
                players.get(small).getName(), postedSmall,
                players.get(big).getName(), postedBig));
    }

    private void dealHoleCards() {
        // Una pasada por jugador en cada ronda, como en el reparto real.
        for (int i = 0; i < 2; i++) {
            for (Player player : players) {
                Card card = deck.deal();
                player.addCard(card);
                listener.onHoleCard(player, card, i);
            }
        }
        for (Player player : players) {
            List<Card> hole = player.getHoleCards();
            listener.onHoleCards(player, hole.get(0), hole.get(1));
        }
    }

    private void dealCommunity(int count) {
        deck.burn();
        for (int i = 0; i < count; i++) {
            Card card = deck.deal();
            board.add(card);
            listener.onCommunityCard(card, board.size() - 1, List.copyOf(board));
        }
        String street = count == 3 ? "flop" : board.size() == 4 ? "turn" : "river";
        listener.onCommunityCards(List.copyOf(board));
        listener.onMessage(street + ": " + board);
    }

    private void resetRoundBets() {
        for (Player player : players) player.resetCurrentBet();
    }

    private int countInHand() {
        int count = 0;
        for (Player player : players) if (!player.isFolded()) count++;
        return count;
    }

    private void runBettingRound(int round) {
        int total = players.size();
        int start = round == 0 ? firstToActPreflop() : blindIndex(0);

        boolean[] acted = new boolean[total];
        int guardLimit = total * 12;
        for (int guard = 0; guard < guardLimit; guard++) {
            if (!hasPendingAction(acted)) break;

            for (int step = 0; step < total && hasPendingAction(acted); step++) {
                int index = (start + step) % total;
                Player player = players.get(index);
                if (!player.canAct()) continue;
                int toCall = currentBet - player.getCurrentBet();
                if (acted[index] && toCall == 0) continue;

                String decision = actions.requestAction(player, List.copyOf(board), toCall, currentBet, round);
                String normalized = apply(player, decision, toCall);
                acted[index] = true;
                listener.onAction(player, normalized);
                listener.onMessage(ROUND_NAMES[round] + ": " + player.getName() + " -> " + normalized);

                if (isAggressive(normalized)) Arrays.fill(acted, false);
                if (countInHand() < 2) return;
            }
        }
    }

    private int firstToActPreflop() {
        int dealer = dealerButton % players.size();
        return players.size() == 2 ? dealer : (dealer + 3) % players.size(); // UTG
    }

    private boolean hasPendingAction(boolean[] acted) {
        for (int i = 0; i < players.size(); i++) {
            Player player = players.get(i);
            if (player.canAct() && (!acted[i] || player.getCurrentBet() < currentBet)) return true;
        }
        return false;
    }

    /** Aplica la acción y devuelve una descripción normalizada para los logs. */
    private String apply(Player player, String raw, int toCall) {
        String action = raw == null ? "CHECK" : raw.trim().toUpperCase(Locale.ROOT);

        if (action.startsWith("FOLD")) {
            player.fold();
            return "FOLD";
        }
        if (action.startsWith("ALL") || action.equals("ALLIN")) {
            int paid = commit(player, player.getChips());
            return paid > 0 ? "ALL-IN " + paid : "CHECK";
        }
        if (action.startsWith("RAISE") || action.startsWith("BET")) {
            int previousBet = currentBet;
            int target = Math.max(parseAmount(action, currentBet + minimumRaise),
                                  currentBet + minimumRaise);
            int paid = commit(player, target - player.getCurrentBet());
            if (paid == 0) return toCall > 0 ? call(player) : "CHECK";
            minimumRaise = Math.max(1, currentBet - previousBet);
            return "RAISE " + currentBet + (player.isAllIn() ? " (ALL-IN)" : "");
        }
        if (action.startsWith("CHECK")) {
            return toCall > 0 ? call(player) : "CHECK";
        }
        return call(player); // CALL por defecto
    }

    private String call(Player player) {
        int before = player.getCurrentBet();
        int paid = commit(player, currentBet - before);
        if (paid < currentBet - before) return "ALL-IN " + paid;
        return paid == 0 ? "CHECK" : "CALL " + paid;
    }

    private int commit(Player player, int amount) {
        int paid = player.commit(amount);
        if (paid > 0) {
            pot += paid;
            listener.onPotChanged(pot);
        }
        if (player.getCurrentBet() > currentBet) currentBet = player.getCurrentBet();
        return paid;
    }

    private static int parseAmount(String action, int fallback) {
        String[] parts = action.trim().split("\\s+");
        if (parts.length < 2) return fallback;
        try {
            return Math.max(0, Integer.parseInt(parts[1]));
        } catch (NumberFormatException e) {
            return fallback;
        }
    }

    private static boolean isAggressive(String normalized) {
        return normalized.startsWith("RAISE") || normalized.startsWith("ALL-IN");
    }

    private void showdown() {
        List<Player> contenders = new ArrayList<>();
        for (Player player : players) {
            if (!player.isFolded()) contenders.add(player);
        }

        if (contenders.size() == 1) {
            Player winner = contenders.get(0);
            winner.collect(pot);
            listener.onMessage(winner.getName() + " gana " + pot + " (todos se retiraron)");
            listener.onShowdown(Map.of(), List.of(winner), Map.of(winner, pot));
            pot = 0;
            return;
        }

        Map<Player, HandRank> ranks = new LinkedHashMap<>();
        for (Player player : contenders) {
            List<Card> all = new ArrayList<>(player.getHoleCards());
            all.addAll(board);
            ranks.put(player, HandEvaluator.evaluate(all));
            listener.onMessage(player.getName() + " -> " + ranks.get(player));
        }

        Map<Player, Integer> payouts = new LinkedHashMap<>();
        Set<Player> allWinners = new LinkedHashSet<>();
        int[] levels = contributionLevels();
        int previous = 0;
        for (int level : levels) {
            int slice = 0;
            for (Player player : players) {
                int committed = player.getTotalCommitted();
                if (committed > previous) slice += Math.min(committed, level) - previous;
            }
            List<Player> eligible = new ArrayList<>();
            for (Player player : contenders) {
                if (player.getTotalCommitted() >= level) eligible.add(player);
            }
            if (slice > 0 && !eligible.isEmpty()) {
                award(slice, eligible, ranks, payouts, allWinners);
            }
            previous = level;
        }
        pot = 0;
        listener.onShowdown(ranks, List.copyOf(allWinners), payouts);
    }

    private int[] contributionLevels() {
        TreeSet<Integer> levels = new TreeSet<>();
        for (Player player : players) {
            if (player.getTotalCommitted() > 0) levels.add(player.getTotalCommitted());
        }
        int[] result = new int[levels.size()];
        int index = 0;
        for (int level : levels) result[index++] = level;
        return result;
    }

    private void award(int amount, List<Player> eligible, Map<Player, HandRank> ranks,
                       Map<Player, Integer> payouts, Set<Player> allWinners) {
        HandRank best = null;
        for (Player player : eligible) {
            HandRank rank = ranks.get(player);
            if (best == null || rank.compareTo(best) > 0) best = rank;
        }

        List<Player> winners = new ArrayList<>();
        for (Player player : eligible) {
            if (ranks.get(player).compareTo(best) == 0) winners.add(player);
        }

        int share = amount / winners.size();
        int remainder = amount % winners.size();
        for (int i = 0; i < winners.size(); i++) {
            int prize = share + (i < remainder ? 1 : 0); // sobrante al primero
            winners.get(i).collect(prize);
            payouts.merge(winners.get(i), prize, Integer::sum);
        }
        allWinners.addAll(winners);

        String names = String.join(", ", winners.stream().map(Player::getName).toList());
        listener.onMessage("Pozo " + amount + " -> " + names + " (" + best + ")");
    }
}
