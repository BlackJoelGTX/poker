package client;

import javafx.scene.image.Image;
import model.Card;

import java.io.InputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HashMap;
import java.util.Map;

/** Carga una sola vez cada imagen de carta (52 como máximo). */
public final class CardImageCache {
    private static final Map<Integer, Image> CACHE = new HashMap<>();
    private static final Path RESOURCES = Path.of("resources");

    private CardImageCache() { }

    public static Image get(int cardId) {
        synchronized (CACHE) {
            return CACHE.computeIfAbsent(cardId, CardImageCache::load);
        }
    }

    public static Image get(Card card) { return get(card.toId()); }

    private static Image load(int cardId) {
        Card card = Card.fromId(cardId);
        Path file = RESOURCES.resolve(card.imageName());
        if (!Files.isRegularFile(file)) return null;
        try (InputStream stream = Files.newInputStream(file)) {
            return new Image(stream);
        } catch (Exception e) {
            System.err.println("No se pudo cargar " + file + ": " + e.getMessage());
            return null;
        }
    }
}
