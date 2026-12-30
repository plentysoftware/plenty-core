package org.plentysoftware.shell;

import android.app.Activity;
import android.content.Intent;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.drawable.GradientDrawable;
import android.os.Bundle;
import android.util.Log;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowManager;
import android.webkit.RenderProcessGoneDetail;
import android.webkit.WebResourceRequest;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.widget.Toast;

/**
 * A web page on screen (plenty_shell::webpage::show): a bar in the app's colour saying whose page it is, the page,
 * and one pinned button that runs the app's script on the page and hands its answer straight back to Rust. Back goes
 * back a page, then leaves with no answer. No logic here (docs/SHELL.md).
 */
public final class PlentyWebScreen extends Activity {
    private static native void used(int request, String answer);

    private int request;
    private boolean answered;
    private WebView web;
    private TextView sub;

    private int dp(float v) {
        return Math.round(TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, v, getResources().getDisplayMetrics()));
    }

    /** The bar's back arrow, drawn (Android's fonts don't all have one). */
    private static final class Arrow extends View {
        private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);

        Arrow(Activity a, int colour) {
            super(a);
            paint.setColor(colour);
            paint.setStyle(Paint.Style.STROKE);
            paint.setStrokeCap(Paint.Cap.ROUND);
            paint.setStrokeJoin(Paint.Join.ROUND);
        }

        private final Path arrow = new Path();

        @Override
        protected void onDraw(Canvas c) {
            float w = getWidth(), h = getHeight(), s = Math.min(w, h) * 0.36f;
            paint.setStrokeWidth(s * 0.22f);
            Path p = arrow;
            p.reset();
            p.moveTo(w / 2 + s, h / 2);
            p.lineTo(w / 2 - s, h / 2);
            p.moveTo(w / 2 - s * 0.1f, h / 2 - s);
            p.lineTo(w / 2 - s, h / 2);
            p.lineTo(w / 2 - s * 0.1f, h / 2 + s);
            c.drawPath(p, paint);
        }
    }

    private static int onColour(int colour) {
        double l = 0.299 * Color.red(colour) + 0.587 * Color.green(colour) + 0.114 * Color.blue(colour);
        return l > 150 ? Color.BLACK : Color.WHITE;
    }

    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        Intent in = getIntent();
        request = in.getIntExtra("request", 0);
        try {
            PlentyRust.load(this);
        } catch (Throwable t) {
            Log.w("PlentyWebScreen", "the app's Rust library couldn't be loaded", t);
            finish();
            return;
        }
        if (in.getIntExtra("secure", 1) != 0) getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
        final String site = in.getStringExtra("site") == null ? "" : in.getStringExtra("site");
        final String script = in.getStringExtra("script");
        int bar = 0xFF000000 | in.getIntExtra("bar", 0x0A6661);
        int accent = 0xFF000000 | in.getIntExtra("accent", 0xFFC93C);
        int onAccent = 0xFF000000 | in.getIntExtra("onaccent", 0x000000);
        int onBar = onColour(bar);
        getWindow().setStatusBarColor(bar);

        try {
            web = new WebView(this);
        } catch (Throwable t) {
            Toast.makeText(this, in.getStringExtra("nobrowser"), Toast.LENGTH_LONG).show();
            answer(null);
            finish();
            return;
        }

        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(Color.WHITE);

        LinearLayout top = new LinearLayout(this);
        top.setOrientation(LinearLayout.HORIZONTAL);
        top.setGravity(Gravity.CENTER_VERTICAL);
        top.setBackgroundColor(bar);
        top.setPadding(dp(4), dp(6), dp(16), dp(8));
        Arrow back = new Arrow(this, onBar);
        back.setContentDescription(in.getStringExtra("back"));
        back.setClickable(true);
        back.setFocusable(true);
        back.setOnClickListener(v -> leave());
        top.addView(back, new LinearLayout.LayoutParams(dp(48), dp(48)));
        LinearLayout words = new LinearLayout(this);
        words.setOrientation(LinearLayout.VERTICAL);
        TextView title = new TextView(this);
        title.setText(in.getStringExtra("title"));
        title.setTextColor(onBar);
        title.setTextSize(TypedValue.COMPLEX_UNIT_SP, 20);
        title.setSingleLine(true);
        sub = new TextView(this);
        sub.setTextColor(onBar);
        sub.setAlpha(0.85f);
        sub.setTextSize(TypedValue.COMPLEX_UNIT_SP, 14);
        sub.setSingleLine(true);
        words.addView(title);
        words.addView(sub);
        LinearLayout.LayoutParams wl = new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f);
        wl.setMarginStart(dp(8));
        top.addView(words, wl);
        root.addView(top, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));

        PlentyWebPage.setUp(web, true);
        web.setWebViewClient(new WebViewClient() {
            // web pages only (a shop's "open our app" link stays here)
            @Override
            public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest r) {
                String u = r.getUrl().toString();
                return r.isForMainFrame() && !u.regionMatches(true, 0, "https://", 0, 8);
            }

            @Override
            public void onPageStarted(WebView view, String url, android.graphics.Bitmap icon) {
                sub.setText(PlentyWebPage.bare(url));
            }

            @Override
            public boolean onRenderProcessGone(WebView view, RenderProcessGoneDetail detail) {
                web = null;
                answer(null);
                finish();
                return true;
            }
        });
        root.addView(web, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));

        LinearLayout bottom = new LinearLayout(this);
        bottom.setBackgroundColor(Color.WHITE);
        bottom.setPadding(dp(16), dp(10), dp(16), dp(10));
        Button use = new Button(this);
        use.setAllCaps(false);
        use.setText(in.getStringExtra("button"));
        use.setTextColor(onAccent);
        use.setTextSize(TypedValue.COMPLEX_UNIT_SP, 16);
        GradientDrawable shape = new GradientDrawable();
        shape.setColor(accent);
        shape.setCornerRadius(dp(24));
        use.setBackground(shape);
        use.setMinHeight(dp(52));
        final String elsewhere = in.getStringExtra("elsewhere");
        use.setOnClickListener(v -> {
            WebView w = web;
            if (w == null || answered) return;
            if (!PlentyWebPage.onSite(site, w.getUrl())) {
                Toast.makeText(this, elsewhere, Toast.LENGTH_LONG).show();
                return;
            }
            w.evaluateJavascript(script == null ? "null" : script, value -> {
                answer(value == null ? "null" : value);
                finish();
            });
        });
        bottom.addView(use, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        root.addView(bottom, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));

        setContentView(root);
        if (saved != null) web.restoreState(saved);
        else web.loadUrl(in.getStringExtra("url"));
    }

    @Override
    protected void onSaveInstanceState(Bundle out) {
        super.onSaveInstanceState(out);
        if (web != null) web.saveState(out);
    }

    private void answer(String a) {
        if (answered) return;
        answered = true;
        try {
            used(request, a);
        } catch (Throwable t) {
            Log.w("PlentyWebScreen", "the answer couldn't be handed back", t);
        }
    }

    private void leave() {
        answer(null);
        finish();
    }

    @Override
    @SuppressWarnings("deprecation")
    public void onBackPressed() {
        if (web != null && web.canGoBack()) web.goBack();
        else leave();
    }

    @Override
    protected void onDestroy() {
        if (isFinishing()) answer(null);
        if (web != null) {
            ViewGroup p = (ViewGroup) web.getParent();
            if (p != null) p.removeView(web);
            web.destroy();
            web = null;
        }
        super.onDestroy();
    }
}
