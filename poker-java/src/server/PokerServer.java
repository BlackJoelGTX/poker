package server;

import engine.ActionProvider;
import engine.AiPolicy;
import engine.GameEngine;
import engine.GameListener;
import model.Card;
import model.HandEvaluator.HandRank;
import model.Player;

import javax.swing.BorderFactory;
import javax.swing.JButton;
import javax.swing.JFrame;
import javax.swing.JLabel;
import javax.swing.JPanel;
import javax.swing.JScrollPane;
import javax.swing.JSplitPane;
import javax.swing.JTable;
import javax.swing.JTextPane;
import javax.swing.SwingConstants;
import javax.swing.SwingUtilities;
import javax.swing.text.BadLocationException;
import javax.swing.text.SimpleAttributeSet;
import javax.swing.text.StyleConstants;
import javax.swing.table.DefaultTableModel;
import javax.swing.text.StyledDocument;
import java.awt.BorderLayout;
import java.awt.Color;
import java.awt.Font;
import java.awt.FlowLayout;
import java.io.IOException;
import java.net.ServerSocket;
import java.net.Socket;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Map;
import java.util.StringJoiner;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.TimeUnit;

/** Servidor Swing: acepta clientes, ejecuta el motor y traduce eventos a protocolo. */
public final class PokerServer extends JFrame {
    private static final int PORT = 54000;
    private static final int STARTING_CHIPS = 1000;
    private static final int SMALL_BLIND = 10;
    private static final int BIG_BLIND = 20;
    private static final int ACTION_TIMEOUT_SECONDS = 15;
    private static final int AI_THINK_MS = 650;
    private static final int HAND_PAUSE_MS = 2500;
    private static final int MAX_SEATS = 7;

    private static final Color BACKGROUND = new Color(11, 27, 18);
    private static final Color PANEL = new Color(19, 44, 30);
    private static final Color GOLD = new Color(216, 180, 90);
    private static final Color TEXT = new Color(214, 231, 217);

    private final DefaultTableModel playerTableModel = new DefaultTableModel(
            new Object[]{"Jugador", "Fichas", "Tipo", "Estado"}, 0) {
        @Override
        public boolean isCellEditable(int row, int column) { return false; }
    };
    private final JTextPane logPane = new JTextPane();
    private JLabel statusLabel;
    private JLabel turnLabel;

    private final List<ClientHandler> clients = Collections.synchronizedList(new ArrayList<>());
    private final List<Player> players = Collections.synchronizedList(new ArrayList<>());
    private final Map<String, ClientHandler> handlersByName = new ConcurrentHashMap<>();
    private final AiPolicy ai = new AiPolicy();

    private volatile ServerSocket serverSocket;
    private volatile boolean running = true;
    private int handNumber;

    public PokerServer() {
        super("Poker Server — Panel de control");
        buildUi();
        new Thread(this::acceptLoop, "poker-accept").start();
        new Thread(this::gameLoop, "poker-game").start();
    }

