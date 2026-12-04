import androidx.constraintlayout.core.motion.utils.SpringStopEngine;

public class BhooSpringStoppedProbe {
    public static void main(String[] args) {
        SpringStopEngine spring = new SpringStopEngine();
        spring.springConfig(0.9995f, 1f, 0f, 1f, 100f, 5f, 0.001f, 0);
        for (float time : new float[] {0f, 0.016f}) {
            System.out.printf("%.3f %.9f %s%n", time, spring.getInterpolation(time), spring.isStopped());
        }
    }
}
