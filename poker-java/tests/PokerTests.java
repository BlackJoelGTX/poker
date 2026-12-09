import engine.AiPolicy;
import engine.GameEngine;
import engine.GameListener;
import model.Card;
import model.Deck;
import model.HandEvaluator;
import model.HandEvaluator.HandCategory;
import model.HandEvaluator.HandRank;
import model.Player;

import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Random;
import java.util.Set;

/** Tests sin dependencias: se ejecutan con RunTests.bat. */
public final class PokerTests {
    private static int passed;
    private static int failed;

    public static void main(String[] args) {
        cardIdentity();
        deckIntegrity();
        handCategories();
        tiebreakers();
        straightEdgeCases();
        dealerEvents();
        chipConservation();

        System.out.printf("%nResultado: %d correctos, %d fallidos%n", passed, failed);
        if (failed > 0) System.exit(1);
    }

    private static void cardIdentity() {
        Card aceOfSpades = Card.of(Card.Suit.SPADES, Card.Rank.ACE);
        eq("id carta", 51, aceOfSpades.toId());
        eq("fromId", aceOfSpades, Card.fromId(51));
        eq("nombre imagen", "AS.png", aceOfSpades.imageName());
        eq("toString", "AS", aceOfSpades.toString());
    }

    private static void deckIntegrity() {
        Deck deck = new Deck(new Random(1));
        Set<Integer> ids = new HashSet<>();
        for (int i = 0; i < 52; i++) ids.add(deck.deal().toId());
        eq("52 cartas distintas", 52, ids.size());
        eq("mazo vacío", 0, deck.remaining());
        deck.reset();
        eq("reset", 52, deck.remaining());
        deck.deal();
        deck.burn();
        eq("quemar y repartir", 50, deck.remaining());
        eq("histórico", 2, deck.dealtCards().size());
    }

    private static void handCategories() {
        category("royal flush", "AS KS QS JS TS", HandCategory.ROYAL_FLUSH, 14);
        category("straight flush", "9S 8S 7S 6S 5S", HandCategory.STRAIGHT_FLUSH, 9);
        category("straight flush rueda", "AS 2S 3S 4S 5S", HandCategory.STRAIGHT_FLUSH, 5);
        category("póker", "AH AD AC AS KH", HandCategory.FOUR_OF_A_KIND, 14);
        category("full house", "AH AD AC KH KD", HandCategory.FULL_HOUSE, 14);
        category("color", "AH JH 9H 4H 2H 8C 3D", HandCategory.FLUSH, 14);
        category("escalera", "AS KH QH JH TH 2C 3D", HandCategory.STRAIGHT, 14);
        category("escalera rueda", "AH 2D 3C 4S 5H 9C KD", HandCategory.STRAIGHT, 5);
        category("trío", "7H 7D 7C KS 2H 9D 3C", HandCategory.THREE_OF_A_KIND, 7);
        category("doble par", "AH AD KH KD 2C 9D 3C", HandCategory.TWO_PAIR, 14);
        category("pareja", "2H 2D AH KS QH 9D 3C", HandCategory.ONE_PAIR, 2);
        category("carta alta", "AH KD 9C 7S 5H 2D 3C", HandCategory.HIGH_CARD, 14);
    }

    private static void tiebreakers() {
        eq("color: top 5", List.of(14, 11, 9, 4, 2),
                HandEvaluator.evaluate(cards("AH JH 9H 4H 2H 8C 3D")).getTiebreakers());
        eq("full house: trío y par", List.of(14, 13),
                HandEvaluator.evaluate(cards("AH AD AC KH KD")).getTiebreakers());
        eq("doble par + kicker", List.of(14, 13, 9),
                HandEvaluator.evaluate(cards("AH AD KH KD 2C 9D 3C")).getTiebreakers());
        eq("pareja + kickers", List.of(2, 14, 13, 12),
                HandEvaluator.evaluate(cards("2H 2D AH KS QH 9D 3C")).getTiebreakers());

        HandRank aces = HandEvaluator.evaluate(cards("AH AD 9C 8D 2H 7S 3C"));
        HandRank kings = HandEvaluator.evaluate(cards("KH KD 9C 8D 2H 7S 3C"));
        check("pareja de ases gana a pareja de reyes", aces.compareTo(kings) > 0);
        check("equals entre manos iguales",
                HandEvaluator.evaluate(cards("AH AD 9C 8D 2H 7S 3C")).equals(aces));
    }

