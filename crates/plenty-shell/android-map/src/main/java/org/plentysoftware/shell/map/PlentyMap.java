package org.plentysoftware.shell.map;

import java.lang.ref.WeakReference;

import android.annotation.SuppressLint;

import android.app.Activity;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Point;
import android.graphics.PointF;
import android.graphics.RectF;
import android.view.View;
import android.view.ViewGroup;
import android.widget.FrameLayout;

import java.util.List;
import java.util.concurrent.ConcurrentLinkedQueue;

import org.maplibre.android.MapLibre;
import org.maplibre.android.camera.CameraUpdateFactory;
import org.maplibre.android.geometry.LatLng;
import org.maplibre.android.geometry.LatLngBounds;
import org.maplibre.android.maps.MapLibreMap;
import org.maplibre.android.maps.MapView;
import org.maplibre.android.maps.Style;
import org.maplibre.android.style.expressions.Expression;
import org.maplibre.android.style.layers.CircleLayer;
import org.maplibre.android.style.layers.FillLayer;
import org.maplibre.android.style.layers.LineLayer;
import org.maplibre.android.style.layers.Property;
import org.maplibre.android.style.layers.PropertyFactory;
import org.maplibre.android.style.layers.SymbolLayer;
import org.maplibre.android.style.sources.GeoJsonOptions;
import org.maplibre.android.style.sources.GeoJsonSource;
import org.maplibre.geojson.Feature;

/**
 * The shared map (plenty_shell::map; Plenty Refuel and Plenty Find): MapLibre Native in a MapView placed under the
 * Rust screen (the window is see-through there), as the camera's picture is. Rust sends the style, the pins as
 * GeoJSON, the person's dot and every gesture (the Rust screen takes the touches); what happens goes back as lines
 * Rust polls with event(). No logic here.
 */
public final class PlentyMap {
    private PlentyMap() {}

    private static final ConcurrentLinkedQueue<String> events = new ConcurrentLinkedQueue<>();
    // held weakly: the window holds the map's view while it's on screen
    private static WeakReference<MapView> view = new WeakReference<>(null);
    private static MapLibreMap map;
    private static Style style;
    private static GeoJsonSource pins;
    private static GeoJsonSource me;
    private static String pendingPins;
    private static GeoJsonSource people;
    private static GeoJsonSource circles;
    private static String pendingPeople;
    private static String pendingCircles;
    private static final String EMPTY = "{\"type\":\"FeatureCollection\",\"features\":[]}";
    private static int accent = 0xFF8A3D, onAccent = 0x000000;

    private static void tell(String line) {
        if (events.size() < 256) events.add(line);
    }

    /** The next line for Rust, or null. */
    public static String event() {
        return events.poll();
    }

    /** Opens the map under the screen with a style, centred on a point. */
    public static void open(Activity a, String styleUrl, double lat, double lon, double zoom) {
        a.runOnUiThread(() -> {
            try {
                if (view.get() != null) {
                    go(a, lat, lon, zoom);
                    return;
                }
                MapLibre.getInstance(a.getApplicationContext());
                MapView view = new MapView(a);
                PlentyMap.view = new WeakReference<>(view);
                view.onCreate(null);
                a.addContentView(view, new FrameLayout.LayoutParams(1, 1));
                view.onStart();
                view.onResume();
                view.getMapAsync(m -> {
                    map = m;
                    m.getUiSettings().setAllGesturesEnabled(false);
                    m.getUiSettings().setAttributionEnabled(false);
                    m.getUiSettings().setLogoEnabled(false);
                    m.getUiSettings().setCompassEnabled(false);
                    m.moveCamera(CameraUpdateFactory.newLatLngZoom(new LatLng(lat, lon), zoom));
                    m.addOnCameraIdleListener(PlentyMap::moved);
                    m.setStyle(styleUrl.trim().startsWith("{") ? new Style.Builder().fromJson(styleUrl) : new Style.Builder().fromUri(styleUrl), s -> {
                        style = s;
                        addLayers(s);
                        applyColours(s);
                        tell("ready");
                        moved();
                    });
                });
                view.addOnDidFailLoadingMapListener(msg -> tell("failed " + (msg == null ? "" : msg)));
            } catch (Throwable t) {
                tell("failed " + t.getClass().getSimpleName());
            }
        });
    }

    /** The family's colours over the style's own (plenty_ui::pins::map_colours), or null for the style's. */
    private static String colourRules;

