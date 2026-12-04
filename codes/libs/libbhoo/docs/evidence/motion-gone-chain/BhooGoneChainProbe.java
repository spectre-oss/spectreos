import androidx.constraintlayout.core.widgets.*;
import androidx.constraintlayout.core.widgets.ConstraintAnchor.Type;

public class BhooGoneChainProbe {
  static void run(int gone, int style, boolean rtl, boolean margins) {
    var root = new ConstraintWidgetContainer(348, 200);
    root.setOptimizationLevel(0); root.setRtl(rtl);
    var a = new ConstraintWidget(60,40); var b = new ConstraintWidget(60,40); var c = new ConstraintWidget(60,40);
    var observer = new ConstraintWidget(10,10);
    root.add(a); root.add(b); root.add(c); root.add(observer);
    for (var v : new ConstraintWidget[]{a,b,c}) { v.setHorizontalChainStyle(style); v.setHorizontalBiasPercent(0.25f); v.connect(Type.TOP,root,Type.TOP); }
    a.connect(Type.LEFT,root,Type.LEFT); a.connect(Type.RIGHT,b,Type.LEFT);
    b.connect(Type.LEFT,a,Type.RIGHT); b.connect(Type.RIGHT,c,Type.LEFT);
    c.connect(Type.LEFT,b,Type.RIGHT); c.connect(Type.RIGHT,root,Type.RIGHT);
    if (margins) {
      a.getAnchor(Type.LEFT).setMargin(11); a.getAnchor(Type.RIGHT).setMargin(10); a.getAnchor(Type.RIGHT).setGoneMargin(13);
      b.getAnchor(Type.LEFT).setMargin(20); b.getAnchor(Type.LEFT).setGoneMargin(14);
      b.getAnchor(Type.RIGHT).setMargin(30); b.getAnchor(Type.RIGHT).setGoneMargin(15);
      c.getAnchor(Type.LEFT).setMargin(40); c.getAnchor(Type.LEFT).setGoneMargin(17); c.getAnchor(Type.RIGHT).setMargin(12);
    }
    var items = new ConstraintWidget[]{a,b,c}; items[gone].setVisibility(ConstraintWidget.GONE);
    observer.connect(Type.LEFT,items[gone],Type.RIGHT); observer.connect(Type.TOP,root,Type.TOP);
    root.layout();
    System.out.printf("gone=%d style=%d rtl=%s margins=%s => %d,%d,%d observer=%d%n", gone, style, rtl, margins, a.getX(),b.getX(),c.getX(),observer.getX());
  }
  static void runMultiple(int mask, int style, boolean rtl, boolean margins) {
    var root = new ConstraintWidgetContainer(348, 200);
    root.setOptimizationLevel(0); root.setRtl(rtl);
    var a = new ConstraintWidget(60,40); var b = new ConstraintWidget(60,40); var c = new ConstraintWidget(60,40);
    var items = new ConstraintWidget[]{a,b,c};
    for (var v : items) { root.add(v); v.setHorizontalChainStyle(style); v.setHorizontalBiasPercent(0.25f); v.connect(Type.TOP,root,Type.TOP); }
    a.connect(Type.LEFT,root,Type.LEFT); a.connect(Type.RIGHT,b,Type.LEFT);
    b.connect(Type.LEFT,a,Type.RIGHT); b.connect(Type.RIGHT,c,Type.LEFT);
    c.connect(Type.LEFT,b,Type.RIGHT); c.connect(Type.RIGHT,root,Type.RIGHT);
    if (margins) {
      a.getAnchor(Type.LEFT).setMargin(11); a.getAnchor(Type.RIGHT).setMargin(10); a.getAnchor(Type.RIGHT).setGoneMargin(13);
      b.getAnchor(Type.LEFT).setMargin(20); b.getAnchor(Type.LEFT).setGoneMargin(14);
      b.getAnchor(Type.RIGHT).setMargin(30); b.getAnchor(Type.RIGHT).setGoneMargin(15);
      c.getAnchor(Type.LEFT).setMargin(40); c.getAnchor(Type.LEFT).setGoneMargin(17); c.getAnchor(Type.RIGHT).setMargin(12);
    }
    var observers = new ConstraintWidget[3];
    for (int i=0;i<3;i++) {
      if ((mask & (1 << i)) != 0) items[i].setVisibility(ConstraintWidget.GONE);
      observers[i] = new ConstraintWidget(10,10); root.add(observers[i]);
      observers[i].connect(Type.LEFT,items[i],Type.RIGHT); observers[i].connect(Type.TOP,root,Type.TOP);
    }
    root.layout();
    System.out.printf("mask=%d style=%d rtl=%s margins=%s => %d,%d,%d observers=%d,%d,%d%n",mask,style,rtl,margins,
        a.getX(),b.getX(),c.getX(),observers[0].getX(),observers[1].getX(),observers[2].getX());
  }
  public static void main(String[] args) {
    for (boolean rtl : new boolean[]{false,true}) for (boolean margins : new boolean[]{false,true}) for (int style=0;style<3;style++) for (int gone=0;gone<3;gone++) run(gone,style,rtl,margins);
    for (boolean rtl : new boolean[]{false,true}) for (boolean margins : new boolean[]{false,true}) for (int style=0;style<3;style++) for (int mask : new int[]{3,5,6,7}) runMultiple(mask,style,rtl,margins);
  }
}
