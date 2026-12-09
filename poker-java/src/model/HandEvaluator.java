package model;

import java.util.ArrayList;
import java.util.List;
import java.util.Objects;

/**
 * Evaluador de manos Hold'em. Analiza 5..7 cartas directamente, sin generar
 * combinaciones: es O(n) y no crea objetos intermedios por combinación.
 */
public final class HandEvaluator {

    public enum HandCategory {
        HIGH_CARD, ONE_PAIR, TWO_PAIR, THREE_OF_A_KIND, STRAIGHT,
        FLUSH, FULL_HOUSE, FOUR_OF_A_KIND, STRAIGHT_FLUSH, ROYAL_FLUSH
    }

    /** Categoría + desempates ordenados por relevancia. */
    public static final class HandRank implements Comparable<HandRank> {
        private final HandCategory category;
        private final int[] tiebreakers;

        private HandRank(HandCategory category, int... tiebreakers) {
            this.category = category;
            this.tiebreakers = tiebreakers.clone();
        }

        public HandCategory getCategory() { return category; }
        public List<Integer> getTiebreakers() {
            List<Integer> result = new ArrayList<>(tiebreakers.length);
            for (int value : tiebreakers) result.add(value);
            return List.copyOf(result);
        }

        @Override
        public int compareTo(HandRank other) {
            int cmp = Integer.compare(category.ordinal(), other.category.ordinal());
            if (cmp != 0) return cmp;
            int n = Math.min(tiebreakers.length, other.tiebreakers.length);
            for (int i = 0; i < n; i++) {
                cmp = Integer.compare(tiebreakers[i], other.tiebreakers[i]);
                if (cmp != 0) return cmp;
            }
            return Integer.compare(tiebreakers.length, other.tiebreakers.length);
        }

        /** Puntuación numérica para logs (mayor es mejor). */
        public long score() {
            long score = category.ordinal();
            for (int value : tiebreakers) score = score * 15 + value;
            return score;
        }

        @Override
        public boolean equals(Object o) { return o instanceof HandRank other && compareTo(other) == 0; }

        @Override
        public int hashCode() { return Long.hashCode(score()); }

        @Override
        public String toString() {
            StringBuilder sb = new StringBuilder(category.name());
            if (tiebreakers.length > 0) {
                sb.append('[');
                for (int i = 0; i < tiebreakers.length; i++) {
                    if (i > 0) sb.append(',');
                    sb.append(rankName(tiebreakers[i]));
                }
                sb.append(']');
            }
            return sb.toString();
        }
    }

    private static final int MIN = 2;
    private static final int ACE = 14;
    private static final int SIZE = ACE + 1;

    private HandEvaluator() { }

    /** Alias conservado por compatibilidad. */
    public static HandRank evaluateBestHand(List<Card> cards) { return evaluate(cards); }

    public static HandRank evaluate(List<Card> cards) {
        if (cards == null || cards.size() < 5 || cards.size() > 7) {
            throw new IllegalArgumentException("Se requieren entre 5 y 7 cartas.");
        }

        int[] counts = new int[SIZE];
        boolean[][] bySuit = new boolean[4][SIZE];
        for (Card card : cards) {
            Objects.requireNonNull(card, "card");
            int value = card.getRank().value();
            counts[value]++;
            bySuit[card.getSuit().ordinal()][value] = true;
        }

        // 1. Escalera de color / Royal flush
        for (int suit = 0; suit < 4; suit++) {
            int high = highestStraight(bySuit[suit]);
            if (high > 0) {
                HandCategory category = high == ACE
                        ? HandCategory.ROYAL_FLUSH : HandCategory.STRAIGHT_FLUSH;
                return new HandRank(category, high);
            }
        }

        // 2. Póker
        int quad = highestWithCount(counts, 4);
        if (quad > 0) {
            return new HandRank(HandCategory.FOUR_OF_A_KIND, quad, topRanks(counts, 1, quad)[0]);
        }

        // 3. Full house (con dos tríos, el más alto es el trío)
        int[] trips = ranksWithAtLeast(counts, 3);
        int[] pairs = ranksWithAtLeast(counts, 2);
        if (trips.length > 0) {
            for (int pair : pairs) {
                if (pair != trips[0]) {
                    return new HandRank(HandCategory.FULL_HOUSE, trips[0], pair);
                }
            }
        }

        // 4. Color
        for (int suit = 0; suit < 4; suit++) {
            if (countSuit(bySuit[suit]) >= 5) {
                return new HandRank(HandCategory.FLUSH, topRanksBySuit(bySuit[suit], 5));
            }
        }

        // 5. Escalera
        int straightHigh = highestStraight(presence(counts));
        if (straightHigh > 0) {
            return new HandRank(HandCategory.STRAIGHT, straightHigh);
        }

        // 6. Trío
        if (trips.length > 0) {
            return new HandRank(HandCategory.THREE_OF_A_KIND,
                    concat(trips[0], topRanks(counts, 2, trips[0])));
        }

        // 7. Doble par
        if (pairs.length >= 2) {
            int first = pairs[0];
            int second = pairs[1];
            return new HandRank(HandCategory.TWO_PAIR,
                    concat(first, concat(second, topRanks(counts, 1, first, second))));
        }

        // 8. Pareja
        if (pairs.length == 1) {
            return new HandRank(HandCategory.ONE_PAIR,
                    concat(pairs[0], topRanks(counts, 3, pairs[0])));
        }

        // 9. Carta alta
        return new HandRank(HandCategory.HIGH_CARD, topRanks(counts, 5));
    }

