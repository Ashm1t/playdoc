package in.playdoc.ashtop;

import android.app.Activity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.ActivityInfo;
import android.content.pm.ApplicationInfo;
import android.content.res.Configuration;
import android.graphics.Color;
import android.graphics.Insets;
import android.graphics.Rect;
import android.net.ConnectivityManager;
import android.net.Network;
import android.net.Uri;
import android.net.wifi.WifiManager;
import android.os.Build;
import android.os.Bundle;
import android.os.SystemClock;
import android.view.DisplayCutout;
import android.view.InputDevice;
import android.view.RoundedCorner;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;
import android.view.inputmethod.InputMethodManager;
import android.webkit.JavascriptInterface;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceRequest;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.FrameLayout;
import android.widget.Toast;

import com.google.zxing.integration.android.IntentIntegrator;
import com.google.zxing.integration.android.IntentResult;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.IOException;
import java.net.DatagramPacket;
import java.net.DatagramSocket;
import java.net.InetAddress;
import java.nio.charset.StandardCharsets;

/** The native shell: rotation, keyboard, clipboard, camera and file picking around the deck page. */
public class MainActivity extends Activity {
    private static final int PICK_FILES = 7;

    private WebView web;
    private ValueCallback<Uri[]> filesWanted;
    private boolean typing;
    private boolean keyboardSeen;
    private long typingSince;
    private volatile String screen = "{}";   // corner radius and camera holes, in page pixels
    private WifiManager.WifiLock wifi;   // stops the radio dozing between messages, the main source of lag

    @Override
    protected void onPause() {
        super.onPause();
        if (wifi.isHeld()) wifi.release();
    }

    @Override
    protected void onResume() {
        super.onResume();
        wifi.acquire();
    }

    private final Runnable showKeyboard = () -> {
        if (!typing) return;
        web.requestFocus();
        getSystemService(InputMethodManager.class).showSoftInput(web, InputMethodManager.SHOW_IMPLICIT);
    };

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        wifi = getApplicationContext().getSystemService(WifiManager.class)
                .createWifiLock(WifiManager.WIFI_MODE_FULL_LOW_LATENCY, "playdoc");
        wifi.setReferenceCounted(false);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        getWindow().getAttributes().layoutInDisplayCutoutMode =
                WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS;
        getWindow().setDecorFitsSystemWindows(false);

        FrameLayout root = new FrameLayout(this);
        root.setBackgroundColor(Color.rgb(7, 2, 3));
        web = new WebView(this);
        web.setBackgroundColor(Color.rgb(7, 2, 3));
        // Hand touches to the page as they happen, not batched to the next screen refresh.
        web.requestUnbufferedDispatch(InputDevice.SOURCE_CLASS_POINTER);
        root.addView(web);
        // Reconnect the moment Wi-Fi comes back.
        getSystemService(ConnectivityManager.class).registerDefaultNetworkCallback(new ConnectivityManager.NetworkCallback() {
            @Override
            public void onAvailable(Network network) {
                runOnUiThread(() -> web.evaluateJavascript("window.wake&&wake()", null));
            }
        });
        setContentView(root);

        // The page fills the whole panel. It is told where the corners and camera holes are,
        // and only shrinks to make room for the keyboard.
        root.setOnApplyWindowInsetsListener((view, insets) -> {
            describeScreen(insets);
            Insets ime = insets.getInsets(WindowInsets.Type.ime());
            view.setPadding(0, 0, 0, ime.bottom);
            boolean visible = insets.isVisible(WindowInsets.Type.ime());
            if (visible) {
                keyboardSeen = true;
            } else if (typing && keyboardSeen && SystemClock.uptimeMillis() - typingSince > 900) {
                keyboardSeen = false;   // the user swiped the keyboard away: go back to the controls
                web.evaluateJavascript("closeKeys()", null);
            }
            return insets;
        });

