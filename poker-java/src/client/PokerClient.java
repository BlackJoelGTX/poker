package client;

import javafx.animation.AnimationTimer;
import javafx.animation.FadeTransition;
import javafx.animation.ParallelTransition;
import javafx.animation.PauseTransition;
import javafx.animation.RotateTransition;
import javafx.animation.ScaleTransition;
import javafx.animation.TranslateTransition;
import javafx.application.Application;
import javafx.application.Platform;
import javafx.collections.FXCollections;
import javafx.collections.ObservableList;
import javafx.geometry.Bounds;
import javafx.geometry.Insets;
import javafx.geometry.Point2D;
import javafx.geometry.Pos;
import javafx.scene.Node;
import javafx.scene.Scene;
import javafx.scene.control.Alert;
import javafx.scene.control.Button;
import javafx.scene.control.ButtonType;
import javafx.scene.control.Label;
import javafx.scene.control.ListCell;
import javafx.scene.control.ListView;
import javafx.scene.control.ProgressBar;
import javafx.scene.control.TextField;
import javafx.scene.input.KeyCode;
import javafx.scene.layout.BorderPane;
import javafx.scene.layout.HBox;
import javafx.scene.layout.Pane;
import javafx.scene.layout.Priority;
import javafx.scene.layout.Region;
import javafx.scene.layout.StackPane;
import javafx.scene.layout.VBox;
import javafx.scene.shape.Ellipse;
import javafx.stage.Modality;
import javafx.stage.Stage;
import javafx.util.Duration;

import java.io.IOException;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.net.Socket;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/** Cliente JavaFX: mesa visual, asientos, acciones y registro de eventos. */
public final class PokerClient extends Application {
    private static final int PORT = 54000;
    private static final String DEFAULT_HOST = "localhost";
    private static final String DEFAULT_NAME = "Jugador";

    private ObjectOutputStream out;
    private ObjectInputStream in;
    private volatile boolean connected;
    private String playerName = DEFAULT_NAME;
    private String currentTurn = "";
    private int toCall;
    private int currentBet;
    private int handNumber;
    private int smallBlind;
    private int bigBlind;
    private int maxSeats;
    private int turnSeconds = 15;
    private boolean holeDealStarted;
    private double holeDealDelayMs;
    private double boardDealDelayMs;

    private final Map<String, SeatView> seats = new LinkedHashMap<>();
    private final List<PauseTransition> dealTimers = new ArrayList<>();
    private Pane seatsPane;
    private Pane flyLayer;
    private Node deckIcon;
    private HBox communityPane;
    private Label potLabel;
    private Label statusLabel;
    private Label streetLabel;
    private Label connectionLabel;
    private Label gameInfoLabel;
    private Label winnerBanner;
    private Label turnLabel;
    private Label timerLabel;
    private ProgressBar turnProgress;
    private AnimationTimer turnClock;
    private long turnStartNanos;
    private long turnDurationNanos;
    private ListView<String> logList;
    private final ObservableList<String> logItems = FXCollections.observableArrayList();

    private Button foldButton;
    private Button callButton;
    private Button raiseButton;
    private Button allInButton;
    private TextField raiseField;

    @Override
    public void start(Stage stage) {
        buildUi(stage);
        List<String> arguments = getParameters().getRaw();
        boolean connectedOk = arguments.size() >= 2
                ? connectToServer(arguments.get(0), arguments.get(1))
                : showConnectionDialog(stage);
        if (!connectedOk) {
            stage.close();
            return;
        }
        stage.show();
    }

