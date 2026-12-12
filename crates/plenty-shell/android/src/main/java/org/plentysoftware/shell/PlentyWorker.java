package org.plentysoftware.shell;

import android.content.Context;

import androidx.annotation.NonNull;
import androidx.work.Worker;
import androidx.work.WorkerParameters;

/**
 * Background work (a sync, a scheduled backup): WorkManager starts this, and it hands straight to the app's Rust
 * library, which does the work. No logic here (docs/SHELL.md). The work's name says which job it is.
 */
public final class PlentyWorker extends Worker {
    public PlentyWorker(@NonNull Context context, @NonNull WorkerParameters params) {
        super(context, params);
    }

    /** Runs the named job in Rust; true when it went well (or there was nothing to do). */
    private static native boolean run(Context context, String job);

    @NonNull
    @Override
    public Result doWork() {
        Context c = getApplicationContext();
        try {
            // the app's Rust library, loaded if the app isn't open
            PlentyRust.load(c);
            String job = getInputData().getString("job");
            return run(c, job == null ? "" : job) ? Result.success() : Result.retry();
        } catch (Throwable t) {
            // never a crash: the next scheduled run tries again
            return Result.retry();
        }
    }
}
