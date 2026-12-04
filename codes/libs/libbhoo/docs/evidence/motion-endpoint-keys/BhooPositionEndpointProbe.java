import androidx.constraintlayout.core.motion.utils.CurveFit;

public class BhooPositionEndpointProbe {
  static void run(double[] times, double[][] values) {
    for (int type : new int[]{CurveFit.SPLINE, CurveFit.LINEAR}) {
      CurveFit fit = CurveFit.get(type, times, values);
      double[] result = new double[1];
      double[] samples = new double[3];
      double[] progress = {0, 0.5, 1};
      for (int i = 0; i < progress.length; i++) {
        fit.getPos(progress[i], result);
        samples[i] = result[0];
      }
      System.out.printf("%s %s => %.3f %.3f %.3f%n",
          java.util.Arrays.toString(times), type == CurveFit.SPLINE ? "spline" : "linear",
          samples[0], samples[1], samples[2]);
    }
  }
  public static void main(String[] args) {
    run(new double[]{0,0,1}, new double[][]{{0},{20},{100}});
    run(new double[]{0,1,1}, new double[][]{{0},{80},{100}});
  }
}