    /**
     * Colours the map's water, parks and roads (Plenty Core 0.34.0, FIND-05): {@code rules} is a JSON list of
     * {"type":"fill"|"line", "match":[words], "except":[words], "colour":"#RRGGBB"} from Rust, applied now and to every
     * style loaded after; "" for the style's own colours (applied the next time a style loads).
     */
    public static void recolour(Activity a, String rules) {
        a.runOnUiThread(() -> {
            colourRules = rules == null || rules.trim().isEmpty() ? null : rules;
            if (style != null) applyColours(style);
        });
    }

    private static boolean has(String id, org.json.JSONArray words) {
        if (words == null) return false;
        for (int n = 0; n < words.length(); n++) {
            String w = words.optString(n);
            if (!w.isEmpty() && id.contains(w)) return true;
        }
        return false;
    }

    // the shell logs with Android's own Log, as every Plenty library does; Timber is MapLibre's choice, not ours
    @SuppressLint("LogNotTimber")
    private static void applyColours(Style s) {
        String rules = colourRules;
        if (rules == null) return;
        try {
            org.json.JSONArray list = new org.json.JSONArray(rules);
            for (org.maplibre.android.style.layers.Layer layer : s.getLayers()) {
                String id = layer.getId().toLowerCase(java.util.Locale.ROOT);
                if (id.startsWith("plenty-")) continue;
                boolean fill = layer instanceof FillLayer, line = layer instanceof LineLayer;
                if (!fill && !line) continue;
                for (int n = 0; n < list.length(); n++) {
                    org.json.JSONObject r = list.optJSONObject(n);
                    if (r == null) continue;
                    String type = r.optString("type");
                    if (!(fill ? "fill" : "line").equals(type)) continue;
                    if (!has(id, r.optJSONArray("match")) || has(id, r.optJSONArray("except"))) continue;
                    String colour = r.optString("colour");
                    if (fill) ((FillLayer) layer).setProperties(PropertyFactory.fillColor(colour));
                    else ((LineLayer) layer).setProperties(PropertyFactory.lineColor(colour));
                    break;
                }
            }
        } catch (Throwable t) {
            // the style keeps its own colours
            android.util.Log.w("PlentyMap", "the map's colours couldn't change: " + t.getClass().getSimpleName());
        }
    }

