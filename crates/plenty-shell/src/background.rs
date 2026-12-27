//! Background work through WorkManager (docs/SHELL.md "Schedule"): Rust schedules a job by name; when it's due,
//! WorkManager starts the shell's `PlentyWorker`, which loads the app's library and calls back into Rust here, and
//! this hands the job to the app's `plenty_background_job` (defined by the app's generated stub).

use jni::objects::{JClass, JObject, JString, JValue};
use jni::sys::{jboolean, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;

use crate::phone::{class, Phone};

extern "Rust" {
    /// The app's background job runner: `job` is the job's name; `phone` reaches the system (its folder,
    /// notifications).
    fn plenty_background_job(job: &str, phone: &Phone) -> bool;
}

/// How often a job repeats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    /// Once, after this many seconds.
    Once(i64),
    /// Every this many minutes (at least 15, Android's floor).
    Every(i64),
}

impl When {
    /// Every `minutes`, kept to what WorkManager runs well: 15 minutes (Android's floor) to a day. Weather's checks
    /// run every 15 minutes to 3 hours (branch `weather-core`).
    pub fn every(minutes: i64) -> When {
        When::Every(minutes.clamp(15, 24 * 60))
    }
}

/// Stops a scheduled job (Weather's widget updates set to "Only when Weather is opened", notifications all off). A
/// job that isn't scheduled is fine (branch `weather-core`).
pub fn cancel(phone: &Phone, job: &str) -> Result<(), String> {
    phone.with("background work couldn't be stopped", |env, c| {
        let c_work_manager = class(env, c, "androidx.work.WorkManager")?;
        let wm = env
            .call_static_method(
                &c_work_manager,
                "getInstance",
                "(Landroid/content/Context;)Landroidx/work/WorkManager;",
                &[JValue::Object(c)],
            )?
            .l()?;
        let name = env.new_string(job)?;
        env.call_method(
            &wm,
            "cancelUniqueWork",
            "(Ljava/lang/String;)Landroidx/work/Operation;",
            &[JValue::Object(&name)],
        )?;
        Ok(())
    })
}

/// What a job waits for before it runs (branch `news-core`, Plenty News handover §8.4 and §12.1 #5).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Needs {
    /// Any network.
    pub network: bool,
    /// "Only on Wi-Fi": a network that isn't metered (WorkManager's `UNMETERED`).
    pub wifi: bool,
    /// "Only while charging".
    pub charging: bool,
}

impl Needs {
    /// The network type WorkManager is asked for: `UNMETERED`, `CONNECTED` or none.
    pub fn network_type(self) -> Option<&'static str> {
        if self.wifi {
            Some("UNMETERED")
        } else if self.network {
            Some("CONNECTED")
        } else {
            None
        }
    }
}

/// Schedules `job` (replacing one of the same name). Needs a network when `network` is true.
pub fn schedule(phone: &Phone, job: &str, when: When, network: bool) -> Result<(), String> {
    schedule_needing(
        phone,
        job,
        when,
        Needs {
            network,
            ..Needs::default()
        },
    )
}

/// Schedules `job` (replacing one of the same name), waiting for what `needs` says: Plenty News' checks with
/// "Only on Wi-Fi" and "Only while charging".
pub fn schedule_needing(phone: &Phone, job: &str, when: When, needs: Needs) -> Result<(), String> {
    phone.with("background work couldn't be scheduled", |env, c| {
        enqueue(env, c, job, when, needs)
    })
}

