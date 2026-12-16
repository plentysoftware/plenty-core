package org.plentysoftware.shell;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import android.os.Build;
import android.util.Log;

import androidx.health.connect.client.HealthConnectClient;
import androidx.health.connect.client.PermissionController;
import androidx.health.connect.client.records.BloodPressureRecord;
import androidx.health.connect.client.records.BodyFatRecord;
import androidx.health.connect.client.records.DistanceRecord;
import androidx.health.connect.client.records.ExerciseSessionRecord;
import androidx.health.connect.client.records.FloorsClimbedRecord;
import androidx.health.connect.client.records.HeartRateRecord;
import androidx.health.connect.client.records.HydrationRecord;
import androidx.health.connect.client.records.MenstruationFlowRecord;
import androidx.health.connect.client.records.NutritionRecord;
import androidx.health.connect.client.records.OxygenSaturationRecord;
import androidx.health.connect.client.records.Record;
import androidx.health.connect.client.records.RestingHeartRateRecord;
import androidx.health.connect.client.records.SleepSessionRecord;
import androidx.health.connect.client.records.StepsRecord;
import androidx.health.connect.client.records.WeightRecord;
import androidx.health.connect.client.records.metadata.Metadata;
import androidx.health.connect.client.request.ReadRecordsRequest;
import androidx.health.connect.client.response.ReadRecordsResponse;
import androidx.health.connect.client.time.TimeRangeFilter;
import androidx.health.connect.client.units.Mass;
import androidx.health.connect.client.units.Volume;

import org.json.JSONArray;
import org.json.JSONObject;

import java.time.Instant;
import java.time.ZoneId;
import java.time.ZoneOffset;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.atomic.AtomicInteger;

import kotlin.coroutines.Continuation;
import kotlin.coroutines.CoroutineContext;
import kotlin.coroutines.EmptyCoroutineContext;
import kotlin.jvm.JvmClassMappingKt;
import kotlin.reflect.KClass;

/**
 * Health Connect (docs/SHELL.md "Health Connect"; plenty-shell's hconnect.rs): Google's Jetpack client, which reaches
 * the Health Connect app on Android 9 to 13 and Android's own on 14 and newer. Each call that waits returns a ticket
 * at once; the answer (JSON) waits in {@link #answer} until Rust asks. Values cross as whole numbers in the units
 * hconnect.rs says. No logic here, and nothing personal in the log.
 */
public final class PlentyHealthConnect {
    private PlentyHealthConnect() {}

    private static final String TAG = "PlentyHealthConnect";
    private static final AtomicInteger NEXT = new AtomicInteger(1);
    private static final Map<Integer, String> ANSWERS = new ConcurrentHashMap<>();

    /** 0 missing (Android 8), 1 needs installing or updating, 2 ready. */
    public static int status(Context c) {
        if (Build.VERSION.SDK_INT < 28) return 0;
        try {
            int s = HealthConnectClient.getSdkStatus(c);
            if (s == HealthConnectClient.SDK_AVAILABLE) return 2;
            if (s == HealthConnectClient.SDK_UNAVAILABLE_PROVIDER_UPDATE_REQUIRED) return 1;
            return Build.VERSION.SDK_INT >= 34 ? 0 : 1;
        } catch (Throwable t) {
            Log.w(TAG, "status: " + t.getClass().getSimpleName());
            return 0;
        }
    }

    /** Health Connect's permission screen for these permissions. */
    public static boolean ask(Activity a, String[] permissions) {
        try {
            Set<String> wanted = new HashSet<>(Arrays.asList(permissions));
            Intent i = PermissionController.createRequestPermissionResultContract().createIntent(a, wanted);
            a.startActivityForResult(i, 4730);
            return true;
        } catch (Throwable t) {
            Log.w(TAG, "ask: " + t.getClass().getSimpleName());
            return false;
        }
    }