    private void buildUi(Stage stage) {
        BorderPane root = new BorderPane();
        root.getStyleClass().add("app-root");

        /* ---------- Cabecera ---------- */
        HBox header = new HBox(18);
        header.getStyleClass().add("header");
        header.setAlignment(Pos.CENTER_LEFT);

        VBox brand = new VBox(2);
        Label title = new Label("♠  TEXAS HOLD'EM");
        title.getStyleClass().add("brand");
        Label subtitle = new Label("Mesa de póker en línea");
        subtitle.getStyleClass().add("brand-sub");
        brand.getChildren().addAll(title, subtitle);

        gameInfoLabel = new Label("Mano —   ·   Ciegas —");
        gameInfoLabel.getStyleClass().add("game-info");

        Region spacer = new Region();
        HBox.setHgrow(spacer, Priority.ALWAYS);

        potLabel = new Label("Pozo  0");
        potLabel.getStyleClass().add("pot-label");
        connectionLabel = new Label("● Desconectado");
        connectionLabel.getStyleClass().addAll("pill", "pill-off");

        header.getChildren().addAll(brand, gameInfoLabel, spacer, potLabel, connectionLabel);
        root.setTop(header);

        /* ---------- Mesa ---------- */
        StackPane table = new StackPane();
        table.getStyleClass().add("table-stack");

        Ellipse rail = new Ellipse();
        rail.getStyleClass().add("table-rail");
        bindEllipse(rail, table, 0.46, 0.43);

        Ellipse felt = new Ellipse();
        felt.getStyleClass().add("table-felt");
        bindEllipse(felt, table, 0.425, 0.395);

        streetLabel = new Label("PRE-FLOP");
        streetLabel.getStyleClass().add("street-label");

        communityPane = new HBox(8);
        communityPane.setAlignment(Pos.CENTER);
        resetCommunity();

        timerLabel = new Label("");
        timerLabel.getStyleClass().add("timer-label");
        turnProgress = new ProgressBar(0);
        turnProgress.getStyleClass().add("turn-progress");
        turnProgress.setPrefWidth(230);
        HBox clockBox = new HBox(10, timerLabel, turnProgress);
        clockBox.setAlignment(Pos.CENTER);
        clockBox.setPickOnBounds(false);

        turnLabel = new Label("Esperando jugadores…");
        turnLabel.getStyleClass().add("turn-label");

        statusLabel = new Label("");
        statusLabel.getStyleClass().add("status-label");

        VBox centerBox = new VBox(10, streetLabel, communityPane, clockBox, turnLabel, statusLabel);
        centerBox.setAlignment(Pos.CENTER);
        centerBox.setPickOnBounds(false);

        seatsPane = new Pane();
        seatsPane.setPickOnBounds(false);

        deckIcon = new Label("♠");
        deckIcon.getStyleClass().add("deck-icon");
        StackPane.setAlignment(deckIcon, Pos.TOP_RIGHT);
        StackPane.setMargin(deckIcon, new Insets(26, 34, 0, 0));

        flyLayer = new Pane();
        flyLayer.setPickOnBounds(false);

        winnerBanner = new Label("");
        winnerBanner.getStyleClass().add("winner-banner");
        winnerBanner.setVisible(false);
        winnerBanner.setManaged(false);
        StackPane.setAlignment(winnerBanner, Pos.TOP_CENTER);
        StackPane.setMargin(winnerBanner, new Insets(14, 0, 0, 0));

        table.getChildren().addAll(rail, felt, centerBox, seatsPane,
                deckIcon, flyLayer, winnerBanner);
        table.widthProperty().addListener((obs, old, value) -> layoutSeats());
        table.heightProperty().addListener((obs, old, value) -> layoutSeats());
        root.setCenter(table);

        /* ---------- Registro ---------- */
        VBox sidebar = new VBox(8);
        sidebar.getStyleClass().add("sidebar");
        sidebar.setPrefWidth(250);
        Label logTitle = new Label("REGISTRO");
        logTitle.getStyleClass().add("sidebar-title");
        logList = new ListView<>(logItems);
        logList.getStyleClass().add("log-list");
        VBox.setVgrow(logList, Priority.ALWAYS);
        logList.setCellFactory(list -> new ListCell<>() {
            @Override
            protected void updateItem(String item, boolean empty) {
                super.updateItem(item, empty);
                getStyleClass().setAll("log-cell");
                if (empty || item == null) {
                    setText(null);
                    return;
                }
                setText(item);
                String plain = item.replaceFirst("^\\d{2}:\\d{2}:\\d{2}\\s+", "");
                if (plain.startsWith("GANADOR")) getStyleClass().add("log-win");
                else if (plain.startsWith("Tú:")) getStyleClass().add("log-me");
                else if (plain.startsWith("SHOW")) getStyleClass().add("log-show");
                else if (plain.contains(" → ") || plain.contains("->")) getStyleClass().add("log-action");
                else getStyleClass().add("log-info");
            }
        });
        sidebar.getChildren().addAll(logTitle, logList);
        root.setRight(sidebar);

        /* ---------- Acciones ---------- */
        HBox actionBar = new HBox(12);
        actionBar.getStyleClass().add("action-bar");
        actionBar.setAlignment(Pos.CENTER);

        foldButton = actionButton("Pasar", "btn-fold");
        callButton = actionButton("Check", "btn-call");
        raiseField = new TextField("20");
        raiseField.getStyleClass().add("raise-field");
        raiseField.setPrefWidth(92);
        raiseField.setAlignment(Pos.CENTER);
        raiseButton = actionButton("Subir ↑", "btn-raise");
        allInButton = actionButton("All-in ★", "btn-allin");

        Label raiseHint = new Label("apuesta total");
        raiseHint.getStyleClass().add("raise-hint");
        HBox raiseBox = new HBox(8, raiseField, raiseButton, raiseHint);
        raiseBox.setAlignment(Pos.CENTER);

        actionBar.getChildren().addAll(foldButton, callButton, raiseBox, allInButton);
        root.setBottom(actionBar);

        foldButton.setOnAction(e -> sendAction("FOLD"));
        callButton.setOnAction(e -> sendAction(toCall <= 0 ? "CHECK" : "CALL"));
        raiseButton.setOnAction(e -> submitRaise());
        raiseField.setOnAction(e -> submitRaise());
        allInButton.setOnAction(e -> sendAction("ALL-IN"));
        setActionsEnabled(false);

        Scene scene = new Scene(root, 1120, 720);
        Path stylesheet = Path.of("resources", "style.css");
        if (Files.isRegularFile(stylesheet)) {
            scene.getStylesheets().add(stylesheet.toUri().toString());
        }
        scene.setOnKeyPressed(event -> {
            if (foldButton.isDisabled()) return;
            switch (event.getCode()) {
                case F -> foldButton.fire();
                case C, SPACE -> callButton.fire();
                case R -> raiseField.requestFocus();
                case A -> allInButton.fire();
                default -> { }
            }
        });

        stage.setOnCloseRequest(e -> connected = false);
        stage.setTitle("Texas Hold'em");
        stage.setScene(scene);
    }