    private void buildUi() {
        setDefaultCloseOperation(DO_NOTHING_ON_CLOSE);
        setSize(900, 560);
        setLocationRelativeTo(null);
        getContentPane().setBackground(BACKGROUND);

        /* Cabecera */
        JPanel header = new JPanel(new BorderLayout());
        header.setBackground(PANEL);
        header.setBorder(BorderFactory.createMatteBorder(0, 0, 2, 0, GOLD));
        JLabel title = new JLabel("  ♠  POKER SERVER", SwingConstants.LEFT);
        title.setForeground(GOLD);
        title.setFont(new Font("Segoe UI", Font.BOLD, 18));
        title.setBorder(BorderFactory.createEmptyBorder(10, 6, 10, 6));
        statusLabel = new JLabel("Mano #0   ·   Jugadores: 0   ·   Clientes: 0   ", SwingConstants.RIGHT);
        statusLabel.setForeground(TEXT);
        statusLabel.setFont(new Font("Segoe UI", Font.PLAIN, 12));
        header.add(title, BorderLayout.WEST);
        header.add(statusLabel, BorderLayout.EAST);
        add(header, BorderLayout.NORTH);

        /* Tabla de jugadores */
        JTable playerTable = new JTable(playerTableModel);
        playerTable.setBackground(BACKGROUND);
        playerTable.setForeground(TEXT);
        playerTable.setSelectionBackground(new Color(46, 94, 62));
        playerTable.setSelectionForeground(Color.WHITE);
        playerTable.setGridColor(new Color(40, 72, 51));
        playerTable.setRowHeight(26);
        playerTable.setFont(new Font("Segoe UI", Font.PLAIN, 12));
        playerTable.getTableHeader().setBackground(PANEL);
        playerTable.getTableHeader().setForeground(GOLD);
        JScrollPane playersScroll = new JScrollPane(playerTable);
        playersScroll.setBorder(BorderFactory.createTitledBorder(
                BorderFactory.createLineBorder(new Color(40, 72, 51)), " JUGADORES "));
        playersScroll.getViewport().setBackground(BACKGROUND);

        /* Registro */
        logPane.setEditable(false);
        logPane.setBackground(new Color(7, 18, 12));
        logPane.setForeground(TEXT);
        logPane.setFont(new Font("Consolas", Font.PLAIN, 12));
        JScrollPane logScroll = new JScrollPane(logPane);
        logScroll.setBorder(BorderFactory.createTitledBorder(
                BorderFactory.createLineBorder(new Color(40, 72, 51)), " REGISTRO "));

        JSplitPane split = new JSplitPane(JSplitPane.HORIZONTAL_SPLIT, playersScroll, logScroll);
        split.setDividerLocation(260);
        split.setBackground(BACKGROUND);
        add(split, BorderLayout.CENTER);

        /* Barra de herramientas */
        JButton fillButton = new JButton("↻ Rellenar mesa");
        fillButton.setFocusPainted(false);
        fillButton.setBackground(new Color(43, 105, 66));
        fillButton.setForeground(Color.WHITE);
        fillButton.setFont(new Font("Segoe UI", Font.BOLD, 12));
        fillButton.setBorder(BorderFactory.createEmptyBorder(8, 14, 8, 14));
        fillButton.addActionListener(e -> fillWithBots());

        JLabel capacity = new JLabel("   Máximo " + MAX_SEATS
                + " jugadores · huecos cubiertos con bots   ");
        capacity.setForeground(new Color(150, 174, 156));
        capacity.setFont(new Font("Segoe UI", Font.PLAIN, 11));

        turnLabel = new JLabel("   TURNO: —   ");
        turnLabel.setForeground(GOLD);
        turnLabel.setFont(new Font("Segoe UI", Font.BOLD, 12));
        turnLabel.setBorder(BorderFactory.createCompoundBorder(
                BorderFactory.createLineBorder(new Color(70, 110, 82)),
                BorderFactory.createEmptyBorder(5, 10, 5, 10)));

        JPanel toolbar = new JPanel(new FlowLayout(FlowLayout.LEFT));
        toolbar.setBackground(PANEL);
        toolbar.setBorder(BorderFactory.createMatteBorder(2, 0, 0, 0, GOLD));
        toolbar.add(fillButton);
        toolbar.add(capacity);
        toolbar.add(turnLabel);
        add(toolbar, BorderLayout.SOUTH);

        addWindowListener(new java.awt.event.WindowAdapter() {
            @Override
            public void windowClosing(java.awt.event.WindowEvent e) { shutdown(); }
        });
        setVisible(true);
    }

    private void acceptLoop() {
        try (ServerSocket socket = new ServerSocket(PORT)) {
            serverSocket = socket;
            log("Servidor iniciado en el puerto " + PORT);
            while (running) {
                Socket client = socket.accept();
                ClientHandler handler = new ClientHandler(client, this);
                clients.add(handler);
                handler.start();
            }
        } catch (IOException e) {
            if (running) log("Error del servidor: " + e.getMessage());
        }
    }

    private void gameLoop() {
        while (running) {
            try {
                long humans;
                synchronized (players) {
                    humans = players.stream().filter(player -> !player.isAI()).count();
                }
                if (humans == 0) {
                    Thread.sleep(1000);
                    continue;
                }

                fillWithBots();
                handNumber++;
                updatePlayerList();
                GameEngine engine = new GameEngine(
                        snapshotPlayers(), createActionProvider(), createListener(),
                        SMALL_BLIND, BIG_BLIND, null);
                engine.playHand();
                Thread.sleep(HAND_PAUSE_MS);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
                break;
            } catch (Exception e) {
                log("Error en el motor: " + e);
            }
        }
    }

    private List<Player> snapshotPlayers() {
        synchronized (players) {
            return new ArrayList<>(players);
        }
    }

