import androidx.constraintlayout.core.motion.utils.ArcCurveFit;

public class BhooPositionEndpointArcProbe {
  static void run(int mode, double[] times, double[][] positions) {
    ArcCurveFit fit = new ArcCurveFit(new int[]{mode, -1, -1}, times, positions);
    double[] point = new double[2];
    System.out.print("mode " + mode + " " + java.util.Arrays.toString(times) + " end " + java.util.Arrays.toString(positions[2]));
    for (double progress : new double[]{-0.2, 0, 0.5, 1, 1.2}) {
      fit.getPos(progress, point);
      System.out.printf(" => %.3f,%.3f", point[0], point[1]);
    }
    System.out.println();
  }
  public static void main(String[] args) {
    for (int mode : new int[]{0, 1, 2, 3, 4, 5}) {
      run(mode, new double[]{0,0,1}, new double[][]{{0,0},{20,20},{100,100}});
      run(mode, new double[]{0,1,1}, new double[][]{{0,0},{80,80},{100,100}});
      run(mode, new double[]{0,1,1}, new double[][]{{0,0},{-80,-80},{-100,-100}});
    }
  }
}
