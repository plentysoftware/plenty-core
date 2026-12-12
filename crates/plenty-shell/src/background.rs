//! Background work through WorkManager (docs/SHELL.md "Schedule"): Rust schedules a job by name; when it's due,
//! WorkManager starts the shell's `PlentyWorker`, which loads the app's library and calls back into Rust here, and
//! this hands the job to the app's `plenty_background_job` (defined by the app's generated stub).

use jni::objects::{JClass, JObject, JString, JValue};
use jni::sys::{jboolean, JNI_FALSE, JNI_TRUE};
use jni::{JNIEnv, JavaVM};

extern "Rust" {
    /// The app's background job runner: `job` is the job's name, `files` the app's own folder.
    fn plenty_background_job(job: &str, files: &std::path::Path) -> bool;
}

/// How often a job repeats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    /// Once, after this many seconds.
    Once(i64),
    /// Every this many minutes (at least 15, Android's floor).
    Every(i64),
}

fn fail(e: impl std::fmt::Display) -> String {
    format!("background work couldn't be scheduled ({e})")
}

/// Schedules `job` (replacing one of the same name). Needs a network when `network` is true.
pub fn schedule(
    app: &android_activity::AndroidApp,
    job: &str,
    when: When,
    network: bool,
) -> Result<(), String> {
    // SAFETY (reviewed, docs/SHELL.md "The Java machine"): the process's JavaVM pointer, valid for its life.
    #[allow(unsafe_code)]
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }.map_err(fail)?;
    let mut env = vm.attach_current_thread().map_err(fail)?;
    // SAFETY (reviewed, docs/SHELL.md "The activity"): android-activity's activity object, a global reference
    // valid while the app runs; it's only read here (a `JObject` never deletes its reference).
    #[allow(unsafe_code)]
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    let out = enqueue(&mut env, &activity, job, when, network);
    if env.exception_check().unwrap_or(false) {
        // Java's own description of what went wrong (a class or method name, nothing personal) to the phone's log
        let _ = env.exception_describe();
        let _ = env.exception_clear();
    }
    out.map_err(fail)
}

/// One of the app's own classes (androidx included), through its class loader: on a native thread JNI's FindClass
/// only sees Android's own.
fn class<'a>(
    env: &mut JNIEnv<'a>,
    loader: &JObject<'_>,
    name: &str,
) -> jni::errors::Result<JClass<'a>> {
    let n = env.new_string(name)?;
    Ok(env
        .call_method(
            loader,
            "loadClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            &[JValue::Object(&n)],
        )?
        .l()?
        .into())
}

fn enqueue(
    env: &mut JNIEnv<'_>,
    activity: &JObject<'_>,
    job: &str,
    when: When,
    network: bool,
) -> jni::errors::Result<()> {
    // the app's own classes come from its class loader (a native thread only sees the system's)
    let loader = env
        .call_method(activity, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
        .l()?;
    let c_constraints_builder = class(env, &loader, "androidx.work.Constraints$Builder")?;
    let c_data_builder = class(env, &loader, "androidx.work.Data$Builder")?;
    let c_existing_periodic_work_policy =
        class(env, &loader, "androidx.work.ExistingPeriodicWorkPolicy")?;
    let c_existing_work_policy = class(env, &loader, "androidx.work.ExistingWorkPolicy")?;
    let c_network_type = class(env, &loader, "androidx.work.NetworkType")?;
    let c_one_time_work_request_builder =
        class(env, &loader, "androidx.work.OneTimeWorkRequest$Builder")?;
    let c_periodic_work_request_builder =
        class(env, &loader, "androidx.work.PeriodicWorkRequest$Builder")?;
    let c_work_manager = class(env, &loader, "androidx.work.WorkManager")?;
    let name = env.new_string("org.plentysoftware.shell.PlentyWorker")?;
    let worker = env
        .call_method(
            &loader,
            "loadClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            &[JValue::Object(&name)],
        )?
        .l()?;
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
    // on a network, when asked
    let cb = env.new_object(&c_constraints_builder, "()V", &[])?;
    if network {
        let connected = env
            .get_static_field(&c_network_type, "CONNECTED", "Landroidx/work/NetworkType;")?
            .l()?;
        env.call_method(
            &cb,
            "setRequiredNetworkType",
            "(Landroidx/work/NetworkType;)Landroidx/work/Constraints$Builder;",
            &[JValue::Object(&connected)],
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
            &[JValue::Object(activity)],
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

fn files_dir(env: &mut JNIEnv<'_>, context: &JObject<'_>) -> jni::errors::Result<String> {
    let dir = env
        .call_method(context, "getFilesDir", "()Ljava/io/File;", &[])?
        .l()?;
    let path: JString = env
        .call_method(&dir, "getAbsolutePath", "()Ljava/lang/String;", &[])?
        .l()?
        .into();
    let s: String = env.get_string(&path)?.into();
    Ok(s)
}

/// Called by `PlentyWorker.run`: hands the job to the app.
// The name Android's JNI looks for. Reviewed (docs/SHELL.md "PlentyWorker.run"): takes only what JNI gives it, catches
// nothing it can't, and never panics (outside input never crashes).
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
    let Ok(dir) = files_dir(&mut env, &context) else {
        return JNI_FALSE;
    };
    // SAFETY (reviewed): the app's stub defines this function with exactly this signature.
    let ok = unsafe { plenty_background_job(&job, std::path::Path::new(&dir)) };
    if ok {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}
