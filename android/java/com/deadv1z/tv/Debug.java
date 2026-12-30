package com.deadv1z.tv;

import android.app.Activity;
import android.content.Intent;
import android.content.IntentFilter;
import android.hardware.display.DisplayManager;
import android.hardware.usb.UsbDevice;
import android.hardware.usb.UsbManager;
import android.net.ConnectivityManager;
import android.net.LinkAddress;
import android.net.LinkProperties;
import android.net.Network;
import android.net.NetworkCapabilities;
import android.os.BatteryManager;
import android.os.Handler;
import android.os.Looper;
import android.view.Display;

// What the phone is plugged into, for the drawer's DEBUG page: power, the
// displays, the USB devices and every network, read every few seconds and
// handed to the native side as lines of text. Setting up at a venue, this is
// the page that says which of the hub's legs is not there.
final class Debug {
    private static final long EVERY_MS = 3000;

    private static native void debug(String report);

    private final Activity activity;
    private final Handler main = new Handler(Looper.getMainLooper());
    private final Runnable read = this::read;

    Debug(Activity activity) {
        this.activity = activity;
        read();
    }

    private void read() {
        StringBuilder s = new StringBuilder();
        try {
            power(s);
            displays(s);
            usb(s);
            networks(s);
        } catch (RuntimeException e) {
            s.append("can't read: ").append(e).append('\n');
        }
        debug(s.toString());
        main.postDelayed(read, EVERY_MS);
    }

    private void power(StringBuilder s) {
        Intent now = activity.getApplicationContext().registerReceiver(null, new IntentFilter(Intent.ACTION_BATTERY_CHANGED));
        s.append("POWER\n");
        if (now == null) {
            s.append("  unknown\n");
            return;
        }
        int level = now.getIntExtra(BatteryManager.EXTRA_LEVEL, -1);
        int scale = now.getIntExtra(BatteryManager.EXTRA_SCALE, 100);
        int plugged = now.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0);
        String from = plugged == 0 ? "ON BATTERY: nothing feeds the phone"
                : (plugged & BatteryManager.BATTERY_PLUGGED_AC) != 0 ? "charger (USB-C power)"
                : (plugged & BatteryManager.BATTERY_PLUGGED_USB) != 0 ? "a USB port (slow)"
                : (plugged & BatteryManager.BATTERY_PLUGGED_DOCK) != 0 ? "dock" : "wireless";
        s.append("  ").append(level * 100 / Math.max(scale, 1)).append("%  ").append(from).append('\n');
        BatteryManager battery = activity.getSystemService(BatteryManager.class);
        if (battery != null) {
            // microamps; the sign differs by phone, so only its size is said
            long ua = battery.getLongProperty(BatteryManager.BATTERY_PROPERTY_CURRENT_NOW);
            int status = now.getIntExtra(BatteryManager.EXTRA_STATUS, 0);
            String doing = status == BatteryManager.BATTERY_STATUS_CHARGING ? "charging"
                    : status == BatteryManager.BATTERY_STATUS_FULL ? "full"
                    : status == BatteryManager.BATTERY_STATUS_DISCHARGING ? "draining" : "holding";
            s.append("  ").append(doing).append("  ").append(Math.abs(ua) / 1000).append(" mA  ")
                    .append(now.getIntExtra(BatteryManager.EXTRA_TEMPERATURE, 0) / 10).append(" C\n");
        }
    }

    private void displays(StringBuilder s) {
        s.append("DISPLAYS\n");
        DisplayManager manager = activity.getSystemService(DisplayManager.class);
        int real = 0;
        for (Display d : manager.getDisplays()) {
            // the app's own off-screen display (the cut layer) is no output
            if (d.getName().startsWith("deadsh0w")) continue;
            real++;
            Display.Mode m = d.getMode();
            s.append("  ").append(d.getDisplayId() == Display.DEFAULT_DISPLAY ? "phone" : d.getName())
                    .append("  ").append(m.getPhysicalWidth()).append('x').append(m.getPhysicalHeight())
                    .append(' ').append(Math.round(m.getRefreshRate()))
                    .append(d.getState() == Display.STATE_ON ? "" : "  (off)").append('\n');
        }
        if (real < 2) {
            s.append("  no HDMI display: hub, cable or input\n");
        }
    }

    private void usb(StringBuilder s) {
        s.append("USB\n");
        UsbManager manager = activity.getSystemService(UsbManager.class);
        if (manager == null || manager.getDeviceList().isEmpty()) {
            // an ethernet or HDMI leg of a hub is not a USB device an app sees
            s.append("  none an app can see\n");
            return;
        }
        for (UsbDevice d : manager.getDeviceList().values()) {
            String name = d.getProductName();
            s.append("  ").append(name == null ? "device" : name)
                    .append(String.format("  %04x:%04x", d.getVendorId(), d.getProductId()))
                    .append(manager.hasPermission(d) ? "" : "  (not allowed)").append('\n');
        }
    }

    private void networks(StringBuilder s) {
        s.append("NETWORKS\n");
        ConnectivityManager manager = activity.getSystemService(ConnectivityManager.class);
        Network main = manager.getActiveNetwork();
        boolean vpn = false;
        for (Network n : manager.getAllNetworks()) {
            NetworkCapabilities c = manager.getNetworkCapabilities(n);
            LinkProperties p = manager.getLinkProperties(n);
            if (c == null || p == null) continue;
            // the phone's own virtual ethernet (its Linux terminal) is no wire
            if (p.getInterfaceName() != null && p.getInterfaceName().startsWith("avf_")) continue;
            String kind = c.hasTransport(NetworkCapabilities.TRANSPORT_VPN) ? "VPN"
                    : c.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET) ? "ETHERNET"
                    : c.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) ? "WIFI"
                    : c.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) ? "CELL" : "OTHER";
            vpn |= kind.equals("VPN");
            s.append("  ").append(kind).append(' ').append(p.getInterfaceName());
            for (LinkAddress a : p.getLinkAddresses()) {
                if (a.getAddress() instanceof java.net.Inet4Address) {
                    s.append("  ").append(a.getAddress().getHostAddress()).append('/').append(a.getPrefixLength());
                }
            }
            if (n.equals(main)) s.append("  (default)");
            if (!c.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED)) s.append("  no internet");
            s.append('\n');
        }
        if (vpn) {
            s.append("  ! a VPN is on: it can stop the stream and\n    the decks using the ethernet. Turn it off.\n");
        }
    }

    void close() {
        main.removeCallbacks(read);
    }
}
