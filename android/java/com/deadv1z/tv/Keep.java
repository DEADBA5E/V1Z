package com.deadv1z.tv;

import android.Manifest;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.pm.ServiceInfo;
import android.os.IBinder;

/**
 * Keeps the show running while another app is in front: without a foreground
 * service Android freezes the process a few seconds after it leaves the screen,
 * and the output, the stream and the web tracker stop with it.
 */
public final class Keep extends Service {
    private static final String CHANNEL = "show";

    static void start(android.content.Context activity) {
        activity.startForegroundService(new Intent(activity, Keep.class));
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        NotificationManager manager = getSystemService(NotificationManager.class);
        manager.createNotificationChannel(new NotificationChannel(CHANNEL, "The show", NotificationManager.IMPORTANCE_LOW));
        PendingIntent open = PendingIntent.getActivity(this, 0, new Intent(this, MainActivity.class), PendingIntent.FLAG_IMMUTABLE);
        Notification note = new Notification.Builder(this, CHANNEL)
            .setContentTitle("V1Z is on")
            .setContentText("The output, the stream and the tracker keep running.")
            .setSmallIcon(getResources().getIdentifier("icon", "mipmap", getPackageName()))
            .setContentIntent(open)
            .setOngoing(true)
            .build();
        // The microphone only keeps listening behind another app when the service says it uses one.
        int types = ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK;
        if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) {
            types |= ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE;
        }
        startForeground(1, note, types);
        return START_STICKY;
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }
}
