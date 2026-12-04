import androidx.constraintlayout.core.motion.utils.SpringStopEngine;

public class BhooZeroSpringProbe {
    public static void main(String[] args) {
        SpringStopEngine spring = new SpringStopEngine();
        float damping = args.length > 0 ? Float.parseFloat(args[0]) : 0f;
        float threshold = args.length > 1 ? Float.parseFloat(args[1]) : 0f;
        float stiffness = args.length > 2 ? Float.parseFloat(args[2]) : 100f;
        spring.springConfig(0.6f, 1f, 0f, 1f, stiffness, damping, threshold, 0);
        for (float time : new float[] {0.016f, 0.033f, 0.083f, 0.166f, 0.416f}) {
            System.out.printf("%.3f %.9f %s%n", time, spring.getInterpolation(time), spring.isStopped());
        }
    }
}
