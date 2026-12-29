package com.deadv1z.tv;

import android.Manifest;
import android.app.Activity;
import android.content.pm.PackageManager;
import android.media.AudioFormat;
import android.media.AudioRecord;
import android.media.MediaRecorder;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;

// The microphone as an input: the native side says when it is wanted, this
// asks for it once, records mono 16-bit at 48 kHz and hands every block over.
final class Mic {
    static final int REQUEST = 7;
    private static final int RATE = 48000;
    private static final int BLOCK = 960;

    // Blocks until what is wanted changes; true is "record".
    private static native boolean awaitWanted();

    private static native void pcm(ByteBuffer block, int bytes);

    // 1 recording, 0 off, -1 not allowed.
    private static native void state(int state);

    private final Activity activity;
    private volatile boolean wanted;
    // The prompt has been shown for this switching-on: a refusal is not asked about again.
    private boolean asked;
    private Thread recorder;

    Mic(Activity activity) {
        this.activity = activity;
        Thread asks = new Thread(() -> {
            while (true) {
                wanted = awaitWanted();
                activity.runOnUiThread(() -> {
                    asked = false;
                    follow();
                });
            }
        }, "mic-asks");
        asks.setDaemon(true);
        asks.start();
    }

    // The answer to the permission prompt has come.
    void answered() {
        // allowed now: the service that keeps the show up says so, to listen behind other apps
        Keep.start(activity);
        follow();
    }

    private void follow() {
        if (!wanted) {
            stop();
            state(0);
        } else if (activity.checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
            // not allowed is only said once Android's prompt has been answered
            if (!asked) {
                asked = true;
                MainActivity.ask(activity, Manifest.permission.RECORD_AUDIO, REQUEST);
            } else {
                state(-1);
            }
        } else if (recorder == null) {
            recorder = new Thread(this::record, "mic");
            recorder.setDaemon(true);
            recorder.start();
        }
    }

    private void stop() {
        Thread was = recorder;
        recorder = null;
        if (was != null) {
            was.interrupt();
        }
    }

    private void record() {
        int room = Math.max(AudioRecord.getMinBufferSize(RATE, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT), BLOCK * 8);
        AudioRecord in;
        try {
            in = new AudioRecord(MediaRecorder.AudioSource.UNPROCESSED, RATE, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT, room);
        } catch (SecurityException | IllegalArgumentException e) {
            state(-1);
            return;
        }
        if (in.getState() != AudioRecord.STATE_INITIALIZED) {
            in.release();
            state(-1);
            return;
        }
        ByteBuffer block = ByteBuffer.allocateDirect(BLOCK * 2).order(ByteOrder.nativeOrder());
        in.startRecording();
        state(1);
        while (recorder == Thread.currentThread()) {
            int read = in.read(block, BLOCK * 2);
            if (read <= 0) {
                break;
            }
            pcm(block, read);
        }
        in.stop();
        in.release();
        if (recorder == Thread.currentThread()) {
            // The recording broke off (another app took the microphone): try again shortly.
            recorder = null;
            state(0);
            activity.getWindow().getDecorView().postDelayed(this::follow, 1000);
        }
    }
}
