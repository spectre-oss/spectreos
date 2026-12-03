// Compare unconventional Schlick parameters with the pinned AndroidX core.
import androidx.constraintlayout.core.motion.utils.Easing;

public class BhooSchlickParametersProbe {
    public static void main(String[] args) {
        for (String curve : new String[] {"Schlick(-1,2,0)", "Schlick(0,-0.5,0)"}) {
            System.out.println(curve + " at 0.5 = " + Easing.getInterpolator(curve).get(0.5));
        }
    }
}
