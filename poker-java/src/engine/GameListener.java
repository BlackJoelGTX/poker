package engine;

import model.Card;
import model.HandEvaluator;
import model.Player;

import java.util.List;
import java.util.Map;

/**
 * Eventos emitidos por el motor. Así la lógica no depende de Swing, JavaFX
 * ni de los sockets: cada capa decide qué hacer con la información.
 */
public interface GameListener {
    /** Nueva mano: se entregan la lista de jugadores y sus estados iniciales. */
    default void onHandStart(List<Player> players) { }

    default void onMessage(String message) { }

    /** Carta privada entregada a un jugador (índice 0 u 1). */
    default void onHoleCard(Player player, Card card, int index) { }

    /** Se envía sólo al jugador dueño de esas cartas (compatibilidad). */
    default void onHoleCards(Player player, Card first, Card second) { }

    /** Carta pública que acaba de caer al tablero. */
    default void onCommunityCard(Card card, int index, List<Card> board) { }

    /** Tablero completo acumulado hasta el momento (compatibilidad). */
    default void onCommunityCards(List<Card> board) { }

    default void onAction(Player player, String action) { }

    default void onPotChanged(int pot) { }

    default void onShowdown(Map<Player, HandEvaluator.HandRank> ranks,
                            List<Player> winners,
                            Map<Player, Integer> payouts) { }
}
