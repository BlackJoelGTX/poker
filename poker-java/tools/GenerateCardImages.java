import javax.imageio.ImageIO;
import java.awt.*;
import java.awt.geom.*;
import java.awt.image.BufferedImage;
import java.io.File;

/**
 * Genera las 52 imagenes de carta en resources/.
 * Uso (desde la raiz del proyecto):  java tools/GenerateCardImages.java
 */
public final class GenerateCardImages {
    private static final int W = 240;
    private static final int H = 336;
    private static final int ARC = 20;

    private static final String[] RANKS = {"2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K", "A"};
    private static final String[] SUITS = {"C", "D", "H", "S"};
    private static final String[] GLYPHS = {"\u2663", "\u2666", "\u2665", "\u2660"};

    private static final Color INK = new Color(0x1a1a1f);
    private static final Color RED = new Color(0xc62828);
    private static final Color PAPER = new Color(0xfdfdfb);
    private static final Color EDGE = new Color(0xcfcfd6);
    private static final Color INNER = new Color(0xe7e7ee);

    private static Font serif(int style, int size) {
        return new Font("Serif", style, size);
    }

    private static Font symbol(int style, int size) {
        return new Font("Segoe UI Symbol", style, size);
    }

    public static void main(String[] args) throws Exception {
        File dir = new File("resources");
        if (!dir.isDirectory() && !dir.mkdirs()) {
            throw new IllegalStateException("No se pudo crear " + dir.getAbsolutePath());
        }
        for (int s = 0; s < SUITS.length; s++) {
            for (String rank : RANKS) {
                String name = rank + SUITS[s] + ".png";
                ImageIO.write(draw(rank, s), "png", new File(dir, name));
            }
        }
        System.out.println("Generadas 52 cartas en " + dir.getAbsolutePath());
    }

    private static BufferedImage draw(String rank, int suit) throws Exception {
        BufferedImage img = new BufferedImage(W, H, BufferedImage.TYPE_INT_ARGB);
        Graphics2D g = img.createGraphics();
        g.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON);
        g.setRenderingHint(RenderingHints.KEY_TEXT_ANTIALIASING, RenderingHints.VALUE_TEXT_ANTIALIAS_ON);
        g.setRenderingHint(RenderingHints.KEY_RENDERING, RenderingHints.VALUE_RENDER_QUALITY);
        g.setRenderingHint(RenderingHints.KEY_STROKE_CONTROL, RenderingHints.VALUE_STROKE_PURE);

        Color color = (suit == 1 || suit == 2) ? RED : INK;

        // Sombra exterior suave.
        for (int i = 6; i >= 1; i--) {
            g.setColor(new Color(0, 0, 0, 6));
            g.fill(new RoundRectangle2D.Double(1 + i * 0.8, 2 + i * 0.8, W - 2 - i * 1.6, H - 2 - i * 1.6, ARC, ARC));
        }

        // Papel.
        g.setColor(PAPER);
        g.fill(new RoundRectangle2D.Double(1, 1, W - 2, H - 2, ARC, ARC));
        g.setColor(EDGE);
        g.setStroke(new BasicStroke(2f));
        g.draw(new RoundRectangle2D.Double(1, 1, W - 2, H - 2, ARC, ARC));

        // Marco interior muy tenue.
        g.setColor(INNER);
        g.setStroke(new BasicStroke(1f));
        g.draw(new RoundRectangle2D.Double(10, 10, W - 20, H - 20, ARC * 0.6, ARC * 0.6));

        // Esquinas.
        drawCorner(g, rank, GLYPHS[suit], color, 18, 20, false);
        drawCorner(g, rank, GLYPHS[suit], color, W - 18, H - 20, true);

