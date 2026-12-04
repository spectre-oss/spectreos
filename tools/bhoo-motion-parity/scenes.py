"""Generate identical Android layouts and MotionScenes for both renderers."""

NAMESPACES = ('xmlns:android="http://schemas.android.com/apk/res/android" '
              'xmlns:app="http://schemas.android.com/apk/res-auto"')
COLOR = "#F04838"
BACKGROUND = "#17191D"
SIZE = 64
STEPS = 17


def constraint(name, x, y, width=14, height=10, motion=""):
    return f'''<Constraint android:id="@id/{name}" android:layout_width="{width}dp"
        android:layout_height="{height}dp" android:layout_marginLeft="{x}dp"
        android:layout_marginTop="{y}dp" app:layout_constraintLeft_toLeftOf="parent"
        app:layout_constraintTop_toTopOf="parent">{motion}</Constraint>'''


def key(kind, position, attributes):
    return (f'<{kind} app:motionTarget="@id/tile" app:framePosition="{position}" '
            f'{attributes} />')


CASES = {
    "linear": {},
    "resize": {"start": constraint("tile", 6, 8, 8, 20),
               "end": constraint("tile", 42, 43, 21, 8)},
    "path_arc": {"transition": 'app:pathMotionArc="startVertical"'},
    "key_position": {"keys": key("KeyPosition", 50, 'app:keyPositionType="parentRelative" '
                                 'app:percentX="0.22" app:percentY="0.75" app:curveFit="linear"')},
    "key_alpha": {"keys": key("KeyAttribute", 50, 'android:alpha="0.2" app:curveFit="linear"')},
    "key_transform": {"keys": key("KeyAttribute", 50, 'android:rotation="55" '
                                  'android:scaleX="1.5" android:scaleY="0.7" app:curveFit="linear"')},
    "stagger": {"transition": 'app:staggered="0.35"', "second": True},
    "key_cycle": {"keys": "".join(key("KeyCycle", pos, 'android:translationY="7dp" '
                                     'app:wavePeriod="1" app:waveShape="sin"') for pos in (0, 100))},
    "start_easing": {"start": constraint("tile", 6, 8, motion='<Motion app:transitionEasing="standard" />')},
    "inheritance": {"inheritance": True},
}


def write_scenes(resources):
    for subdir in ("xml", "layout"):
        (resources / subdir).mkdir(parents=True, exist_ok=True)
    for name, options in CASES.items():
        second = options.get("second", False)
        tile = f'<View android:id="@+id/tile" android:layout_width="14dp" android:layout_height="10dp" android:background="{COLOR}" />'
        other = ('<View android:id="@+id/other_tile" android:layout_width="11dp" '
                 'android:layout_height="12dp" android:background="#278BD2" />') if second else ""
        (resources / "layout" / f"{name}.xml").write_text(f'''
<androidx.constraintlayout.motion.widget.MotionLayout {NAMESPACES} android:id="@+id/motion"
    android:layout_width="match_parent" android:layout_height="match_parent" android:background="{BACKGROUND}"
    app:layoutDescription="@xml/{name}_scene">{tile}{other}
</androidx.constraintlayout.motion.widget.MotionLayout>
''')
        start = options.get("start", constraint("tile", 6, 8))
        end = options.get("end", constraint("tile", 44, 43))
        if second:
            start += constraint("other_tile", 18, 30, 11, 12)
            end += constraint("other_tile", 48, 12, 11, 12)
        derived = ""
        if options.get("inheritance"):
            # Leave Layout unspecified on the derived Constraint: AndroidX inherits
            # whole Constraint sections. The two derived sets supply transforms.
            start = '<Constraint android:id="@id/tile"><Transform android:translationX="-4dp" /></Constraint>'
            end = '<Constraint android:id="@id/tile"><Transform android:translationX="22dp" /></Constraint>'
            derived = 'app:deriveConstraintsFrom="@id/base"'
        base = f'<ConstraintSet android:id="@+id/base">{constraint("tile", 16, 29)}</ConstraintSet>' if derived else ""
        keys = options.get("keys", "")
        key_frame_set = f"<KeyFrameSet>{keys}</KeyFrameSet>" if keys else ""
        (resources / "xml" / f"{name}_scene.xml").write_text(f'''
<MotionScene {NAMESPACES}>
    <Transition android:id="@+id/edge" app:constraintSetStart="@id/start_state"
        app:constraintSetEnd="@id/end_state" app:duration="800" app:motionInterpolator="linear"
        {options.get("transition", "")}>{key_frame_set}</Transition>
    {base}
    <ConstraintSet android:id="@+id/start_state" {derived}>{start}</ConstraintSet>
    <ConstraintSet android:id="@+id/end_state" {derived}>{end}</ConstraintSet>
</MotionScene>
''')