    /** Health Connect's own settings, or its store page when it needs installing. */
    public static boolean open(Activity a) {
        try {
            if (status(a) == 1) {
                Intent i = new Intent(Intent.ACTION_VIEW, Uri.parse(
                    "market://details?id=com.google.android.apps.healthdata&url=healthconnect%3A%2F%2Fonboarding"));
                i.setPackage("com.android.vending");
                a.startActivity(i);
                return true;
            }
            String action = Build.VERSION.SDK_INT >= 34
                ? "android.health.connect.action.MANAGE_HEALTH_PERMISSIONS"
                : "androidx.health.ACTION_HEALTH_CONNECT_SETTINGS";
            Intent i = new Intent(action);
            if (Build.VERSION.SDK_INT >= 34) i.putExtra(Intent.EXTRA_PACKAGE_NAME, a.getPackageName());
            a.startActivity(i);
            return true;
        } catch (Throwable t) {
            Log.w(TAG, "open: " + t.getClass().getSimpleName());
            return false;
        }
    }

    /** A ticket's answer once it's there (then forgotten), or null while waiting. */
    public static String answer(int ticket) {
        return ANSWERS.remove(ticket);
    }

    private interface Done<T> { void done(T value) throws Exception; }

    private static String problem(Throwable t) {
        try {
            return new JSONObject().put("ok", false).put("problem", t.getClass().getSimpleName()).toString();
        } catch (Exception e) {
            return "{\"ok\":false}";
        }
    }

    /** Runs a Kotlin suspend call from Java: the answer, or the problem, goes to the ticket. */
    @SuppressWarnings("unchecked")
    private static <T> int start(int ticket, java.util.function.Function<Continuation<? super T>, Object> call, Done<T> done) {
        Continuation<T> k = new Continuation<T>() {
            @Override
            public CoroutineContext getContext() {
                return EmptyCoroutineContext.INSTANCE;
            }

            @Override
            public void resumeWith(Object result) {
                if (result instanceof kotlin.Result.Failure) {
                    ANSWERS.put(ticket, problem(((kotlin.Result.Failure) result).exception));
                    return;
                }
                try {
                    done.done((T) result);
                } catch (Throwable t) {
                    ANSWERS.put(ticket, problem(t));
                }
            }
        };
        try {
            Object r = call.apply(k);
            if (r != kotlin.coroutines.intrinsics.IntrinsicsKt.getCOROUTINE_SUSPENDED()) k.resumeWith(r);
        } catch (Throwable t) {
            ANSWERS.put(ticket, problem(t));
        }
        return ticket;
    }

    /** What's allowed now. */
    public static int granted(Context c) {
        try {
            HealthConnectClient hc = HealthConnectClient.getOrCreate(c);
            final int me = NEXT.getAndIncrement();
            return PlentyHealthConnect.<Set<String>>start(me,
                k -> hc.getPermissionController().getGrantedPermissions(k),
                set -> ANSWERS.put(me, new JSONObject().put("ok", true)
                    .put("granted", new JSONArray(new ArrayList<>(set))).toString()));
        } catch (Throwable t) {
            int ticket = NEXT.getAndIncrement();
            ANSWERS.put(ticket, problem(t));
            return ticket;
        }
    }

    private static KClass<? extends Record> type(String kind) {
        switch (kind) {
            case "steps": return JvmClassMappingKt.getKotlinClass(StepsRecord.class);
            case "distance": return JvmClassMappingKt.getKotlinClass(DistanceRecord.class);
            case "floors": return JvmClassMappingKt.getKotlinClass(FloorsClimbedRecord.class);
            case "exercise": return JvmClassMappingKt.getKotlinClass(ExerciseSessionRecord.class);
            case "sleep": return JvmClassMappingKt.getKotlinClass(SleepSessionRecord.class);
            case "heart": return JvmClassMappingKt.getKotlinClass(HeartRateRecord.class);
            case "resting_heart": return JvmClassMappingKt.getKotlinClass(RestingHeartRateRecord.class);
            case "weight": return JvmClassMappingKt.getKotlinClass(WeightRecord.class);
            case "body_fat": return JvmClassMappingKt.getKotlinClass(BodyFatRecord.class);
            case "hydration": return JvmClassMappingKt.getKotlinClass(HydrationRecord.class);
            case "nutrition": return JvmClassMappingKt.getKotlinClass(NutritionRecord.class);
            case "oxygen": return JvmClassMappingKt.getKotlinClass(OxygenSaturationRecord.class);
            case "pressure": return JvmClassMappingKt.getKotlinClass(BloodPressureRecord.class);
            case "menstruation_flow": return JvmClassMappingKt.getKotlinClass(MenstruationFlowRecord.class);
            default: return null;
        }
    }

