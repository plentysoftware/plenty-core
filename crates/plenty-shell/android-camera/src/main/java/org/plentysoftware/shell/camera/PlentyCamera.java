package org.plentysoftware.shell.camera;

import java.lang.ref.WeakReference;

import android.annotation.SuppressLint;
import android.app.Activity;
import android.app.Application;
import android.content.ContentResolver;
import android.content.ContentValues;
import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Matrix;
import android.graphics.PixelFormat;
import android.graphics.Rect;
import android.hardware.camera2.CameraCharacteristics;
import android.hardware.camera2.CameraManager;
import android.hardware.camera2.CameraMetadata;
import android.hardware.camera2.CaptureRequest;
import android.hardware.camera2.CaptureResult;
import android.hardware.camera2.TotalCaptureResult;
import android.hardware.camera2.params.Face;
import android.hardware.camera2.params.StreamConfigurationMap;
import android.media.Image;
import android.media.MediaCodec;
import android.media.MediaCodecInfo;
import android.media.MediaFormat;
import android.media.MediaMuxer;
import android.media.MediaScannerConnection;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Environment;
import android.os.SystemClock;
import android.provider.DocumentsContract;
import android.provider.MediaStore;
import android.util.Range;
import android.util.Size;
import android.view.Gravity;
import android.view.OrientationEventListener;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.util.Log;
import android.view.View;
import android.view.ViewGroup;
import android.widget.FrameLayout;

import androidx.annotation.NonNull;
import androidx.camera.camera2.interop.Camera2CameraControl;
import androidx.camera.camera2.interop.Camera2Interop;
import androidx.camera.camera2.interop.CaptureRequestOptions;
import androidx.camera.camera2.interop.ExperimentalCamera2Interop;
import androidx.camera.core.Camera;
import androidx.camera.core.CameraInfo;
import androidx.camera.core.CameraSelector;
import androidx.camera.core.DynamicRange;
import androidx.camera.core.ExperimentalSessionConfig;
import androidx.camera.core.FocusMeteringAction;
import androidx.camera.core.ImageAnalysis;
import androidx.camera.core.ImageCapture;
import androidx.camera.core.ImageCaptureException;
import androidx.camera.core.ImageProxy;
import androidx.camera.core.MeteringPoint;
import androidx.camera.core.Preview;
import androidx.camera.core.ResolutionInfo;
import androidx.camera.core.SurfaceOrientedMeteringPointFactory;
import androidx.camera.core.SurfaceRequest;
import androidx.camera.core.DisplayOrientedMeteringPointFactory;
import androidx.camera.core.UseCase;
import androidx.camera.core.resolutionselector.AspectRatioStrategy;
import androidx.camera.core.resolutionselector.ResolutionSelector;
import androidx.camera.core.resolutionselector.ResolutionStrategy;
import androidx.camera.extensions.ExtensionMode;
import androidx.camera.extensions.ExtensionsManager;
import androidx.camera.lifecycle.ProcessCameraProvider;
import androidx.camera.video.AudioStats;
import androidx.camera.video.ExperimentalHighSpeedVideo;
import androidx.camera.video.FallbackStrategy;
import androidx.camera.video.HighSpeedVideoSessionConfig;
import androidx.camera.video.FileOutputOptions;
import androidx.camera.video.MediaStoreOutputOptions;
import androidx.camera.video.PendingRecording;
import androidx.camera.video.Quality;
import androidx.camera.video.QualitySelector;
import androidx.camera.video.Recorder;
import androidx.camera.video.Recording;
import androidx.camera.video.VideoCapabilities;
import androidx.camera.video.VideoCapture;
import androidx.camera.video.VideoRecordEvent;
import androidx.heifwriter.HeifWriter;
import androidx.core.content.ContextCompat;
import androidx.lifecycle.Lifecycle;
import androidx.lifecycle.LifecycleOwner;
import androidx.lifecycle.LifecycleRegistry;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.ByteBuffer;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import java.util.concurrent.ConcurrentLinkedQueue;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/**
 * The camera for a Rust app (docs/SHELL.md "The camera"; Plenty Camera handover §11): CameraX opened on the app's
 * own NativeActivity, its live picture in a SurfaceView of its own placed under the Rust screen (the window is made
 * translucent, and the Rust screen draws nothing over the picture's place), photos and video saved where Rust says,
 * the torch, zoom, focus, Pro's manual controls through Camera2, the phone maker's modes, the camera's own face
 * finding, and small grey frames for Rust to read codes, pages and the palm in. Everything that happens comes back
 * to Rust as a line in a queue ({@link #event}), read on a short timer. No logic here: Rust decides everything.
 */
@androidx.annotation.OptIn(markerClass = {ExperimentalCamera2Interop.class, ExperimentalHighSpeedVideo.class, ExperimentalSessionConfig.class})
public final class PlentyCamera {
    private PlentyCamera() {}

    /** What happened, for Rust: "photo <path>", "photo-failed", "video-time <ms>", "video-saved <uri>", ... */
    private static final ConcurrentLinkedQueue<String> events = new ConcurrentLinkedQueue<>();
    private static final ExecutorService work = Executors.newSingleThreadExecutor();
    private static final ExecutorService frames = Executors.newSingleThreadExecutor();

    /**
     * The live picture: a plain SurfaceView sized to the picture's own shape. Not CameraX's PreviewView: its
     * SurfaceView is laid out at the camera's buffer size (1440 x 1080, sideways) and corrected with setScaleX/Y,
     * which a NativeActivity window never applies (it draws no views), so the picture came out squashed into a
     * landscape box at the top with black below (Plenty Camera 0.21.0). Here the view's own size is the picture's.
     */
    // held weakly: the window holds the view while it's on screen (and the view its Feed, as the holder's callback)
    private static WeakReference<SurfaceView> view = new WeakReference<>(null);
    // held weakly: the window holds the view while it's on screen (and the view its Feed, as the holder's callback)
    private static WeakReference<Feed> feed = new WeakReference<>(null);
    // held weakly: the window holds the view while it's on screen (and the view its Feed, as the holder's callback)
    private static WeakReference<Activity> viewOf = new WeakReference<>(null);
    /** Timings (tag PlentyCamTime, milliseconds only): the shutter, the camera binding, for measuring speed. */
    private static final String TIME = "PlentyCamTime";
    /** The tag the live picture's measurements are logged under (sizes only, nothing personal). */
    private static final String LAYOUT = "PlentyCamLayout";
    // what CameraX said of the picture: the buffer's size and how far it's turned for the screen
    private static int bufW, bufH, bufTurn = -1;
    private static ProcessCameraProvider provider;
    private static ExtensionsManager extensions;
    private static Camera camera;
    private static ImageCapture capture;
    private static VideoCapture<Recorder> video;
    private static ImageAnalysis analysis;
    private static Recording recording;
    private static OrientationEventListener turning;
    // held weakly: Android's activity callbacks hold it until end()
    private static WeakReference<Owner> owner = new WeakReference<>(null);
    private static int rotation = Surface.ROTATION_0;
    private static Preview preview;
    /** What's bound: "photo", "video", "scan", "slow" (high-speed) or "lapse" (time-lapse). */
    private static String using = "photo";
    private static long bindStarted;

    // where Rust asked the picture to go, and the frame the picture really has: the camera's own shape, centred and
    // big enough to cover the place (centre-crop, as Android's camera), so it's never stretched
    private static int askX, askY, askW = 1, askH = 1;
    private static int picX, picY, picW = 1, picH = 1;
    /** The picture's width over its height as it shows on the screen (0 until known). */
    private static float shown;

    // Flash "torch": the light stays on before and while taking (Photo and Video), off in the background
    private static boolean torchWanted;
    // RAW (DNG) beside each photo, where the phone can
    private static boolean raw;
    // sound asked for this recording, and whether its trouble was told
    private static boolean soundAsked, soundTold;

    // time-lapse: the camera's frames, one every so often, made into a 30-a-second video as they come
    private static final int LAPSE_FPS = 30;
    private static volatile boolean lapseOn, lapsePaused;
    private static volatile long lapseEveryMs = 1000;
    private static long lapseLastAt, lapseStartedAt, lapsePausedAt, lapsePausedFor, lapseFrames, lapsePts = -1;
    private static MediaCodec lapseCodec;
    private static MediaMuxer lapseMuxer;
    private static int lapseTrack = -1, lapseW, lapseH;
    private static boolean lapseMuxing;
    private static String lapseFile, lapseName;
    private static boolean lapseToCamera;
    // the application context, which lives as long as the app
    @SuppressLint("StaticFieldLeak")
    private static Context lapseApp;

    // the newest grey frame, for Rust
    private static volatile byte[] frame;
    private static volatile int frameW, frameH, frameTurn;
    private static volatile boolean wantFrames;
    private static volatile long lastFrameAt;
    private static volatile int frameGapMs = 200;

    // the camera's own face finding: how many, and the biggest one's middle across (0..1000)
    private static volatile int faceCount = -1;
    private static volatile int faceX = -1;

    // Pro's keys (Plenty Core 0.34.0, from Camera): Pro's manual JSON as last given, Kelvin's colour gains (r, g, g, b;
    // null for the camera's own white balance) and the exposure lock. All three go to Camera2 together, as
    // setCaptureRequestOptions replaces what was there; they stay until changed or the camera closes
    private static JSONObject manualNow = new JSONObject();
    private static float[] wbGains;
    private static boolean aeLock;
    // a photo with its own exposure is being taken (Plenty Core 0.34.1, takeExposed): once it's saved, or fails, the
    // camera goes back to what it was set to, so the live picture is quick again
    private static volatile boolean exposedPending;
    // what the camera used for the newest frame of the live picture (read back for Pro's numbers): the exposure time
    // (ns), ISO, the colour gains and the focus (diopters); -1 until known
    private static volatile long usedNs = -1;
    private static volatile int usedIso = -1;
    private static volatile float usedR = -1, usedGe = -1, usedGo = -1, usedB = -1, usedFocus = -1;

    private static void tell(String line) {
        if (events.size() < 256) events.add(line);
    }

    /** The next thing that happened, or null for none. */
    public static String event() {
        return events.poll();
    }

    // ------------------------------------------------------------------ the lifecycle CameraX needs

    /** NativeActivity isn't a LifecycleOwner: this one follows the activity's start and stop. */
    private static final class Owner implements LifecycleOwner, Application.ActivityLifecycleCallbacks {
        final LifecycleRegistry registry = new LifecycleRegistry(this);
        final Activity activity;

        Owner(Activity a) {
            activity = a;
            registry.setCurrentState(Lifecycle.State.CREATED);
            registry.setCurrentState(Lifecycle.State.RESUMED);
            a.getApplication().registerActivityLifecycleCallbacks(this);
        }

        @NonNull
        @Override
        public Lifecycle getLifecycle() {
            return registry;
        }

        void end() {
            activity.getApplication().unregisterActivityLifecycleCallbacks(this);
            registry.setCurrentState(Lifecycle.State.DESTROYED);
        }

