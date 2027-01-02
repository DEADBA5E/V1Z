package com.deadv1z.tv;

import android.app.NativeActivity;
import android.app.Presentation;
import android.content.Context;
import android.graphics.Color;
import android.graphics.PixelFormat;
import android.hardware.display.DisplayManager;
import android.hardware.display.VirtualDisplay;
import android.media.Image;
import android.media.ImageReader;
import android.os.Handler;
import android.os.HandlerThread;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import java.nio.ByteBuffer;
import android.net.wifi.WifiManager;
import android.os.Bundle;
import android.provider.Settings;
import android.system.ErrnoException;
import android.system.Os;
import android.view.Display;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.WindowManager;

// The droid's own window is the tracker, drawn natively. The renderer's
// picture goes to the external display (HDMI, cast): a Presentation there
// hands its surface to the native side, and takes it back when the display
// goes.
public class MainActivity extends NativeActivity implements DisplayManager.DisplayListener {
    private WifiManager.MulticastLock multicast;
    private WifiManager.WifiLock wifi;
    private DisplayManager displays;
    private Output output;
    private Dmx dmx;
    private Mic mic;
    private Hotspot hotspot;
    private Wire wire;
    private Battery battery;
    private Debug debug;
    private boolean started;

    // The native activity loads this library itself, where JNI can't see it.
    static {
        System.loadLibrary("v1z");
    }

    private native void output(Surface surface, int width, int height);

    // What display() tells the native side.
    private static final int NONE = 0, UP = 1, REFUSED = 2;
    // What awaitOutput answers besides a mode id: present again.
    private static final int AGAIN = -1;

    // The display the output is for: whether it is there and presenting (NONE,
    // UP, REFUSED), its name, the id of the mode it is in, and its modes, each
    // as "id:width:height:rate;". Answers the mode id to prefer on it (0
    // leaves the mode to Android).
    private static native int display(int status, String name, int mode, String modes);

    // Blocks until the drawer wants something of the output: a mode id to
    // prefer (0 leaves it to Android), or AGAIN.
    private static native int awaitOutput();

    // The activity the drawer's asks go to; the thread that waits for them is
    // started once and outlives any one activity.
    private static volatile MainActivity asked;
    private static Thread asks;

    private static synchronized void listen(MainActivity activity) {
        asked = activity;
        if (asks != null) {
            return;
        }
        asks = new Thread(() -> {
            while (true) {
                int what = awaitOutput();
                MainActivity now = asked;
                if (now == null) {
                    continue;
                }
                now.runOnUiThread(() -> {
                    now.modeLost = false;
                    if (what == AGAIN) {
                        now.again();
                    } else {
                        now.prefer(what);
                    }
                });
            }
        }, "output-asks");
        asks.setDaemon(true);
        asks.start();
    }

    // One frame of the cuts page: RGBA rows, `stride` bytes apart.
    private native void cut(ByteBuffer pixels, int width, int height, int stride);

    // The cuts are V1Z's: JavaScript drawing on a canvas. The system WebView is
    // the engine that runs them. It draws V1Z's own display page on a display
    // nobody sees, and every frame of that goes to the native side, which lays
    // it over the renderer: so a cut reaches the projector, the stream and the
    // preview alike.
    private static final String CUTS = "http://127.0.0.1:1337/display?view=display&rate=20";
    private static final String CUTS_DISPLAY = "deadsh0w-cuts";
    private static final int CUTS_W = 960, CUTS_H = 540, RETRY_MS = 500;
    private HandlerThread cutThread;
    private ImageReader cutReader;
    private VirtualDisplay cutDisplay;
    private Presentation cutStage;
    private WebView cutView;

