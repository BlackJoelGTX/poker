package engine;

import model.Card;
import model.Player;

import java.util.List;

/** Obtiene la acción de un jugador: el servidor para humanos, {@link AiPolicy} para bots. */
public interface ActionProvider {
    /**
     * @return una de {@code FOLD}, {@code CHECK}, {@code CALL},
     *         {@code RAISE <apuestaTotal>} o {@code ALL-IN}
     */
    String requestAction(Player player, List<Card> board, int toCall, int currentBet, int round);
}