        @Override public void onActivityCreated(@NonNull Activity a, Bundle b) {}
        @Override public void onActivityStarted(@NonNull Activity a) { if (a == activity) registry.setCurrentState(Lifecycle.State.STARTED); }
        @Override public void onActivityResumed(@NonNull Activity a) { if (a == activity) registry.setCurrentState(Lifecycle.State.RESUMED); }
        @Override public void onActivityPaused(@NonNull Activity a) { if (a == activity) registry.setCurrentState(Lifecycle.State.STARTED); }
        @Override public void onActivityStopped(@NonNull Activity a) {
            if (a != activity) return;
            // the torch never stays on behind another app (it comes back on when Camera opens again)
            torch(false);
            registry.setCurrentState(Lifecycle.State.CREATED);
        }
        @Override public void onActivitySaveInstanceState(@NonNull Activity a, @NonNull Bundle b) {}
        @Override public void onActivityDestroyed(@NonNull Activity a) { if (a == activity) end(); }
    }

    // ------------------------------------------------------------------ opening and placing

    /**
     * Opens the camera under the Rust screen. {@code json}: {"facing":"back"|"front", "use":"photo"|"video"|"scan",
     * "x","y","w","h" (where the picture goes, in pixels), "frames":true|false, "frame_gap_ms", "quality" (JPEG,
     * 60..100), "max_size":true|false, "ultra_hdr":true|false, "extension":""|"night"|"portrait",
     * "video":"4k"|"1080p"|"720p", "faces":true|false, "flash":"auto"|"on"|"off"|"torch", "raw":true|false,
     * "slow_fps":120|240, "lapse_every_ms"}. "use" may also be "slow" (slow motion, high-speed) or "lapse" (time-lapse).
     * The picture keeps the camera's shape and covers the place given, centred (centre-crop). Tells "open" when
     * ready, or "open-failed" ("slow-failed" when slow motion can't start here).
     */
    public static void open(Activity a, String json) {
        a.runOnUiThread(() -> {
            try {
                JSONObject o = new JSONObject(json);
                // see-through: the Rust screen lets the picture under it show
                a.getWindow().setFormat(PixelFormat.TRANSLUCENT);
                if (view.get() == null) {
                    SurfaceView sv = new SurfaceView(a);
                    sv.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
                    feed = new WeakReference<>(new Feed(sv));
                    view = new WeakReference<>(sv);
                    viewOf = new WeakReference<>(a);
                    a.addContentView(sv, new FrameLayout.LayoutParams(1, 1));
                }
                using = o.optString("use", "photo");
                // until the camera says, the picture takes the shape it's sure to be close to (4:3 for photos,
                // 16:9 for video, upright on a tall screen), so it's never shown stretched to the place for a moment
                String u = o.optString("use", "photo");
                float guess = "video".equals(u) || "lapse".equals(u) || "slow".equals(u) ? 16f / 9f : 4f / 3f;
                shown = o.optInt("h", 1) >= o.optInt("w", 1) ? 1f / guess : guess;
                bufTurn = -1;
                placeNow(o.optInt("x"), o.optInt("y"), o.optInt("w", 1), o.optInt("h", 1));
                Owner was = owner.get();
                if (was == null || was.activity != a) {
                    if (was != null) was.end();
                    owner = new WeakReference<>(new Owner(a));
                }
                listenTurning(a);
                com.google.common.util.concurrent.ListenableFuture<ProcessCameraProvider> f = ProcessCameraProvider.getInstance(a);
                f.addListener(() -> {
                    try {
                        provider = f.get();
                        if (extensions == null) {
                            com.google.common.util.concurrent.ListenableFuture<ExtensionsManager> e = ExtensionsManager.getInstanceAsync(a, provider);
                            e.addListener(() -> {
                                try { extensions = e.get(); } catch (Throwable ignored) { extensions = null; }
                                bind(a, o);
                            }, ContextCompat.getMainExecutor(a));
                        } else {
                            bind(a, o);
                        }
                    } catch (Throwable t) {
                        tell("open-failed");
                    }
                }, ContextCompat.getMainExecutor(a));
            } catch (Throwable t) {
                tell("open-failed");
            }
        });
    }

    private static void bind(Activity a, JSONObject o) {
        bindStarted = SystemClock.uptimeMillis();
        try {
            camera = null;
            capture = null;
            video = null;
            analysis = null;
            boolean front = "front".equals(o.optString("facing"));
            CameraSelector selector = front ? CameraSelector.DEFAULT_FRONT_CAMERA : CameraSelector.DEFAULT_BACK_CAMERA;
            // a lens by its camera id (Plenty Core 0.34.0, CAM-01): a camera Android lists on its own, or one lens of
            // a logical camera ("camera_of"), reached through that camera with the lens's physical id (Android 9+)
            String lensId = o.optString("camera_id");
            String lensOf = o.optString("camera_of");
            String physical = null;
            if (!lensId.isEmpty()) {
                final String openId = lensOf.isEmpty() ? lensId : lensOf;
                if (!lensOf.isEmpty() && Build.VERSION.SDK_INT >= 28) physical = lensId;
                selector = new CameraSelector.Builder().addCameraFilter(infos -> {
                    List<CameraInfo> keep = new ArrayList<>();
                    for (CameraInfo info : infos) {
                        try {
                            if (openId.equals(androidx.camera.camera2.interop.Camera2CameraInfo.from(info).getCameraId())) keep.add(info);
                        } catch (Throwable ignored) {
                            // not a Camera2 camera: not this one
                        }
                    }
                    return keep;
                }).build();
            }
            String ext = o.optString("extension");
            int mode = "night".equals(ext) ? ExtensionMode.NIGHT : "portrait".equals(ext) ? ExtensionMode.BOKEH : ExtensionMode.NONE;
            if (mode != ExtensionMode.NONE && extensions != null && extensions.isExtensionAvailable(selector, mode)) {
                selector = extensions.getExtensionEnabledCameraSelector(selector, mode);
            }
            using = o.optString("use", "photo");
            torchWanted = "torch".equals(o.optString("flash"));
            raw = o.optBoolean("raw");
            lapseEveryMs = Math.max(100, o.optLong("lapse_every_ms", 1000));
            boolean wide = "video".equals(using) || "lapse".equals(using);
            Preview.Builder pb = new Preview.Builder();
            if (physical != null && Build.VERSION.SDK_INT >= 28) new Camera2Interop.Extender<>(pb).setPhysicalCameraId(physical);
            if (!wide && !"slow".equals(using) && mode == ExtensionMode.NONE) {
                // a smooth picture in dim light: the camera's default lets it drop to 15 a second (16.7 measured on
                // the Pixel 9a indoors in the evening); 24 to 30 keeps it smooth (Plenty Camera 0.21.1)
                new Camera2Interop.Extender<>(pb).setCaptureRequestOption(CaptureRequest.CONTROL_AE_TARGET_FPS_RANGE, new Range<>(24, 30));
            }
            if (!"slow".equals(using)) {
                // the picture's shape: 4:3 for photos (the whole sensor), 16:9 for video, so the screen shows what's kept
                pb.setResolutionSelector(new ResolutionSelector.Builder()
                    .setAspectRatioStrategy(wide ? AspectRatioStrategy.RATIO_16_9_FALLBACK_AUTO_STRATEGY : AspectRatioStrategy.RATIO_4_3_FALLBACK_AUTO_STRATEGY)
                    .build());
            }
            // one capture callback on the live picture: what the camera used (Pro's read-back), and the faces when
            // asked. Not with the phone maker's modes, whose sessions are their own
            final boolean wantFaces = o.optBoolean("faces") && !"slow".equals(using);
            if (wantFaces || (mode == ExtensionMode.NONE && !"slow".equals(using))) {
                Camera2Interop.Extender<Preview> ex = new Camera2Interop.Extender<>(pb);
                if (wantFaces) {
                    ex.setCaptureRequestOption(CaptureRequest.STATISTICS_FACE_DETECT_MODE, CameraMetadata.STATISTICS_FACE_DETECT_MODE_SIMPLE);
                }
                ex.setSessionCaptureCallback(new android.hardware.camera2.CameraCaptureSession.CaptureCallback() {
                    @Override
                    public void onCaptureCompleted(@NonNull android.hardware.camera2.CameraCaptureSession s, @NonNull CaptureRequest r, @NonNull TotalCaptureResult result) {
                        readBack(result);
                        if (!wantFaces) return;
                        Face[] faces = result.get(CaptureResult.STATISTICS_FACES);
                        Rect crop = result.get(CaptureResult.SCALER_CROP_REGION);
                        if (faces == null) return;
                        faceCount = faces.length;
                        Face big = null;
                        for (Face fc : faces) if (big == null || fc.getBounds().width() > big.getBounds().width()) big = fc;
                        if (big != null && crop != null && crop.width() > 0) {
                            faceX = (int) ((big.getBounds().exactCenterX() - crop.left) * 1000f / crop.width());
                        } else {
                            faceX = -1;
                        }
                    }
                });
            }
            if (!wantFaces) faceCount = -1;
            preview = pb.build();
            Feed fd = feed.get();
            if (fd != null) preview.setSurfaceProvider(ContextCompat.getMainExecutor(a), fd);
            if ("slow".equals(using)) {
                bindSlow(selector, o.optInt("slow_fps", 120));
                return;
            }
            List<UseCase> use = new ArrayList<>();
            use.add(preview);
            String what = using;
            if ("lapse".equals(what)) {
                // the frames themselves make the video: no photo or recorder beside them
                analysis = new ImageAnalysis.Builder()
                    .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
                    .setOutputImageFormat(ImageAnalysis.OUTPUT_IMAGE_FORMAT_YUV_420_888)
                    .setResolutionSelector(new ResolutionSelector.Builder()
                        .setAspectRatioStrategy(AspectRatioStrategy.RATIO_16_9_FALLBACK_AUTO_STRATEGY)
                        .setResolutionStrategy(new ResolutionStrategy(new Size(1920, 1080), ResolutionStrategy.FALLBACK_RULE_CLOSEST_LOWER_THEN_HIGHER))
                        .build())
                    .build();
                analysis.setAnalyzer(frames, PlentyCamera::onFrame);
                use.add(analysis);
            } else if ("video".equals(what)) {
                Quality q = "4k".equals(o.optString("video")) ? Quality.UHD : "720p".equals(o.optString("video")) ? Quality.HD : Quality.FHD;
                Recorder recorder = new Recorder.Builder()
                    .setQualitySelector(QualitySelector.from(q, FallbackStrategy.lowerQualityOrHigherThan(q)))
                    .build();
                if (physical != null && Build.VERSION.SDK_INT >= 28) {
                    VideoCapture.Builder<Recorder> vb = new VideoCapture.Builder<>(recorder);
                    new Camera2Interop.Extender<>(vb).setPhysicalCameraId(physical);
                    video = vb.build();
                } else {
                    video = VideoCapture.withOutput(recorder);
                }
                video.setTargetRotation(rotation);
                use.add(video);
            } else {
                ImageCapture.Builder cb = new ImageCapture.Builder()
                    .setCaptureMode(ImageCapture.CAPTURE_MODE_MINIMIZE_LATENCY)
                    .setJpegQuality(Math.max(60, Math.min(100, o.optInt("quality", 92))))
                    .setTargetRotation(rotation);
                if (physical != null && Build.VERSION.SDK_INT >= 28) new Camera2Interop.Extender<>(cb).setPhysicalCameraId(physical);
                if (o.optBoolean("ultra_hdr") && Build.VERSION.SDK_INT >= 34) {
                    try {
                        if (ImageCapture.getImageCaptureCapabilities(provider.getCameraInfo(selector)).getSupportedOutputFormats()
                                .contains(ImageCapture.OUTPUT_FORMAT_JPEG_ULTRA_HDR)) {
                            cb.setOutputFormat(ImageCapture.OUTPUT_FORMAT_JPEG_ULTRA_HDR);
                        }
                    } catch (Throwable ignored) {
                        // a plain JPEG then
                    }
                }
                if (raw && !o.optBoolean("ultra_hdr") && mode == ExtensionMode.NONE) {
                    try {
                        if (ImageCapture.getImageCaptureCapabilities(provider.getCameraInfo(selector)).getSupportedOutputFormats()
                                .contains(ImageCapture.OUTPUT_FORMAT_RAW_JPEG)) {
                            cb.setOutputFormat(ImageCapture.OUTPUT_FORMAT_RAW_JPEG);
                            cb.setCaptureMode(ImageCapture.CAPTURE_MODE_MAXIMIZE_QUALITY);
                        } else {
                            raw = false;
                        }
                    } catch (Throwable notHere) {
                        raw = false;
                    }
                } else {
                    raw = false;
                }
                capture = cb.build();
                capture.setFlashMode(flashMode(o.optString("flash", "auto")));
                use.add(capture);
            }
            if (o.optBoolean("frames") && analysis == null) {
                frameGapMs = Math.max(50, o.optInt("frame_gap_ms", 200));
                analysis = new ImageAnalysis.Builder()
                    .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
                    .setOutputImageFormat(ImageAnalysis.OUTPUT_IMAGE_FORMAT_YUV_420_888)
                    .build();
                analysis.setAnalyzer(frames, PlentyCamera::onFrame);
                wantFrames = true;
                use.add(analysis);
            } else if (analysis == null || !o.optBoolean("frames")) {
                wantFrames = false;
                frame = null;
            }
            try {
                camera = bindAll(selector, use);
            } catch (Throwable tooMany) {
                // some phones can't run the frames beside a photo or a video: the picture matters more
                if (analysis == null || "lapse".equals(what)) throw tooMany;
                use.remove(analysis);
                analysis = null;
                wantFrames = false;
                camera = bindAll(selector, use);
                tell("frames-off");
            }
            opened();
        } catch (Throwable t) {
            tell("open-failed");
        }
    }

