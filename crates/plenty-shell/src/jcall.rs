//! Calling the shell's static Java methods with plain arguments (texts, switches, whole numbers), for the Talk
//! family's pieces (`telecom`, `texting`, `rows`). Any Java exception is an error, never a crash.

use jni::objects::{JObject, JString, JValue};

use crate::phone::{class, Phone};

/// One argument.
pub(crate) enum Arg<'s> {
    /// A `String`.
    S(&'s str),
    /// A `boolean`.
    B(bool),
    /// An `int`.
    I(i32),
}

/// What comes back.
pub(crate) enum Ret {
    /// `String`, or `None` for Java's null.
    S(Option<String>),
    /// `boolean`.
    B(bool),
    /// `int`.
    I(i32),
    /// `long`.
    J(i64),
    /// `void`.
    V,
}

/// Calls `class.method`, the app's context first when `context` is set, then `args`; `ret` is the return's JNI type
/// (`Ljava/lang/String;`, `Z`, `I`, `J`, `V`).
pub(crate) fn call(
    phone: &Phone,
    what: &str,
    cls: &str,
    method: &str,
    context: bool,
    args: &[Arg<'_>],
    ret: &str,
) -> Result<Ret, String> {
    let mut sig = String::from("(");
    if context {
        sig.push_str("Landroid/content/Context;");
    }
    for a in args {
        sig.push_str(match a {
            Arg::S(_) => "Ljava/lang/String;",
            Arg::B(_) => "Z",
            Arg::I(_) => "I",
        });
    }
    sig.push(')');
    sig.push_str(ret);
    phone.with(what, |env, c| {
        let k = class(env, c, cls)?;
        let mut held: Vec<JObject<'_>> = Vec::new();
        for a in args {
            if let Arg::S(s) = a {
                held.push(env.new_string(s)?.into());
            }
        }
        let mut jargs: Vec<JValue<'_, '_>> = Vec::new();
        if context {
            jargs.push(JValue::Object(c));
        }
        let mut strings = held.iter();
        for a in args {
            match a {
                Arg::S(_) => {
                    if let Some(o) = strings.next() {
                        jargs.push(JValue::Object(o));
                    }
                }
                Arg::B(b) => jargs.push(JValue::Bool(u8::from(*b))),
                Arg::I(i) => jargs.push(JValue::Int(*i)),
            }
        }
        let r = env.call_static_method(&k, method, &sig, &jargs)?;
        Ok(match ret {
            "Z" => Ret::B(r.z()?),
            "I" => Ret::I(r.i()?),
            "J" => Ret::J(r.j()?),
            "V" => Ret::V,
            _ => {
                let o = r.l()?;
                if o.is_null() {
                    Ret::S(None)
                } else {
                    let s: String = env.get_string(&JString::from(o))?.into();
                    Ret::S(Some(s))
                }
            }
        })
    })
}

/// A `String` method's answer (`None` for null or a failure).
pub(crate) fn text(
    phone: &Phone,
    cls: &str,
    method: &str,
    context: bool,
    args: &[Arg<'_>],
) -> Option<String> {
    match call(
        phone,
        method,
        cls,
        method,
        context,
        args,
        "Ljava/lang/String;",
    ) {
        Ok(Ret::S(s)) => s,
        _ => None,
    }
}

/// A `boolean` method's answer (false on a failure).
pub(crate) fn yes(phone: &Phone, cls: &str, method: &str, context: bool, args: &[Arg<'_>]) -> bool {
    matches!(
        call(phone, method, cls, method, context, args, "Z"),
        Ok(Ret::B(true))
    )
}

/// An `int` method's answer (`None` on a failure).
pub(crate) fn int(
    phone: &Phone,
    cls: &str,
    method: &str,
    context: bool,
    args: &[Arg<'_>],
) -> Option<i32> {
    match call(phone, method, cls, method, context, args, "I") {
        Ok(Ret::I(i)) => Some(i),
        _ => None,
    }
}

/// A `long` method's answer (`None` on a failure).
pub(crate) fn long(
    phone: &Phone,
    cls: &str,
    method: &str,
    context: bool,
    args: &[Arg<'_>],
) -> Option<i64> {
    match call(phone, method, cls, method, context, args, "J") {
        Ok(Ret::J(i)) => Some(i),
        _ => None,
    }
}

/// A `void` method (false on a failure).
pub(crate) fn run(phone: &Phone, cls: &str, method: &str, context: bool, args: &[Arg<'_>]) -> bool {
    matches!(
        call(phone, method, cls, method, context, args, "V"),
        Ok(Ret::V)
    )
}