        if ((getApplicationInfo().flags & ApplicationInfo.FLAG_DEBUGGABLE) != 0) {
            WebView.setWebContentsDebuggingEnabled(true);
        }
        web.getSettings().setJavaScriptEnabled(true);
        web.getSettings().setDomStorageEnabled(true);
        web.addJavascriptInterface(new Bridge(), "Android");
        web.setWebViewClient(new WebViewClient() {
            @Override
            public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
                return true;   // never leave the bundled page: it can reach native functions
            }
        });
        web.setWebChromeClient(new WebChromeClient() {
            @Override
            public boolean onShowFileChooser(WebView view, ValueCallback<Uri[]> callback, FileChooserParams params) {
                if (filesWanted != null) filesWanted.onReceiveValue(null);
                filesWanted = callback;
                Intent pick = new Intent(Intent.ACTION_GET_CONTENT)
                        .addCategory(Intent.CATEGORY_OPENABLE)
                        .setType("*/*")
                        .putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
                startActivityForResult(pick, PICK_FILES);
                return true;
            }
        });
        web.loadUrl("file:///android_asset/index.html");
    }

    /** Every phone differs, so nothing here is specific to a model: Android reports the shape. */
    private void describeScreen(WindowInsets insets) {
        float density = getResources().getDisplayMetrics().density;
        try {
            int radius = 0;
            if (Build.VERSION.SDK_INT >= 31) {
                for (int corner = 0; corner < 4; corner++) {
                    RoundedCorner c = insets.getRoundedCorner(corner);
                    if (c != null) radius = Math.max(radius, c.getRadius());
                }
            }
            JSONArray holes = new JSONArray();
            DisplayCutout cutout = insets.getDisplayCutout();
            if (cutout != null) {
                for (Rect r : cutout.getBoundingRects()) {
                    holes.put(new JSONArray().put(r.left / density).put(r.top / density)
                            .put(r.right / density).put(r.bottom / density));
                }
            }
            String next = new JSONObject().put("radius", radius / density).put("holes", holes).toString();
            if (!next.equals(screen)) {
                screen = next;
                web.evaluateJavascript("window.layout && layout()", null);
            }
        } catch (JSONException e) {
            throw new AssertionError(e);
        }
    }

    @Override
    public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        WindowInsetsController bars = getWindow().getInsetsController();
        if (focused && bars != null) {
            bars.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
            bars.hide(WindowInsets.Type.systemBars());
        }
    }

    @Override
    public void onConfigurationChanged(Configuration config) {
        super.onConfigurationChanged(config);
        // Raise the keyboard once the screen has finished turning upright.
        if (typing && config.orientation == Configuration.ORIENTATION_PORTRAIT) {
            web.removeCallbacks(showKeyboard);
            web.postDelayed(showKeyboard, 200);
        }
    }

    @Override
    public void onBackPressed() {
        if (typing) web.evaluateJavascript("closeKeys()", null);
        else super.onBackPressed();
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        if (request == PICK_FILES) {
            Uri[] chosen = null;
            if (result == RESULT_OK && data != null) {
                ClipData many = data.getClipData();
                if (many != null) {
                    chosen = new Uri[many.getItemCount()];
                    for (int i = 0; i < chosen.length; i++) chosen[i] = many.getItemAt(i).getUri();
                } else if (data.getData() != null) {
                    chosen = new Uri[]{data.getData()};
                }
            }
            if (filesWanted != null) filesWanted.onReceiveValue(chosen);
            filesWanted = null;
            return;
        }
        IntentResult scan = IntentIntegrator.parseActivityResult(request, result, data);
        if (scan != null && scan.getContents() != null) paired(scan.getContents());
    }

    /** Accepts the bridge's code: playdoc://pair?h=ADDRESS&t=CODE */
    private void paired(String scanned) {
        Uri link = Uri.parse(scanned);
        String host = "playdoc".equals(link.getScheme()) ? link.getQueryParameter("h") : null;
        String token = host == null ? null : link.getQueryParameter("t");
        if (token == null) {
            Toast.makeText(this, "That is not a Playdoc code", Toast.LENGTH_SHORT).show();
            return;
        }
        String args = new JSONArray().put(host).put(token).toString();
        web.evaluateJavascript("pair(..." + args + ")", null);
    }

    /** Functions the page can call. Android runs these off the main thread. */
    private class Bridge {
        private SharedPreferences prefs() {
            return getSharedPreferences("deck", MODE_PRIVATE);
        }

        @JavascriptInterface
        public String getScreen() {
            return screen;
        }

        @JavascriptInterface
        public String getConfig() {
            return new JSONArray().put(prefs().getString("host", "")).put(prefs().getString("token", "")).toString();
        }

        @JavascriptInterface
        public void saveConfig(String host, String token) {
            prefs().edit().putString("host", host).putString("token", token).apply();
        }

        @JavascriptInterface
        public void setTyping(boolean on) {
            runOnUiThread(() -> {
                typing = on;
                keyboardSeen = false;
                typingSince = SystemClock.uptimeMillis();
                web.removeCallbacks(showKeyboard);
                if (on) {
                    setRequestedOrientation(ActivityInfo.SCREEN_ORIENTATION_PORTRAIT);
                    web.requestFocus();
                    web.postDelayed(showKeyboard, 450);
                } else {
                    getSystemService(InputMethodManager.class).hideSoftInputFromWindow(web.getWindowToken(), 0);
                    setRequestedOrientation(ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE);
                }
            });
        }

        /** Asks the network which machine is running the bridge, for when its address has changed. */
        @JavascriptInterface
        public void discover() {
            new Thread(() -> {
                try (DatagramSocket socket = new DatagramSocket()) {
                    socket.setBroadcast(true);
                    socket.setSoTimeout(800);
                    byte[] ask = "playdoc?".getBytes(StandardCharsets.US_ASCII);
                    socket.send(new DatagramPacket(ask, ask.length, InetAddress.getByName("255.255.255.255"), 8787));
                    DatagramPacket reply = new DatagramPacket(new byte[16], 16);
                    socket.receive(reply);
                    String said = new String(reply.getData(), 0, reply.getLength(), StandardCharsets.US_ASCII);
                    if (said.equals("playdoc!")) {
                        String address = reply.getAddress().getHostAddress();
                        runOnUiThread(() -> web.evaluateJavascript("window.found&&found('" + address + "')", null));
                    }
                } catch (IOException nobodyAnswered) {
                    // The page tries again on its own.
                }
            }).start();
        }

        @JavascriptInterface
        public String getClipboard() {
            ClipData clip = getSystemService(ClipboardManager.class).getPrimaryClip();
            if (clip == null || clip.getItemCount() == 0) return "";
            CharSequence text = clip.getItemAt(0).coerceToText(MainActivity.this);
            return text == null ? "" : text.toString();
        }

        @JavascriptInterface
        public void setClipboard(String text) {
            getSystemService(ClipboardManager.class).setPrimaryClip(ClipData.newPlainText("Playdoc", text));
        }

        @JavascriptInterface
        public void toast(String message) {
            runOnUiThread(() -> Toast.makeText(MainActivity.this, message, Toast.LENGTH_SHORT).show());
        }

        @JavascriptInterface
        public void scan() {
            runOnUiThread(() -> new IntentIntegrator(MainActivity.this)
                    .setDesiredBarcodeFormats(IntentIntegrator.QR_CODE)
                    .setPrompt("Point at the code on your computer")
                    .setBeepEnabled(false)
                    .setOrientationLocked(false)
                    .initiateScan());
        }

        @JavascriptInterface
        public void openClaude() {
            runOnUiThread(() -> {
                Intent claude = getPackageManager().getLaunchIntentForPackage("com.anthropic.claude");
                if (claude != null) startActivity(claude);
                else toast("Install the Claude app to continue the session on this phone");
            });
        }
    }
}