    private void startCuts() {
        if (cutStage != null) {
            return;
        }
        cutThread = new HandlerThread("cuts");
        cutThread.start();
        cutReader = ImageReader.newInstance(CUTS_W, CUTS_H, PixelFormat.RGBA_8888, 2);
        cutReader.setOnImageAvailableListener(reader -> {
            Image image = reader.acquireLatestImage();
            if (image == null) {
                return;
            }
            Image.Plane plane = image.getPlanes()[0];
            cut(plane.getBuffer(), image.getWidth(), image.getHeight(), plane.getRowStride());
            image.close();
        }, new Handler(cutThread.getLooper()));
        cutDisplay = displays.createVirtualDisplay(CUTS_DISPLAY, CUTS_W, CUTS_H, 160, cutReader.getSurface(), DisplayManager.VIRTUAL_DISPLAY_FLAG_OWN_CONTENT_ONLY);
        cutStage = new Presentation(this, cutDisplay.getDisplay());
        cutView = new WebView(cutStage.getContext());
        cutView.setBackgroundColor(Color.TRANSPARENT);
        cutView.getSettings().setJavaScriptEnabled(true);
        cutView.getSettings().setMediaPlaybackRequiresUserGesture(false);
        cutView.setWebViewClient(new WebViewClient() {
            @Override
            public void onReceivedError(WebView view, WebResourceRequest request, WebResourceError error) {
                // The page is served by the native side, which may not be up yet.
                if (request.isForMainFrame()) {
                    view.postDelayed(() -> view.loadUrl(CUTS), RETRY_MS);
                }
            }

            @Override
            public boolean onRenderProcessGone(WebView view, android.webkit.RenderProcessGoneDetail detail) {
                // The cuts' page died (memory, a bad cut): the app and the output stay up, the page starts over.
                view.post(() -> {
                    stopCuts();
                    startCuts();
                });
                return true;
            }

            @Override
            public void onPageFinished(WebView view, String url) {
                // Only the cut: the page's own panel and strip are for a screen someone reads.
                view.evaluateJavascript("(()=>{const s=document.createElement('style');s.textContent='.hud{display:none!important}html,body{background:transparent!important}';document.head.append(s)})()", null);
            }
        });
        cutStage.setContentView(cutView);
        cutStage.getWindow().setBackgroundDrawable(new android.graphics.drawable.ColorDrawable(Color.TRANSPARENT));
        try {
            cutStage.show();
            cutView.loadUrl(CUTS);
        } catch (WindowManager.InvalidDisplayException e) {
            // refused for now (see present()): leave nothing behind, so the
            // next ask starts clean
            cutStage = null;
            stopCuts();
        }
    }

    private void stopCuts() {
        if (cutStage != null) {
            cutStage.dismiss();
            cutStage = null;
        }
        if (cutView != null) {
            cutView.destroy();
            cutView = null;
        }
        if (cutDisplay != null) {
            cutDisplay.release();
            cutDisplay = null;
        }
        if (cutReader != null) {
            cutReader.close();
            cutReader = null;
        }
        if (cutThread != null) {
            cutThread.quitSafely();
            cutThread = null;
        }
    }

    private final class Output extends Presentation implements SurfaceHolder.Callback {
        Output(Context context, Display display) {
            super(context, display);
            setOnDismissListener(dialog -> lost(this));
        }

        // A Presentation cancels itself when its display's size changes, which
        // is what picking a mode of another size does. The window follows the
        // display and the surface comes again at the new size, so it stays up;
        // a display that is gone is taken down by present().
        @Override
        public void cancel() {
            if (!getDisplay().isValid()) {
                super.cancel();
            }
        }

        @Override
        protected void onCreate(Bundle state) {
            super.onCreate(state);
            getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
            SurfaceView view = new SurfaceView(getContext());
            view.getHolder().addCallback(this);
            setContentView(view);
        }

        @Override
        public void surfaceCreated(SurfaceHolder holder) {
        }

        @Override
        public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {
            output(holder.getSurface(), width, height);
        }

        @Override
        public void surfaceDestroyed(SurfaceHolder holder) {
            output(null, 0, 0);
        }
    }

    @Override
    protected void onCreate(Bundle state) {
        String name = Settings.Global.getString(getContentResolver(), Settings.Global.DEVICE_NAME);
        try {
            Os.setenv("TMPDIR", getCacheDir().getPath(), true);
            Os.setenv("DEADSH0W_NAME", name == null ? android.os.Build.MODEL : name, true);
        } catch (ErrnoException e) {
            throw new IllegalStateException(e);
        }
        WifiManager manager = getApplicationContext().getSystemService(WifiManager.class);
        multicast = manager.createMulticastLock("deadsh0w");
        multicast.acquire();
        wifi = manager.createWifiLock(WifiManager.WIFI_MODE_FULL_HIGH_PERF, "deadsh0w");
        wifi.acquire();
        displays = getSystemService(DisplayManager.class);
        super.onCreate(state);
        dmx = new Dmx(this);
        dmx.ask();
        mic = new Mic(this);
        hotspot = new Hotspot(this);
        wire = new Wire(this);
        battery = new Battery(this);
        debug = new Debug(this);
        listen(this);
    }

    // Android shows one permission prompt at a time and drops a second asked
    // meanwhile (the mic and the hotspot can both be switched on at once), so
    // they wait their turn here.
    private static final java.util.ArrayDeque<Object[]> prompts = new java.util.ArrayDeque<>();
    private static boolean asking;

    static void ask(android.app.Activity activity, String permission, int request) {
        if (asking) {
            prompts.add(new Object[] {permission, request});
            return;
        }
        asking = true;
        activity.requestPermissions(new String[] {permission}, request);
    }

    @Override
    public void onRequestPermissionsResult(int request, String[] permissions, int[] results) {
        super.onRequestPermissionsResult(request, permissions, results);
        asking = false;
        Object[] next = prompts.poll();
        if (next != null) {
            ask(this, (String) next[0], (Integer) next[1]);
        }
        if (request == Mic.REQUEST) {
            mic.answered();
        }
        if (request == Hotspot.REQUEST) {
            hotspot.answered();
        }
    }

