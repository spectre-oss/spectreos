import androidx.constraintlayout.core.motion.utils.KeyCycleOscillator;

public class BhooDuplicateCycleProbe {
  static void run(int[] frames, float[] values) {
    KeyCycleOscillator oscillator = KeyCycleOscillator.makeWidgetCycle("translationX");
    for (int i = 0; i < frames.length; i++)
      oscillator.setPoint(frames[i], 0, null, 0, 1, 0, 0, values[i]);
    try {
      oscillator.setup(1);
      System.out.printf("%s => %.3f %.3f %.3f%n", java.util.Arrays.toString(frames),
          oscillator.get(.25f), oscillator.get(.5f), oscillator.get(.75f));
    } catch (RuntimeException error) {
      System.out.printf("%s => %s%n", java.util.Arrays.toString(frames), error.getClass().getSimpleName());
    }
  }
  public static void main(String[] args) {
    run(new int[]{50,50}, new float[]{2,8});
    run(new int[]{25,50,50,75}, new float[]{1,2,8,4});
    run(new int[]{0,25,25,50,75,100}, new float[]{1,2,8,4,6,3});
  }
}
