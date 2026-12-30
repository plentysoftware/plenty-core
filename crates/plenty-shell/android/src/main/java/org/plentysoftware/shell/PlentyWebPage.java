package org.plentysoftware.shell;

import android.annotation.SuppressLint;
import android.content.Context;
import android.graphics.Bitmap;
import android.os.Handler;
import android.os.Looper;
import android.view.View;
import android.webkit.CookieManager;
import android.webkit.RenderProcessGoneDetail;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;

import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;

/**
 * A web page out of sight (plenty_shell::webpage): one page at a time in Android's own browser, staying on its own
 * site. Rust opens it, asks how it's going, runs a script on it and blanks it; the waiting and reading are Rust's.
 * No logic here beyond keeping the page on its site (docs/SHELL.md).
 */
public final class PlentyWebPage {
    private PlentyWebPage() {}

    private static final Handler MAIN = new Handler(Looper.getMainLooper());
    // one off-screen WebView made with the application context, let go when its page is done
    @SuppressLint("StaticFieldLeak")
    private static WebView web;
    private static volatile String site = "";
    private static volatile boolean finished = true;
    private static volatile boolean failed = false;
    private static volatile boolean noBrowser = false;
    private static volatile int status = 200;

    /** Settings for every page the shell opens: scripts on (shops need them), the phone's files and location off. */
    @SuppressLint("SetJavaScriptEnabled")
    static void setUp(WebView w, boolean pictures) {
        WebSettings s = w.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true);
        s.setBlockNetworkImage(!pictures);
        s.setAllowContentAccess(false);
        s.setAllowFileAccess(false);
        s.setGeolocationEnabled(false);
        s.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);
        s.setSafeBrowsingEnabled(false);
        s.setMediaPlaybackRequiresUserGesture(true);
        CookieManager.getInstance().setAcceptCookie(true);
        // shops' "are you a person" checks come from another site
        CookieManager.getInstance().setAcceptThirdPartyCookies(w, true);
    }

    /** A host without its "www.", "m.", "mobile." or "shop.". */
    static String bare(String url) {
        String h;
        try {
            h = android.net.Uri.parse(url).getHost();
        } catch (Throwable t) {
            h = null;
        }
        if (h == null) return "";
        h = h.toLowerCase(java.util.Locale.ROOT);
        while (h.endsWith(".")) h = h.substring(0, h.length() - 1);
        for (String p : new String[] {"www.", "m.", "mobile.", "shop."}) if (h.startsWith(p)) h = h.substring(p.length());
        return h;
    }

    /** Whether {@code url} is on {@code ownSite} (the same rule as the app's, Price Tracker's web::same_site). */
    static boolean onSite(String ownSite, String url) {
        if (url == null || !url.regionMatches(true, 0, "https://", 0, 8)) return false;
        String a = ownSite;
        String b = bare(url);
        return !a.isEmpty() && (b.equals(a) || b.endsWith("." + a)
            || (a.endsWith("." + b) && b.contains(".") && b.length() > 6));
    }

    private static boolean make(Context c) {
        if (web != null) return true;
        try {
            WebView w = new WebView(c.getApplicationContext());
            setUp(w, false);
            w.measure(View.MeasureSpec.makeMeasureSpec(1080, View.MeasureSpec.EXACTLY),
                View.MeasureSpec.makeMeasureSpec(2340, View.MeasureSpec.EXACTLY));
            w.layout(0, 0, 1080, 2340);
            w.setWebViewClient(new WebViewClient() {
                @Override
                public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest r) {
                    return r.isForMainFrame() && !onSite(site, r.getUrl().toString());
                }

                @Override
                public void onPageStarted(WebView view, String url, Bitmap icon) {
                    // off the site by a way that doesn't ask first
                    if (url != null && !"about:blank".equals(url) && !onSite(site, url)) {
                        failed = true;
                        view.stopLoading();
                        view.loadUrl("about:blank");
                    }
                }

                @Override
                public void onReceivedHttpError(WebView view, WebResourceRequest r, WebResourceResponse response) {
                    if (r.isForMainFrame()) status = response.getStatusCode();
                }

                @Override
                public void onReceivedError(WebView view, WebResourceRequest r, WebResourceError e) {
                    if (r.isForMainFrame()) failed = true;
                }

                @Override
                public void onPageFinished(WebView view, String url) {
                    if (url != null && !"about:blank".equals(url)) finished = true;
                }

                @Override
                public boolean onRenderProcessGone(WebView view, RenderProcessGoneDetail detail) {
                    // the page ran Android's browser out of memory: a new one next time, the app carries on
                    failed = true;
                    finished = true;
                    if (web == view) web = null;
                    view.destroy();
                    return true;
                }
            });
            web = w;
            return true;
        } catch (Throwable t) {
            noBrowser = true;
            return false;
        }
    }

    /** Opens {@code url}, staying on {@code ownSite}. Comes back at once. */
    public static void open(Context c, String url, String ownSite) {
        site = ownSite == null ? "" : ownSite;
        status = 200;
        failed = false;
        finished = false;
        noBrowser = false;
        MAIN.post(() -> {
            if (!make(c)) {
                failed = true;
                finished = true;
                return;
            }
            web.loadUrl(url);
        });
    }

    /**
     * The phone's connection: "online|unmetered", each "1" or "0" (online: Android checked it reaches the internet;
     * unmetered: Wi-Fi or another connection not charged by the amount). Needs ACCESS_NETWORK_STATE.
     */
    // checked above (checkSelfPermission); Lint still wants the library's own manifest to declare it, which each app that uses this does
    @SuppressLint("MissingPermission")
    public static String network(Context c) {
        if (c.checkSelfPermission(android.Manifest.permission.ACCESS_NETWORK_STATE) != android.content.pm.PackageManager.PERMISSION_GRANTED) return "1|1";
        try {
            android.net.ConnectivityManager cm = c.getSystemService(android.net.ConnectivityManager.class);
            android.net.NetworkCapabilities caps = cm.getNetworkCapabilities(cm.getActiveNetwork());
            boolean online = caps != null && caps.hasCapability(android.net.NetworkCapabilities.NET_CAPABILITY_VALIDATED);
            boolean free = !cm.isActiveNetworkMetered();
            return (online ? "1" : "0") + "|" + (free ? "1" : "0");
        } catch (Throwable t) {
            return "1|1";
        }
    }

    /** "finished|status|failed|no browser". */
    public static String state() {
        return (finished ? "1" : "0") + "|" + status + "|" + (failed ? "1" : "0") + "|" + (noBrowser ? "1" : "0");
    }

    /** Runs {@code script} on the page and waits for its answer (null when there's none). Never on the main thread. */
    public static String run(String script, int seconds) {
        if (Looper.myLooper() == Looper.getMainLooper()) return null;
        final CountDownLatch done = new CountDownLatch(1);
        final String[] out = new String[1];
        MAIN.post(() -> {
            try {
                if (web == null) {
                    done.countDown();
                    return;
                }
                web.evaluateJavascript(script, v -> {
                    out[0] = v;
                    done.countDown();
                });
            } catch (Throwable t) {
                done.countDown();
            }
        });
        try {
            done.await(Math.max(1, seconds), TimeUnit.SECONDS);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
        return out[0];
    }

    /** Stops the page and blanks it, so its scripts don't keep running. */
    public static void blank() {
        MAIN.post(() -> {
            if (web != null) {
                web.stopLoading();
                web.loadUrl("about:blank");
            }
        });
    }
}
