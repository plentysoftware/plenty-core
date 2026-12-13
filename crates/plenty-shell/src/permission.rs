//! Permissions (docs/SHELL.md "Permissions"): whether the app has one, and asking for it. Android shows its own
//! question; the app checks again when it's back in front (`has`), as the Kotlin `PlentyPermissions` does.

use jni::objects::{JObject, JValue};

use crate::phone::Phone;

/// Notifications, from Android 13.
pub const NOTIFICATIONS: &str = "android.permission.POST_NOTIFICATIONS";
/// The camera (scanning a code).
pub const CAMERA: &str = "android.permission.CAMERA";

/// Whether the app has `permission`.
pub fn has(phone: &Phone, permission: &str) -> bool {
    // before Android 13 notifications needed no asking: they're allowed
    if permission == NOTIFICATIONS && crate::phone::sdk(phone) < 33 {
        return true;
    }
    phone
        .with("the permission couldn't be checked", |env, c| {
            let p = env.new_string(permission)?;
            // PackageManager.PERMISSION_GRANTED
            Ok(env
                .call_method(
                    c,
                    "checkSelfPermission",
                    "(Ljava/lang/String;)I",
                    &[JValue::Object(&p)],
                )?
                .i()?
                == 0)
        })
        .unwrap_or(false)
}

/// Asks the person for `permissions` (Android shows its question over the app). Needs the app open.
pub fn ask(phone: &Phone, permissions: &[&str]) -> Result<(), String> {
    phone.with_screen("the permission couldn't be asked for", |env, activity| {
        let len = i32::try_from(permissions.len()).unwrap_or(0);
        let arr = env.new_object_array(len, "java/lang/String", JObject::null())?;
        for (i, p) in permissions.iter().enumerate() {
            let s = env.new_string(p)?;
            env.set_object_array_element(&arr, i32::try_from(i).unwrap_or(0), &s)?;
        }
        env.call_method(
            activity,
            "requestPermissions",
            "([Ljava/lang/String;I)V",
            &[JValue::Object(&arr), JValue::Int(1)],
        )?;
        Ok(())
    })
}