    private static Button actionButton(String text, String styleClass) {
        Button button = new Button(text);
        button.getStyleClass().addAll("action-button", styleClass);
        button.setMinWidth(110);
        return button;
    }

    private static void bindEllipse(Ellipse ellipse, StackPane table,
                                    double radiusXFactor, double radiusYFactor) {
        ellipse.centerXProperty().bind(table.widthProperty().divide(2));
        ellipse.centerYProperty().bind(table.heightProperty().divide(2));
        ellipse.radiusXProperty().bind(table.widthProperty().multiply(radiusXFactor));
        ellipse.radiusYProperty().bind(table.heightProperty().multiply(radiusYFactor));
    }

    private void layoutSeats() {
        int count = seats.size();
        if (count == 0 || seatsPane.getWidth() <= 0) return;
        double width = seatsPane.getWidth();
        double height = seatsPane.getHeight();
        double cx = width / 2;
        double cy = height / 2;
        double radiusX = width * 0.38;
        double radiusY = height * 0.35;

        int index = 0;
        for (SeatView seat : seats.values()) {
            // El jugador local (primero) queda abajo en el centro.
            double angle = Math.PI / 2 + index * 2 * Math.PI / count;
            double x = cx + radiusX * Math.cos(angle) - SeatView.WIDTH / 2;
            double y = cy + radiusY * Math.sin(angle) - SeatView.HEIGHT / 2;
            seat.setLayoutX(clamp(x, 8, width - SeatView.WIDTH - 8));
            seat.setLayoutY(clamp(y, 8, height - SeatView.HEIGHT - 8));
            index++;
        }
    }

    private static double clamp(double value, double min, double max) {
        return Math.max(min, Math.min(value, Math.max(min, max)));
    }

