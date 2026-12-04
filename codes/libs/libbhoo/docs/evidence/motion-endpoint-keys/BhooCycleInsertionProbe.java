import androidx.constraintlayout.core.motion.utils.KeyCycleOscillator;

public class BhooCycleInsertionProbe {
    public static void main(String[] args) {
        for (float period : new float[] {1.0f, -1.0f}) {
            KeyCycleOscillator oscillator = KeyCycleOscillator.makeWidgetCycle("translationX");
            oscillator.setPoint(50, 0, null, 0, period, 0, 0, 1);
            oscillator.setup(1);
            System.out.printf("period %.1f:", period);
            for (float progress : new float[] {.125f, .25f, .375f, .625f, .75f}) {
                System.out.printf(" %.8f", oscillator.get(progress));
            }
            System.out.println();
        }
        KeyCycleOscillator custom = KeyCycleOscillator.makeWidgetCycle("translationX");
        custom.setPoint(50, 7, "wave(0,0.1,1,0)", 0, 1, 20, 0, 10);
        custom.setup(1);
        System.out.print("custom:");
        for (float progress : new float[] {.125f, .25f, .5f, .75f}) {
            System.out.printf(" %.8f", custom.get(progress));
        }
        System.out.println();
        for (int frame : new int[] {30, 50, 70}) {
            KeyCycleOscillator oscillator = KeyCycleOscillator.makeWidgetCycle("translationX");
            oscillator.setPoint(frame, 0, null, 0, 1, 0, 0, 1);
            oscillator.setup(1);
            float progress = frame / 100.0f;
            System.out.printf("frame %d at float progress %.9f: %.8f%n", frame, progress, oscillator.get(progress));
        }
        KeyCycleOscillator fast = KeyCycleOscillator.makeWidgetCycle("translationX");
        fast.setPoint(50, 0, null, 0, 100000, 0, 0, 1);
        fast.setup(1);
        for (float progress : new float[] {.1234567f, .2345678f, .654321f}) {
            System.out.printf("fast %.7f: %.8f%n", progress, fast.get(progress));
        }
        KeyCycleOscillator fastCustom = KeyCycleOscillator.makeWidgetCycle("translationX");
        fastCustom.setPoint(50, 7, "wave(0,0.1,1,0)", 0, 100000, 0, 0, 1);
        fastCustom.setup(1);
        for (float progress : new float[] {.1234567f, .2345678f, .654321f}) {
            System.out.printf("fast custom %.7f: %.8f%n", progress, fastCustom.get(progress));
        }
    }
}
