package client;

import javafx.animation.FadeTransition;
import javafx.animation.ScaleTransition;
import javafx.geometry.Pos;
import javafx.scene.Node;
import javafx.scene.control.Label;
import javafx.scene.control.ProgressBar;
import javafx.scene.layout.HBox;
import javafx.scene.layout.StackPane;
import javafx.scene.layout.VBox;
import javafx.util.Duration;

/** Panel de un jugador alrededor de la mesa, con reloj de turno. */
final class SeatView extends VBox {
    static final double WIDTH = 132;
    static final double HEIGHT = 118;
    static final double CARD_WIDTH = 30;

    private final Label nameLabel;
    private final Label chipsLabel;
    private final Label betLabel;
    private final Label badgeLabel;
    private final Label timerLabel;
    private final ProgressBar timerBar;
    private final VBox timerBox;
    private final HBox cardsBox;
    private final String playerName;
    private final boolean[] holeDealt = new boolean[2];
    private final Node[] cardNodes = new Node[2];

    private int chips;
    private boolean dealer;
    private boolean smallBlind;
    private boolean bigBlind;

    SeatView(String name, boolean hero, boolean ai) {
        this.playerName = name;
        setPrefSize(WIDTH, HEIGHT);
        setAlignment(Pos.CENTER);
        setSpacing(3);
        getStyleClass().add("seat");
        if (hero) getStyleClass().add("seat-hero");
        if (ai) getStyleClass().add("seat-ai");

        Label avatar = new Label(initials(name));
        avatar.getStyleClass().add("seat-avatar");
        if (hero) avatar.getStyleClass().add("avatar-hero");
        if (ai) avatar.getStyleClass().add("avatar-ai");

        nameLabel = new Label(name + (ai ? "  · BOT" : ""));
        nameLabel.getStyleClass().add("seat-name");
        HBox identity = new HBox(6, avatar, nameLabel);
        identity.setAlignment(Pos.CENTER);

        chipsLabel = new Label("◉ 0");
        chipsLabel.getStyleClass().add("seat-chips");

        betLabel = new Label("");
        betLabel.getStyleClass().add("seat-bet");
        betLabel.setVisible(false);

        badgeLabel = new Label("");
        badgeLabel.getStyleClass().add("seat-badge");
        badgeLabel.setVisible(false);

        StackPane top = new StackPane(betLabel, badgeLabel);
        top.setAlignment(Pos.CENTER);
        StackPane.setAlignment(betLabel, Pos.CENTER_LEFT);
        StackPane.setAlignment(badgeLabel, Pos.CENTER_RIGHT);
        top.setPrefHeight(18);

        cardsBox = new HBox(3);
        cardsBox.setAlignment(Pos.CENTER);
        cardNodes[0] = CardView.back(CARD_WIDTH);
        cardNodes[1] = CardView.back(CARD_WIDTH);
        cardsBox.getChildren().addAll(cardNodes[0], cardNodes[1]);

        timerLabel = new Label("");
        timerLabel.getStyleClass().add("seat-timer");
        timerBar = new ProgressBar(1);
        timerBar.getStyleClass().add("seat-timer-bar");
        timerBar.setPrefWidth(WIDTH - 24);
        timerBox = new VBox(1, timerLabel, timerBar);
        timerBox.setAlignment(Pos.CENTER);
        timerBox.setVisible(false);
        timerBox.setManaged(false);

        getChildren().addAll(top, identity, cardsBox, chipsLabel, timerBox);
    }

    private static String initials(String name) {
        String[] parts = name.replaceAll("[^a-zA-Z0-9 ]", "").trim().split("\\s+");
        if (parts.length == 0 || parts[0].isEmpty()) return "?";
        StringBuilder result = new StringBuilder();
        result.append(Character.toUpperCase(parts[0].charAt(0)));
        if (parts.length > 1) result.append(Character.toUpperCase(parts[1].charAt(0)));
        return result.toString();
    }

    String getPlayerName() { return playerName; }
    int getChips() { return chips; }
    boolean isDealer() { return dealer; }
    boolean isSmallBlind() { return smallBlind; }
    boolean isBigBlind() { return bigBlind; }

    void update(int chips, boolean dealer, boolean smallBlind, boolean bigBlind,
                int bet, boolean folded, boolean allIn) {
        this.chips = chips;
        this.dealer = dealer;
        this.smallBlind = smallBlind;
        this.bigBlind = bigBlind;
        chipsLabel.setText("◉ " + chips);
        StringBuilder badge = new StringBuilder();
        if (dealer) badge.append("D ");
        if (smallBlind) badge.append("SB ");
        if (bigBlind) badge.append("BB ");
        badgeLabel.setText(badge.toString().trim());
        badgeLabel.setVisible(!badge.isEmpty());

        if (bet > 0) {
            betLabel.setText("◉ " + bet);
            betLabel.setVisible(true);
        } else {
            betLabel.setVisible(false);
        }
        setFolded(folded);
        setAllIn(allIn);
    }

    Node getCardNode(int index) { return cardNodes[index]; }

    boolean hasHoleCards() { return holeDealt[0] && holeDealt[1]; }

    void setHoleCard(int index, int cardId) {
        if (index < 0 || index > 1 || cardId < 0) return;
        Node front = CardView.front(cardId, CARD_WIDTH);
        cardNodes[index] = front;
        cardsBox.getChildren().set(index, front);
        holeDealt[index] = true;
    }

    void setHoleCards(int first, int second) {
        setHoleCard(0, first);
        setHoleCard(1, second);
    }

    /** Revela las cartas con un giro para el showdown. */
    void revealHoleCards(int first, int second) {
        setHoleCards(first, second);
        for (Node card : cardNodes) {
            ScaleTransition flip = new ScaleTransition(Duration.millis(240), card);
            flip.setFromX(0.05);
            flip.setToX(1);
            FadeTransition fade = new FadeTransition(Duration.millis(240), card);
            fade.setFromValue(0.2);
            fade.setToValue(1);
            new javafx.animation.ParallelTransition(flip, fade).play();
        }
    }

    void hideCards() {
        holeDealt[0] = false;
        holeDealt[1] = false;
        cardNodes[0] = CardView.back(CARD_WIDTH);
        cardNodes[1] = CardView.back(CARD_WIDTH);
        cardsBox.getChildren().setAll(cardNodes[0], cardNodes[1]);
    }

    void setTurnTimer(int remaining, double fraction) {
        timerLabel.setText(remaining + "s");
        timerLabel.getStyleClass().setAll(remaining <= 5
                ? new String[]{"seat-timer", "seat-timer-low"}
                : new String[]{"seat-timer"});
        timerBar.setProgress(Math.max(0, Math.min(1, fraction)));
        timerBox.setVisible(true);
        timerBox.setManaged(true);
        if (!getStyleClass().contains("seat-on-clock")) getStyleClass().add("seat-on-clock");
    }

    void clearTurnTimer() {
        timerBox.setVisible(false);
        timerBox.setManaged(false);
        getStyleClass().remove("seat-on-clock");
    }

    void setActive(boolean active) { toggle("seat-active", active); }
    void setWinner(boolean winner) { toggle("seat-winner", winner); }

    void setFolded(boolean folded) {
        toggle("seat-folded", folded);
        setOpacity(folded ? 0.42 : 1);
    }

    void setAllIn(boolean allIn) { toggle("seat-allin", allIn); }

    private void toggle(String styleClass, boolean enabled) {
        if (enabled) {
            if (!getStyleClass().contains(styleClass)) getStyleClass().add(styleClass);
        } else {
            getStyleClass().remove(styleClass);
        }
    }
}