    private static void straightEdgeCases() {
        // A-K-5-4-3 NO es escalera (falta el 2 para la rueda).
        HandRank invalid = HandEvaluator.evaluate(cards("AS KH 5D 4C 3S 9H 7D"));
        eq("A K 5 4 3 no es escalera", HandCategory.HIGH_CARD, invalid.getCategory());

        HandRank wheel = HandEvaluator.evaluate(cards("AS 2D 3C 4S 5H 9C KD"));
        HandRank sixHigh = HandEvaluator.evaluate(cards("6S 2D 3C 4S 5H 9C KD"));
        eq("rueda alta=5", 5, wheel.getTiebreakers().get(0));
        check("6-alta gana a rueda", sixHigh.compareTo(wheel) > 0);
    }

    private static void dealerEvents() {
        List<Player> players = new ArrayList<>();
        for (int i = 0; i < 4; i++) players.add(new Player("D" + i, 1000, true, i));

        int[] holes = new int[2];
        int[] board = new int[5];
        GameListener counting = new GameListener() {
            @Override
            public void onHoleCard(Player player, Card card, int index) { holes[index]++; }

            @Override
            public void onCommunityCard(Card card, int index, List<Card> accumulated) {
                board[index]++;
            }
        };

        new GameEngine(players, new AiPolicy(new Random(5)), counting,
                10, 20, new Random(6)).playHand();

        eq("eventos carta privada 1", 4, holes[0]);
        eq("eventos carta privada 2", 4, holes[1]);
        for (int i = 0; i < 5; i++) {
            eq("evento tablero " + i, 1, board[i]);
        }
    }

    private static void chipConservation() {
        List<Player> players = new ArrayList<>();
        for (int i = 0; i < 4; i++) players.add(new Player("P" + i, 1000, true, i));

        GameListener silent = new GameListener() { };
        GameEngine engine = new GameEngine(players,
                new AiPolicy(new Random(11)), silent, 10, 20, new Random(23));

        engine.playHands(30);
        int total = players.stream().mapToInt(Player::getChips).sum();
        eq("conservación de fichas", 4000, total);
        eq("pozo vacío al terminar", 0, engine.getPot());
        for (Player player : players) {
            check("fichas no negativas: " + player.getName(), player.getChips() >= 0);
        }
    }

    private static void category(String label, String hand, HandCategory expected, int high) {
        HandRank rank = HandEvaluator.evaluate(cards(hand));
        eq(label + " categoría", expected, rank.getCategory());
        eq(label + " carta alta", high, rank.getTiebreakers().get(0));
    }

    private static List<Card> cards(String spec) {
        List<Card> result = new ArrayList<>();
        for (String token : spec.trim().split("\\s+")) {
            char rankChar = token.charAt(0);
            char suitChar = token.charAt(1);
            Card.Rank rank = switch (rankChar) {
                case 'A' -> Card.Rank.ACE;
                case 'K' -> Card.Rank.KING;
                case 'Q' -> Card.Rank.QUEEN;
                case 'J' -> Card.Rank.JACK;
                case 'T' -> Card.Rank.TEN;
                default -> Card.Rank.values()[rankChar - '2'];
            };
            Card.Suit suit = switch (suitChar) {
                case 'C' -> Card.Suit.CLUBS;
                case 'D' -> Card.Suit.DIAMONDS;
                case 'H' -> Card.Suit.HEARTS;
                case 'S' -> Card.Suit.SPADES;
                default -> throw new IllegalArgumentException("Palo desconocido: " + suitChar);
            };
            result.add(Card.of(suit, rank));
        }
        return result;
    }

    private static void check(String label, boolean condition) {
        if (condition) {
            passed++;
        } else {
            failed++;
            System.out.println("FALLO: " + label);
        }
    }

    private static void eq(String label, Object expected, Object actual) {
        if (expected.equals(actual)) {
            passed++;
        } else {
            failed++;
            System.out.println("FALLO: " + label + " -> esperado " + expected + ", obtenido " + actual);
        }
    }
}
