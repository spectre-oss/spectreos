import androidx.constraintlayout.core.motion.Motion;
import androidx.constraintlayout.core.motion.MotionWidget;
import androidx.constraintlayout.core.motion.utils.KeyCache;

/** Probe a new core Motion controller initialized from an already sampled pose. */
public class BhooInterruptedProbe {
    public static void main(String[] args) {
        MotionWidget start = new MotionWidget();
        start.setBounds(80, 30, 140, 70);
        start.setRotationZ(30);
        start.setTranslationX(12);
        start.setScaleX(1.25f);
        MotionWidget end = new MotionWidget();
        end.setBounds(200, 80, 300, 140);
        end.setRotationZ(90);
        end.setTranslationX(32);
        end.setScaleX(0.75f);
        MotionWidget output = new MotionWidget();
        Motion motion = new Motion(output);
        motion.setStart(start);
        motion.setEnd(end);
        motion.setup(348, 220, 1, 0);
        KeyCache cache = new KeyCache();
        for (float p : new float[]{0, .25f, .5f, .75f, 1}) {
            motion.interpolate(output, p, 0, cache);
            System.out.printf("%.2f: %d,%d %dx%d rotation=%.2f tx=%.2f scaleX=%.2f%n",
                p, output.getLeft(), output.getTop(), output.getWidth(), output.getHeight(),
                output.getRotationZ(), output.getTranslationX(), output.getScaleX());
        }
    }
}
