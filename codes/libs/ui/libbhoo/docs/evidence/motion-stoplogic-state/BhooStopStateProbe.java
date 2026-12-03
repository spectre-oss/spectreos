import androidx.constraintlayout.core.motion.utils.StopLogicEngine;

public class BhooStopStateProbe {
    public static void main(String[] args) {
        StopLogicEngine engine = new StopLogicEngine();
        engine.config(0.2f, 0.8f, 0.2f, 0.7f, 1f, 2f);
        for (float time : new float[] {0.5f, 0.6f, 1.0f, 2.0f, 10.0f}) {
            System.out.printf("fresh %.3f %.9f %.9f %s%n", time,
                engine.getInterpolation(time), engine.getVelocity(), engine.isStopped());
        }
        engine.config(0.2f, 0.8f, 0.2f, 0.7f, 1f, 0.3f);
        engine.getInterpolation(10f);
        engine.config(0.2f, 0.8f, 2f, 0.7f, 1f, 2f);
        for (float time : new float[] {0.6f, 1.0f, 2.0f}) {
            System.out.printf("reused %.3f %.9f %.9f %s%n", time,
                engine.getInterpolation(time), engine.getVelocity(), engine.isStopped());
        }
        engine = new StopLogicEngine();
        engine.config(0f, 0.7f, 1.1f, 0.1f, 1f, 0.5f);
        for (float time : new float[] {0f, 0.1f, 0.5f, 1f, 2f}) {
            System.out.printf("over-limit %.3f %.9f %.9f %s%n", time,
                engine.getInterpolation(time), engine.getVelocity(), engine.isStopped());
        }
        engine = new StopLogicEngine();
        engine.config(0.8f, 0.2f, -0.2f, 0.7f, 1f, 0.3f);
        for (float time : new float[] {0.5f, 0.6f, 0.7f}) {
            System.out.printf("reverse %.3f %.9f %.9f %s%n", time,
                engine.getInterpolation(time), engine.getVelocity(), engine.isStopped());
        }
        engine = new StopLogicEngine();
        engine.config(0.9009004831314087f, 0.11320596188306808f, -0.2f, 0.7f, 1f, 2f);
        for (float time : new float[] {2f, 10f}) {
            System.out.printf("rounding %.3f %.9f %.9f %s%n", time,
                engine.getInterpolation(time), engine.getVelocity(), engine.isStopped());
        }
    }
}