    /**
     * Binds the use cases, the view staying where it is (a new tab or mode keeps showing the last picture until the
     * new one comes, instead of going black). Swapping them as one SessionConfig was tried and measured: CameraX
     * still closed and opened the camera, so it gained nothing (0.43 to 0.49 s a tab either way) and it's not used.
     */
    private static Camera bindAll(CameraSelector selector, List<UseCase> use) {
        provider.unbindAll();
        Owner o = owner.get();
        if (o == null) throw new IllegalStateException("the camera's screen has gone");
        Camera c = provider.bindToLifecycle(o, selector, use.toArray(new UseCase[0]));
        Log.i(TIME, "bound " + using + " in " + (SystemClock.uptimeMillis() - bindStarted) + " ms");
        return c;
    }

    private static int flashMode(String f) {
        // "torch": the light is already on, so the photo's own flash stays off
        return "on".equals(f) ? ImageCapture.FLASH_MODE_ON : "off".equals(f) || "torch".equals(f) ? ImageCapture.FLASH_MODE_OFF : ImageCapture.FLASH_MODE_AUTO;
    }

    /** The camera is showing: the picture takes its real shape, the torch comes on if asked, and Rust is told. */
    private static void opened() {
        fitPicture();
        // the camera may have stayed open from the last tab: its torch follows this one's choice
        torch(torchWanted);
        tell("open");
    }

    /**
     * Slow motion: CameraX's high-speed session (Camera2's constrained high-speed underneath) at 120 or 240 a second,
     * recorded as slow motion (it plays back slowed to 30 a second). No sound, no photos and no frames beside it.
     */
    private static void bindSlow(CameraSelector selector, int fps) {
        try {
            CameraInfo info = provider.getCameraInfo(selector);
            VideoCapabilities caps = Recorder.getHighSpeedVideoCapabilities(info);
            List<Quality> qualities = caps == null ? new ArrayList<>() : caps.getSupportedQualities(DynamicRange.SDR);
            if (qualities.isEmpty()) {
                tell("slow-failed");
                return;
            }
            Quality q = qualities.contains(Quality.FHD) ? Quality.FHD : qualities.contains(Quality.HD) ? Quality.HD : qualities.get(0);
            Recorder recorder = new Recorder.Builder().setQualitySelector(QualitySelector.from(q)).build();
            video = VideoCapture.withOutput(recorder);
            Set<Range<Integer>> rates = info.getSupportedFrameRateRanges(new HighSpeedVideoSessionConfig(video, preview));
            Range<Integer> pick = null;
            for (Range<Integer> r : rates) {
                boolean fits = r.getUpper() == fps;
                boolean steady = r.getLower().equals(r.getUpper());
                if (pick == null || (fits && (pick.getUpper() != fps || steady))) pick = r;
            }
            if (pick == null) {
                tell("slow-failed");
                return;
            }
            HighSpeedVideoSessionConfig session = new HighSpeedVideoSessionConfig(video, preview, pick, true);
            provider.unbindAll();
            Owner o = owner.get();
            if (o == null) throw new IllegalStateException("the camera's screen has gone");
            camera = provider.bindToLifecycle(o, selector, session);
            opened();
        } catch (Throwable t) {
            video = null;
            tell("slow-failed");
        }
    }

    /** The picture's shape on the screen, from what the camera really sends (its size, turned as the screen is). */
    private static void fitPicture() {
        float aspect = 0;
        try {
            ResolutionInfo ri = preview == null ? null : preview.getResolutionInfo();
            int w0 = bufW, h0 = bufH, turn = bufTurn;
            if (ri != null) {
                Log.i(LAYOUT, "resolution-info " + ri.getResolution().getWidth() + "x" + ri.getResolution().getHeight()
                    + " turn " + ri.getRotationDegrees() + " crop " + ri.getCropRect().toShortString());
                if (turn < 0 || w0 <= 0) {
                    w0 = ri.getResolution().getWidth();
                    h0 = ri.getResolution().getHeight();
                    turn = ri.getRotationDegrees();
                }
            }
            boolean turned = turn == 90 || turn == 270;
            float w = turned ? h0 : w0;
            float h = turned ? w0 : h0;
            if (w > 0 && h > 0) aspect = w / h;
        } catch (Throwable ignored) {
            // the guess below
        }
        if (aspect <= 0) {
            boolean wide = "video".equals(using) || "lapse".equals(using) || "slow".equals(using);
            float a = wide ? 16f / 9f : 4f / 3f;
            aspect = askH >= askW ? 1f / a : a;
        }
        shown = aspect;
        Log.i(LAYOUT, "picture " + using + " shown " + aspect);
        placeNow(askX, askY, askW, askH);
    }

    private static void listenTurning(Activity a) {
        if (turning != null) return;
        turning = new OrientationEventListener(a) {
            @Override
            public void onOrientationChanged(int degrees) {
                if (degrees == ORIENTATION_UNKNOWN) return;
                int r = degrees >= 45 && degrees < 135 ? Surface.ROTATION_270
                    : degrees >= 135 && degrees < 225 ? Surface.ROTATION_180
                    : degrees >= 225 && degrees < 315 ? Surface.ROTATION_90 : Surface.ROTATION_0;
                if (r == rotation) return;
                rotation = r;
                if (capture != null) capture.setTargetRotation(r);
                if (video != null) video.setTargetRotation(r);
                tell("turned " + (r == Surface.ROTATION_90 ? 90 : r == Surface.ROTATION_180 ? 180 : r == Surface.ROTATION_270 ? 270 : 0));
            }
        };
        if (turning.canDetectOrientation()) turning.enable();
    }

    private static void placeNow(int x, int y, int w, int h) {
        askX = x;
        askY = y;
        askW = Math.max(1, w);
        askH = Math.max(1, h);
        SurfaceView view = PlentyCamera.view.get();
        if (view == null) return;
        // the picture keeps its own shape and covers the place, centred: what spills over is cut off by the screen
        // (or covered by the app's own black where it shows a shape); the view itself is never stretched, so the
        // picture is right whether or not the view's own scaling reaches a NativeActivity window
        int fw = askW, fh = askH;
        if (shown > 0) {
            if (askW / (float) askH > shown) {
                fh = Math.round(askW / shown);
            } else {
                fw = Math.round(askH * shown);
            }
        }
        picX = askX + (askW - fw) / 2;
        picY = askY + (askH - fh) / 2;
        picW = fw;
        picH = fh;
        // Rust's place is in the window's own pixels (Slint draws the whole NativeActivity window, under the bars);
        // the view sits in the content frame, which may start lower (or further in): take its offset off, once
        int[] at = new int[2];
        View parent = view.getParent() instanceof View ? (View) view.getParent() : null;
        if (parent != null) parent.getLocationInWindow(at);
        FrameLayout.LayoutParams p = new FrameLayout.LayoutParams(fw, fh);
        p.gravity = Gravity.TOP | Gravity.START;
        p.leftMargin = picX - at[0];
        p.topMargin = picY - at[1];
        view.setLayoutParams(p);
        view.setVisibility(View.VISIBLE);
        measure("place asked " + askX + "," + askY + " " + askW + "x" + askH + " picture " + picX + "," + picY + " "
            + fw + "x" + fh + " frame-at " + at[0] + "," + at[1]);
    }

