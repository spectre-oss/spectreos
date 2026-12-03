import androidx.constraintlayout.core.motion.utils.CurveFit;

public class BhooTimeCycleCurveProbe {
  public static void main(String[] args) {
    double[] time = {0, 0.5, 1};
    double[][] values = {{0}, {10}, {0}};
    for (int type : new int[]{CurveFit.SPLINE, CurveFit.LINEAR}) {
      System.out.printf("%s: %.3f%n", type == CurveFit.SPLINE ? "spline" : "linear",
          CurveFit.get(type, time, values).getPos(0.25, 0));
    }
  }
}
