import androidx.constraintlayout.core.motion.utils.SplineSet;

public class BhooDuplicateProbe {
  static void run(int[] frames, float[] values) {
    SplineSet spline = SplineSet.makeSpline("alpha", 0);
    for (int i = 0; i < frames.length; i++) spline.setPoint(frames[i], values[i]);
    spline.setPoint(0, 1); spline.setPoint(100, 1); spline.setup(1);
    System.out.printf("%s => %.2f %.2f %.2f%n", java.util.Arrays.toString(frames), spline.get(0), spline.get(.5f), spline.get(1));
  }
  public static void main(String[] args) {
    run(new int[]{50, 50}, new float[]{.2f, .8f});
    run(new int[]{50, 20, 50}, new float[]{.2f, .4f, .8f});
    run(new int[]{100, 0, 100, 50}, new float[]{.2f, .4f, .8f, .6f});
  }
}
