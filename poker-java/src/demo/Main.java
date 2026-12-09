package demo;

import engine.AiPolicy;
import engine.GameEngine;
import engine.GameListener;
import model.Player;

import java.util.List;
import java.util.Random;

/** Demo de consola: cuatro bots juegan varias manos sin UI ni red. */
public final class Main {
    public static void main(String[] args) {
        List<Player> players = List.of(
                new Player("Alice", 1000, true, 1),
                new Player("Bob", 1000, true, 2),
                new Player("Charlie", 1000, true, 3),
                new Player("Diana", 1000, true, 4));

        GameListener listener = new GameListener() {
            @Override
            public void onMessage(String message) { System.out.println(message); }
        };

        GameEngine engine = new GameEngine(players,
                new AiPolicy(new Random(7)), listener, 10, 20, new Random(42));
        engine.playHands(3);

        System.out.println("\nStacks finales:");
        for (Player player : players) {
            System.out.println("  " + player.getName() + ": " + player.getChips());
        }
    }
}