    private static JSONObject row(Instant start, Instant end, Record r) throws Exception {
        JSONObject o = new JSONObject();
        o.put("start", start.toEpochMilli());
        o.put("end", end.toEpochMilli());
        Metadata m = r.getMetadata();
        o.put("source", m.getDataOrigin().getPackageName());
        String client = m.getClientRecordId();
        if (client != null) o.put("client", client);
        return o;
    }

    /** Adds one record's rows (heart rate gives one row per sample). */
    private static void rows(Record r, JSONArray out) throws Exception {
        if (r instanceof StepsRecord) {
            StepsRecord s = (StepsRecord) r;
            out.put(row(s.getStartTime(), s.getEndTime(), r).put("value", s.getCount()));
        } else if (r instanceof DistanceRecord) {
            DistanceRecord s = (DistanceRecord) r;
            out.put(row(s.getStartTime(), s.getEndTime(), r).put("value", Math.round(s.getDistance().getMeters() * 1000)));
        } else if (r instanceof FloorsClimbedRecord) {
            FloorsClimbedRecord s = (FloorsClimbedRecord) r;
            out.put(row(s.getStartTime(), s.getEndTime(), r).put("value", Math.round(s.getFloors() * 1000)));
        } else if (r instanceof ExerciseSessionRecord) {
            ExerciseSessionRecord s = (ExerciseSessionRecord) r;
            out.put(row(s.getStartTime(), s.getEndTime(), r).put("what", s.getExerciseType()));
        } else if (r instanceof SleepSessionRecord) {
            SleepSessionRecord s = (SleepSessionRecord) r;
            JSONArray st = new JSONArray();
            for (SleepSessionRecord.Stage g : s.getStages()) {
                st.put(new JSONArray().put(g.getStartTime().toEpochMilli()).put(g.getEndTime().toEpochMilli()).put(g.getStage()));
            }
            out.put(row(s.getStartTime(), s.getEndTime(), r).put("stages", st));
        } else if (r instanceof HeartRateRecord) {
            HeartRateRecord s = (HeartRateRecord) r;
            for (HeartRateRecord.Sample x : s.getSamples()) {
                out.put(row(x.getTime(), x.getTime(), r).put("value", x.getBeatsPerMinute()));
            }
        } else if (r instanceof RestingHeartRateRecord) {
            RestingHeartRateRecord s = (RestingHeartRateRecord) r;
            out.put(row(s.getTime(), s.getTime(), r).put("value", s.getBeatsPerMinute()));
        } else if (r instanceof WeightRecord) {
            WeightRecord s = (WeightRecord) r;
            out.put(row(s.getTime(), s.getTime(), r).put("value", Math.round(s.getWeight().getGrams())));
        } else if (r instanceof BodyFatRecord) {
            BodyFatRecord s = (BodyFatRecord) r;
            out.put(row(s.getTime(), s.getTime(), r).put("value", Math.round(s.getPercentage().getValue() * 10)));
        } else if (r instanceof OxygenSaturationRecord) {
            OxygenSaturationRecord s = (OxygenSaturationRecord) r;
            out.put(row(s.getTime(), s.getTime(), r).put("value", Math.round(s.getPercentage().getValue() * 10)));
        } else if (r instanceof BloodPressureRecord) {
            BloodPressureRecord s = (BloodPressureRecord) r;
            out.put(row(s.getTime(), s.getTime(), r)
                .put("value", Math.round(s.getSystolic().getMillimetersOfMercury()))
                .put("value2", Math.round(s.getDiastolic().getMillimetersOfMercury())));
        } else if (r instanceof HydrationRecord) {
            HydrationRecord s = (HydrationRecord) r;
            out.put(row(s.getStartTime(), s.getEndTime(), r).put("value", Math.round(s.getVolume().getMilliliters())));
        } else if (r instanceof NutritionRecord) {
            NutritionRecord s = (NutritionRecord) r;
            JSONObject o = row(s.getStartTime(), s.getEndTime(), r);
            if (s.getEnergy() != null) o.put("value", Math.round(s.getEnergy().getKilojoules()));
            out.put(o);
        } else if (r instanceof MenstruationFlowRecord) {
            MenstruationFlowRecord s = (MenstruationFlowRecord) r;
            out.put(row(s.getTime(), s.getTime(), r).put("value", s.getFlow()));
        }
    }

