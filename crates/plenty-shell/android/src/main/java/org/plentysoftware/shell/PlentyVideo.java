package org.plentysoftware.shell;

import android.app.Activity;
import android.graphics.Color;
import android.media.MediaPlayer;
import android.media.PlaybackParams;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.view.Gravity;
import android.view.WindowManager;
import android.widget.FrameLayout;
import android.widget.MediaController;
import android.widget.VideoView;

import java.io.File;

/**
 * A video played full screen with Android's own player and its controls (play, pause, the seek bar), at the speed,
 * looping and sound Rust asks for (plenty_shell::media::play; family answer 48: Android's media player through the
 * shell). Back closes it; where it stopped is kept for Rust.
 */
public final class PlentyVideo extends Activity {
    static volatile int lastPosition;
    private VideoView view;

    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        lastPosition = 0;
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        String path = getIntent().getStringExtra("path");
        String title = getIntent().getStringExtra("title");
        float speed = getIntent().getFloatExtra("speed", 1f);
        boolean loop = getIntent().getBooleanExtra("loop", false);
        boolean mute = getIntent().getBooleanExtra("mute", false);
        int start = getIntent().getIntExtra("start", 0);
        if (title != null) setTitle(title);
        FrameLayout root = new FrameLayout(this);
        root.setBackgroundColor(Color.BLACK);
        view = new VideoView(this);
        root.addView(view, new FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.WRAP_CONTENT, Gravity.CENTER));
        setContentView(root);
        MediaController controls = new MediaController(this);
        controls.setAnchorView(view);
        view.setMediaController(controls);
        view.setOnPreparedListener(mp -> {
            mp.setLooping(loop);
            if (mute) mp.setVolume(0f, 0f);
            if (Build.VERSION.SDK_INT >= 23 && speed > 0f && speed != 1f) {
                try {
                    PlaybackParams p = mp.getPlaybackParams();
                    mp.setPlaybackParams(p.setSpeed(speed));
                } catch (Throwable ignored) {
                }
            }
            if (start > 0) mp.seekTo(start);
            mp.start();
            controls.show(2500);
        });
        view.setOnCompletionListener(mp -> {
            lastPosition = 0;
            if (!loop) finish();
        });
        view.setOnErrorListener((mp, what, extra) -> {
            lastPosition = -1;
            finish();
            return true;
        });
        if (path == null) {
            finish();
            return;
        }
        view.setVideoURI(path.startsWith("content:") ? Uri.parse(path) : Uri.fromFile(new File(path)));
    }

    @Override
    protected void onPause() {
        super.onPause();
        if (view != null && lastPosition != -1) lastPosition = view.getCurrentPosition();
    }
}