    private boolean showConnectionDialog(Stage owner) {
        Stage dialog = new Stage();
        dialog.initOwner(owner);
        dialog.initModality(Modality.APPLICATION_MODAL);
        dialog.setTitle("Conectar a la mesa");
        dialog.setResizable(false);

        TextField hostField = new TextField(DEFAULT_HOST);
        TextField nameField = new TextField(DEFAULT_NAME);
        hostField.getStyleClass().add("dialog-field");
        nameField.getStyleClass().add("dialog-field");
        Button connectButton = actionButton("Conectar", "btn-call");
        connectButton.setDefaultButton(true);

        Label hostCaption = new Label("SERVIDOR");
        hostCaption.getStyleClass().add("field-caption");
        Label nameCaption = new Label("TU NOMBRE");
        nameCaption.getStyleClass().add("field-caption");
        Label capacity = new Label("Mesa de 7 jugadores · se completa con bots");
        capacity.getStyleClass().add("dialog-note");

        VBox content = new VBox(5);
        content.getStyleClass().add("dialog-content");
        content.setAlignment(Pos.CENTER);
        content.getChildren().addAll(
                new Label("Conectar a la mesa"), capacity,
                hostCaption, hostField, nameCaption, nameField, connectButton);

        boolean[] accepted = {false};
        connectButton.setOnAction(e -> {
            String host = hostField.getText().trim();
            String name = nameField.getText().trim();
            if (host.isEmpty() || name.isEmpty()) {
                showError("Completa la IP y tu nombre.");
                return;
            }
            if (connectToServer(host, name)) {
                accepted[0] = true;
                dialog.close();
            } else {
                showError("No se pudo conectar con " + host + ":" + PORT);
            }
        });

        Scene scene = new Scene(content, 340, 340);
        Path stylesheet = Path.of("resources", "style.css");
        if (Files.isRegularFile(stylesheet)) scene.getStylesheets().add(stylesheet.toUri().toString());
        dialog.setScene(scene);
        dialog.showAndWait();
        return accepted[0];
    }

    private boolean connectToServer(String host, String name) {
        try {
            Socket socket = new Socket(host, PORT);
            out = new ObjectOutputStream(socket.getOutputStream());
            out.flush();
            in = new ObjectInputStream(socket.getInputStream());
            out.writeObject(name);
            out.flush();
            connected = true;

            Platform.runLater(() -> {
                connectionLabel.setText("● Conectado");
                connectionLabel.getStyleClass().setAll("pill", "pill-on");
                statusLabel.setText("Conectado a " + host);
            });

            Thread reader = new Thread(this::readLoop, "poker-client-reader");
            reader.setDaemon(true);
            reader.start();
            return true;
        } catch (IOException e) {
            append("Error de conexión: " + e.getMessage());
            return false;
        }
    }

    private void readLoop() {
        while (connected) {
            try {
                Object message = in.readObject();
                if (message instanceof String text) {
                    Platform.runLater(() -> handleMessage(text));
                }
            } catch (Exception e) {
                if (connected) {
                    connected = false;
                    Platform.runLater(() -> {
                        connectionLabel.setText("● Desconectado");
                        connectionLabel.getStyleClass().setAll("pill", "pill-off");
                        append("Desconectado del servidor.");
                        setActionsEnabled(false);
                    });
                }
                break;
            }
        }
    }