    @Override
    protected void onNewIntent(android.content.Intent intent) {
        super.onNewIntent(intent);
        dmx.open();
    }

    @Override
    protected void onResume() {
        super.onResume();
        dmx.open();
        tries = 0;
        present();
        startCuts();
    }

    @Override
    protected void onStart() {
        super.onStart();
        if (!started) {
            started = true;
            Keep.start(this);
            displays.registerDisplayListener(this, null);
        }
        present();
        startCuts();
    }

    @Override
    protected void onStop() {
        // Out of sight is not off: the output and the cuts stay up while the app is behind another.
        super.onStop();
        // ! a TV's own screen is the output, and its memory holds one big app
        if (television() && !isChangingConfigurations()) {
            finishAndRemoveTask();
        }
    }

    private boolean television() {
        return getSystemService(android.app.UiModeManager.class).getCurrentModeType()
            == android.content.res.Configuration.UI_MODE_TYPE_TELEVISION;
    }

    @Override
    protected void onDestroy() {
        if (asked == this) {
            asked = null;
        }
        stopService(new android.content.Intent(this, Keep.class));
        displays.unregisterDisplayListener(this);
        stopCuts();
        dismiss();
        dmx.close();
        wire.close();
        battery.close();
        debug.close();
        wifi.release();
        multicast.release();
        super.onDestroy();
    }

    private void dismiss() {
        if (output != null) {
            Output was = output;
            output = null;
            was.dismiss();
        }
    }

    // The mode asked for cost the output its presentation: the mode is left
    // to Android until one is picked again.
    private boolean modeLost;

    // An output went down that was not taken down here: present again.
    private void lost(Output was) {
        if (output != was) {
            return;
        }
        output = null;
        modeLost = was.getWindow().getAttributes().preferredDisplayModeId != 0;
        present();
    }

    // Show the output on the first external display, or take it down when
    // there is none.
    private void present() {
        Display[] external = displays.getDisplays(DisplayManager.DISPLAY_CATEGORY_PRESENTATION);
        Display want = null;
        for (Display d : external) {
            if (!CUTS_DISPLAY.equals(d.getName())) {
                want = d;
                break;
            }
        }
        if (output != null && (want == null || output.getDisplay().getDisplayId() != want.getDisplayId())) {
            dismiss();
        }
        if (want == null) {
            modeLost = false;
        }
        boolean refused = false;
        if (output == null && want != null) {
            output = new Output(this, want);
            try {
                output.show();
                tries = 0;
            } catch (WindowManager.InvalidDisplayException e) {
                // Android refuses a presentation until this activity is in
                // view and focused, and says so only by refusing: ask again
                // when that changes (onResume, onWindowFocusChanged), and a
                // few times after, a second apart.
                output = null;
                refused = true;
                if (tries++ < 30) {
                    getWindow().getDecorView().postDelayed(this::present, 1000);
                }
            }
        }
        report(want, refused);
    }

    private int tries;

    // Tell the native side what the output's display is (the drawer says so),
    // and give the display the mode kept for it.
    private void report(Display d, boolean refused) {
        if (d == null) {
            display(NONE, null, 0, null);
            return;
        }
        StringBuilder modes = new StringBuilder();
        for (Display.Mode m : d.getSupportedModes()) {
            modes.append(m.getModeId()).append(':').append(m.getPhysicalWidth()).append(':').append(m.getPhysicalHeight()).append(':').append(m.getRefreshRate()).append(';');
        }
        prefer(display(refused ? REFUSED : UP, d.getName(), d.getMode().getModeId(), modes.toString()));
    }

    // Ask Android to put the output's display in this mode; 0 leaves the
    // choice to Android.
    private void prefer(int mode) {
        if (output == null) {
            return;
        }
        if (modeLost) {
            mode = 0;
        }
        WindowManager.LayoutParams lp = output.getWindow().getAttributes();
        if (lp.preferredDisplayModeId != mode) {
            lp.preferredDisplayModeId = mode;
            output.getWindow().setAttributes(lp);
        }
    }

    // Take the output down and present again: for a display that says "no
    // signal" while Android holds it is up, this makes Android send again.
    private void again() {
        dismiss();
        tries = 0;
        present();
    }

    @Override
    public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        if (focused) {
            tries = 0;
            present();
            startCuts();
        }
    }

    @Override
    public void onDisplayAdded(int id) {
        present();
    }

    @Override
    public void onDisplayRemoved(int id) {
        present();
    }

    @Override
    public void onDisplayChanged(int id) {
        // its mode changed (asked for here, or by Android): say what it is in now
        if (output != null && output.getDisplay().getDisplayId() == id) {
            report(output.getDisplay(), false);
        }
    }
}
