package engine;

import model.Card;
import model.HandEvaluator;
import model.Player;

import java.util.ArrayList;
import java.util.List;
import java.util.Objects;
import java.util.Random;

/** Política de IA sencilla: estima fuerza de mano y decide con algo de aleatoriedad. */
public final class AiPolicy implements ActionProvider {
    private final Random random;

    public AiPolicy() { this(new Random()); }

    public AiPolicy(Random random) { this.random = Objects.requireNonNull(random, "random"); }

    @Override
    public String requestAction(Player player, List<Card> board, int toCall, int currentBet, int round) {
        double strength = strength(player, board);

        if (toCall == 0) {
            if (strength > 0.62 && random.nextDouble() < 0.55) {
                int target = currentBet + Math.max(1, (int) (10 + 14 * strength));
                return "RAISE " + target;
            }
            return "CHECK";
        }

        if (strength > 0.72 && random.nextDouble() < 0.25 && player.getChips() > toCall * 2) {
            int target = currentBet + Math.max(1, toCall + (int) (12 * strength));
            return "RAISE " + target;
        }

        double tolerance = 0.28 + strength * 0.55;
        if (toCall <= player.getChips() * tolerance && random.nextDouble() < 0.82) {
            return "CALL";
        }
        if (random.nextDouble() < 0.05 && player.getChips() > toCall * 3) {
            return "ALL-IN";
        }
        return "FOLD";
    }

    /** 0..1: estimación burda usando cartas privadas y, si existe, el board. */
    private double strength(Player player, List<Card> board) {
        List<Card> hole = player.getHoleCards();
        if (hole.size() < 2) return 0.4;

        double score = 0.0;
        if (hole.get(0).getRank() == hole.get(1).getRank()) score += 0.45;
        score += Math.max(0, hole.get(0).getRank().value() - 7) * 0.025;
        score += Math.max(0, hole.get(1).getRank().value() - 7) * 0.025;
        if (hole.get(0).getSuit() == hole.get(1).getSuit()) score += 0.07;
        if (Math.abs(hole.get(0).getRank().value() - hole.get(1).getRank().value()) <= 4) score += 0.05;

        if (board != null && board.size() >= 3) {
            List<Card> all = new ArrayList<>(hole);
            all.addAll(board);
            score += HandEvaluator.evaluate(all).getCategory().ordinal() * 0.09;
        }
        return Math.min(1.0, score);
    }
}
