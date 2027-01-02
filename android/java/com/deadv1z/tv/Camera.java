package com.deadv1z.tv;

import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.hardware.usb.UsbConstants;
import android.hardware.usb.UsbDevice;
import android.hardware.usb.UsbDeviceConnection;
import android.hardware.usb.UsbEndpoint;
import android.hardware.usb.UsbInterface;
import android.hardware.usb.UsbManager;
import android.util.Log;
import java.io.File;
import java.io.IOException;

// A USB camera, asked for its largest JPEG picture. Android's own camera API does
// not offer the one built into a projector, so this speaks USB video to it.
final class Camera implements AutoCloseable {
    private static native int start(int fd, int endpoint, int packet, int most);
    private static native int save(String path, int skip);
    private static native void stop(int fd);

    private static final int VIDEO = 14;
    private final UsbDeviceConnection usb;
    private final UsbInterface control;
    private UsbInterface stream;
    private int format, frame, width, height, terminal;
    private boolean jpeg;

    private Camera(UsbDeviceConnection usb, UsbInterface control) {
        this.usb = usb;
        this.control = control;
    }

    static UsbDevice find(UsbManager manager) {
        for (UsbDevice d : manager.getDeviceList().values()) {
            for (int i = 0; i < d.getInterfaceCount(); i++) if (d.getInterface(i).getInterfaceClass() == VIDEO) return d;
        }
        return null;
    }

    static boolean allowed(Context context) throws IOException {
        UsbManager manager = context.getSystemService(UsbManager.class);
        UsbDevice device = find(manager);
        if (device == null) throw new IOException("no USB camera");
        if (manager.hasPermission(device)) return true;
        Intent back = new Intent("com.deadv1z.tv.CAMERA").setPackage(context.getPackageName());
        manager.requestPermission(device, PendingIntent.getBroadcast(context, 0, back, PendingIntent.FLAG_MUTABLE));
        return false;
    }

    static Camera open(Context context) throws IOException {
        UsbManager manager = context.getSystemService(UsbManager.class);
        UsbDevice device = find(manager);
        UsbDeviceConnection usb = device == null ? null : manager.openDevice(device);
        if (usb == null) throw new IOException("the camera did not open");
        UsbInterface control = null;
        for (int i = 0; i < device.getInterfaceCount(); i++) {
            UsbInterface one = device.getInterface(i);
            if (one.getInterfaceClass() == VIDEO && one.getInterfaceSubclass() == 1) control = one;
        }
        Camera camera = new Camera(usb, control);
        try {
            camera.describe(usb.getRawDescriptors());
            camera.begin(device);
            return camera;
        } catch (IOException | RuntimeException e) {
            camera.close();
            throw e;
        }
    }

    private void describe(byte[] d) {
        int format = 0, subclass = 0;
        for (int i = 0; i + 2 < d.length && d[i] > 0; i += d[i] & 255) {
            int type = d[i + 1] & 255, sub = d[i + 2] & 255;
            if (type == 4) subclass = d[i + 6];
            if (type != 0x24) continue;
            if (subclass == 1 && sub == 2 && (d[i + 4] & 255) == 1 && (d[i + 5] & 255) == 2) terminal = d[i + 3] & 255;
            if (subclass != 2) continue;
            if (sub == 4 || sub == 6) format = d[i + 3] & 255;
            if (sub == 5 || sub == 7) {
                int w = le(d, i + 5, 2), h = le(d, i + 7, 2);
                boolean isJpeg = sub == 7;
                Log.i("V1Z", "camera offers " + (isJpeg ? "jpeg " : "raw ") + w + "x" + h);
                if (isJpeg && !jpeg || isJpeg == jpeg && w * h > width * height) {
                    this.format = format;
                    frame = d[i + 3] & 255;
                    width = w;
                    height = h;
                    jpeg = isJpeg;
                }
            }
        }
    }