    private void handleMessage(String message) {
        if (message.startsWith("YOU ")) {
            playerName = message.substring(4).trim();
            getStage().ifPresent(stage -> stage.setTitle("Texas Hold'em — " + playerName));
        } else if (message.equals("FULL")) {
            showError("La mesa está llena (7 jugadores). Inténtalo más tarde.");
            connected = false;
            setActionsEnabled(false);
        } else if (message.startsWith("BLINDS ")) {
            String[] parts = message.split(" ");
            if (parts.length >= 4) {
                smallBlind = Math.max(0, parseId(parts[1]));
                bigBlind = Math.max(0, parseId(parts[2]));
                maxSeats = Math.max(0, parseId(parts[3]));
                if (parts.length >= 5) {
                    int parsed = parseId(parts[4]);
                    if (parsed > 0) turnSeconds = parsed;
                }
                updateGameInfo();
            }
        } else if (message.startsWith("NEW_HAND")) {
            String[] parts = message.split(" ");
            handNumber = parts.length > 1 ? parseId(parts[1]) : handNumber + 1;
            updateGameInfo();
            newHand();
        } else if (message.startsWith("SEATS ")) {
            buildSeats(message);
        } else if (message.startsWith("DEAL_HOLE ")) {
            applyHoleDeal(message);
        } else if (message.startsWith("DEAL_BOARD ")) {
            applyBoardDeal(message);
        } else if (message.startsWith("HAND ")) {
            String[] parts = message.split(" ");
            if (parts.length >= 3 && !holeDealStarted) {
                int first = parseId(parts[1]);
                int second = parseId(parts[2]);
                if (first >= 0 && second >= 0) {
                    SeatView seat = seats.get(playerName);
                    if (seat != null) {
                        seat.setHoleCards(first, second);
                        holeDealStarted = true;
                    }
                }
            }
        } else if (message.startsWith("COMMUNITY")) {
            // El tablero ya se ha animado con DEAL_BOARD; se ignora el resumen.
        } else if (message.startsWith("STREET ")) {
            streetLabel.setText(message.substring(7).trim());
            boardDealDelayMs = 380;
        } else if (message.startsWith("TURN ")) {
            String[] parts = message.split(" ");
            currentTurn = parts.length > 1 ? parts[1] : "";
            int seconds = parts.length > 2 ? Math.max(1, parseId(parts[2])) : turnSeconds;
            boolean mine = currentTurn.equals(playerName);
            setActionsEnabled(mine);
            setTurnVisuals(currentTurn);
            turnLabel.setText(mine ? "★ TU TURNO ★" : "Turno de " + currentTurn);
            turnLabel.getStyleClass().setAll(mine ? "turn-label-mine" : "turn-label");
            startTurnTimer(seconds);
        } else if (message.startsWith("TO_CALL ")) {
            String[] parts = message.split(" ");
            toCall = Math.max(0, parseId(parts.length > 1 ? parts[1] : "0"));
            currentBet = Math.max(0, parseId(parts.length > 2 ? parts[2] : "0"));
            callButton.setText(toCall <= 0 ? "Check" : "Llamar " + toCall);
            raiseField.setText(String.valueOf(currentBet + 20));
        } else if (message.startsWith("POT ")) {
            potLabel.setText("Pozo  " + Math.max(0, parseId(message.substring(4).trim())));
        } else if (message.startsWith("BET ")) {
            applyBet(message);
        } else if (message.startsWith("ACTION ")) {
            String detail = message.substring(7).replace(" -> ", " → ");
            String[] parts = detail.split(" ");
            if (parts.length > 1 && parts[0].equals(currentTurn)) stopTurnTimer();
            append(detail);
        } else if (message.startsWith("TIMEUP ")) {
            String name = message.substring(7).trim();
            append("⏱ " + name + " agotó su tiempo");
            statusLabel.setText("⏱ Tiempo agotado para " + name);
        } else if (message.startsWith("SHOW ")) {
            applyShow(message);
        } else if (message.startsWith("WINNER ")) {
            String[] parts = message.split(" ");
            if (parts.length >= 3) {
                String winner = parts[1];
                int amount = Math.max(0, parseId(parts[2]));
                SeatView seat = seats.get(winner);
                if (seat != null) seat.setWinner(true);
                stopTurnTimer();
                setTurnVisuals(null);
                statusLabel.setText("🏆 " + winner + " gana " + amount);
                showWinnerBanner("🏆  " + winner + "  gana  " + amount);
                append("GANADOR: " + winner + " (+" + amount + ")");
            }
        } else if (message.startsWith("INFO ")) {
            append(message.substring(5));
        } else {
            append(message);
        }
    }

    private void updateGameInfo() {
        gameInfoLabel.setText("Mano " + (handNumber > 0 ? "#" + handNumber : "—")
                + "   ·   Ciegas " + (smallBlind > 0 ? smallBlind + "/" + bigBlind : "—")
                + (maxSeats > 0 ? "   ·   " + maxSeats + " asientos" : "")
                + "   ·   Turno " + turnSeconds + "s");
    }