    /** Logs the live picture's sizes (tag PlentyCamLayout): what was asked, and what the views really are once laid out. */
    private static void measure(String what) {
        Log.i(LAYOUT, what + " using " + using + " shown " + shown);
        final SurfaceView v = view.get();
        final Activity a = viewOf.get();
        if (v == null || a == null) return;
        v.post(() -> {
            try {
                int[] win = new int[2], scr = new int[2];
                v.getLocationInWindow(win);
                v.getLocationOnScreen(scr);
                View decor = a.getWindow().getDecorView();
                View content = a.findViewById(android.R.id.content);
                int[] cAt = new int[2];
                if (content != null) content.getLocationInWindow(cAt);
                String insets = "";
                if (Build.VERSION.SDK_INT >= 30 && decor.getRootWindowInsets() != null) {
                    android.graphics.Insets i = decor.getRootWindowInsets().getInsets(android.view.WindowInsets.Type.systemBars());
                    insets = " bars " + i.left + "," + i.top + "," + i.right + "," + i.bottom;
                }
                android.util.DisplayMetrics dm = a.getResources().getDisplayMetrics();
                int turn = a.getWindowManager().getDefaultDisplay().getRotation();
                String sensor = "";
                try {
                    if (camera != null) sensor = " sensor " + camera.getCameraInfo().getSensorRotationDegrees();
                } catch (Throwable ignored) {
                    // not open yet
                }
                Log.i(LAYOUT, "laid-out view " + v.getWidth() + "x" + v.getHeight() + " at-window " + win[0] + "," + win[1]
                    + " at-screen " + scr[0] + "," + scr[1] + " window " + decor.getWidth() + "x" + decor.getHeight()
                    + " content " + (content == null ? "-" : content.getWidth() + "x" + content.getHeight() + " at " + cAt[0] + "," + cAt[1])
                    + " display " + dm.widthPixels + "x" + dm.heightPixels + " rotation " + turn + sensor + insets
                    + " buffer " + bufW + "x" + bufH + " turn " + bufTurn);
            } catch (Throwable ignored) {
                // only a log
            }
        });
    }

    /**
     * Answers CameraX's request for the live picture's surface with the SurfaceView's own, once it has the buffer size
     * CameraX asked for (CameraX's own PreviewView waits the same way). The camera turns what it sends for a
     * SurfaceView itself (and mirrors the front camera), so only the view's size matters: it's the picture's shape.
     */
    private static final class Feed implements SurfaceHolder.Callback, Preview.SurfaceProvider {
        private final SurfaceView sv;
        private SurfaceRequest request;
        private Size has;
        private boolean given;

        Feed(SurfaceView sv) {
            this.sv = sv;
            sv.getHolder().addCallback(this);
        }

        @Override
        public void onSurfaceRequested(@NonNull SurfaceRequest r) {
            if (request != null && !given) request.willNotProvideSurface();
            request = r;
            given = false;
            Size want = r.getResolution();
            Log.i(LAYOUT, "surface-request " + want.getWidth() + "x" + want.getHeight() + " using " + using);
            r.setTransformationInfoListener(ContextCompat.getMainExecutor(sv.getContext()), info -> {
                bufW = want.getWidth();
                bufH = want.getHeight();
                bufTurn = info.getRotationDegrees();
                Log.i(LAYOUT, "transformation turn " + info.getRotationDegrees() + " crop " + info.getCropRect().toShortString());
                if (view.get() == sv) fitPicture();
            });
            sv.getHolder().setFixedSize(want.getWidth(), want.getHeight());
            give();
        }

        private void give() {
            SurfaceRequest r = request;
            if (r == null || given || has == null || !has.equals(r.getResolution())) return;
            Surface s = sv.getHolder().getSurface();
            if (s == null || !s.isValid()) return;
            given = true;
            r.provideSurface(s, ContextCompat.getMainExecutor(sv.getContext()), result -> {
                Log.i(LAYOUT, "surface-done " + result.getResultCode());
                if (request == r) {
                    request = null;
                    given = false;
                }
            });
        }

        @Override
        public void surfaceCreated(@NonNull SurfaceHolder h) {}

        @Override
        public void surfaceChanged(@NonNull SurfaceHolder h, int format, int w, int hh) {
            has = new Size(w, hh);
            Log.i(LAYOUT, "surface " + w + "x" + hh);
            give();
        }

        @Override
        public void surfaceDestroyed(@NonNull SurfaceHolder h) {
            has = null;
            SurfaceRequest r = request;
            request = null;
            if (r == null) return;
            if (given) {
                // the surface is gone: CameraX lets go of it (SurfaceRequest.invalidate, CameraX 1.3 and newer)
                try {
                    SurfaceRequest.class.getMethod("invalidate").invoke(r);
                } catch (Throwable ignored) {
                    // the camera closes with the view anyway
                }
            } else {
                r.willNotProvideSurface();
            }
            given = false;
        }
    }

    /** The photo's flash, as soon as it's chosen ("auto", "on", "off", "torch"), so the next photo needn't wait. */
    public static void flash(String f) {
        try {
            ImageCapture c = capture;
            int fm = flashMode(f);
            if (c != null && c.getFlashMode() != fm) c.setFlashMode(fm);
        } catch (Throwable ignored) {
            // set again at the photo
        }
    }

    /** Moves the picture (the shape changed, or the screen turned). */
    public static void place(Activity a, int x, int y, int w, int h) {
        a.runOnUiThread(() -> placeNow(x, y, w, h));
    }

    /** Closes the camera and takes the picture away (Settings, Just taken, or Camera going to the background). */
    public static void close(Activity a) {
        a.runOnUiThread(() -> {
            try {
                if (recording != null) recording.stop();
                recording = null;
                if (lapseOn) stopLapse();
                torch(false);
                manualNow = new JSONObject();
                wbGains = null;
                aeLock = false;
                usedNs = -1;
                usedIso = -1;
                if (provider != null) provider.unbindAll();
                camera = null;
                capture = null;
                video = null;
                analysis = null;
                preview = null;
                wantFrames = false;
                frame = null;
                if (turning != null) turning.disable();
                turning = null;
                SurfaceView sv = view.get();
                if (sv != null) {
                    ViewGroup parent = (ViewGroup) sv.getParent();
                    if (parent != null) parent.removeView(sv);
                    view = new WeakReference<>(null);
                    feed = new WeakReference<>(null);
                    viewOf = new WeakReference<>(null);
                    bufW = 0;
                    bufH = 0;
                    bufTurn = -1;
                }
                a.getWindow().setFormat(PixelFormat.OPAQUE);
            } catch (Throwable ignored) {
                // already closed
            }
        });
    }

    // ------------------------------------------------------------------ photos

    /**
     * Takes a photo into {@code path} (the app's cache): tells "photo <path>" when it's whole, or "photo-failed".
     * {@code mirror}: saved as the screen showed it (selfies); {@code lat}/{@code lon}: the place, or NaN. When the
     * camera was opened with "raw" and the phone can, a DNG goes to {@code path}.dng too, told as "raw <path>.dng".
     */
    public static void take(Activity a, String path, String flash, boolean mirror, double lat, double lon) {
        ImageCapture c = capture;
        if (c == null) {
            tell("photo-failed");
            exposedDone();
            return;
        }
        Log.i(TIME, "take");
        try {
            // only when it changes: setting it makes CameraX wait for the camera to take it (0.3 s a photo, measured)
            int fm = flashMode(flash);
            if (c.getFlashMode() != fm) c.setFlashMode(fm);
            File f = new File(path);
            ImageCapture.Metadata m = new ImageCapture.Metadata();
            m.setReversedHorizontal(mirror);
            // the place, looked at only now, only when "Add where it was taken" is on (NaN: none)
            if (!Double.isNaN(lat) && !Double.isNaN(lon)) {
                android.location.Location l = new android.location.Location("plenty");
                l.setLatitude(lat);
                l.setLongitude(lon);
                l.setTime(System.currentTimeMillis());
                m.setLocation(l);
            }
            ImageCapture.OutputFileOptions out = new ImageCapture.OutputFileOptions.Builder(f).setMetadata(m).build();
            if (raw) {
                String dng = path + ".dng";
                ImageCapture.OutputFileOptions rawOut = new ImageCapture.OutputFileOptions.Builder(new File(dng)).setMetadata(m).build();
                c.takePicture(rawOut, out, work, new ImageCapture.OnImageSavedCallback() {
                    @Override
                    public void onImageSaved(@NonNull ImageCapture.OutputFileResults r) {
                        // one answer for each file: the DNG's says RAW_SENSOR, the JPEG's says JPEG
                        if (r.getImageFormat() == android.graphics.ImageFormat.RAW_SENSOR) tell("raw " + dng);
                        else tell("photo " + path);
                        exposedDone();
                    }

                    @Override
                    public void onError(@NonNull ImageCaptureException e) {
                        tell("photo-failed");
                        exposedDone();
                    }
                });
                return;
            }
            c.takePicture(out, work, new ImageCapture.OnImageSavedCallback() {
                @Override
                public void onImageSaved(@NonNull ImageCapture.OutputFileResults r) {
                    Log.i(TIME, "captured");
                    tell("photo " + path);
                    exposedDone();
                }

                @Override
                public void onError(@NonNull ImageCaptureException e) {
                    tell("photo-failed");
                    exposedDone();
                }
            });
        } catch (Throwable t) {
            tell("photo-failed");
            exposedDone();
        }
    }

    /**
     * Takes a photo with its own exposure (Plenty Core 0.34.1, CAM-03: Camera's Long exposure and Night): the
     * sensor's exposure time {@code shutterNs} and sensitivity {@code iso} (0 or less: the ISO the live picture last
     * used) for this photo only, with the camera's own exposure off; then the camera goes straight back to what it
     * was set to (Auto, or Pro's settings), so the live picture is quick again. Rust keeps the times inside the
     * sensor's range (plenty_shell::camera::long_exposure). Tells as {@link #take} does.
     */
    public static void takeExposed(Activity a, String path, String flash, boolean mirror, double lat, double lon,
            long shutterNs, int iso) {
        if (camera == null || capture == null) {
            tell("photo-failed");
            return;
        }
        JSONObject was = manualNow;
        try {
            JSONObject o = new JSONObject(was.toString());
            o.put("shutter_ns", shutterNs);
            int i = iso > 0 ? iso : usedIso;
            if (i > 0) o.put("iso", i);
            manualNow = o;
            applyOptions();
        } catch (Throwable t) {
            manualNow = was;
            tell("photo-failed");
            return;
        } finally {
            manualNow = was;
        }
        exposedPending = true;
        take(a, path, flash, mirror, lat, lon);
    }

    /** After a photo with its own exposure: the camera's settings as they were. */
    private static void exposedDone() {
        if (!exposedPending) return;
        exposedPending = false;
        applyOptions();
    }

    // ------------------------------------------------------------------ video

    /**
     * Starts filming. With no folder ({@code tree} empty) straight into DCIM/Camera as {@code name}; with a chosen
     * folder into {@code path} first (then Rust saves it there). Tells "video-time <ms>" as it goes, then
     * "video-saved <uri or path>" or "video-failed". With {@code sound} but no microphone allowed it films without
     * sound and tells "video-no-sound"; if the microphone fails while filming, "video-sound-failed". Opened for
     * time-lapse, it makes the time-lapse instead (never with sound); opened for slow motion, slow motion.
     */
    public static void record(Activity a, String name, String path, boolean sound) {
        record(a, name, path, sound, "auto");
    }

    /** A Bluetooth headset made the call device for filming (let go when the video is done). */
    private static boolean micRouted;

