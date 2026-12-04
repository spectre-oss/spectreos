import androidx.constraintlayout.core.widgets.*;
import androidx.constraintlayout.core.widgets.ConstraintAnchor.Type;
import androidx.constraintlayout.core.widgets.ConstraintWidget.DimensionBehaviour;
public class BhooChainProbe {
  static void run(int minA,int maxA,int minB,int maxB,int style,float a,float b) {
    var root=new ConstraintWidgetContainer(348,200); root.setOptimizationLevel(0);
    var x=new ConstraintWidget(0,40); var y=new ConstraintWidget(0,40);
    root.add(x); root.add(y);
    for (var v:new ConstraintWidget[]{x,y}) v.setHorizontalDimensionBehaviour(DimensionBehaviour.MATCH_CONSTRAINT);
    x.setHorizontalMatchStyle(0,minA,maxA,1); y.setHorizontalMatchStyle(0,minB,maxB,1);
    x.setHorizontalWeight(a); y.setHorizontalWeight(b); x.setHorizontalChainStyle(style);
    x.connect(Type.LEFT,root,Type.LEFT); x.connect(Type.RIGHT,y,Type.LEFT);
    y.connect(Type.LEFT,x,Type.RIGHT); y.connect(Type.RIGHT,root,Type.RIGHT);
    x.connect(Type.TOP,root,Type.TOP); y.connect(Type.TOP,root,Type.TOP);
    root.layout();
    System.out.printf("%d,%d,%d,%d style%d weights%.1f,%.1f => %d:%d %d:%d%n",minA,maxA,minB,maxB,style,a,b,x.getX(),x.getWidth(),y.getX(),y.getWidth());
  }
  static void runGone(int gone, int style, boolean rtl) {
    var root=new ConstraintWidgetContainer(348,200); root.setOptimizationLevel(0); root.setRtl(rtl);
    var x=new ConstraintWidget(0,40); var y=new ConstraintWidget(0,40);
    root.add(x); root.add(y);
    for (var v:new ConstraintWidget[]{x,y}) {
      v.setHorizontalDimensionBehaviour(DimensionBehaviour.MATCH_CONSTRAINT);
      v.setHorizontalChainStyle(style); v.connect(Type.TOP,root,Type.TOP);
    }
    x.setHorizontalWeight(1); y.setHorizontalWeight(3);
    x.connect(Type.LEFT,root,Type.LEFT,11); x.connect(Type.RIGHT,y,Type.LEFT,10);
    y.connect(Type.LEFT,x,Type.RIGHT,20); y.connect(Type.RIGHT,root,Type.RIGHT,12);
    x.getAnchor(Type.RIGHT).setGoneMargin(13); y.getAnchor(Type.LEFT).setGoneMargin(14);
    if (gone==0) x.setVisibility(ConstraintWidget.GONE);
    if (gone==1) y.setVisibility(ConstraintWidget.GONE);
    root.layout();
    System.out.printf("gone=%d style=%d rtl=%s => %d:%d %d:%d%n",gone,style,rtl,x.getX(),x.getWidth(),y.getX(),y.getWidth());
  }
  public static void main(String[] args) {
    for(int s=0;s<3;s++) {run(0,100,0,0,s,1,1);run(0,60,0,0,s,1,3);run(150,0,0,0,s,1,3);run(180,0,0,80,s,1,1);run(50,90,120,160,s,1,1);run(0,0,0,0,s,0,-1);run(0,0,0,0,s,0,0);}
    for(boolean rtl:new boolean[]{false,true}) for(int style=0;style<3;style++) for(int gone:new int[]{-1,0,1}) runGone(gone,style,rtl);
  }
}
