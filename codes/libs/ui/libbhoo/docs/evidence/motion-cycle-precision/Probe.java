package androidx.constraintlayout.core.motion.utils;

public class Probe {
    public static void main(String[] args) {
        var oscillator = new RefCycle.CycleOscillator(0, null, 0, 2);
        oscillator.setPoint(0, 10, 4f, 0.1f, 0.12345679f, 1000000f);
        oscillator.setPoint(1, 90, 8f, 0.3f, 0.9876543f, 1500000f);
        oscillator.setup(1f);
        for (float progress : new float[] {0.15f, 0.31f, 0.47f, 0.83f}) {
            System.out.printf("%.2f %.9f%n", progress, (float) oscillator.getValues(progress));
        }
        var curved = new RefCycle.CycleOscillator(0, null, 0, 3);
        curved.setPoint(0, 0, 1f, 0f, 0f, 0f);
        curved.setPoint(1, 50, 1f, 0f, 0f, 10f);
        curved.setPoint(2, 100, 1f, 0f, 0f, 10f);
        curved.setup(1f);
        for (float progress : new float[] {0.25f, 0.75f}) {
            System.out.printf("curve %.2f %.9f%n", progress, (float) curved.getValues(progress));
        }
    }
}