    private static Bitmap pill(int colour, boolean ring) {
        int w = 64, h = 40, r = 20;
        Bitmap b = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888);
        Canvas c = new Canvas(b);
        Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
        p.setColor(0xFF000000 | colour);
        c.drawRoundRect(new RectF(0, 0, w, h), r, r, p);
        if (ring) {
            Paint q = new Paint(Paint.ANTI_ALIAS_FLAG);
            q.setStyle(Paint.Style.STROKE);
            q.setStrokeWidth(4);
            q.setColor(0xFFFFFFFF);
            c.drawRoundRect(new RectF(2, 2, w - 2, h - 2), r - 2, r - 2, q);
        }
        return b;
    }

    private static void addLayers(Style s) {
        s.addImage("plenty-pill", pill(0x1C1C1E, false));
        s.addImage("plenty-pill-chosen", pill(0x1C1C1E, true));
        s.addImage("plenty-pill-best", pill(accent, false));
        pins = new GeoJsonSource("plenty-pins", pendingPins == null ? "{\"type\":\"FeatureCollection\",\"features\":[]}" : pendingPins,
                new GeoJsonOptions().withCluster(true).withClusterRadius(48).withClusterMaxZoom(12));
        s.addSource(pins);
        // Plenty Find: places' and areas' circles under everything, people as round pins (never clustered)
        circles = new GeoJsonSource("plenty-circles", pendingCircles == null ? EMPTY : pendingCircles);
        s.addSource(circles);
        FillLayer circleFill = new FillLayer("plenty-circle-fill", "plenty-circles");
        circleFill.setProperties(PropertyFactory.fillColor(Expression.toColor(Expression.get("colour"))), PropertyFactory.fillOpacity(0.18f));
        s.addLayer(circleFill);
        LineLayer circleLine = new LineLayer("plenty-circle-line", "plenty-circles");
        circleLine.setProperties(PropertyFactory.lineColor(Expression.toColor(Expression.get("colour"))), PropertyFactory.lineWidth(2f));
        s.addLayer(circleLine);
        people = new GeoJsonSource("plenty-people", pendingPeople == null ? EMPTY : pendingPeople);
        s.addSource(people);
        me = new GeoJsonSource("plenty-me");
        s.addSource(me);
        CircleLayer clusters = new CircleLayer("plenty-clusters", "plenty-pins");
        clusters.setFilter(Expression.has("point_count"));
        clusters.setProperties(PropertyFactory.circleColor(0xFF1C1C1E), PropertyFactory.circleRadius(18f),
                PropertyFactory.circleStrokeColor(0xFFFFFFFF), PropertyFactory.circleStrokeWidth(1.5f));
        s.addLayer(clusters);
        SymbolLayer counts = new SymbolLayer("plenty-counts", "plenty-pins");
        counts.setFilter(Expression.has("point_count"));
        counts.setProperties(PropertyFactory.textField(Expression.toString(Expression.get("point_count"))),
                PropertyFactory.textColor(0xFFFFFFFF), PropertyFactory.textSize(14f), PropertyFactory.textAllowOverlap(true));
        s.addLayer(counts);
        SymbolLayer labels = new SymbolLayer("plenty-labels", "plenty-pins");
        labels.setFilter(Expression.not(Expression.has("point_count")));
        labels.setProperties(
                PropertyFactory.textField(Expression.get("label")),
                PropertyFactory.textSize(15f),
                PropertyFactory.textColor(Expression.switchCase(Expression.toBool(Expression.get("best")),
                        Expression.color(0xFF000000 | onAccent), Expression.color(0xFFFFFFFF))),
                PropertyFactory.iconImage(Expression.switchCase(
                        Expression.toBool(Expression.get("best")), Expression.literal("plenty-pill-best"),
                        Expression.toBool(Expression.get("chosen")), Expression.literal("plenty-pill-chosen"),
                        Expression.literal("plenty-pill"))),
                PropertyFactory.iconTextFit(Property.ICON_TEXT_FIT_BOTH),
                PropertyFactory.iconTextFitPadding(new Float[] {8f, 14f, 8f, 14f}),
                PropertyFactory.iconAllowOverlap(true),
                PropertyFactory.textAllowOverlap(true),
                PropertyFactory.symbolSortKey(Expression.switchCase(Expression.toBool(Expression.get("best")),
                        Expression.literal(2), Expression.toBool(Expression.get("chosen")), Expression.literal(1), Expression.literal(0))));
        s.addLayer(labels);
        CircleLayer faces = new CircleLayer("plenty-people", "plenty-people");
        faces.setProperties(PropertyFactory.circleColor(Expression.toColor(Expression.get("colour"))), PropertyFactory.circleRadius(20f),
                PropertyFactory.circleStrokeColor(0xFFFFFFFF), PropertyFactory.circleStrokeWidth(3f),
                PropertyFactory.circleOpacity(Expression.switchCase(Expression.toBool(Expression.get("dim")), Expression.literal(0.5f), Expression.literal(1f))));
        s.addLayer(faces);
        SymbolLayer initials = new SymbolLayer("plenty-people-initials", "plenty-people");
        initials.setProperties(PropertyFactory.textField(Expression.get("initials")), PropertyFactory.textSize(15f),
                PropertyFactory.textColor(0xFFFFFFFF), PropertyFactory.textAllowOverlap(true), PropertyFactory.textIgnorePlacement(true));
        s.addLayer(initials);
        SymbolLayer under = new SymbolLayer("plenty-people-labels", "plenty-people");
        under.setProperties(PropertyFactory.textField(Expression.get("label")), PropertyFactory.textSize(12f),
                PropertyFactory.textColor(0xFFFFFFFF), PropertyFactory.textHaloColor(0xFF000000), PropertyFactory.textHaloWidth(1.5f),
                PropertyFactory.textOffset(new Float[] {0f, 2.4f}), PropertyFactory.textAllowOverlap(true));
        s.addLayer(under);
        CircleLayer dot = new CircleLayer("plenty-me", "plenty-me");
        dot.setProperties(PropertyFactory.circleColor(0xFF4C8DFF), PropertyFactory.circleRadius(9f),
                PropertyFactory.circleStrokeColor(0xFFFFFFFF), PropertyFactory.circleStrokeWidth(3f));
        s.addLayer(dot);
    }

    private static void moved() {
        MapLibreMap m = map;
        if (m == null) return;
        LatLngBounds b = m.getProjection().getVisibleRegion().latLngBounds;
        tell("moved " + b.getLatSouth() + " " + b.getLonWest() + " " + b.getLatNorth() + " " + b.getLonEast() + " "
                + m.getCameraPosition().zoom);
    }

    /** Where the map goes on screen, in pixels. */
    public static void place(Activity a, int x, int y, int w, int h) {
        a.runOnUiThread(() -> {
            MapView v = view.get();
            if (v == null) return;
            ViewGroup.LayoutParams lp = v.getLayoutParams();
            lp.width = Math.max(1, w);
            lp.height = Math.max(1, h);
            v.setLayoutParams(lp);
            v.setX(x);
            v.setY(y);
            v.setVisibility(w > 1 && h > 1 ? View.VISIBLE : View.INVISIBLE);
        });
    }

    /** Closes the map. */
    public static void close(Activity a) {
        a.runOnUiThread(() -> {
            MapView v = view.get();
            view = new WeakReference<>(null);
            map = null;
            style = null;
            pins = null;
            people = null;
            circles = null;
            me = null;
            if (v == null) return;
            v.onPause();
            v.onStop();
            v.onDestroy();
            ViewGroup parent = (ViewGroup) v.getParent();
            if (parent != null) parent.removeView(v);
        });
    }

    /** The pins, as GeoJSON, and their colours. */
    public static void pins(Activity a, String geojson, int accentColour, int onAccentColour) {
        a.runOnUiThread(() -> {
            pendingPins = geojson;
            if (accentColour != accent && style != null) {
                style.addImage("plenty-pill-best", pill(accentColour, false));
            }
            accent = accentColour;
            onAccent = onAccentColour;
            if (pins != null) pins.setGeoJson(geojson);
        });
    }

    /** People's round pins (Plenty Find), as GeoJSON: id, initials, colour, label, dim. */
    public static void people(Activity a, String geojson) {
        a.runOnUiThread(() -> {
            pendingPeople = geojson;
            if (people != null) people.setGeoJson(geojson);
        });
    }

    /** Circles (places, areas) as GeoJSON polygons with a colour. */
    public static void circles(Activity a, String geojson) {
        a.runOnUiThread(() -> {
            pendingCircles = geojson;
            if (circles != null) circles.setGeoJson(geojson);
        });
    }

    /** The person's dot. */
    public static void me(Activity a, double lat, double lon, boolean on) {
        a.runOnUiThread(() -> {
            if (me == null) return;
            me.setGeoJson(on ? "{\"type\":\"Point\",\"coordinates\":[" + lon + "," + lat + "]}"
                    : "{\"type\":\"FeatureCollection\",\"features\":[]}");
        });
    }

    /** Moves the view. */
    public static void go(Activity a, double lat, double lon, double zoom) {
        a.runOnUiThread(() -> {
            if (map != null) map.animateCamera(CameraUpdateFactory.newLatLngZoom(new LatLng(lat, lon), zoom));
        });
    }

    /** A drag from the Rust screen, in pixels. */
    public static void drag(Activity a, float dx, float dy) {
        a.runOnUiThread(() -> {
            if (map != null) map.scrollBy(dx, dy);
        });
    }

    /** A pinch from the Rust screen: scale by factor about (x, y). */
    public static void zoom(Activity a, float factor, float x, float y) {
        a.runOnUiThread(() -> {
            if (map == null || factor <= 0f) return;
            map.moveCamera(CameraUpdateFactory.zoomBy(Math.log(factor) / Math.log(2), new Point((int) x, (int) y)));
        });
    }

    /** A tap from the Rust screen: which pin, if any. */
    public static void tap(Activity a, float x, float y) {
        a.runOnUiThread(() -> {
            MapLibreMap m = map;
            if (m == null) return;
            List<Feature> hit = m.queryRenderedFeatures(new PointF(x, y), "plenty-people", "plenty-people-initials", "plenty-labels", "plenty-clusters", "plenty-counts");
            for (Feature f : hit) {
                if (f.hasProperty("point_count")) {
                    m.animateCamera(CameraUpdateFactory.zoomBy(2, new Point((int) x, (int) y)));
                    tell("cluster");
                    return;
                }
                if (f.hasProperty("id")) {
                    tell("pin " + f.getStringProperty("id"));
                    return;
                }
            }
            tell("empty");
        });
    }
}
