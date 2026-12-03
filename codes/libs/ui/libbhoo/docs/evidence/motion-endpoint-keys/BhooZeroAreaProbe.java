import androidx.constraintlayout.core.motion.utils.Oscillator;

public class BhooZeroAreaProbe {
    public static void main(String[] args) {
        for (float[] periods : new float[][] {{0, 0, 0}, {1, -1, 1}}) {
            for (int shape : new int[] {Oscillator.SIN_WAVE, Oscillator.SQUARE_WAVE}) {
                Oscillator oscillator = new Oscillator();
                oscillator.setType(shape, null);
                for (int index = 0; index < periods.length; index++) {
                    oscillator.addPoint(index * 0.5, periods[index]);
                }
                oscillator.normalize();
                System.out.printf("%s shape=%d:", java.util.Arrays.toString(periods), shape);
                for (double progress : new double[] {0.0, 0.25, 0.5, 0.75, 1.0}) {
                    System.out.print(" " + oscillator.getValue(progress, 0.0));
                }
                System.out.println();
            }
        }
    }
}
