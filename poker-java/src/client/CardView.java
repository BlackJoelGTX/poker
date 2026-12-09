package client;

import javafx.scene.Node;
import javafx.scene.layout.StackPane;
import javafx.scene.paint.Color;
import javafx.scene.shape.Rectangle;
import javafx.scene.text.Font;
import javafx.scene.text.Text;
import model.Card;

/** Fábrica de vistas de carta: frente, dorso y hueco vacío. */
public final class CardView {
    private static final double RATIO = 1.4;

    private CardView() { }

    public static Node front(int cardId, double width) {
        javafx.scene.image.Image image = CardImageCache.get(cardId);
        if (image != null) {
            javafx.scene.image.ImageView view = new javafx.scene.image.ImageView(image);
            view.setFitWidth(width);
            view.setPreserveRatio(true);
            view.getStyleClass().add("card-front");
            return view;
        }
        Card card = Card.fromId(cardId);
        StackPane pane = new StackPane(new Text(card.toString()));
        pane.setPrefSize(width, width * RATIO);
        pane.getStyleClass().add("card-placeholder");
        return pane;
    }

    public static Node back(double width) {
        double height = width * RATIO;
        Rectangle rect = new Rectangle(0, 0, width, height);
        rect.setArcWidth(width * 0.14);
        rect.setArcHeight(width * 0.14);
        rect.setStyle("-fx-fill: linear-gradient(#1d4e89, #0d2748); "
                + "-fx-stroke: #d8b45a; -fx-stroke-width: 2;");
        Text mark = new Text("♠");
        mark.setFont(Font.font(20));
        mark.setFill(Color.web("#d8b45a"));
        StackPane pane = new StackPane(rect, mark);
        pane.setPrefSize(width, height);
        pane.getStyleClass().add("card-back");
        return pane;
    }

    public static Node slot(double width) {
        Rectangle rect = new Rectangle(0, 0, width, width * RATIO);
        rect.setArcWidth(width * 0.14);
        rect.setArcHeight(width * 0.14);
        rect.setStyle("-fx-fill: rgba(255,255,255,0.04); "
                + "-fx-stroke: rgba(255,255,255,0.25); -fx-stroke-width: 1.5; "
                + "-fx-stroke-dash-array: 6 5;");
        StackPane pane = new StackPane(rect);
        pane.setPrefSize(width, width * RATIO);
        pane.getStyleClass().add("card-slot");
        return pane;
    }
}
