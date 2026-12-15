package org.plentysoftware.shell.camera;

import android.annotation.SuppressLint;
import android.app.Activity;
import android.app.Application;
import android.content.ContentResolver;
import android.content.ContentValues;
import android.content.Context;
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
import android.media.MediaScannerConnection;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Environment;
import android.provider.DocumentsContract;
import android.provider.MediaStore;
import android.util.Range;
import android.util.Size;
import android.view.OrientationEventListener;
import android.view.Surface;
import android.view.View;
import android.view.ViewGroup;
import android.widget.FrameLayout;

import androidx.annotation.NonNull;
import androidx.camera.camera2.interop.Camera2CameraControl;
import androidx.camera.camera2.interop.Camera2Interop;
import androidx.camera.camera2.interop.CaptureRequestOptions;
import androidx.camera.camera2.interop.ExperimentalCamera2Interop;
import androidx.camera.core.Camera;
import androidx.camera.core.CameraSelector;
import androidx.camera.core.FocusMeteringAction;
import androidx.camera.core.ImageAnalysis;
import androidx.camera.core.ImageCapture;
import androidx.camera.core.ImageCaptureException;
import androidx.camera.core.ImageProxy;
import androidx.camera.core.MeteringPoint;
import androidx.camera.core.Preview;
import androidx.camera.core.SurfaceOrientedMeteringPointFactory;
import androidx.camera.core.UseCase;
import androidx.camera.extensions.ExtensionMode;
import androidx.camera.extensions.ExtensionsManager;
import androidx.camera.lifecycle.ProcessCameraProvider;
import androidx.camera.video.FallbackStrategy;
import androidx.camera.video.FileOutputOptions;
import androidx.camera.video.MediaStoreOutputOptions;
import androidx.camera.video.PendingRecording;
import androidx.camera.video.Quality;
import androidx.camera.video.QualitySelector;
import androidx.camera.video.Recorder;
import androidx.camera.video.Recording;
import androidx.camera.video.VideoCapture;
import androidx.camera.video.VideoRecordEvent;
import androidx.camera.view.PreviewView;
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
import java.util.concurrent.ConcurrentLinkedQueue;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/**
 * The camera for a Rust app (docs/SHELL.md "The camera"; Plenty Camera handover §11): CameraX opened on the app's
 * own NativeActivity, its live picture in a PreviewView placed under the Rust screen (the window is made
 * translucent, and the Rust screen draws nothing over the picture's place), photos and video saved where Rust says,
 * the torch, zoom, focus, Pro's manual controls through Camera2, the phone maker's modes, the camera's own face
 * finding, and small grey frames for Rust to read codes, pages and the palm in. Everything that happens comes back
 * to Rust as a line in a queue ({@link #event}), read on a short timer. No logic here: Rust decides everything.
 */
@androidx.annotation.OptIn(markerClass = ExperimentalCamera2Interop.class)
public final class PlentyCamera {
    private PlentyCamera() {}

    /** What happened, for Rust: "photo <path>", "photo-failed", "video-time <ms>", "video-saved <uri>", ... */
    private static final ConcurrentLinkedQueue<String> events = new ConcurrentLinkedQueue<>();
    private static final ExecutorService work = Executors.newSingleThreadExecutor();
    private static final ExecutorService frames = Executors.newSingleThreadExecutor();

    private static PreviewView view;
    private static ProcessCameraProvider provider;
    private static ExtensionsManager extensions;
    private static Camera camera;
    private static ImageCapture capture;
    private static VideoCapture<Recorder> video;
    private static ImageAnalysis analysis;
    private static Recording recording;
    private static OrientationEventListener turning;
    private static Owner owner;
    private static int rotation = Surface.ROTATION_0;

    // the newest grey frame, for Rust
    private static volatile byte[] frame;
    private static volatile int frameW, frameH, frameTurn;
    private static volatile boolean wantFrames;
    private static volatile long lastFrameAt;
    private static volatile int frameGapMs = 200;

