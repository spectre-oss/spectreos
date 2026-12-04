import androidx.constraintlayout.core.motion.utils.SpringStopEngine;
public class BhooSpringProbe {
  static void run(float velocity) {
    var s = new SpringStopEngine();
    s.springConfig(0.6f,1f,velocity,1f,100f,5f,0.001f,2);
    for (float t : new float[]{0.016f,0.033f,0.083f,0.166f,0.416f,1.416f})
      System.out.printf("initial=%.1f t=%.3f pos=%.9f velocity=%.9f%n",velocity,t,s.getInterpolation(t),s.getVelocity(t));
    s.springConfig(0.5f,0f,-velocity,1f,100f,5f,0.001f,1);
    for (float t : new float[]{0.016f,0.083f,0.25f})
      System.out.printf("restart=%.1f t=%.3f pos=%.9f velocity=%.9f%n",velocity,t,s.getInterpolation(t),s.getVelocity(t));
  }
  public static void main(String[] args) {
    run(0f);run(1f);run(-1f);
    var retained = new SpringStopEngine();
    retained.springConfig(0.6f,1f,0f,1f,100f,5f,0.001f,2);
    for (float t : new float[]{0.016f,0.033f,0.083f,0.016f,0.032f})
      System.out.printf("retained t=%.3f pos=%.9f%n",t,retained.getInterpolation(t));
  }
}