fn enqueue(
    env: &mut JNIEnv<'_>,
    context: &JObject<'_>,
    job: &str,
    when: When,
    needs: Needs,
) -> jni::errors::Result<()> {
    let c_constraints_builder = class(env, context, "androidx.work.Constraints$Builder")?;
    let c_data_builder = class(env, context, "androidx.work.Data$Builder")?;
    let c_existing_periodic_work_policy =
        class(env, context, "androidx.work.ExistingPeriodicWorkPolicy")?;
    let c_existing_work_policy = class(env, context, "androidx.work.ExistingWorkPolicy")?;
    let c_network_type = class(env, context, "androidx.work.NetworkType")?;
    let c_one_time_work_request_builder =
        class(env, context, "androidx.work.OneTimeWorkRequest$Builder")?;
    let c_periodic_work_request_builder =
        class(env, context, "androidx.work.PeriodicWorkRequest$Builder")?;
    let c_work_manager = class(env, context, "androidx.work.WorkManager")?;
    let worker = class(env, context, "org.plentysoftware.shell.PlentyWorker")?;
    // the job's name goes with it
    let builder = env.new_object(&c_data_builder, "()V", &[])?;
    let (k, v) = (env.new_string("job")?, env.new_string(job)?);
    env.call_method(
        &builder,
        "putString",
        "(Ljava/lang/String;Ljava/lang/String;)Landroidx/work/Data$Builder;",
        &[JValue::Object(&k), JValue::Object(&v)],
    )?;
    let data = env
        .call_method(&builder, "build", "()Landroidx/work/Data;", &[])?
        .l()?;
    // on a network (or Wi-Fi only), and charging, when asked
    let cb = env.new_object(&c_constraints_builder, "()V", &[])?;
    if let Some(kind) = needs.network_type() {
        let network = env
            .get_static_field(&c_network_type, kind, "Landroidx/work/NetworkType;")?
            .l()?;
        env.call_method(
            &cb,
            "setRequiredNetworkType",
            "(Landroidx/work/NetworkType;)Landroidx/work/Constraints$Builder;",
            &[JValue::Object(&network)],
        )?;
    }
    if needs.charging {
        env.call_method(
            &cb,
            "setRequiresCharging",
            "(Z)Landroidx/work/Constraints$Builder;",
            &[JValue::Bool(JNI_TRUE)],
        )?;
    }
    let constraints = env
        .call_method(&cb, "build", "()Landroidx/work/Constraints;", &[])?
        .l()?;
    let unit_name = if matches!(when, When::Once(_)) {
        "SECONDS"
    } else {
        "MINUTES"
    };
    let unit = env
        .get_static_field(
            "java/util/concurrent/TimeUnit",
            unit_name,
            "Ljava/util/concurrent/TimeUnit;",
        )?
        .l()?;
    let wm = env
        .call_static_method(
            &c_work_manager,
            "getInstance",
            "(Landroid/content/Context;)Landroidx/work/WorkManager;",
            &[JValue::Object(context)],
        )?
        .l()?;
    let job_name = env.new_string(job)?;
    match when {
        When::Once(secs) => {
            let rb = env.new_object(
                &c_one_time_work_request_builder,
                "(Ljava/lang/Class;)V",
                &[JValue::Object(&worker)],
            )?;
            env.call_method(
                &rb,
                "setInitialDelay",
                "(JLjava/util/concurrent/TimeUnit;)Landroidx/work/WorkRequest$Builder;",
                &[JValue::Long(secs.max(0)), JValue::Object(&unit)],
            )?;
            env.call_method(
                &rb,
                "setInputData",
                "(Landroidx/work/Data;)Landroidx/work/WorkRequest$Builder;",
                &[JValue::Object(&data)],
            )?;
            env.call_method(
                &rb,
                "setConstraints",
                "(Landroidx/work/Constraints;)Landroidx/work/WorkRequest$Builder;",
                &[JValue::Object(&constraints)],
            )?;
            let req = env
                .call_method(&rb, "build", "()Landroidx/work/WorkRequest;", &[])?
                .l()?;
            let policy = env
                .get_static_field(
                    &c_existing_work_policy,
                    "REPLACE",
                    "Landroidx/work/ExistingWorkPolicy;",
                )?
                .l()?;
            env.call_method(
                &wm,
                "enqueueUniqueWork",
                "(Ljava/lang/String;Landroidx/work/ExistingWorkPolicy;Landroidx/work/OneTimeWorkRequest;)Landroidx/work/Operation;",
                &[JValue::Object(&job_name), JValue::Object(&policy), JValue::Object(&req)],
            )?;
        }
        When::Every(mins) => {
            let rb = env.new_object(
                &c_periodic_work_request_builder,
                "(Ljava/lang/Class;JLjava/util/concurrent/TimeUnit;)V",
                &[
                    JValue::Object(&worker),
                    JValue::Long(mins.max(15)),
                    JValue::Object(&unit),
                ],
            )?;
            env.call_method(
                &rb,
                "setInputData",
                "(Landroidx/work/Data;)Landroidx/work/WorkRequest$Builder;",
                &[JValue::Object(&data)],
            )?;
            env.call_method(
                &rb,
                "setConstraints",
                "(Landroidx/work/Constraints;)Landroidx/work/WorkRequest$Builder;",
                &[JValue::Object(&constraints)],
            )?;
            let req = env
                .call_method(&rb, "build", "()Landroidx/work/WorkRequest;", &[])?
                .l()?;
            let policy = env
                .get_static_field(
                    &c_existing_periodic_work_policy,
                    "UPDATE",
                    "Landroidx/work/ExistingPeriodicWorkPolicy;",
                )?
                .l()?;
            env.call_method(
                &wm,
                "enqueueUniquePeriodicWork",
                "(Ljava/lang/String;Landroidx/work/ExistingPeriodicWorkPolicy;Landroidx/work/PeriodicWorkRequest;)Landroidx/work/Operation;",
                &[JValue::Object(&job_name), JValue::Object(&policy), JValue::Object(&req)],
            )?;
        }
    }
    Ok(())
}

/// Called by `PlentyWorker.run`: hands the job to the app.
// The name Android's JNI looks for. Reviewed (docs/SHELL.md "PlentyWorker.run"): takes only what JNI gives it, and
// never panics (outside input never crashes).
#[allow(unsafe_code)]
#[no_mangle]
pub extern "system" fn Java_org_plentysoftware_shell_PlentyWorker_run<'a>(
    mut env: JNIEnv<'a>,
    _class: JClass<'a>,
    context: JObject<'a>,
    job: JString<'a>,
) -> jboolean {
    let job: String = match env.get_string(&job) {
        Ok(s) => s.into(),
        Err(_) => return JNI_FALSE,
    };
    let Ok(phone) = Phone::from_context(&mut env, &context) else {
        return JNI_FALSE;
    };
    // Core's own round (Plenty Core 0.34.0): every app's repeat is the same job, run by Core
    // and a ping's (instant sync, Plenty Core 0.35.0) or a round waiting for Wi-Fi or charging
    if job == plenty_sync::schedule::JOB || job == plenty_sync::push::JOB {
        return if crate::sync_job::run_job(&phone) {
            JNI_TRUE
        } else {
            JNI_FALSE
        };
    }
    // SAFETY (reviewed): the app's stub defines this function with exactly this signature.
    let ok = unsafe { plenty_background_job(&job, &phone) };
    if ok {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}

#[cfg(test)]
mod needs_tests {
    use super::Needs;

    #[test]
    fn wifi_wins_over_any_network() {
        assert_eq!(Needs::default().network_type(), None);
        let any = Needs {
            network: true,
            ..Needs::default()
        };
        assert_eq!(any.network_type(), Some("CONNECTED"));
        let wifi = Needs {
            network: true,
            wifi: true,
            charging: true,
        };
        assert_eq!(wifi.network_type(), Some("UNMETERED"));
    }
}
