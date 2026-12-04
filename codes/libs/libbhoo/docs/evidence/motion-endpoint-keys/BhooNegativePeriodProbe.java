import androidx.constraintlayout.core.motion.utils.Oscillator;

public class BhooNegativePeriodProbe {
    public static void main(String[] args) {
        Oscillator oscillator = new Oscillator();
        oscillator.setType(Oscillator.SIN_WAVE, null);
        for (double position : new double[] {0.0, 0.5, 1.0}) {
            oscillator.addPoint(position, -1.0f);
        }
        oscillator.normalize();
        for (double progress : new double[] {0.125, 0.25, 0.75}) {
            System.out.printf("%.3f %.8f%n", progress, oscillator.getValue(progress, 0.0));
        }
    }
}
