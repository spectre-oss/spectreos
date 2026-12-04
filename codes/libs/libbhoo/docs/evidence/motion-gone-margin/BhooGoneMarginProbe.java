import androidx.constraintlayout.core.widgets.*;
import androidx.constraintlayout.core.widgets.ConstraintAnchor.Type;
public class BhooGoneMarginProbe {
  public static void main(String[] args) {
    var root = new ConstraintWidgetContainer(600, 200); root.setOptimizationLevel(0);
    var guide = new Guideline(); guide.setOrientation(Guideline.VERTICAL); guide.setGuideBegin(200);
    var gone = new ConstraintWidget(40,40); gone.setVisibility(ConstraintWidget.GONE);
    var item = new ConstraintWidget(100,40);
    root.add(guide); root.add(gone); root.add(item);
    gone.connect(Type.LEFT,guide,Type.LEFT); item.connect(Type.LEFT,gone,Type.RIGHT,16);
    item.setGoneMargin(Type.LEFT,-20);
    root.layout();
    System.out.printf("goneMargin=-20 => gone.x=%d item.x=%d margin=%d%n", gone.getX(), item.getX(), item.getAnchor(Type.LEFT).getMargin());
  }
}