    /**
     * Filming with the sound from a chosen microphone (plenty_shell::camera::Mic): "auto", "builtin", "wired" and
     * "usb" are Android's own routing (a plugged-in headset or USB microphone is used by itself); "bluetooth" makes a
     * Bluetooth headset the call device first, and starts a second later, once it's connected. Not connected: the
     * phone's own records, and Rust is told ("video-mic-missing"). No logic here.
     */
    public static void record(final Activity a, final String name, final String path, final boolean sound, String mic) {
        boolean slow = "slow".equals(using) || "lapse".equals(using);
        if (sound && !slow && !"auto".equals(mic) && mic != null) {
            String kind = micKind(a, mic);
            if (kind == null) {
                tell("video-mic-missing");
            } else if ("bluetooth".equals(kind) && routeBluetooth(a, true)) {
                micRouted = true;
                new android.os.Handler(android.os.Looper.getMainLooper())
                    .postDelayed(() -> recordNow(a, name, path, sound), 1000);
                return;
            }
        }
        recordNow(a, name, path, sound);
    }

    /** The chosen kind of microphone when one is connected, else null. */
    private static String micKind(Context c, String mic) {
        android.media.AudioManager am = c.getSystemService(android.media.AudioManager.class);
        if (am == null) return null;
        for (android.media.AudioDeviceInfo d : am.getDevices(android.media.AudioManager.GET_DEVICES_INPUTS)) {
            String kind;
            switch (d.getType()) {
                case android.media.AudioDeviceInfo.TYPE_BUILTIN_MIC: kind = "builtin"; break;
                case android.media.AudioDeviceInfo.TYPE_WIRED_HEADSET: kind = "wired"; break;
                case android.media.AudioDeviceInfo.TYPE_USB_DEVICE:
                case android.media.AudioDeviceInfo.TYPE_USB_HEADSET:
                case android.media.AudioDeviceInfo.TYPE_USB_ACCESSORY: kind = "usb"; break;
                case android.media.AudioDeviceInfo.TYPE_BLUETOOTH_SCO: kind = "bluetooth"; break;
                default: continue;
            }
            if (kind.equals(mic)) return kind;
        }
        return null;
    }

    /** Makes a Bluetooth headset the call device (on) or lets it go (off), as PlentyRecorder.bluetooth. */
    @SuppressWarnings("deprecation")
    private static boolean routeBluetooth(Context c, boolean on) {
        android.media.AudioManager am = c.getSystemService(android.media.AudioManager.class);
        if (am == null) return false;
        try {
            if (Build.VERSION.SDK_INT >= 31) {
                if (!on) {
                    am.clearCommunicationDevice();
                    return true;
                }
                for (android.media.AudioDeviceInfo d : am.getAvailableCommunicationDevices()) {
                    if (d.getType() == android.media.AudioDeviceInfo.TYPE_BLUETOOTH_SCO) return am.setCommunicationDevice(d);
                }
                return false;
            }
            if (on) {
                am.startBluetoothSco();
                am.setBluetoothScoOn(true);
            } else {
                am.setBluetoothScoOn(false);
                am.stopBluetoothSco();
            }
            return true;
        } catch (Throwable t) {
            return false;
        }
    }

    /** The headset let go once filming is done. */
    private static void unrouteMic(Context c) {
        if (!micRouted) return;
        micRouted = false;
        routeBluetooth(c, false);
    }

    @SuppressLint("MissingPermission")
    private static void recordNow(Activity a, String name, String path, boolean sound) {
        if ("lapse".equals(using)) {
            startLapse(a, name, path);
            return;
        }
        VideoCapture<Recorder> v = video;
        if (v == null || recording != null) {
            if (recording == null) unrouteMic(a.getApplicationContext());
            tell("video-failed");
            return;
        }
        try {
            PendingRecording p;
            if (path == null || path.isEmpty()) {
                ContentValues cv = new ContentValues();
                cv.put(MediaStore.MediaColumns.DISPLAY_NAME, name);
                cv.put(MediaStore.MediaColumns.MIME_TYPE, "video/mp4");
                if (Build.VERSION.SDK_INT >= 29) cv.put(MediaStore.MediaColumns.RELATIVE_PATH, Environment.DIRECTORY_DCIM + "/Camera");
                MediaStoreOutputOptions out = new MediaStoreOutputOptions.Builder(a.getContentResolver(), MediaStore.Video.Media.EXTERNAL_CONTENT_URI)
                    .setContentValues(cv).build();
                p = v.getOutput().prepareRecording(a, out);
            } else {
                p = v.getOutput().prepareRecording(a, new FileOutputOptions.Builder(new File(path)).build());
            }
            boolean slow = "slow".equals(using);
            boolean micAllowed = ContextCompat.checkSelfPermission(a, android.Manifest.permission.RECORD_AUDIO) == android.content.pm.PackageManager.PERMISSION_GRANTED;
            soundAsked = sound && !slow;
            soundTold = false;
            if (soundAsked && micAllowed) {
                p = p.withAudioEnabled();
            } else if (soundAsked) {
                soundTold = true;
                tell("video-no-sound");
            }
            recording = p.start(ContextCompat.getMainExecutor(a), e -> {
                if (e instanceof VideoRecordEvent.Status) {
                    tell("video-time " + (e.getRecordingStats().getRecordedDurationNanos() / 1_000_000L));
                    if (soundAsked && !soundTold) {
                        int state = e.getRecordingStats().getAudioStats().getAudioState();
                        if (state == AudioStats.AUDIO_STATE_SOURCE_ERROR || state == AudioStats.AUDIO_STATE_ENCODER_ERROR) {
                            soundTold = true;
                            tell("video-sound-failed");
                        }
                    }
                } else if (e instanceof VideoRecordEvent.Finalize) {
                    VideoRecordEvent.Finalize fin = (VideoRecordEvent.Finalize) e;
                    recording = null;
                    unrouteMic(a.getApplicationContext());
                    Uri u = fin.getOutputResults().getOutputUri();
                    boolean bad = fin.hasError() && fin.getError() != VideoRecordEvent.Finalize.ERROR_SOURCE_INACTIVE;
                    tell(bad || u == null || Uri.EMPTY.equals(u) ? "video-failed" : "video-saved " + u);
                }
            });
        } catch (Throwable t) {
            recording = null;
            unrouteMic(a.getApplicationContext());
            tell("video-failed");
        }
    }

    /** Pauses filming. */
    public static void pause() {
        if (lapseOn && !lapsePaused) {
            lapsePaused = true;
            lapsePausedAt = SystemClock.elapsedRealtime();
            return;
        }
        try { if (recording != null) recording.pause(); } catch (Throwable ignored) { /* not filming */ }
    }

    /** Carries on filming. */
    public static void resume() {
        if (lapseOn && lapsePaused) {
            lapsePausedFor += SystemClock.elapsedRealtime() - lapsePausedAt;
            lapsePaused = false;
            return;
        }
        try { if (recording != null) recording.resume(); } catch (Throwable ignored) { /* not filming */ }
    }

    /** Stops filming (the "video-saved" line follows). */
    public static void stop() {
        if (lapseOn) {
            stopLapse();
            return;
        }
        try { if (recording != null) recording.stop(); } catch (Throwable ignored) { /* not filming */ }
    }

    // ------------------------------------------------------------------ time-lapse (as Plenty Camera 0.3.3's encoder)

    private static void startLapse(Activity a, String name, String path) {
        if (lapseOn || analysis == null) {
            tell("video-failed");
            return;
        }
        lapseApp = a.getApplicationContext();
        lapseName = name;
        lapseToCamera = path == null || path.isEmpty();
        lapseFile = lapseToCamera ? new File(a.getCacheDir(), "lapse-" + System.currentTimeMillis() + ".mp4").getAbsolutePath() : path;
        lapseFrames = 0;
        lapsePts = -1;
        lapseLastAt = 0;
        lapsePausedFor = 0;
        lapsePaused = false;
        lapseStartedAt = SystemClock.elapsedRealtime();
        lapseOn = true;
    }

    private static void stopLapse() {
        lapseOn = false;
        // on the frames' own thread, after any frame being added
        frames.execute(PlentyCamera::finishLapse);
    }

