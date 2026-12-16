//! Is this app genuine? (docs/SHELL.md "Signer"): the SHA-256 of each certificate the app is signed with, from
//! Android's package manager (`PlentySigner`). `plenty_privacy::genuine::verdict` decides.

/// The digests from the shell's hex, each 32 bytes (anything else left out).
///
/// ```
/// let d = plenty_shell::signer::from_hex(&["00".repeat(32), "zz".into()]);
/// assert_eq!(d, vec![[0u8; 32]]);
/// ```
pub fn from_hex(list: &[String]) -> Vec<[u8; 32]> {
    list.iter()
        .filter_map(|h| {
            if h.len() != 64 {
                return None;
            }
            let mut out = [0u8; 32];
            for (i, o) in out.iter_mut().enumerate() {
                *o = u8::from_str_radix(h.get(i * 2..i * 2 + 2)?, 16).ok()?;
            }
            Some(out)
        })
        .collect()
}

/// The app's signing certificates' digests (empty when Android won't say).
#[cfg(target_os = "android")]
pub fn digests(phone: &crate::phone::Phone) -> Vec<[u8; 32]> {
    use jni::objects::{JObjectArray, JString, JValue};
    let hex = phone
        .with("the app's signature couldn't be read", |env, c| {
            let cls = crate::phone::class(env, c, "org.plentysoftware.shell.PlentySigner")?;
            let arr = env
                .call_static_method(
                    &cls,
                    "digests",
                    "(Landroid/content/Context;)[Ljava/lang/String;",
                    &[JValue::Object(c)],
                )?
                .l()?;
            let mut out: Vec<String> = Vec::new();
            if arr.is_null() {
                return Ok(out);
            }
            let arr = JObjectArray::from(arr);
            for i in 0..env.get_array_length(&arr)? {
                let o = env.get_object_array_element(&arr, i)?;
                out.push(env.get_string(&JString::from(o))?.into());
            }
            Ok(out)
        })
        .unwrap_or_default();
    from_hex(&hex)
}
