package com.deadv1z.tv;

import android.Manifest;
import android.app.Activity;
import android.content.pm.PackageManager;
import android.util.Log;
import java.io.File;
import java.io.FileWriter;
import java.io.IOException;
import java.util.Locale;
import java.util.concurrent.atomic.AtomicBoolean;

// Photographs the room under each stripe pattern, for android/scan.py
// to work out where every part of the projector's picture lands. Asked for with
// an intent: android/mapping.sh scan.
final class Scan {
    static final String ASK = "scan";
    static final int PATTERNS = 38;
    private static final int EXPOSING = 40, LAGGING = 7;
    private static final AtomicBoolean running = new AtomicBoolean();

    // Blocks until the pattern is on the screen; false when it never got there.
    private static native boolean show(int pattern);
    private static native void end();

    static void start(Activity activity, int patterns) {
        if (!running.compareAndSet(false, true)) return;
        new Thread(() -> {
            File folder = activity.getExternalFilesDir("scan");
            String said = "done";
            try {
                shoot(activity, folder, Math.max(1, Math.min(PATTERNS, patterns)));
            } catch (IOException | RuntimeException e) {
                Log.w("V1Z", e);
                said = "failed: " + e.getMessage();
            } finally {
                end();
                running.set(false);
            }
            Log.i("V1Z", "scan " + said);
            try (FileWriter out = new FileWriter(new File(folder, "result"))) {
                out.write(said + "\n");
            } catch (IOException e) {
                Log.w("V1Z", e);
            }
        }, "scan").start();
    }

    private static void shoot(Activity activity, File folder, int patterns) throws IOException {
        if (activity.checkSelfPermission(Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) {
            throw new IOException("V1Z may not use the camera");
        }
        if (!Camera.allowed(activity)) throw new IOException("allow the camera on the screen, then scan again");
        File[] old = folder.listFiles();
        if (old != null) for (File f : old) if (!f.delete()) throw new IOException("the last scan can't be cleared");
        pattern(0);
        try (Camera camera = Camera.open(activity)) {
            try {
                camera.save(new File(folder, "warm"), EXPOSING);
                camera.holdExposure();
                for (int i = 0; i < patterns; i++) {
                    pattern(i);
                    camera.save(new File(folder, String.format(Locale.ROOT, "p%02d", i)), LAGGING);
                }
            } finally {
                camera.freeExposure();
            }
        }
    }

    private static void pattern(int i) throws IOException {
        if (!show(i)) throw new IOException("this screen is not showing the picture");
    }
}