    private ActionProvider createActionProvider() {
        return (player, board, toCall, currentBet, round) -> {
            String name = player.getName();
            setTurnIndicator(name);
            broadcast("TO_CALL " + toCall + " " + currentBet);
            broadcast("TURN " + name + " " + ACTION_TIMEOUT_SECONDS);

            if (player.isAI()) {
                // Pequeña pausa para que el turno de los bots sea visible en pantalla.
                try {
                    Thread.sleep(AI_THINK_MS);
                } catch (InterruptedException e) {
                    Thread.currentThread().interrupt();
                }
                return ai.requestAction(player, board, toCall, currentBet, round);
            }

            ClientHandler handler = handlersByName.get(name);
            if (handler == null) return "FOLD";
            String action = handler.awaitAction(ACTION_TIMEOUT_SECONDS, TimeUnit.SECONDS);
            if ("TIMEOUT".equals(action)) {
                broadcast("TIMEUP " + name);
                return "FOLD";
            }
            return action;
        };
    }

    private void setTurnIndicator(String name) {
        SwingUtilities.invokeLater(() -> {
            if (turnLabel != null) {
                turnLabel.setText("   TURNO: " + (name == null ? "—" : name) + "   ");
            }
        });
    }

    private GameListener createListener() {
        return new GameListener() {
            @Override
            public void onHandStart(List<Player> players) {
                StringBuilder seats = new StringBuilder("SEATS");
                for (Player player : players) {
                    seats.append(' ').append(player.getName())
                            .append(':').append(player.getChips())
                            .append(':').append(player.isAI() ? 1 : 0)
                            .append(':').append(player.isDealer() ? 1 : 0)
                            .append(':').append(player.isSmallBlind() ? 1 : 0)
                            .append(':').append(player.isBigBlind() ? 1 : 0);
                }
                broadcast("NEW_HAND " + handNumber);
                broadcast(seats.toString());
            }

            @Override
            public void onMessage(String message) {
                log(message);
                broadcast("INFO " + message);
            }

            @Override
            public void onHoleCard(Player player, Card card, int index) {
                // Todos ven cómo se reparten las cartas; sólo el dueño ve su valor.
                broadcast("DEAL_HOLE " + player.getName() + " " + card.toId() + " " + index);
            }

            @Override
            public void onHoleCards(Player player, Card first, Card second) {
                // Mensaje de compatibilidad: el cliente ya animó DEAL_HOLE.
                ClientHandler handler = handlersByName.get(player.getName());
                if (handler != null) {
                    handler.send("HAND " + first.toId() + " " + second.toId());
                }
            }

            @Override
            public void onCommunityCard(Card card, int index, List<Card> board) {
                if (index == 0) {
                    broadcast("STREET " + (board.size() == 3 ? "FLOP"
                            : board.size() == 4 ? "TURN" : "RIVER"));
                }
                broadcast("DEAL_BOARD " + card.toId() + " " + index);
            }

            @Override
            public void onCommunityCards(List<Card> board) {
                StringJoiner message = new StringJoiner(" ");
                message.add("COMMUNITY");
                for (Card card : board) message.add(String.valueOf(card.toId()));
                broadcast(message.toString());
            }

            @Override
            public void onPotChanged(int pot) { broadcast("POT " + pot); }

            @Override
            public void onAction(Player player, String action) {
                broadcast("ACTION " + player.getName() + " " + action);
                broadcast("BET " + player.getName() + " " + player.getCurrentBet() + " "
                        + player.getChips() + " " + (player.isFolded() ? 1 : 0) + " "
                        + (player.isAllIn() ? 1 : 0));
                updatePlayerList();
            }

            @Override
            public void onShowdown(Map<Player, HandRank> ranks, List<Player> winners,
                                   Map<Player, Integer> payouts) {
                for (Map.Entry<Player, HandRank> entry : ranks.entrySet()) {
                    Player player = entry.getKey();
                    List<Card> hole = player.getHoleCards();
                    StringJoiner show = new StringJoiner(" ");
                    show.add("SHOW").add(player.getName()).add(String.valueOf(entry.getValue()));
                    for (Card card : hole) show.add(String.valueOf(card.toId()));
                    broadcast(show.toString());
                }
                for (Player winner : winners) {
                    broadcast("WINNER " + winner.getName() + " "
                            + payouts.getOrDefault(winner, 0));
                }
                setTurnIndicator("—");
                updatePlayerList();
            }
        };
    }

