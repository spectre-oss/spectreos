import androidx.constraintlayout.core.motion.utils.CurveFit;
import androidx.constraintlayout.core.motion.utils.TimeCycleSplineSet;

public class BhooDuplicateTimeCycleProbe {
  static void run(int[] frames, float[] values) {
    TimeCycleSplineSet spline = new TimeCycleSplineSet() {};
    for (int i = 0; i < frames.length; i++) spline.setPoint(frames[i], values[i], 1, 0, 0);
    spline.setup(CurveFit.LINEAR);
    System.out.printf("%s => %.1f%n", java.util.Arrays.toString(frames), spline.getCurveFit().getPos(.5, 0));
  }
  public static void main(String[] args) {
    run(new int[]{50, 50}, new float[]{2, 8});
    run(new int[]{50, 20, 50}, new float[]{2, 4, 8});
    run(new int[]{50, 80, 50, 20}, new float[]{2, 4, 8, 6});
  }
}