    private void newHand() {
        stopTurnTimer();
        setTurnVisuals(null);
        clearDealAnimations();
        holeDealStarted = false;
        holeDealDelayMs = 260;
        boardDealDelayMs = 380;
        winnerBanner.setVisible(false);
        resetCommunity();
        streetLabel.setText("PRE-FLOP");
        turnLabel.setText("Repartiendo…");
        turnLabel.getStyleClass().setAll("turn-label");
        statusLabel.setText("");
        potLabel.setText("Pozo  0");
        currentBet = 0;
        toCall = 0;
        setActionsEnabled(false);
        for (SeatView seat : seats.values()) {
            seat.hideCards();
            seat.setWinner(false);
            seat.setActive(false);
            seat.setFolded(false);
            seat.setAllIn(false);
            seat.update(seat.getChips(), seat.isDealer(), seat.isSmallBlind(),
                    seat.isBigBlind(), 0, false, false);
        }
    }

    private void buildSeats(String message) {
        String[] tokens = message.split(" ");
        List<String[]> parsed = new ArrayList<>();
        for (int i = 1; i < tokens.length; i++) {
            String[] fields = tokens[i].split(":");
            if (fields.length >= 6) parsed.add(fields);
        }
        // El jugador local va primero para colocarlo abajo en el centro de la mesa.
        parsed.sort((a, b) -> {
            boolean aHero = a[0].equals(playerName);
            boolean bHero = b[0].equals(playerName);
            return aHero == bHero ? 0 : (aHero ? -1 : 1);
        });

        seats.clear();
        seatsPane.getChildren().clear();
        for (String[] fields : parsed) {
            String name = fields[0];
            SeatView seat = new SeatView(name, name.equals(playerName), fields[2].equals("1"));
            seat.update(parseId(fields[1]), fields[3].equals("1"), fields[4].equals("1"),
                    fields[5].equals("1"), 0, false, false);
            seats.put(name, seat);
            seatsPane.getChildren().add(seat);
        }
        layoutSeats();
    }

    private void applyBet(String message) {
        String[] parts = message.split(" ");
        if (parts.length < 6) return;
        SeatView seat = seats.get(parts[1]);
        if (seat == null) return;
        int bet = Math.max(0, parseId(parts[2]));
        int chips = Math.max(0, parseId(parts[3]));
        boolean folded = parts[4].equals("1");
        boolean allIn = parts[5].equals("1");
        seat.update(chips, seat.isDealer(), seat.isSmallBlind(),
                seat.isBigBlind(), bet, folded, allIn);
    }

    private void applyShow(String message) {
        String[] parts = message.split(" ");
        if (parts.length < 4) return;
        SeatView seat = seats.get(parts[1]);
        if (seat == null) return;
        int first = parseId(parts[3]);
        int second = parts.length > 4 ? parseId(parts[4]) : -1;
        if (first >= 0 && second >= 0) seat.revealHoleCards(first, second);
        append(parts[1] + " muestra " + parts[2]);
    }

    private void resetCommunity() {
        communityPane.getChildren().setAll(
                CardView.slot(78), CardView.slot(78), CardView.slot(78),
                CardView.slot(78), CardView.slot(78));
    }

    private void showWinnerBanner(String text) {
        winnerBanner.setText(text);
        winnerBanner.setVisible(true);
        winnerBanner.setOpacity(0);
        winnerBanner.setScaleX(0.9);
        winnerBanner.setScaleY(0.9);
        FadeTransition fadeIn = new FadeTransition(Duration.millis(220), winnerBanner);
        fadeIn.setToValue(1);
        ScaleTransition scale = new ScaleTransition(Duration.millis(220), winnerBanner);
        scale.setToX(1);
        scale.setToY(1);
        fadeIn.setOnFinished(e -> {
            PauseTransition pause = new PauseTransition(Duration.seconds(2.4));
            FadeTransition fadeOut = new FadeTransition(Duration.millis(320), winnerBanner);
            fadeOut.setToValue(0);
            fadeOut.setOnFinished(event -> winnerBanner.setVisible(false));
            new javafx.animation.SequentialTransition(pause, fadeOut).play();
        });
        new ParallelTransition(fadeIn, scale).play();
    }