        // Centro.
        switch (rank) {
            case "A" -> {
                g.setFont(symbol(Font.PLAIN, 150));
                drawCentered(g, GLYPHS[suit], W / 2.0, H / 2.0 + 16, color);
                g.setColor(new Color(color.getRed(), color.getGreen(), color.getBlue(), 40));
                g.setStroke(new BasicStroke(2f));
                g.draw(new Ellipse2D.Double(W / 2.0 - 62, H / 2.0 - 62, 124, 124));
            }
            case "J", "Q", "K" -> {
                // Panel de figura estilizado.
                g.setColor(new Color(color.getRed(), color.getGreen(), color.getBlue(), 14));
                g.fill(new RoundRectangle2D.Double(46, 74, W - 92, H - 148, 18, 18));
                g.setColor(new Color(color.getRed(), color.getGreen(), color.getBlue(), 55));
                g.setStroke(new BasicStroke(1.4f));
                g.draw(new RoundRectangle2D.Double(46, 74, W - 92, H - 148, 18, 18));

                g.setFont(serif(Font.BOLD, 92));
                drawCentered(g, rank, W / 2.0, H / 2.0 - 6, color);
                g.setFont(symbol(Font.PLAIN, 58));
                drawCentered(g, GLYPHS[suit], W / 2.0, H / 2.0 + 70, color);

                // Adornos.
                g.setColor(new Color(color.getRed(), color.getGreen(), color.getBlue(), 70));
                g.setStroke(new BasicStroke(1.2f));
                g.draw(new Line2D.Double(72, H / 2.0 + 110, W - 72, H / 2.0 + 110));
            }
            default -> drawPips(g, rank, suit, color);
        }

        g.dispose();
        return img;
    }

    private static void drawCorner(Graphics2D g, String rank, String glyph, Color color,
                                   double cx, double cy, boolean flip) {
        AffineTransform saved = g.getTransform();
        if (flip) {
            g.rotate(Math.PI, cx, cy);
        }
        g.setColor(color);
        g.setFont(serif(Font.BOLD, rank.equals("10") ? 34 : 42));
        FontMetrics fm = g.getFontMetrics();
        int rankWidth = fm.stringWidth(rank);
        g.drawString(rank, (float) (cx - rankWidth / 2.0), (float) (cy + fm.getAscent() * 0.35));

        g.setFont(symbol(Font.PLAIN, 30));
        FontMetrics sm = g.getFontMetrics();
        int suitWidth = sm.stringWidth(glyph);
        g.drawString(glyph, (float) (cx - suitWidth / 2.0), (float) (cy + 35 + sm.getAscent() * 0.4));
        g.setTransform(saved);
    }

    private static void drawPips(Graphics2D g, String rank, int suit, Color color) {
        int n = Integer.parseInt(rank);
        double[][] positions = switch (n) {
            case 2 -> new double[][]{{.5, .25}, {.5, .75}};
            case 3 -> new double[][]{{.5, .22}, {.5, .5}, {.5, .78}};
            case 4 -> new double[][]{{.3, .22}, {.7, .22}, {.3, .78}, {.7, .78}};
            case 5 -> new double[][]{{.3, .22}, {.7, .22}, {.5, .5}, {.3, .78}, {.7, .78}};
            case 6 -> new double[][]{{.3, .2}, {.7, .2}, {.3, .5}, {.7, .5}, {.3, .8}, {.7, .8}};
            case 7 -> new double[][]{{.3, .19}, {.7, .19}, {.5, .34}, {.3, .46}, {.7, .46}, {.3, .73}, {.7, .73}};
            case 8 -> new double[][]{{.3, .18}, {.7, .18}, {.5, .31}, {.3, .44}, {.7, .44}, {.5, .63}, {.3, .76}, {.7, .76}};
            case 9 -> new double[][]{{.3, .17}, {.7, .17}, {.3, .39}, {.7, .39}, {.5, .5}, {.3, .61}, {.7, .61}, {.3, .83}, {.7, .83}};
            default -> new double[][]{{.3, .16}, {.7, .16}, {.5, .28}, {.3, .4}, {.7, .4}, {.3, .6}, {.7, .6}, {.5, .72}, {.3, .84}, {.7, .84}};
        };
        g.setFont(symbol(Font.PLAIN, n <= 3 ? 64 : 50));
        for (double[] p : positions) {
            drawCentered(g, GLYPHS[suit], p[0] * W, p[1] * H, color);
        }
    }

    private static void drawCentered(Graphics2D g, String text, double cx, double cy, Color color) {
        g.setColor(color);
        FontMetrics fm = g.getFontMetrics();
        int w = fm.stringWidth(text);
        int h = fm.getAscent();
        g.drawString(text, (float) (cx - w / 2.0), (float) (cy + h / 2.0 - 2));
    }
}