    /**
     * Registra un jugador humano. Si la mesa está llena, libera el último bot;
     * si no hay bots, devuelve {@code null} y se rechaza la conexión.
     */
    String registerPlayer(ClientHandler handler, String requestedName) {
        String safeName = requestedName.replaceAll("\\s+", "_");
        if (safeName.length() > 16) safeName = safeName.substring(0, 16);
        String name;
        synchronized (players) {
            if (players.size() >= MAX_SEATS) {
                int botIndex = lastBotIndex();
                if (botIndex < 0) return null;
                players.remove(botIndex);
                log("Se libera un asiento de bot para un jugador humano.");
            }
            name = uniqueName(safeName);
            players.add(new Player(name, STARTING_CHIPS, false, players.size()));
            renumberSeats();
        }
        handlersByName.put(name, handler);
        handler.send("YOU " + name);
        handler.send("BLINDS " + SMALL_BLIND + " " + BIG_BLIND + " " + MAX_SEATS
                + " " + ACTION_TIMEOUT_SECONDS);
        log(name + " se ha unido.");
        broadcast("INFO " + name + " se ha unido a la mesa");
        updatePlayerList();
        return name;
    }

    void unregisterPlayer(ClientHandler handler) {
        String name = handler.getPlayerName();
        if (name == null) return;
        handlersByName.remove(name, handler);
        synchronized (players) {
            players.removeIf(player -> player.getName().equals(name));
            renumberSeats();
        }
        log(name + " se ha desconectado.");
        broadcast("INFO " + name + " se ha desconectado");
        updatePlayerList();
    }

    private String uniqueName(String base) {
        String candidate = base;
        int suffix = 2;
        while (containsName(candidate)) candidate = base + suffix++;
        return candidate;
    }

    private boolean containsName(String name) {
        synchronized (players) {
            for (Player player : players) {
                if (player.getName().equalsIgnoreCase(name)) return true;
            }
        }
        return false;
    }

    /** Completa la mesa con bots hasta MAX_SEATS jugadores. */
    private void fillWithBots() {
        boolean added = false;
        synchronized (players) {
            while (players.size() < MAX_SEATS) {
                String name = uniqueName("Bot");
                players.add(new Player(name, STARTING_CHIPS, true, players.size()));
                added = true;
            }
            if (added) renumberSeats();
        }
        if (added) updatePlayerList();
    }

    private int lastBotIndex() {
        for (int i = players.size() - 1; i >= 0; i--) {
            if (players.get(i).isAI()) return i;
        }
        return -1;
    }

    private void renumberSeats() {
        for (int i = 0; i < players.size(); i++) players.get(i).setSeat(i);
    }

    private void broadcast(String message) {
        for (ClientHandler client : new ArrayList<>(clients)) client.send(message);
    }

    void log(String message) {
        SwingUtilities.invokeLater(() -> {
            StyledDocument document = logPane.getStyledDocument();
            SimpleAttributeSet attributes = new SimpleAttributeSet();
            Color color = new Color(169, 198, 179);
            if (message.contains("GANADOR") || message.startsWith("Pozo")) {
                color = GOLD;
            } else if (message.startsWith("Error") || message.startsWith("Conexión cerrada")) {
                color = new Color(235, 130, 130);
            } else if (message.contains("se ha unido") || message.contains("se ha desconectado")) {
                color = new Color(124, 200, 240);
            }
            StyleConstants.setForeground(attributes, color);
            try {
                document.insertString(document.getLength(), message + "\n", attributes);
            } catch (BadLocationException ignored) {
                // no debería ocurrir
            }
            logPane.setCaretPosition(document.getLength());
        });
    }

    private void updatePlayerList() {
        SwingUtilities.invokeLater(() -> {
            playerTableModel.setRowCount(0);
            for (Player player : snapshotPlayers()) {
                String type = player.isAI() ? "IA" : "Humano";
                String status;
                if (player.isFolded()) status = "Retirado";
                else if (player.isAllIn()) status = "All-in";
                else if (player.isDealer()) status = "Dealer";
                else if (player.isBigBlind()) status = "BB";
                else if (player.isSmallBlind()) status = "SB";
                else status = "En juego";
                playerTableModel.addRow(new Object[]{
                        player.getName(), player.getChips(), type, status});
            }
            statusLabel.setText("Mano #" + handNumber
                    + "   ·   Jugadores: " + players.size()
                    + "   ·   Clientes: " + clients.size() + "   ");
        });
    }

    private void shutdown() {
        running = false;
        ServerSocket socket = serverSocket;
        if (socket != null) {
            try {
                socket.close();
            } catch (IOException ignored) {
                // nada que hacer
            }
        }
        for (ClientHandler client : new ArrayList<>(clients)) client.shutdown();
        dispose();
        System.exit(0);
    }

    public static void main(String[] args) {
        SwingUtilities.invokeLater(PokerServer::new);
    }
}