    // the camera's own face finding: how many, and the biggest one's middle across (0..1000)
    private static volatile int faceCount = -1;
    private static volatile int faceX = -1;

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
        @Override public void onActivityStopped(@NonNull Activity a) { if (a == activity) registry.setCurrentState(Lifecycle.State.CREATED); }
        @Override public void onActivitySaveInstanceState(@NonNull Activity a, @NonNull Bundle b) {}
        @Override public void onActivityDestroyed(@NonNull Activity a) { if (a == activity) end(); }
    }

    // ------------------------------------------------------------------ opening and placing

    /**
     * Opens the camera under the Rust screen. {@code json}: {"facing":"back"|"front", "use":"photo"|"video"|"scan",
     * "x","y","w","h" (where the picture goes, in pixels), "frames":true|false, "frame_gap_ms", "quality" (JPEG,
     * 60..100), "max_size":true|false, "ultra_hdr":true|false, "extension":""|"night"|"portrait",
     * "video":"4k"|"1080p"|"720p", "faces":true|false, "flash":"auto"|"on"|"off"}. Tells "open" when ready, or
     * "open-failed".
     */
    public static void open(Activity a, String json) {
        a.runOnUiThread(() -> {
            try {
                JSONObject o = new JSONObject(json);
                // see-through: the Rust screen lets the picture under it show
                a.getWindow().setFormat(PixelFormat.TRANSLUCENT);
                if (view == null) {
                    view = new PreviewView(a);
                    view.setImplementationMode(PreviewView.ImplementationMode.PERFORMANCE);
                    view.setScaleType(PreviewView.ScaleType.FILL_CENTER);
                    view.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
                    a.addContentView(view, new FrameLayout.LayoutParams(1, 1));
                }
                placeNow(o.optInt("x"), o.optInt("y"), o.optInt("w", 1), o.optInt("h", 1));
                if (owner == null || owner.activity != a) {
                    if (owner != null) owner.end();
                    owner = new Owner(a);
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
        try {
            provider.unbindAll();
            camera = null;
            capture = null;
            video = null;
            analysis = null;
            boolean front = "front".equals(o.optString("facing"));
            CameraSelector selector = front ? CameraSelector.DEFAULT_FRONT_CAMERA : CameraSelector.DEFAULT_BACK_CAMERA;
            String ext = o.optString("extension");
            int mode = "night".equals(ext) ? ExtensionMode.NIGHT : "portrait".equals(ext) ? ExtensionMode.BOKEH : -1;
            if (mode >= 0 && extensions != null && extensions.isExtensionAvailable(selector, mode)) {
                selector = extensions.getExtensionEnabledCameraSelector(selector, mode);
            }
            Preview.Builder pb = new Preview.Builder();
            if (o.optBoolean("faces")) {
                new Camera2Interop.Extender<>(pb)
                    .setCaptureRequestOption(CaptureRequest.STATISTICS_FACE_DETECT_MODE, CameraMetadata.STATISTICS_FACE_DETECT_MODE_SIMPLE)
                    .setSessionCaptureCallback(new android.hardware.camera2.CameraCaptureSession.CaptureCallback() {
                        @Override
                        public void onCaptureCompleted(@NonNull android.hardware.camera2.CameraCaptureSession s, @NonNull CaptureRequest r, @NonNull TotalCaptureResult result) {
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
            } else {
                faceCount = -1;
            }
            Preview preview = pb.build();
            preview.setSurfaceProvider(view.getSurfaceProvider());
            List<UseCase> use = new ArrayList<>();
            use.add(preview);
            String what = o.optString("use", "photo");
            if ("video".equals(what)) {
                Quality q = "4k".equals(o.optString("video")) ? Quality.UHD : "720p".equals(o.optString("video")) ? Quality.HD : Quality.FHD;
                Recorder recorder = new Recorder.Builder()
                    .setQualitySelector(QualitySelector.from(q, FallbackStrategy.lowerQualityOrHigherThan(q)))
                    .build();
                video = VideoCapture.withOutput(recorder);
                video.setTargetRotation(rotation);
                use.add(video);
            } else {
                ImageCapture.Builder cb = new ImageCapture.Builder()
                    .setCaptureMode(ImageCapture.CAPTURE_MODE_MINIMIZE_LATENCY)
                    .setJpegQuality(Math.max(60, Math.min(100, o.optInt("quality", 92))))
                    .setTargetRotation(rotation);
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
                capture = cb.build();
                capture.setFlashMode(flashMode(o.optString("flash", "auto")));
                use.add(capture);
            }
            if (o.optBoolean("frames")) {
                frameGapMs = Math.max(50, o.optInt("frame_gap_ms", 200));
                analysis = new ImageAnalysis.Builder()
                    .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
                    .setOutputImageFormat(ImageAnalysis.OUTPUT_IMAGE_FORMAT_YUV_420_888)
                    .build();
                analysis.setAnalyzer(frames, PlentyCamera::keepFrame);
                wantFrames = true;
                use.add(analysis);
            } else {
                wantFrames = false;
                frame = null;
            }
            UseCase[] all = use.toArray(new UseCase[0]);
            try {
                camera = provider.bindToLifecycle(owner, selector, all);
            } catch (Throwable tooMany) {
                // some phones can't run the frames beside a photo or a video: the picture matters more
                if (analysis == null) throw tooMany;
                use.remove(analysis);
                analysis = null;
                wantFrames = false;
                camera = provider.bindToLifecycle(owner, selector, use.toArray(new UseCase[0]));
                tell("frames-off");
            }
            tell("open");
        } catch (Throwable t) {
            tell("open-failed");
        }
    }

    private static int flashMode(String f) {
        return "on".equals(f) ? ImageCapture.FLASH_MODE_ON : "off".equals(f) ? ImageCapture.FLASH_MODE_OFF : ImageCapture.FLASH_MODE_AUTO;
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
        if (view == null) return;
        FrameLayout.LayoutParams p = new FrameLayout.LayoutParams(Math.max(1, w), Math.max(1, h));
        p.leftMargin = x;
        p.topMargin = y;
        view.setLayoutParams(p);
        view.setVisibility(View.VISIBLE);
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
                if (provider != null) provider.unbindAll();
                camera = null;
                capture = null;
                video = null;
                analysis = null;
                wantFrames = false;
                frame = null;
                if (turning != null) turning.disable();
                turning = null;
                if (view != null) {
                    ViewGroup parent = (ViewGroup) view.getParent();
                    if (parent != null) parent.removeView(view);
                    view = null;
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
     * {@code mirror}: saved as the screen showed it (selfies); {@code lat}/{@code lon}: the place, or NaN.
     */
    public static void take(Activity a, String path, String flash, boolean mirror, double lat, double lon) {
        ImageCapture c = capture;
        if (c == null) {
            tell("photo-failed");
            return;
        }
        try {
            c.setFlashMode(flashMode(flash));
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
            c.takePicture(out, work, new ImageCapture.OnImageSavedCallback() {
                @Override
                public void onImageSaved(@NonNull ImageCapture.OutputFileResults r) {
                    tell("photo " + path);
                }

                @Override
                public void onError(@NonNull ImageCaptureException e) {
                    tell("photo-failed");
                }
            });
        } catch (Throwable t) {
            tell("photo-failed");
        }
    }

    // ------------------------------------------------------------------ video

    /**
     * Starts filming. With no folder ({@code tree} empty) straight into DCIM/Camera as {@code name}; with a chosen
     * folder into {@code path} first (then Rust saves it there). Tells "video-time <ms>" as it goes, then
     * "video-saved <uri or path>" or "video-failed".
     */
    @SuppressLint("MissingPermission")
    public static void record(Activity a, String name, String path, boolean sound) {
        VideoCapture<Recorder> v = video;
        if (v == null || recording != null) {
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
            if (sound && ContextCompat.checkSelfPermission(a, android.Manifest.permission.RECORD_AUDIO) == android.content.pm.PackageManager.PERMISSION_GRANTED) {
                p = p.withAudioEnabled();
            }
            recording = p.start(ContextCompat.getMainExecutor(a), e -> {
                if (e instanceof VideoRecordEvent.Status) {
                    tell("video-time " + (e.getRecordingStats().getRecordedDurationNanos() / 1_000_000L));
                } else if (e instanceof VideoRecordEvent.Finalize) {
                    VideoRecordEvent.Finalize fin = (VideoRecordEvent.Finalize) e;
                    recording = null;
                    Uri u = fin.getOutputResults().getOutputUri();
                    boolean bad = fin.hasError() && fin.getError() != VideoRecordEvent.Finalize.ERROR_SOURCE_INACTIVE;
                    tell(bad || u == null || Uri.EMPTY.equals(u) ? "video-failed" : "video-saved " + u);
                }
            });
        } catch (Throwable t) {
            recording = null;
            tell("video-failed");
        }
    }

    /** Pauses filming. */
    public static void pause() {
        try { if (recording != null) recording.pause(); } catch (Throwable ignored) { /* not filming */ }
    }

    /** Carries on filming. */
    public static void resume() {
        try { if (recording != null) recording.resume(); } catch (Throwable ignored) { /* not filming */ }
    }

    /** Stops filming (the "video-saved" line follows). */
    public static void stop() {
        try { if (recording != null) recording.stop(); } catch (Throwable ignored) { /* not filming */ }
    }

    // ------------------------------------------------------------------ controls

    /** The torch (Video's flash, Scan's torch). */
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

    /** Focuses and meters at a spot on the picture ({@code x}, {@code y} from 0 to 1 across and down). */
    public static void focus(float x, float y) {
        try {
            if (camera == null || view == null) return;
            MeteringPoint p = view.getMeteringPointFactory().createPoint(x * view.getWidth(), y * view.getHeight());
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
     * is Auto.
     */
    public static void manual(String json) {
        try {
            if (camera == null) return;
            JSONObject o = new JSONObject(json);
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
            if (o.has("awb")) b.setCaptureRequestOption(CaptureRequest.CONTROL_AWB_MODE, o.getInt("awb"));
            Camera2CameraControl.from(camera.getCameraControl()).setCaptureRequestOptions(b.build());
        } catch (Throwable ignored) {
            // the phone refused: it stays on Auto
        }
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
        } finally {
            image.close();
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