    private static int le(byte[] b, int at, int n) {
        int v = 0;
        for (int i = n - 1; i >= 0; i--) v = v << 8 | b[at + i] & 255;
        return v;
    }

    private static int packet(UsbEndpoint e) {
        int raw = e.getMaxPacketSize();
        return (raw & 0x7ff) * ((raw >> 11 & 3) + 1);
    }

    private void begin(UsbDevice device) throws IOException {
        if (!usb.claimInterface(control, true)) throw new IOException("the camera is in use");
        UsbInterface idle = null;
        for (int i = 0; i < device.getInterfaceCount(); i++) {
            UsbInterface one = device.getInterface(i);
            if (one.getInterfaceClass() != VIDEO || one.getInterfaceSubclass() != 2) continue;
            if (one.getAlternateSetting() == 0) idle = one;
            if (one.getEndpointCount() > 0 && (stream == null || packet(one.getEndpoint(0)) > packet(stream.getEndpoint(0)))) stream = one;
        }
        if (stream == null || idle == null || !usb.claimInterface(idle, true)) throw new IOException("no camera stream");
        int id = idle.getId();
        byte[] ask = new byte[34];
        int size = 26;
        ask[0] = 1;
        ask[2] = (byte) format;
        ask[3] = (byte) frame;
        int interval = 333333;
        for (int i = 0; i < 4; i++) ask[4 + i] = (byte) (interval >> 8 * i);
        move(UsbConstants.USB_DIR_OUT, 1, 0x100, id, ask, size);
        move(UsbConstants.USB_DIR_IN, 0x81, 0x100, id, ask, size);
        move(UsbConstants.USB_DIR_OUT, 1, 0x200, id, ask, size);
        int max = Math.max(le(ask, 18, 4), width * height * 2);
        if (!usb.setInterface(stream)) throw new IOException("camera bandwidth refused");
        UsbEndpoint e = stream.getEndpoint(0);
        Log.i("V1Z", "camera " + width + "x" + height + (jpeg ? " jpeg" : " raw") + " packet " + packet(e) + " terminal " + terminal);
        int error = start(usb.getFileDescriptor(), e.getAddress(), packet(e), max);
        if (error != 0) throw new IOException("camera stream error " + error);
    }

    private void move(int direction, int request, int value, int id, byte[] data, int size) throws IOException {
        int n = usb.controlTransfer(direction | UsbConstants.USB_TYPE_CLASS | 1, request, value, id, data, size, 1000);
        if (n < 0) throw new IOException("camera refused request " + request + " " + value);
    }

    void holdExposure() {
        byte[] now = new byte[4];
        int index = terminal << 8 | control.getId();
        int got = usb.controlTransfer(0xa1, 0x81, 0x400, index, now, 4, 1000);
        int mode = usb.controlTransfer(0x21, 1, 0x200, index, new byte[] {1}, 1, 1000);
        int set = got == 4 ? usb.controlTransfer(0x21, 1, 0x400, index, now, 4, 1000) : -1;
        Log.i("V1Z", "camera exposure " + le(now, 0, 4) + " read " + got + " manual " + mode + " set " + set);
    }

    void freeExposure() {
        int index = terminal << 8 | control.getId();
        if (usb.controlTransfer(0x21, 1, 0x200, index, new byte[] {8}, 1, 1000) < 0) usb.controlTransfer(0x21, 1, 0x200, index, new byte[] {2}, 1, 1000);
    }

    void save(File file, int skip) throws IOException {
        String kind = jpeg ? ".jpg" : "." + width + "x" + height + ".yuv";
        if (save(file.getPath() + kind, skip) != 0) throw new IOException("the camera sent no picture");
    }

    @Override
    public void close() {
        stop(usb.getFileDescriptor());
        if (stream != null) usb.releaseInterface(stream);
        if (control != null) usb.releaseInterface(control);
        usb.close();
    }
}
