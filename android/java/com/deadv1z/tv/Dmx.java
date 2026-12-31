package com.deadv1z.tv;

import android.app.Activity;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.hardware.usb.UsbDevice;
import android.hardware.usb.UsbDeviceConnection;
import android.hardware.usb.UsbManager;

// The DMX adapter (an Open DMX USB, on a hub beside the display): ask for it,
// claim it, and hand its descriptor to the native side, which lights from the
// show. Taken from V1Z (MIT).
final class Dmx extends BroadcastReceiver {
    private static final String ANSWERED = "com.deadv1z.tv.USB";
    private static final int ASKING = -2;
    private static final int BLOCKED = -1;
    private static final int FT232R = 0x6001;
    private static final int FTDI = 0x0403;

    private final Activity activity;
    private final UsbManager usb;
    private String opened;

    Dmx(Activity activity) {
        this.activity = activity;
        usb = activity.getSystemService(UsbManager.class);
        IntentFilter filter = new IntentFilter(ANSWERED);
        if (android.os.Build.VERSION.SDK_INT >= 33) {
            activity.registerReceiver(this, filter, Context.RECEIVER_NOT_EXPORTED);
        } else {
            activity.registerReceiver(this, filter);
        }
        Thread asks = new Thread(() -> {
            while (true) {
                Runnable next = awaitAsk() ? this::ask : this::reopen;
                activity.runOnUiThread(next);
            }
        }, "dmx-asks");
        asks.setDaemon(true);
        asks.start();
    }

    private static native boolean awaitAsk();

    private static native void connect(int fd);

    void ask() {
        UsbDevice device = find();
        if (device == null || usb.hasPermission(device)) {
            reopen();
            return;
        }
        // Android's prompt is up (or waits behind the lock screen): say so
        connect(ASKING);
        Intent answer = new Intent(ANSWERED).setPackage(activity.getPackageName());
        usb.requestPermission(device, PendingIntent.getBroadcast(activity, 0, answer, PendingIntent.FLAG_MUTABLE));
    }

    void close() {
        activity.unregisterReceiver(this);
    }

    void open() {
        UsbDevice device = find();
        if (device == null || device.getDeviceName().equals(opened)) {
            return;
        }
        UsbDeviceConnection connection = usb.hasPermission(device) ? usb.openDevice(device) : null;
        if (connection == null || !connection.claimInterface(device.getInterface(0), true)) {
            connect(BLOCKED);
        } else {
            opened = device.getDeviceName();
            connect(connection.getFileDescriptor());
        }
        if (connection != null) {
            connection.close();
        }
    }

    private void reopen() {
        opened = null;
        open();
    }

    private UsbDevice find() {
        for (UsbDevice device : usb.getDeviceList().values()) {
            if (device.getVendorId() == FTDI && device.getProductId() == FT232R) {
                return device;
            }
        }
        return null;
    }

    @Override
    public void onReceive(Context context, Intent intent) {
        reopen();
    }
}
