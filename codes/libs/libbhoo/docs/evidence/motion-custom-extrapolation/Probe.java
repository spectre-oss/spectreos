import androidx.constraintlayout.core.motion.utils.LinearCurveFit;
import androidx.constraintlayout.core.motion.utils.MonotonicCurveFit;

public class Probe {
    public static void main(String[] args) {
        double[] times = {0, 0.5, 1};
        double[][] values = {{2}, {10}, {14}};
        var linear = new LinearCurveFit(times, values);
        var precision = new LinearCurveFit(new double[] {0.17, 0.83},
                new double[][] {{23330008}, {-91820848}});
        double[] preciseSample = new double[1];
        precision.getPos((double) 0.42015293f, preciseSample);
        System.out.printf("linear precision %.15f%n", preciseSample[0]);
        var spline = new MonotonicCurveFit(times, values);
        float[] sample = new float[1];
        for (double t : new double[] {-0.5, 0, 0.5, 1, 1.5}) {
            linear.getPos(t, sample);
            float l = sample[0];
            spline.getPos(t, sample);
            System.out.printf("%.1f %.4f %.4f%n", t, l, sample[0]);
        }
        int[][] colors = {{16, 64, 200, 64}, {240, 192, 50, 192}};
        double[][] channels = new double[2][4];
        for (int i = 0; i < 2; i++) {
            for (int j = 0; j < 4; j++) {
                float channel = colors[i][j] / 255.0f;
                channels[i][j] = j == 3 ? channel : (float) Math.pow(channel, 2.2);
            }
        }
        var color = new LinearCurveFit(new double[] {0, 1}, channels);
        float[] rgba = new float[4];
        for (double t : new double[] {-0.5, 0.5, 1.5}) {
            color.getPos(t, rgba);
            System.out.printf("color %.1f", t);
            for (int i = 0; i < 4; i++) {
                float corrected = i == 3 ? rgba[i] : (float) Math.pow(rgba[i], 1.0 / 2.2);
                int component = (int) (corrected * 255.0f);
                System.out.printf(" %d", Math.max(0, Math.min(255, component)));
            }
            System.out.println();
        }
        var envelope = new MonotonicCurveFit(new double[] {0.25, 0.75}, new double[][] {{2, 3}, {6, 5}});
        float[] fields = new float[2];
        for (double t : new double[] {0, 0.25, 0.75, 1}) {
            envelope.getPos(t, fields);
            System.out.printf("envelope %.2f %.3f %.3f%n", t, fields[0], fields[1]);
        }
        for (double[] duplicateTimes : new double[][] {{0, 0, 1}, {0, 1, 1}}) {
            var duplicateLinear = new LinearCurveFit(duplicateTimes, values);
            var duplicateSpline = new MonotonicCurveFit(duplicateTimes, values);
            for (double t : new double[] {-0.5, 0, 0.5, 1, 1.5}) {
                duplicateLinear.getPos(t, sample); float l = sample[0];
                duplicateSpline.getPos(t, sample);
                System.out.printf("duplicate %.0f %.1f %s %s%n", duplicateTimes[1], t, l, sample[0]);
            }
        }
    }
}
