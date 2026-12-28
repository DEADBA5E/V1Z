package com.deadv1z.tv;

import android.app.NativeActivity;
import android.content.Intent;
import android.graphics.Color;
import android.graphics.PixelFormat;
import android.net.wifi.WifiManager;
import android.os.Bundle;
import android.provider.Settings;
import android.system.ErrnoException;
import android.system.Os;
import android.view.View;
import android.view.WindowManager.LayoutParams;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebView;
import android.webkit.WebViewClient;

public class MainActivity extends NativeActivity {
    private static final String HUD = "http://127.0.0.1:8790/?view=display&rate=20";
    private static final int RETRY_MS = 500;

    static {
        System.loadLibrary("v1z");
    }

    private Dmx dmx;
    private WifiManager.MulticastLock multicast;
    private WebView hud;

    private static final class Client extends WebViewClient {
        @Override
        public void onReceivedError(WebView view, WebResourceRequest request, WebResourceError error) {
            if (request.isForMainFrame()) {
                view.setVisibility(View.INVISIBLE);
                view.postDelayed(() -> view.loadUrl(HUD), RETRY_MS);
            }
        }

        @Override
        public void onPageCommitVisible(WebView view, String url) {
            if (url.equals(HUD)) {
                view.setVisibility(View.VISIBLE);
            }
        }
    }

    @Override
    protected void onCreate(Bundle state) {
        String name = Settings.Global.getString(getContentResolver(), Settings.Global.DEVICE_NAME);
        try {
            Os.setenv("TMPDIR", getCacheDir().getPath(), true);
            Os.setenv("V1Z_LIBS", getApplicationInfo().nativeLibraryDir, true);
            Os.setenv("V1Z_REFRESH", Float.toString(getWindowManager().getDefaultDisplay().getRefreshRate()), true);
            Os.setenv("V1Z_NAME", name == null ? android.os.Build.MODEL : name, true);
        } catch (ErrnoException e) {
            throw new IllegalStateException(e);
        }
        multicast = getSystemService(WifiManager.class).createMulticastLock("v1z");
        multicast.acquire();
        super.onCreate(state);
        dmx = new Dmx(this);
        dmx.ask();
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        dmx.open();
    }

    @Override
    protected void onResume() {
        super.onResume();
        dmx.open();
    }

    @Override
    public void onAttachedToWindow() {
        super.onAttachedToWindow();
        hud = new WebView(this);
        hud.setBackgroundColor(Color.TRANSPARENT);
        hud.getSettings().setJavaScriptEnabled(true);
        hud.setWebViewClient(new Client());
        LayoutParams params = new LayoutParams(LayoutParams.TYPE_APPLICATION_PANEL, LayoutParams.FLAG_NOT_FOCUSABLE | LayoutParams.FLAG_NOT_TOUCHABLE | LayoutParams.FLAG_HARDWARE_ACCELERATED, PixelFormat.TRANSLUCENT);
        params.token = getWindow().getDecorView().getWindowToken();
        getWindowManager().addView(hud, params);
        hud.loadUrl(HUD);
    }

    @Override
    protected void onDestroy() {
        if (hud != null) {
            getWindowManager().removeViewImmediate(hud);
            hud.destroy();
        }
        dmx.close();
        multicast.release();
        super.onDestroy();
    }
}