    /** Reads one page of a kind between two times. */
    public static int read(Context c, String kind, String page, long from, long to) {
        try {
            KClass<? extends Record> t = type(kind);
            if (t == null) throw new IllegalArgumentException("kind");
            HealthConnectClient hc = HealthConnectClient.getOrCreate(c);
            @SuppressWarnings({"rawtypes", "unchecked"})
            ReadRecordsRequest<Record> req = new ReadRecordsRequest(t,
                TimeRangeFilter.between(Instant.ofEpochMilli(from), Instant.ofEpochMilli(to)),
                Collections.emptySet(), true, 1000, page == null || page.isEmpty() ? null : page);
            final int me = NEXT.getAndIncrement();
            return PlentyHealthConnect.<ReadRecordsResponse<Record>>start(me,
                k -> hc.readRecords(req, k),
                res -> {
                    JSONArray out = new JSONArray();
                    for (Record r : res.getRecords()) rows(r, out);
                    String next = res.getPageToken();
                    ANSWERS.put(me, new JSONObject().put("ok", true).put("records", out)
                        .put("next", next == null ? "" : next).toString());
                });
        } catch (Throwable t) {
            int ticket = NEXT.getAndIncrement();
            ANSWERS.put(ticket, problem(t));
            return ticket;
        }
    }

    private static ZoneOffset offset(Instant at) {
        return ZoneId.systemDefault().getRules().getOffset(at);
    }

    /** Writes the app's own records (JSON from hconnect.rs's Write), inserted or updated by their client id. */
    public static int write(Context c, String json) {
        try {
            JSONArray in = new JSONArray(json);
            List<Record> records = new ArrayList<>();
            for (int i = 0; i < in.length(); i++) {
                JSONObject o = in.getJSONObject(i);
                Instant s = Instant.ofEpochMilli(o.getLong("start"));
                Instant e = Instant.ofEpochMilli(Math.max(o.getLong("end"), o.getLong("start") + 1));
                Metadata m = Metadata.manualEntry(o.getString("client"), o.optLong("version", 0));
                switch (o.getString("kind")) {
                    case "hydration":
                        records.add(new HydrationRecord(s, offset(s), e, offset(e), Volume.milliliters(o.getLong("value")), m));
                        break;
                    case "weight":
                        records.add(new WeightRecord(s, offset(s), Mass.kilograms(o.getLong("value") / 1000.0), m));
                        break;
                    case "exercise":
                        records.add(new ExerciseSessionRecord(s, offset(s), e, offset(e), m, o.optInt("what", 0),
                            o.optString("title", "")));
                        break;
                    default:
                        break;
                }
            }
            HealthConnectClient hc = HealthConnectClient.getOrCreate(c);
            final int me = NEXT.getAndIncrement();
            return PlentyHealthConnect.<Object>start(me,
                k -> hc.insertRecords(records, k),
                res -> ANSWERS.put(me, "{\"ok\":true}"));
        } catch (Throwable t) {
            int ticket = NEXT.getAndIncrement();
            ANSWERS.put(ticket, problem(t));
            return ticket;
        }
    }

    /** Deletes one of the app's own records by its client id. */
    public static int delete(Context c, String kind, String client) {
        try {
            KClass<? extends Record> t = type(kind);
            if (t == null) throw new IllegalArgumentException("kind");
            HealthConnectClient hc = HealthConnectClient.getOrCreate(c);
            final int me = NEXT.getAndIncrement();
            return PlentyHealthConnect.<Object>start(me,
                k -> hc.deleteRecords(t, Collections.emptyList(), Collections.singletonList(client), k),
                res -> ANSWERS.put(me, "{\"ok\":true}"));
        } catch (Throwable t) {
            int ticket = NEXT.getAndIncrement();
            ANSWERS.put(ticket, problem(t));
            return ticket;
        }
    }
}
