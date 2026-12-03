import androidx.constraintlayout.core.motion.utils.SplineSet;
public class BhooEndpointProbe {
  static void run(int... keys) {
    SplineSet s = SplineSet.makeSpline("rotation", 0);
    for (int k : keys) s.setPoint(k, k == 0 ? 99 : k == 100 ? 88 : 44);
    s.setPoint(0, 30); s.setPoint(100, 60); s.setup(1);
    System.out.printf("%s => %.1f %.1f %.1f%n", java.util.Arrays.toString(keys), s.get(0), s.get(.5f), s.get(1));
  }
  public static void main(String[] args) {run(0);run(100);run(0,100);run(0,50,100);run(100,0,50);}
}
