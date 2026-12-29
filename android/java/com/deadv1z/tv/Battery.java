package com.deadv1z.tv;

import android.app.Activity;
import android.content.Intent;
import android.content.IntentFilter;
import android.os.BatteryManager;
import android.os.Handler;
import android.os.Looper;

// The phone's battery for the tracker's header: how full it is and whether
// anything feeds it, read every few seconds from the sticky broadcast Android
// keeps (no receiver stays registered) and handed to the native side.
final class Battery {
    private static final long EVERY_MS = 15000;

    // percent is -1 when Android did not say.
    private static native void battery(int percent, boolean plugged);

    private final Activity activity;
    private final Handler main = new Handler(Looper.getMainLooper());
    private final Runnable read = this::read;

    Battery(Activity activity) {
        this.activity = activity;
        read();
    }

    private void read() {
        Intent now = activity.getApplicationContext().registerReceiver(null, new IntentFilter(Intent.ACTION_BATTERY_CHANGED));
        if (now != null) {
            int level = now.getIntExtra(BatteryManager.EXTRA_LEVEL, -1);
            int scale = now.getIntExtra(BatteryManager.EXTRA_SCALE, -1);
            // on a charger, a computer or a dock; 0 is on the battery alone
            boolean plugged = now.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) != 0;
            battery(level < 0 || scale <= 0 ? -1 : level * 100 / scale, plugged);
        }
        main.postDelayed(read, EVERY_MS);
    }

    void close() {
        main.removeCallbacks(read);
    }
}