    /* ------------------------------------------------------------------ */
    /* Reparto animado                                                      */
    /* ------------------------------------------------------------------ */

    private void applyHoleDeal(String message) {
        String[] parts = message.split(" ");
        if (parts.length < 4) return;
        String owner = parts[1];
        int cardId = parseId(parts[2]);
        int index = parseId(parts[3]);
        SeatView seat = seats.get(owner);
        if (seat == null || cardId < 0 || index < 0 || index > 1) return;

        boolean mine = owner.equals(playerName);
        if (mine) holeDealStarted = true;
        Node target = seat.getCardNode(index);
        Node flying = mine ? CardView.front(cardId, SeatView.CARD_WIDTH)
                           : CardView.back(SeatView.CARD_WIDTH);
        double delay = holeDealDelayMs;
        holeDealDelayMs += 85;
        scheduleFlight(flying, target, SeatView.CARD_WIDTH, delay,
                () -> { if (mine) seat.setHoleCard(index, cardId); });
    }

    private void applyBoardDeal(String message) {
        String[] parts = message.split(" ");
        if (parts.length < 3) return;
        int cardId = parseId(parts[1]);
        int index = parseId(parts[2]);
        if (cardId < 0 || index < 0 || index >= communityPane.getChildren().size()) return;

        Node target = communityPane.getChildren().get(index);
        double delay = boardDealDelayMs;
        boardDealDelayMs += 240;
        scheduleFlight(CardView.front(cardId, 78), target, 78, delay,
                () -> communityPane.getChildren().set(index, CardView.front(cardId, 78)));
    }

    private void scheduleFlight(Node flying, Node target, double width,
                                double delayMs, Runnable onArrived) {
        PauseTransition wait = new PauseTransition(Duration.millis(Math.max(0, delayMs)));
        dealTimers.add(wait);
        wait.setOnFinished(event -> {
            dealTimers.remove(wait);
            animateFlight(flying, target, width, onArrived);
        });
        wait.play();
    }

    private void animateFlight(Node flying, Node target, double width, Runnable onArrived) {
        if (flyLayer == null || deckIcon == null || target == null) {
            onArrived.run();
            return;
        }
        Point2D start = centerOf(deckIcon, flyLayer);
        Point2D end = centerOf(target, flyLayer);
        double height = width * 1.4;

        flying.setLayoutX(end.getX() - width / 2);
        flying.setLayoutY(end.getY() - height / 2);
        flying.setTranslateX(start.getX() - end.getX());
        flying.setTranslateY(start.getY() - end.getY());
        flying.setScaleX(1.18);
        flying.setScaleY(1.18);
        flying.setRotate(-14);

        TranslateTransition move = new TranslateTransition(Duration.millis(420), flying);
        move.setToX(0);
        move.setToY(0);
        RotateTransition spin = new RotateTransition(Duration.millis(420), flying);
        spin.setToAngle(0);
        ScaleTransition settle = new ScaleTransition(Duration.millis(420), flying);
        settle.setToX(1);
        settle.setToY(1);

        ParallelTransition flight = new ParallelTransition(move, spin, settle);
        flight.setOnFinished(event -> {
            onArrived.run();
            flyLayer.getChildren().remove(flying);
        });
        flyLayer.getChildren().add(flying);
        flight.play();
    }

    private static Point2D centerOf(Node node, Pane container) {
        Bounds bounds = node.getBoundsInLocal();
        if (bounds == null || bounds.isEmpty()) {
            return new Point2D(container.getWidth() / 2, container.getHeight() / 2);
        }
        Point2D inScene = node.localToScene(
                bounds.getMinX() + bounds.getWidth() / 2,
                bounds.getMinY() + bounds.getHeight() / 2);
        if (inScene == null || Double.isNaN(inScene.getX())) {
            return new Point2D(container.getWidth() / 2, container.getHeight() / 2);
        }
        return container.sceneToLocal(inScene);
    }

    private void clearDealAnimations() {
        for (PauseTransition timer : new ArrayList<>(dealTimers)) timer.stop();
        dealTimers.clear();
        if (flyLayer != null) flyLayer.getChildren().clear();
    }