    private static boolean lapseSetUp(ImageProxy image) {
        try {
            lapseW = image.getWidth() & ~1;
            lapseH = image.getHeight() & ~1;
            MediaFormat f = MediaFormat.createVideoFormat(MediaFormat.MIMETYPE_VIDEO_AVC, lapseW, lapseH);
            f.setInteger(MediaFormat.KEY_COLOR_FORMAT, MediaCodecInfo.CodecCapabilities.COLOR_FormatYUV420Flexible);
            f.setInteger(MediaFormat.KEY_BIT_RATE, (int) Math.max(4_000_000L, Math.min(24_000_000L, (long) lapseW * lapseH * 6)));
            f.setInteger(MediaFormat.KEY_FRAME_RATE, LAPSE_FPS);
            f.setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 1);
            lapseCodec = MediaCodec.createEncoderByType(MediaFormat.MIMETYPE_VIDEO_AVC);
            lapseCodec.configure(f, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE);
            lapseCodec.start();
            lapseMuxer = new MediaMuxer(lapseFile, MediaMuxer.OutputFormat.MUXER_OUTPUT_MPEG_4);
            lapseMuxer.setOrientationHint(image.getImageInfo().getRotationDegrees());
            lapseTrack = -1;
            lapseMuxing = false;
            return true;
        } catch (Throwable t) {
            lapseRelease();
            return false;
        }
    }

    private static void lapseFrame(ImageProxy image) {
        long now = SystemClock.elapsedRealtime();
        if (lapsePaused || (lapseLastAt != 0 && now - lapseLastAt < lapseEveryMs)) return;
        lapseLastAt = now;
        if (lapseCodec == null && !lapseSetUp(image)) {
            lapseOn = false;
            tell("video-failed");
            return;
        }
        try {
            int index = lapseCodec.dequeueInputBuffer(10_000);
            int tries = 0;
            while (index < 0 && tries++ < 50) {
                lapseDrain(false);
                index = lapseCodec.dequeueInputBuffer(10_000);
            }
            if (index < 0) return;
            Image in = lapseCodec.getInputImage(index);
            if (in == null) return;
            copyYuv(image, in, lapseW, lapseH);
            long pts = Math.max(lapseFrames * 1_000_000L / LAPSE_FPS, lapsePts + 1);
            lapsePts = pts;
            lapseCodec.queueInputBuffer(index, 0, lapseW * lapseH * 3 / 2, pts, 0);
            lapseFrames++;
            lapseDrain(false);
        } catch (Throwable ignored) {
            // this frame is skipped
        }
        tell("video-time " + (now - lapseStartedAt - lapsePausedFor));
    }

    /** The camera's YUV straight into the encoder's (each plane, by its own strides). */
    private static void copyYuv(ImageProxy from, Image to, int w, int h) {
        ImageProxy.PlaneProxy[] src = from.getPlanes();
        Image.Plane[] dst = to.getPlanes();
        for (int k = 0; k < 3 && k < src.length && k < dst.length; k++) {
            int pw = k == 0 ? w : w / 2, ph = k == 0 ? h : h / 2;
            ByteBuffer s = src[k].getBuffer(), d = dst[k].getBuffer();
            int sRow = src[k].getRowStride(), sPix = src[k].getPixelStride();
            int dRow = dst[k].getRowStride(), dPix = dst[k].getPixelStride();
            int sLimit = s.limit(), dLimit = d.limit();
            for (int r = 0; r < ph; r++) {
                int si = r * sRow, di = r * dRow;
                for (int c = 0; c < pw; c++) {
                    int a = si + c * sPix, b = di + c * dPix;
                    if (a < sLimit && b < dLimit) d.put(b, s.get(a));
                }
            }
        }
    }

    private static void lapseDrain(boolean end) {
        MediaCodec.BufferInfo info = new MediaCodec.BufferInfo();
        int waits = 0;
        while (true) {
            int i = lapseCodec.dequeueOutputBuffer(info, end ? 10_000 : 0);
            if (i == MediaCodec.INFO_TRY_AGAIN_LATER) {
                if (!end || waits++ > 300) return;
            } else if (i == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED) {
                lapseTrack = lapseMuxer.addTrack(lapseCodec.getOutputFormat());
                lapseMuxer.start();
                lapseMuxing = true;
            } else if (i >= 0) {
                ByteBuffer buf = lapseCodec.getOutputBuffer(i);
                if (buf != null && lapseMuxing && info.size > 0 && (info.flags & MediaCodec.BUFFER_FLAG_CODEC_CONFIG) == 0) {
                    buf.position(info.offset);
                    buf.limit(info.offset + info.size);
                    lapseMuxer.writeSampleData(lapseTrack, buf, info);
                }
                lapseCodec.releaseOutputBuffer(i, false);
                if ((info.flags & MediaCodec.BUFFER_FLAG_END_OF_STREAM) != 0) return;
            }
        }
    }

    private static void finishLapse() {
        boolean ok = false;
        try {
            if (lapseCodec != null && lapseFrames > 0) {
                int index = lapseCodec.dequeueInputBuffer(10_000);
                int tries = 0;
                while (index < 0 && tries++ < 200) {
                    lapseDrain(false);
                    index = lapseCodec.dequeueInputBuffer(10_000);
                }
                if (index >= 0) lapseCodec.queueInputBuffer(index, 0, 0, lapsePts + 33_000L, MediaCodec.BUFFER_FLAG_END_OF_STREAM);
                lapseDrain(true);
                ok = lapseMuxing;
            }
        } catch (Throwable ignored) {
            ok = false;
        }
        boolean closed = lapseRelease();
        ok = ok && closed && lapseFrames > 0;
        if (!ok) {
            if (lapseFile != null) new File(lapseFile).delete();
            tell("video-failed");
            return;
        }
        if (lapseToCamera) {
            String uri = save(lapseApp, lapseFile, lapseName, "video/mp4", "");
            new File(lapseFile).delete();
            tell(uri == null ? "video-failed" : "video-saved " + uri);
        } else {
            tell("video-saved " + lapseFile);
        }
    }

    /** Closes the encoder and the file; false if the file couldn't be finished. */
    private static boolean lapseRelease() {
        boolean ok = true;
        try { if (lapseCodec != null) lapseCodec.stop(); } catch (Throwable ignored) { /* already stopped */ }
        try { if (lapseCodec != null) lapseCodec.release(); } catch (Throwable ignored) { /* gone */ }
        lapseCodec = null;
        try { if (lapseMuxer != null && lapseMuxing) lapseMuxer.stop(); } catch (Throwable t) { ok = false; }
        try { if (lapseMuxer != null) lapseMuxer.release(); } catch (Throwable ignored) { /* gone */ }
        lapseMuxer = null;
        lapseMuxing = false;
        return ok;
    }

    // ------------------------------------------------------------------ controls

    /** The torch (Video's flash, Scan's torch, Photo's "always on" flash). */
    public static void torch(boolean on) {
        try { if (camera != null) camera.getCameraControl().enableTorch(on); } catch (Throwable ignored) { /* no torch */ }
    }

    /** The zoom, as a ratio (0.5 for the ultra-wide where the phone reaches it, 2 for twice). */
    public static void zoom(float ratio) {
        try { if (camera != null) camera.getCameraControl().setZoomRatio(ratio); } catch (Throwable ignored) { /* out of range */ }
    }

    /** The zoom range "min max", or "1 1". */
    public static String zoomRange() {
        try {
            androidx.camera.core.ZoomState z = camera.getCameraInfo().getZoomState().getValue();
            return z.getMinZoomRatio() + " " + z.getMaxZoomRatio();
        } catch (Throwable t) {
            return "1 1";
        }
    }

    /** Focuses and meters at a spot ({@code x}, {@code y} from 0 to 1 across and down the place the picture was given). */
    public static void focus(float x, float y) {
        try {
            SurfaceView view = PlentyCamera.view.get();
            if (camera == null || view == null) return;
            // x and y are across and down the place Rust gave; the view is bigger (it keeps the picture's shape)
            float vx = askX + x * askW - picX, vy = askY + y * askH - picY;
            MeteringPoint p = new DisplayOrientedMeteringPointFactory(view.getDisplay(), camera.getCameraInfo(), picW, picH).createPoint(vx, vy);
            camera.getCameraControl().startFocusAndMetering(new FocusMeteringAction.Builder(p).build());
        } catch (Throwable ignored) {
            // the phone can't focus there
        }
    }

    /** Brightness: the exposure step index. */
    public static void exposure(int index) {
        try { if (camera != null) camera.getCameraControl().setExposureCompensationIndex(index); } catch (Throwable ignored) { /* out of range */ }
    }

    /** Brightness's range and step: "min max step", or "0 0 0". */
    public static String exposureRange() {
        try {
            androidx.camera.core.ExposureState e = camera.getCameraInfo().getExposureState();
            if (!e.isExposureCompensationSupported()) return "0 0 0";
            return e.getExposureCompensationRange().getLower() + " " + e.getExposureCompensationRange().getUpper() + " "
                + e.getExposureCompensationStep().floatValue();
        } catch (Throwable t) {
            return "0 0 0";
        }
    }

    /**
     * Pro's manual controls through Camera2: {"iso":n, "shutter_ns":n, "focus":diopters, "awb":mode}; a missing one
     * is Auto. Kelvin's white balance and the exposure lock stay as they were set.
     */
    public static void manual(String json) {
        try {
            manualNow = new JSONObject(json);
        } catch (Throwable bad) {
            manualNow = new JSONObject();
        }
        applyOptions();
    }

    /**
     * White balance at a colour temperature (Plenty Core 0.34.0): the colour gains Rust worked out from the Kelvin
     * ("r g g b", plenty_shell::camera::wb_gains), with the camera's own white balance off; "" for the camera's own.
     */
    public static void whiteBalance(String gains) {
        float[] g = null;
        try {
            String[] p = gains == null ? new String[0] : gains.trim().split(" ");
            if (p.length == 4) {
                g = new float[4];
                for (int n = 0; n < 4; n++) g[n] = Float.parseFloat(p[n]);
            }
        } catch (Throwable bad) {
            g = null;
        }
        wbGains = g;
        applyOptions();
    }

    /** Holds the exposure where it is (Plenty Core 0.34.0), or lets the camera choose again. */
    public static void exposureLock(boolean on) {
        aeLock = on;
        applyOptions();
    }

    /** Pro's manual settings, Kelvin and the exposure lock to Camera2, together. */
    private static void applyOptions() {
        try {
            if (camera == null) return;
            JSONObject o = manualNow;
            CaptureRequestOptions.Builder b = new CaptureRequestOptions.Builder();
            boolean exposure = o.has("iso") || o.has("shutter_ns");
            if (exposure) {
                b.setCaptureRequestOption(CaptureRequest.CONTROL_AE_MODE, CameraMetadata.CONTROL_AE_MODE_OFF);
                if (o.has("iso")) b.setCaptureRequestOption(CaptureRequest.SENSOR_SENSITIVITY, o.getInt("iso"));
                if (o.has("shutter_ns")) b.setCaptureRequestOption(CaptureRequest.SENSOR_EXPOSURE_TIME, o.getLong("shutter_ns"));
            }
            if (o.has("focus")) {
                b.setCaptureRequestOption(CaptureRequest.CONTROL_AF_MODE, CameraMetadata.CONTROL_AF_MODE_OFF);
                b.setCaptureRequestOption(CaptureRequest.LENS_FOCUS_DISTANCE, (float) o.getDouble("focus"));
            }
            float[] g = wbGains;
            if (g != null) {
                b.setCaptureRequestOption(CaptureRequest.CONTROL_AWB_MODE, CameraMetadata.CONTROL_AWB_MODE_OFF);
                b.setCaptureRequestOption(CaptureRequest.COLOR_CORRECTION_MODE, CameraMetadata.COLOR_CORRECTION_MODE_TRANSFORM_MATRIX);
                b.setCaptureRequestOption(CaptureRequest.COLOR_CORRECTION_GAINS,
                    new android.hardware.camera2.params.RggbChannelVector(g[0], g[1], g[2], g[3]));
            } else if (o.has("awb")) {
                b.setCaptureRequestOption(CaptureRequest.CONTROL_AWB_MODE, o.getInt("awb"));
            }
            if (aeLock && !exposure) b.setCaptureRequestOption(CaptureRequest.CONTROL_AE_LOCK, true);
            Camera2CameraControl.from(camera.getCameraControl()).setCaptureRequestOptions(b.build());
        } catch (Throwable ignored) {
            // the phone refused: it stays on Auto
        }
    }

    /** Keeps what the camera used for this frame (Pro's read-back). */
    private static void readBack(TotalCaptureResult result) {
        Long ns = result.get(CaptureResult.SENSOR_EXPOSURE_TIME);
        Integer iso = result.get(CaptureResult.SENSOR_SENSITIVITY);
        android.hardware.camera2.params.RggbChannelVector g = result.get(CaptureResult.COLOR_CORRECTION_GAINS);
        Float focus = result.get(CaptureResult.LENS_FOCUS_DISTANCE);
        if (ns != null) usedNs = ns;
        if (iso != null) usedIso = iso;
        if (g != null) {
            usedR = g.getRed();
            usedGe = g.getGreenEven();
            usedGo = g.getGreenOdd();
            usedB = g.getBlue();
        }
        if (focus != null) usedFocus = focus;
    }

    /**
     * What the camera used for the newest frame: "exposure_ns iso r g g b focus" (plenty_shell::camera::Used), -1 for
     * what isn't known (no frame yet, or the phone maker's mode).
     */
    public static String used() {
        return usedNs + " " + usedIso + " " + usedR + " " + usedGe + " " + usedGo + " " + usedB + " " + usedFocus;
    }

    /** The camera's face finding: "count across" (across from 0 to 1000 for the biggest face; -1 when unknown). */
    public static String faces() {
        return faceCount + " " + faceX;
    }

    // ------------------------------------------------------------------ which way the phone points

    private static android.hardware.SensorEventListener sensing;
    private static volatile float azimuth = Float.NaN, pitch = Float.NaN, roll = Float.NaN;

    /** Starts or stops reading which way the phone points (the spirit level, the panorama's turn). */
    public static void sense(Context c, boolean on) {
        try {
            android.hardware.SensorManager sm = (android.hardware.SensorManager) c.getSystemService(Context.SENSOR_SERVICE);
            if (sm == null) return;
            if (!on) {
                if (sensing != null) sm.unregisterListener(sensing);
                sensing = null;
                azimuth = pitch = roll = Float.NaN;
                return;
            }
            if (sensing != null) return;
            android.hardware.Sensor rv = sm.getDefaultSensor(android.hardware.Sensor.TYPE_ROTATION_VECTOR);
            if (rv == null) rv = sm.getDefaultSensor(android.hardware.Sensor.TYPE_GAME_ROTATION_VECTOR);
            if (rv == null) return;
            sensing = new android.hardware.SensorEventListener() {
                final float[] m = new float[9];
                final float[] o = new float[3];
                @Override
                public void onSensorChanged(android.hardware.SensorEvent e) {
                    android.hardware.SensorManager.getRotationMatrixFromVector(m, e.values);
                    android.hardware.SensorManager.getOrientation(m, o);
                    azimuth = (float) Math.toDegrees(o[0]);
                    pitch = (float) Math.toDegrees(o[1]);
                    // how far the phone leans sideways, from gravity in the rotation matrix
                    roll = (float) Math.toDegrees(Math.atan2(m[6], m[8]));
                }
                @Override
                public void onAccuracyChanged(android.hardware.Sensor s, int a) {}
            };
            sm.registerListener(sensing, rv, android.hardware.SensorManager.SENSOR_DELAY_UI);
        } catch (Throwable ignored) {
            // no sensor
        }
    }

    /** "azimuth pitch roll" in degrees, or "NaN NaN NaN" before the first reading. */
    public static String pointing() {
        return azimuth + " " + pitch + " " + roll;
    }

    // ------------------------------------------------------------------ frames for Rust

    /** Each frame from the camera: time-lapse's picture, and Rust's grey copy, as asked. */
    private static void onFrame(ImageProxy image) {
        try {
            if (lapseOn) lapseFrame(image);
            if (wantFrames) keepFrame(image);
        } catch (Throwable ignored) {
            // this frame is skipped
        } finally {
            image.close();
        }
    }

    private static void keepFrame(ImageProxy image) {
        try {
            long now = System.currentTimeMillis();
            if (!wantFrames || now - lastFrameAt < frameGapMs) return;
            lastFrameAt = now;
            ImageProxy.PlaneProxy y = image.getPlanes()[0];
            ByteBuffer buf = y.getBuffer();
            int w = image.getWidth(), h = image.getHeight(), stride = y.getRowStride();
            int step = Math.max(1, (Math.max(w, h) + 1279) / 1280);
            int ow = w / step, oh = h / step;
            byte[] out = new byte[ow * oh];
            for (int r = 0; r < oh; r++) {
                int row = r * step * stride;
                for (int c = 0; c < ow; c++) {
                    out[r * ow + c] = buf.get(row + c * step);
                }
            }
            frameW = ow;
            frameH = oh;
            frameTurn = image.getImageInfo().getRotationDegrees();
            frame = out;
        } catch (Throwable ignored) {
            // this frame is skipped
        }
    }

    /** The newest grey frame since the last ask (one byte a pixel), or null; its size and turn just after. */
    public static byte[] takeFrame() {
        byte[] f = frame;
        frame = null;
        return f;
    }

    /** The last frame's "width height turn" (the turn in degrees clockwise to stand it upright). */
    public static String frameSize() {
        return frameW + " " + frameH + " " + frameTurn;
    }

    // ------------------------------------------------------------------ what the phone can do

    /**
     * Every lens (Plenty Core 0.34.0, CAM-01): the cameras Android lists, and each logical camera's own lenses
     * (Android 9 and newer), as JSON [{"id","of","physical","facing","focal","fov","zoom_min"}] (plenty_shell::camera::
     * Lens reads it). "of" is the logical camera a physical lens is opened through.
     */
    public static String lenses(Context c) {
        JSONArray out = new JSONArray();
        try {
            CameraManager m = (CameraManager) c.getSystemService(Context.CAMERA_SERVICE);
            for (String id : m.getCameraIdList()) {
                CameraCharacteristics ch = m.getCameraCharacteristics(id);
                out.put(lens(id, "", ch));
                if (Build.VERSION.SDK_INT >= 28) {
                    for (String p : ch.getPhysicalCameraIds()) {
                        try {
                            out.put(lens(p, id, m.getCameraCharacteristics(p)));
                        } catch (Throwable ignored) {
                            // a lens Android won't describe: left out
                        }
                    }
                }
            }
        } catch (Throwable t) {
            Log.w(LAYOUT, "the lenses couldn't be listed: " + t.getClass().getSimpleName());
        }
        return out.toString();
    }

    private static JSONObject lens(String id, String of, CameraCharacteristics ch) throws org.json.JSONException {
        JSONObject o = new JSONObject();
        o.put("id", id);
        o.put("of", of);
        o.put("physical", !of.isEmpty());
        Integer facing = ch.get(CameraCharacteristics.LENS_FACING);
        o.put("facing", facing != null && facing == CameraMetadata.LENS_FACING_FRONT ? "front" : facing != null && facing == CameraMetadata.LENS_FACING_BACK ? "back" : "other");
        float[] focal = ch.get(CameraCharacteristics.LENS_INFO_AVAILABLE_FOCAL_LENGTHS);
        float f = focal != null && focal.length > 0 ? focal[0] : 0;
        o.put("focal", f);
        android.util.SizeF sensor = ch.get(CameraCharacteristics.SENSOR_INFO_PHYSICAL_SIZE);
        o.put("fov", sensor != null && f > 0 ? Math.toDegrees(2 * Math.atan(sensor.getWidth() / (2 * f))) : 0);
        if (Build.VERSION.SDK_INT >= 30) {
            Range<Float> z = ch.get(CameraCharacteristics.CONTROL_ZOOM_RATIO_RANGE);
            o.put("zoom_min", z != null ? z.getLower() : 1);
        } else {
            o.put("zoom_min", 1);
        }
        return o;
    }

    /** What this phone's cameras can do, as JSON (plenty_shell::camera::Facts reads it). */
    public static String facts(Context c) {
        JSONObject out = new JSONObject();
        try {
            CameraManager m = (CameraManager) c.getSystemService(Context.CAMERA_SERVICE);
            JSONArray cams = new JSONArray();
            for (String id : m.getCameraIdList()) {
                CameraCharacteristics ch = m.getCameraCharacteristics(id);
                JSONObject o = new JSONObject();
                o.put("id", id);
                Integer facing = ch.get(CameraCharacteristics.LENS_FACING);
                o.put("facing", facing != null && facing == CameraMetadata.LENS_FACING_FRONT ? "front" : facing != null && facing == CameraMetadata.LENS_FACING_BACK ? "back" : "other");
                float[] focal = ch.get(CameraCharacteristics.LENS_INFO_AVAILABLE_FOCAL_LENGTHS);
                o.put("focal", focal != null && focal.length > 0 ? focal[0] : 0);
                android.util.SizeF sensor = ch.get(CameraCharacteristics.SENSOR_INFO_PHYSICAL_SIZE);
                o.put("sensor_w", sensor != null ? sensor.getWidth() : 0);
                o.put("sensor_h", sensor != null ? sensor.getHeight() : 0);
                Float closest = ch.get(CameraCharacteristics.LENS_INFO_MINIMUM_FOCUS_DISTANCE);
                o.put("closest", closest != null ? closest : 0);
                Size px = ch.get(CameraCharacteristics.SENSOR_INFO_PIXEL_ARRAY_SIZE);
                o.put("mp", px != null ? px.getWidth() * (double) px.getHeight() / 1_000_000.0 : 0);
                int[] caps = ch.get(CameraCharacteristics.REQUEST_AVAILABLE_CAPABILITIES);
                boolean raw = false, manual = false, ten = false;
                if (caps != null) for (int k : caps) {
                    if (k == CameraMetadata.REQUEST_AVAILABLE_CAPABILITIES_RAW) raw = true;
                    if (k == CameraMetadata.REQUEST_AVAILABLE_CAPABILITIES_MANUAL_SENSOR) manual = true;
                    if (Build.VERSION.SDK_INT >= 33 && k == CameraMetadata.REQUEST_AVAILABLE_CAPABILITIES_DYNAMIC_RANGE_TEN_BIT) ten = true;
                }
                o.put("raw", raw);
                o.put("manual", manual);
                o.put("hdr10", ten);
                Boolean flash = ch.get(CameraCharacteristics.FLASH_INFO_AVAILABLE);
                o.put("flash", flash != null && flash);
                int[] faces = ch.get(CameraCharacteristics.STATISTICS_INFO_AVAILABLE_FACE_DETECT_MODES);
                boolean findsFaces = false;
                if (faces != null) for (int f : faces) if (f != CameraMetadata.STATISTICS_FACE_DETECT_MODE_OFF) findsFaces = true;
                o.put("faces", findsFaces);
                StreamConfigurationMap map = ch.get(CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP);
                JSONArray videos = new JSONArray();
                JSONArray slow = new JSONArray();
                double maxMp = 0;
                boolean ultraHdr = false;
                if (map != null) {
                    Size[] rec = map.getOutputSizes(android.media.MediaRecorder.class);
                    if (rec != null) for (Size s : rec) {
                        if (s.getWidth() == 3840 && s.getHeight() == 2160) videos.put("4k");
                        if (s.getWidth() == 1920 && s.getHeight() == 1080) videos.put("1080p");
                        if (s.getWidth() == 1280 && s.getHeight() == 720) videos.put("720p");
                    }
                    Size[] jpeg = map.getOutputSizes(android.graphics.ImageFormat.JPEG);
                    if (jpeg != null) for (Size s : jpeg) maxMp = Math.max(maxMp, s.getWidth() * (double) s.getHeight() / 1_000_000.0);
                    try {
                        for (Range<Integer> r : map.getHighSpeedVideoFpsRanges()) {
                            int top = r.getUpper();
                            if (r.getLower() == top && (top == 120 || top == 240)) slow.put(top);
                        }
                    } catch (Throwable ignored) {
                        // no high-speed filming
                    }
                    if (Build.VERSION.SDK_INT >= 34) {
                        try {
                            Size[] u = map.getOutputSizes(0x1005);
                            ultraHdr = u != null && u.length > 0;
                        } catch (Throwable ignored) {
                            // no Ultra HDR
                        }
                    }
                }
                o.put("videos", videos);
                o.put("slow", slow);
                o.put("max_mp", maxMp);
                o.put("ultra_hdr", ultraHdr);
                float[] fl = focal;
                if (sensor != null && fl != null && fl.length > 0 && fl[0] > 0) {
                    o.put("fov", Math.toDegrees(2 * Math.atan(sensor.getWidth() / (2 * fl[0]))));
                } else {
                    o.put("fov", 65);
                }
                if (Build.VERSION.SDK_INT >= 30) {
                    Range<Float> z = ch.get(CameraCharacteristics.CONTROL_ZOOM_RATIO_RANGE);
                    o.put("zoom_min", z != null ? z.getLower() : 1);
                    o.put("zoom_max", z != null ? z.getUpper() : 1);
                } else {
                    Float z = ch.get(CameraCharacteristics.SCALER_AVAILABLE_MAX_DIGITAL_ZOOM);
                    o.put("zoom_min", 1);
                    o.put("zoom_max", z != null ? z : 1);
                }
                Range<Integer> iso = ch.get(CameraCharacteristics.SENSOR_INFO_SENSITIVITY_RANGE);
                Range<Long> shutter = ch.get(CameraCharacteristics.SENSOR_INFO_EXPOSURE_TIME_RANGE);
                o.put("iso_min", iso != null ? iso.getLower() : 0);
                o.put("iso_max", iso != null ? iso.getUpper() : 0);
                o.put("shutter_min", shutter != null ? shutter.getLower() : 0);
                o.put("shutter_max", shutter != null ? shutter.getUpper() : 0);
                cams.put(o);
            }
            out.put("cameras", cams);
            out.put("sdk", Build.VERSION.SDK_INT);
        } catch (Throwable t) {
            try { out.put("cameras", new JSONArray()); out.put("sdk", Build.VERSION.SDK_INT); } catch (Throwable ignored) { /* empty */ }
        }
        return out.toString();
    }

    /** Which of the phone maker's modes the back camera offers ("night portrait", either or none); needs an open camera. */
    public static String ownModes() {
        StringBuilder s = new StringBuilder();
        try {
            if (extensions != null) {
                if (extensions.isExtensionAvailable(CameraSelector.DEFAULT_BACK_CAMERA, ExtensionMode.NIGHT)) s.append("night ");
                if (extensions.isExtensionAvailable(CameraSelector.DEFAULT_BACK_CAMERA, ExtensionMode.BOKEH)) s.append("portrait");
            }
        } catch (Throwable ignored) {
            // none
        }
        return s.toString().trim();
    }

    // ------------------------------------------------------------------ saving where photos go

    /**
     * Saves a finished file into DCIM/Camera (or the chosen folder, {@code tree}: a folder the person picked),
     * written whole before it shows. Gives its address, or null when it couldn't be saved.
     */
    public static String save(Context c, String path, String name, String mime, String tree) {
        ContentResolver r = c.getContentResolver();
        File f = new File(path);
        try {
            if (tree != null && !tree.isEmpty()) {
                Uri t = Uri.parse(tree);
                Uri parent = DocumentsContract.buildDocumentUriUsingTree(t, DocumentsContract.getTreeDocumentId(t));
                String plain = name.contains(".") ? name.substring(0, name.lastIndexOf('.')) : name;
                Uri doc = DocumentsContract.createDocument(r, parent, mime, plain);
                if (doc == null) return null;
                if (!copy(f, r.openOutputStream(doc))) {
                    DocumentsContract.deleteDocument(r, doc);
                    return null;
                }
                return doc.toString();
            }
            boolean isVideo = mime.startsWith("video/");
            if (Build.VERSION.SDK_INT >= 29) {
                ContentValues v = new ContentValues();
                v.put(MediaStore.MediaColumns.DISPLAY_NAME, name);
                v.put(MediaStore.MediaColumns.MIME_TYPE, mime);
                v.put(MediaStore.MediaColumns.RELATIVE_PATH, Environment.DIRECTORY_DCIM + "/Camera");
                v.put(MediaStore.MediaColumns.IS_PENDING, 1);
                Uri table = isVideo ? MediaStore.Video.Media.EXTERNAL_CONTENT_URI : MediaStore.Images.Media.EXTERNAL_CONTENT_URI;
                Uri u = r.insert(table, v);
                if (u == null) return null;
                if (!copy(f, r.openOutputStream(u))) {
                    r.delete(u, null, null);
                    return null;
                }
                ContentValues done = new ContentValues();
                done.put(MediaStore.MediaColumns.IS_PENDING, 0);
                r.update(u, done, null, null);
                return u.toString();
            }
            // Android 8 and 9: straight into the camera folder, then the media scanner
            @SuppressWarnings("deprecation")
            File dir = new File(Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DCIM), "Camera");
            if (!dir.exists() && !dir.mkdirs()) return null;
            File dest = new File(dir, name);
            if (!copy(f, new FileOutputStream(dest))) return null;
            MediaScannerConnection.scanFile(c, new String[]{dest.getAbsolutePath()}, new String[]{mime}, null);
            return Uri.fromFile(dest).toString();
        } catch (Throwable t) {
            return null;
        }
    }

    /** Whether a folder the person chose is still ours to write to. */
    public static boolean folderOk(Context c, String tree) {
        try {
            Uri t = Uri.parse(tree);
            for (android.content.UriPermission p : c.getContentResolver().getPersistedUriPermissions()) {
                if (p.getUri().equals(t) && p.isWritePermission()) return true;
            }
        } catch (Throwable ignored) {
            // not ours
        }
        return false;
    }

    /** Copies a saved picture's bytes into {@code path} (the bin, or a copy to share); the number of bytes, or -1. */
    public static long copyOut(Context c, String uri, String path) {
        try (InputStream in = c.getContentResolver().openInputStream(Uri.parse(uri));
             OutputStream out = new FileOutputStream(path)) {
            if (in == null) return -1;
            byte[] b = new byte[64 * 1024];
            long n = 0;
            int k;
            while ((k = in.read(b)) > 0) {
                out.write(b, 0, k);
                n += k;
            }
            return n;
        } catch (Throwable t) {
            return -1;
        }
    }

    /** Takes a saved picture out of the camera folder (after its bytes are safely in the bin). */
    public static boolean delete(Context c, String uri) {
        try {
            Uri u = Uri.parse(uri);
            if ("file".equals(u.getScheme())) return new File(u.getPath()).delete();
            if (DocumentsContract.isDocumentUri(c, u)) return DocumentsContract.deleteDocument(c.getContentResolver(), u);
            return c.getContentResolver().delete(u, null, null) > 0;
        } catch (Throwable t) {
            return false;
        }
    }

    // ------------------------------------------------------------------ answering another app

    /**
     * Answers the app that asked for a photo or a video (IMAGE_CAPTURE, VIDEO_CAPTURE): the file at {@code path}
     * goes to the place that app gave (EXTRA_OUTPUT), or, with none, a small picture inside the answer (a photo) or
     * the saved video's address ({@code saved}); then the screen closes. {@code path} empty: the person backed out.
     */
    public static void answer(Activity a, String path, String saved) {
        a.runOnUiThread(() -> {
            try {
                android.content.Intent asked = a.getIntent();
                if (path == null || path.isEmpty()) {
                    a.setResult(Activity.RESULT_CANCELED);
                    a.finish();
                    return;
                }
                Uri out = asked == null ? null : asked.getParcelableExtra(MediaStore.EXTRA_OUTPUT);
                android.content.Intent result = new android.content.Intent();
                if (out != null) {
                    if (!copy(new File(path), a.getContentResolver().openOutputStream(out))) {
                        a.setResult(Activity.RESULT_CANCELED);
                        a.finish();
                        return;
                    }
                    result.setData(out);
                } else if (asked != null && MediaStore.ACTION_VIDEO_CAPTURE.equals(asked.getAction())) {
                    if (saved != null && !saved.isEmpty()) result.setData(Uri.parse(saved));
                } else {
                    android.graphics.BitmapFactory.Options o = new android.graphics.BitmapFactory.Options();
                    o.inSampleSize = 8;
                    android.graphics.Bitmap small = android.graphics.BitmapFactory.decodeFile(path, o);
                    if (small != null) result.putExtra("data", small);
                }
                result.addFlags(android.content.Intent.FLAG_GRANT_READ_URI_PERMISSION);
                a.setResult(Activity.RESULT_OK, result);
                a.finish();
            } catch (Throwable t) {
                a.setResult(Activity.RESULT_CANCELED);
                a.finish();
            }
        });
    }

    // ------------------------------------------------------------------ HEIC (as Plenty Camera 0.3.3's Heic.kt)

    /**
     * Turns the JPEG at {@code from} into a HEIC at {@code to} (Android 9 and later), upright, at {@code quality}
     * (50 to 100). False if it couldn't, and nothing is left behind (the JPEG is kept then).
     */
    // Android's own ExifInterface reads the turn (Android 9 and newer here, past the old bugs; no androidx.exifinterface in the camera library); close() is HeifWriter's own, which the 1.1.0 metadata marks on its base class
    @SuppressLint({"ExifInterface", "RestrictedApi"})
    public static boolean heic(String from, String to, int quality) {
        if (Build.VERSION.SDK_INT < 28) return false;
        Bitmap bmp = null;
        File dest = new File(to);
        try {
            bmp = BitmapFactory.decodeFile(from);
            if (bmp == null) return false;
            int turn = 0;
            try {
                int o = new android.media.ExifInterface(from).getAttributeInt(android.media.ExifInterface.TAG_ORIENTATION, android.media.ExifInterface.ORIENTATION_NORMAL);
                turn = o == android.media.ExifInterface.ORIENTATION_ROTATE_90 ? 90 : o == android.media.ExifInterface.ORIENTATION_ROTATE_180 ? 180
                    : o == android.media.ExifInterface.ORIENTATION_ROTATE_270 ? 270 : 0;
            } catch (Throwable ignored) {
                turn = 0;
            }
            if (turn != 0) {
                Matrix m = new Matrix();
                m.postRotate(turn);
                Bitmap r = Bitmap.createBitmap(bmp, 0, 0, bmp.getWidth(), bmp.getHeight(), m, true);
                if (r != bmp) bmp.recycle();
                bmp = r;
            }
            HeifWriter w = new HeifWriter.Builder(to, bmp.getWidth(), bmp.getHeight(), HeifWriter.INPUT_MODE_BITMAP)
                .setQuality(Math.max(50, Math.min(100, quality)))
                .setMaxImages(1)
                .build();
            w.start();
            w.addBitmap(bmp);
            w.stop(0);
            w.close();
            return dest.length() > 0;
        } catch (Throwable t) {
            dest.delete();
            return false;
        } finally {
            if (bmp != null) bmp.recycle();
        }
    }

    private static boolean copy(File from, OutputStream out) {
        if (out == null) return false;
        try (InputStream in = new FileInputStream(from); OutputStream o = out) {
            byte[] b = new byte[64 * 1024];
            int k;
            while ((k = in.read(b)) > 0) o.write(b, 0, k);
            return true;
        } catch (Throwable t) {
            return false;
        }
    }

    /** Unused: kept so a metering factory without a view still compiles on every CameraX (focus before the view lays out). */
    static MeteringPoint middle() {
        return new SurfaceOrientedMeteringPointFactory(1f, 1f).createPoint(0.5f, 0.5f);
    }
}