    private static boolean[] presence(int[] counts) {
        boolean[] present = new boolean[SIZE];
        for (int value = MIN; value <= ACE; value++) {
            present[value] = counts[value] > 0;
        }
        return present;
    }

    /** Carta alta de la mejor escalera presente, o 0 si no hay escalera. */
    private static int highestStraight(boolean[] present) {
        // "high" es la carta alta; 14-10 cubre A-high y 6 cubre 6-5-4-3-2.
        for (int high = ACE; high >= 6; high--) {
            boolean ok = true;
            for (int offset = 0; offset < 5; offset++) {
                if (!present[high - offset]) { ok = false; break; }
            }
            if (ok) return high;
        }
        // Rueda A-2-3-4-5: la carta alta de la escalera es 5.
        if (present[ACE] && present[5] && present[4] && present[3] && present[2]) return 5;
        return 0;
    }

    private static int highestWithCount(int[] counts, int n) {
        for (int value = ACE; value >= MIN; value--) {
            if (counts[value] == n) return value;
        }
        return 0;
    }

    /** Rangos con al menos n cartas, de mayor a menor. */
    private static int[] ranksWithAtLeast(int[] counts, int n) {
        int[] tmp = new int[SIZE];
        int size = 0;
        for (int value = ACE; value >= MIN; value--) {
            if (counts[value] >= n) tmp[size++] = value;
        }
        return trim(tmp, size);
    }

    private static int countSuit(boolean[] suitRanks) {
        int count = 0;
        for (int value = MIN; value <= ACE; value++) {
            if (suitRanks[value]) count++;
        }
        return count;
    }

    private static int[] topRanksBySuit(boolean[] suitRanks, int n) {
        int[] out = new int[n];
        int size = 0;
        for (int value = ACE; value >= MIN && size < n; value--) {
            if (suitRanks[value]) out[size++] = value;
        }
        return trim(out, size);
    }

    /** Los n rangos más altos presentes, excluyendo los indicados. */
    private static int[] topRanks(int[] counts, int n, int... excluded) {
        int[] out = new int[n];
        int size = 0;
        for (int value = ACE; value >= MIN && size < n; value--) {
            if (counts[value] == 0) continue;
            boolean skip = false;
            for (int excludedValue : excluded) {
                if (excludedValue == value) { skip = true; break; }
            }
            if (!skip) out[size++] = value;
        }
        return trim(out, size);
    }

    private static int[] concat(int head, int[] tail) {
        int[] out = new int[tail.length + 1];
        out[0] = head;
        System.arraycopy(tail, 0, out, 1, tail.length);
        return out;
    }

    private static int[] trim(int[] values, int size) {
        int[] out = new int[size];
        System.arraycopy(values, 0, out, 0, size);
        return out;
    }

    private static String rankName(int value) {
        return switch (value) {
            case 14 -> "A";
            case 13 -> "K";
            case 12 -> "Q";
            case 11 -> "J";
            case 10 -> "T";
            default -> String.valueOf(value);
        };
    }
}
