import androidx.constraintlayout.core.widgets.*;
import androidx.constraintlayout.core.widgets.ConstraintAnchor.Type;

public class BhooRtlChainProbe {
  static void run(boolean rtl, int leftStyle, int rightStyle, float leftBias, float rightBias) {
    var root = new ConstraintWidgetContainer(348, 200);
    root.setOptimizationLevel(0);
    root.setRtl(rtl);
    var left = new ConstraintWidget(60, 40);
    var right = new ConstraintWidget(60, 40);
    root.add(left); root.add(right);
    left.setHorizontalChainStyle(leftStyle); right.setHorizontalChainStyle(rightStyle);
    left.setHorizontalBiasPercent(leftBias); right.setHorizontalBiasPercent(rightBias);
    left.connect(Type.LEFT, root, Type.LEFT); left.connect(Type.RIGHT, right, Type.LEFT);
    right.connect(Type.LEFT, left, Type.RIGHT); right.connect(Type.RIGHT, root, Type.RIGHT);
    left.connect(Type.TOP, root, Type.TOP); right.connect(Type.TOP, root, Type.TOP);
    root.layout();
    System.out.printf("rtl=%s styles=%d,%d biases=%.2f,%.2f => %d,%d%n", rtl, leftStyle, rightStyle, leftBias, rightBias, left.getX(), right.getX());
  }
  public static void main(String[] args) {
    for (boolean rtl : new boolean[]{false, true}) {
      run(rtl, 2, 0, 0.20f, 0.80f);
      run(rtl, 0, 2, 0.20f, 0.80f);
      run(rtl, 2, 2, 0.20f, 0.80f);
    }
  }
}
