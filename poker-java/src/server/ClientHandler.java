package server;

import java.io.IOException;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.net.Socket;
import java.util.concurrent.ArrayBlockingQueue;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.TimeUnit;

/** Cliente conectado: lee acciones y las expone al motor sin hacer polling. */
final class ClientHandler extends Thread {
    private final Socket socket;
    private final PokerServer server;
    private final BlockingQueue<String> actions = new ArrayBlockingQueue<>(4);

    private ObjectOutputStream out;
    private ObjectInputStream in;
    private volatile String playerName;
    private volatile boolean running = true;

    ClientHandler(Socket socket, PokerServer server) {
        this.socket = socket;
        this.server = server;
        setName("poker-client-handler");
    }

    @Override
    public void run() {
        try {
            // OOS primero en ambos extremos: evita el bloqueo mutuo del handshake.
            out = new ObjectOutputStream(socket.getOutputStream());
            out.flush();
            in = new ObjectInputStream(socket.getInputStream());

            Object first = in.readObject();
            String requested = first instanceof String text ? text.trim() : "Invitado";
            String assigned = server.registerPlayer(this, requested.isEmpty() ? "Invitado" : requested);
            if (assigned == null) {
                send("FULL");
                return;
            }
            playerName = assigned;

            while (running) {
                Object message = in.readObject();
                if (message instanceof String action) {
                    String normalized = action.trim();
                    if (normalized.isEmpty()) continue;
                    actions.clear();   // sólo interesa la acción más reciente
                    actions.offer(normalized);
                    server.log(playerName + " -> " + normalized);
                }
            }
        } catch (Exception e) {
            if (running) server.log("Conexión cerrada con " + playerName + ": " + e.getMessage());
        } finally {
            server.unregisterPlayer(this);
            close();
        }
    }

    String getPlayerName() { return playerName; }

    /** Espera una acción durante un tiempo; si expira devuelve {@code TIMEOUT}. */
    String awaitAction(long timeout, TimeUnit unit) {
        try {
            String action = actions.poll(timeout, unit);
            return action == null ? "TIMEOUT" : action;
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            return "TIMEOUT";
        }
    }

    synchronized void send(String message) {
        if (out == null) return;
        try {
            out.writeObject(message);
            out.flush();
        } catch (IOException e) {
            server.log("Error enviando a " + playerName + ": " + e.getMessage());
        }
    }

    void shutdown() {
        running = false;
        close();
    }

    private void close() {
        try {
            socket.close();
        } catch (IOException ignored) {
            // nada que hacer
        }
    }
}
