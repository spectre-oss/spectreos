package org.spectreos.motionparity;

import android.app.Activity;
import android.content.Context;
import android.content.res.Configuration;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.os.Bundle;
import android.view.LayoutInflater;
import android.view.View;
import android.widget.FrameLayout;
import java.net.HttpURLConnection;
import java.net.URL;
import androidx.constraintlayout.motion.widget.MotionLayout;

public final class CaptureActivity extends Activity {
    private static final int FRAME = Cases.FRAME;
    private static final int STEPS = Cases.STEPS;
    private static final int BORDER = 4;
    private static final int MARKER = 0xfffc13d7;
    private static final int BACKGROUND = 0xff17191d;
    private FrameLayout stage;

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        getWindow().getDecorView().setSystemUiVisibility(
            View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY | View.SYSTEM_UI_FLAG_FULLSCREEN
            | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
            | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION | View.SYSTEM_UI_FLAG_LAYOUT_STABLE);
        stage = new FrameLayout(this);
        setContentView(stage);
        stage.post(() -> {
            try {
                capture();
            } catch (Throwable error) {
                android.widget.TextView diagnostic = new android.widget.TextView(this);
                diagnostic.setText(android.util.Log.getStackTraceString(error));
                stage.removeAllViews();
                stage.addView(diagnostic);
            }
        });
    }

    private void capture() {
        Configuration configuration = new Configuration(getResources().getConfiguration());
        configuration.densityDpi = 160;
        Context dpContext = createConfigurationContext(configuration);
        LayoutInflater inflater = getLayoutInflater().cloneInContext(dpContext);
        Bitmap atlas = Bitmap.createBitmap(FRAME * Cases.LAYOUTS.length + BORDER * 2,
                                            FRAME * STEPS + BORDER * 2, Bitmap.Config.ARGB_8888);
        atlas.setDensity(Bitmap.DENSITY_NONE);
        Canvas canvas = new Canvas(atlas);
        canvas.drawColor(MARKER);
        int spec = View.MeasureSpec.makeMeasureSpec(FRAME, View.MeasureSpec.EXACTLY);
        for (int col = 0; col < Cases.LAYOUTS.length; col++) {
            MotionLayout scene = (MotionLayout) inflater.inflate(Cases.LAYOUTS[col], stage, false);
            stage.addView(scene, new FrameLayout.LayoutParams(FRAME, FRAME));
            for (int row = 0; row < STEPS; row++) {
                scene.setProgress(row / (float) (STEPS - 1));
                scene.measure(spec, spec);
                scene.layout(0, 0, FRAME, FRAME);
                canvas.save();
                canvas.translate(BORDER + col * FRAME, BORDER + row * FRAME);
                canvas.clipRect(0, 0, FRAME, FRAME);
                canvas.drawColor(BACKGROUND);
                scene.draw(canvas);
                canvas.restore();
            }
            stage.removeView(scene);
        }
        View output = new View(this) {
            private final Paint paint = new Paint();

            @Override protected void onDraw(Canvas screen) {
                screen.drawColor(0xff000000);
                screen.drawBitmap(atlas, 8, 8, paint);
            }
        };
        stage.addView(output, new FrameLayout.LayoutParams(-1, -1));
        if (!Cases.RECEIVER.isEmpty()) {
            new Thread(() -> upload(atlas), "motion-parity-export").start();
        }
    }

    private void upload(Bitmap atlas) {
        try {
            HttpURLConnection connection = (HttpURLConnection) new URL(Cases.RECEIVER).openConnection();
            connection.setConnectTimeout(5000);
            connection.setReadTimeout(5000);
            connection.setRequestMethod("POST");
            connection.setDoOutput(true);
            connection.setRequestProperty("Content-Type", "image/png");
            try (java.io.OutputStream stream = connection.getOutputStream()) {
                atlas.compress(Bitmap.CompressFormat.PNG, 100, stream);
            }
            int status = connection.getResponseCode();
            connection.disconnect();
            if (status != 204) throw new IllegalStateException("Export returned HTTP " + status);
        } catch (Exception error) {
            stage.post(() -> {
                android.widget.Toast.makeText(this, "Atlas export failed: " + error.toString(),
                    android.widget.Toast.LENGTH_LONG).show();
            });
        }
    }
}
