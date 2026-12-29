package com.deadv1z.tv;

import android.Manifest;
import android.app.Activity;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.net.wifi.SoftApConfiguration;
import android.net.wifi.WifiManager;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;

// A wifi network of the phone's own, for the phones that hold the tracker
// when the venue has no wifi (or the decks are on the USB-C ethernet): the
// native side says when it is wanted, this asks for it once, and hands back
// the network's name and passphrase, which Android makes up afresh each time.
final class Hotspot {
    static final int REQUEST = 8;
    // What awaitWanted answers.
    private static final int OFF = 0;
    private static final int ON = 1;
    private static final int SETTINGS = 2;

    // Blocks until something is wanted: OFF, ON, or SETTINGS (open the
    // system's tethering page, where ethernet tethering is switched).
    private static native int awaitWanted();

    // up: 1 with the name and passphrase; 0 down; -1 not allowed; -2 failed (why).
    private static native void state(int up, String ssid, String passphrase, int why);

    private final Activity activity;
    private final Handler main = new Handler(Looper.getMainLooper());
    private volatile boolean wanted;
    // The prompt has been shown for this switching-on: a refusal is not asked about again.
    private boolean asked;
    private boolean starting;
    private WifiManager.LocalOnlyHotspotReservation held;

    Hotspot(Activity activity) {
        this.activity = activity;
        Thread asks = new Thread(() -> {
            while (true) {
                int what = awaitWanted();
                activity.runOnUiThread(() -> {
                    if (what == SETTINGS) {
                        settings();
                        return;
                    }
                    wanted = what == ON;
                    asked = false;
                    follow();
                });
            }
        }, "hotspot-asks");
        asks.setDaemon(true);
        asks.start();
    }

    // The answer to the permission prompt has come.
    void answered() {
        follow();
    }

    private static String permission() {
        return Build.VERSION.SDK_INT >= 33 ? Manifest.permission.NEARBY_WIFI_DEVICES : Manifest.permission.ACCESS_FINE_LOCATION;
    }

    private void follow() {
        if (!wanted) {
            WifiManager.LocalOnlyHotspotReservation was = held;
            held = null;
            if (was != null) {
                was.close();
            }
            state(0, null, null, 0);
        } else if (activity.checkSelfPermission(permission()) != PackageManager.PERMISSION_GRANTED) {
            // not allowed is only said once Android's prompt has been answered
            if (!asked) {
                asked = true;
                MainActivity.ask(activity, permission(), REQUEST);
            } else {
                state(-1, null, null, 0);
            }
        } else if (held == null && !starting) {
            starting = true;
            WifiManager wifi = (WifiManager) activity.getApplicationContext().getSystemService(Activity.WIFI_SERVICE);
            try {
                wifi.startLocalOnlyHotspot(new WifiManager.LocalOnlyHotspotCallback() {
                    @Override
                    public void onStarted(WifiManager.LocalOnlyHotspotReservation reservation) {
                        starting = false;
                        if (!wanted) {
                            reservation.close();
                            state(0, null, null, 0);
                            return;
                        }
                        held = reservation;
                        SoftApConfiguration made = reservation.getSoftApConfiguration();
                        String ssid = made.getSsid();
                        state(1, ssid == null ? "" : ssid, made.getPassphrase(), 0);
                    }

                    @Override
                    public void onStopped() {
                        starting = false;
                        held = null;
                        state(0, null, null, 0);
                    }

                    @Override
                    public void onFailed(int reason) {
                        starting = false;
                        held = null;
                        state(-2, null, null, reason);
                    }
                }, main);
            } catch (RuntimeException e) {
                // already running for this app, or the radio is off
                starting = false;
                state(-2, null, null, -1);
            }
        }
    }

    // The system's page where ethernet tethering is switched: with it on, the
    // phone hands addresses to whatever is on its USB-C ethernet (decks with
    // no DHCP server of their own).
    private void settings() {
        Intent tether = new Intent(Intent.ACTION_MAIN);
        tether.setClassName("com.android.settings", "com.android.settings.TetherSettings");
        tether.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        try {
            activity.startActivity(tether);
        } catch (RuntimeException e) {
            activity.startActivity(new Intent(android.provider.Settings.ACTION_WIRELESS_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
        }
    }
}