    /* ------------------------------------------------------------------ */
    /* Cronómetro de turno                                                  */
    /* ------------------------------------------------------------------ */

    private void setTurnVisuals(String name) {
        for (Map.Entry<String, SeatView> entry : seats.entrySet()) {
            entry.getValue().setActive(entry.getKey().equals(name));
            if (!entry.getKey().equals(name)) entry.getValue().clearTurnTimer();
        }
    }

    private void startTurnTimer(int seconds) {
        stopTurnTimer();
        turnDurationNanos = seconds * 1_000_000_000L;
        turnStartNanos = System.nanoTime();
        SeatView active = seats.get(currentTurn);
        if (active != null) active.setTurnTimer(seconds, 1);
        timerLabel.setText(seconds + "s");
        turnProgress.setProgress(1);

        turnClock = new AnimationTimer() {
            @Override
            public void handle(long now) {
                long elapsed = System.nanoTime() - turnStartNanos;
                long leftNanos = turnDurationNanos - elapsed;
                if (leftNanos <= 0) {
                    turnClock.stop();
                    turnClock = null;
                    timerLabel.setText("0s");
                    timerLabel.getStyleClass().setAll("timer-label", "timer-out");
                    turnProgress.setProgress(0);
                    SeatView seat = seats.get(currentTurn);
                    if (seat != null) seat.setTurnTimer(0, 0);
                    statusLabel.setText("⏱ Tiempo agotado para " + currentTurn);
                    return;
                }
                int left = (int) Math.ceil(leftNanos / 1_000_000_000.0);
                double fraction = leftNanos / (double) turnDurationNanos;
                timerLabel.setText(left + "s");
                timerLabel.getStyleClass().setAll(left <= 5
                        ? new String[]{"timer-label", "timer-low"}
                        : new String[]{"timer-label"});
                turnProgress.setProgress(fraction);
                SeatView seat = seats.get(currentTurn);
                if (seat != null) seat.setTurnTimer(left, fraction);
            }
        };
        turnClock.start();
    }

    private void stopTurnTimer() {
        if (turnClock != null) {
            turnClock.stop();
            turnClock = null;
        }
        if (timerLabel != null) {
            timerLabel.setText("");
            timerLabel.getStyleClass().setAll("timer-label");
        }
        if (turnProgress != null) turnProgress.setProgress(0);
        for (SeatView seat : seats.values()) seat.clearTurnTimer();
    }

    private void submitRaise() {
        try {
            int amount = Integer.parseInt(raiseField.getText().trim());
            if (amount <= currentBet) {
                showError("La apuesta debe ser mayor que " + currentBet + ".");
                return;
            }
            sendAction("RAISE " + amount);
        } catch (NumberFormatException e) {
            showError("Introduce un número entero.");
        }
    }

    private void sendAction(String action) {
        if (!connected || out == null) {
            append("No estás conectado.");
            return;
        }
        try {
            out.writeObject(action);
            out.flush();
            append("Tú: " + action);
            setActionsEnabled(false);
        } catch (IOException e) {
            append("Error enviando acción: " + e.getMessage());
        }
    }

    private void setActionsEnabled(boolean enabled) {
        foldButton.setDisable(!enabled);
        callButton.setDisable(!enabled);
        raiseButton.setDisable(!enabled);
        raiseField.setDisable(!enabled);
        allInButton.setDisable(!enabled);
    }

    private void append(String text) {
        String time = java.time.LocalTime.now().format(
                java.time.format.DateTimeFormatter.ofPattern("HH:mm:ss"));
        logItems.add(time + "  " + text);
        if (logItems.size() > 300) logItems.remove(0);
        logList.scrollTo(logItems.size() - 1);
    }

    private java.util.Optional<Stage> getStage() {
        return foldButton.getScene() == null
                ? java.util.Optional.empty()
                : java.util.Optional.of((Stage) foldButton.getScene().getWindow());
    }

    private static int parseId(String value) {
        try {
            return Integer.parseInt(value);
        } catch (NumberFormatException e) {
            return -1;
        }
    }

    private static void showError(String message) {
        new Alert(Alert.AlertType.ERROR, message, ButtonType.OK).showAndWait();
    }

    public static void main(String[] args) { launch(args); }
}
