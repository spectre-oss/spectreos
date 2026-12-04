import androidx.constraintlayout.core.widgets.*;
import androidx.constraintlayout.core.widgets.ConstraintAnchor.Type;
public class BhooBaselineProbe {
  static void run(boolean gone, int goneMargin) {
    var root=new ConstraintWidgetContainer(348,220); root.setOptimizationLevel(0);
    var target=new ConstraintWidget(40,40); var text=new ConstraintWidget(60,40);
    root.add(target); root.add(text); text.setBaselineDistance(20); target.setBaselineDistance(12);
    target.connect(Type.LEFT,root,Type.LEFT); target.connect(Type.TOP,root,Type.TOP,100);
    text.connect(Type.LEFT,root,Type.LEFT);
    text.immediateConnect(Type.BASELINE,target,Type.TOP,5,goneMargin);
    if(gone) target.setVisibility(ConstraintWidget.GONE);
    root.layout();
    System.out.printf("gone=%s goneMargin=%d targetTop=%d baseline=%d%n",gone,goneMargin,target.getY(),text.getY()+text.getBaselineDistance());
  }
  static void guideline() {
    var root=new ConstraintWidgetContainer(348,220); root.setOptimizationLevel(0);
    var guide=new Guideline(); guide.setOrientation(Guideline.HORIZONTAL); guide.setGuideBegin(100); root.add(guide);
    var text=new ConstraintWidget(60,40); text.setBaselineDistance(20); root.add(text); text.connect(Type.LEFT,root,Type.LEFT);
    text.immediateConnect(Type.BASELINE,guide,Type.TOP,5,Integer.MIN_VALUE); root.layout();
    System.out.printf("guideline=%d baseline=%d%n",guide.getY(),text.getY()+text.getBaselineDistance());
  }
  static void barrier() {
    var root=new ConstraintWidgetContainer(348,220); root.setOptimizationLevel(0);
    var source=new ConstraintWidget(26,23); root.add(source); source.connect(Type.TOP,root,Type.TOP,100);
    var barrier=new Barrier(); barrier.setBarrierType(Barrier.BOTTOM); barrier.setMargin(8); barrier.add(source); root.add(barrier);
    var text=new ConstraintWidget(60,40); text.setBaselineDistance(20); root.add(text); text.connect(Type.LEFT,root,Type.LEFT);
    text.immediateConnect(Type.BASELINE,barrier,Type.TOP,5,Integer.MIN_VALUE); root.layout();
    System.out.printf("barrier=%d baseline=%d%n",barrier.getY(),text.getY()+text.getBaselineDistance());
  }
  public static void main(String[] args) { run(false,Integer.MIN_VALUE);run(true,Integer.MIN_VALUE);run(true,7);guideline();barrier(); }
}
