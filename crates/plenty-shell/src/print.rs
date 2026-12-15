//! Printing (Plenty Notes' Print; Declan's yes, 14 December 2026): a PDF the app made in Rust (`plenty-pdf`) handed
//! to Android's print service through the shell's small `PlentyPrint`, which draws nothing itself. The person picks
//! a printer, or Save as PDF, on Android's own print screen.
//!
//! ```
//! use plenty_shell::print::job_name;
//! assert_eq!(job_name("Shopping / list"), "Shopping - list");
//! assert_eq!(job_name("  "), "Plenty");
//! ```

/// The words when the phone has no print service.
pub const NONE_HERE: &str = "Printing isn't available on this phone";

/// The print job's name from a title: one line, no slashes, at most 80 characters ("Plenty" when empty).
pub fn job_name(title: &str) -> String {
    let one: String = title
        .chars()
        .map(|c| {
            if c == '/' || c == '\\' {
                '-'
            } else if c.is_control() {
                ' '
            } else {
                c
            }
        })
        .collect();
    let cut: String = one
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(80)
        .collect();
    if cut.is_empty() {
        "Plenty".into()
    } else {
        cut
    }
}

#[cfg(target_os = "android")]
mod android {
    use jni::objects::JValue;

    use crate::phone::{class, Phone};

    const PRINT: &str = "org.plentysoftware.shell.PlentyPrint";

    /// Whether the phone has a print service.
    pub fn available(phone: &Phone) -> bool {
        phone
            .with_screen("printing couldn't be checked", |env, a| {
                let cls = class(env, a, PRINT)?;
                env.call_static_method(
                    &cls,
                    "available",
                    "(Landroid/content/Context;)Z",
                    &[JValue::Object(a)],
                )?
                .z()
            })
            .unwrap_or(false)
    }

    /// Opens Android's print screen for the PDF at `pdf` (a file of the app's own, kept until printing is done),
    /// named by [`super::job_name`]. An error with [`super::NONE_HERE`] when the phone has no print service.
    pub fn print(phone: &Phone, pdf: &std::path::Path, title: &str) -> Result<(), String> {
        let path = pdf.to_string_lossy().into_owned();
        let name = super::job_name(title);
        let started = phone.with_screen("the print screen couldn't be opened", |env, a| {
            let cls = class(env, a, PRINT)?;
            let (p, n) = (env.new_string(&path)?, env.new_string(&name)?);
            env.call_static_method(
                &cls,
                "print",
                "(Landroid/app/Activity;Ljava/lang/String;Ljava/lang/String;)Z",
                &[JValue::Object(a), JValue::Object(&p), JValue::Object(&n)],
            )?
            .z()
        })?;
        if started {
            Ok(())
        } else {
            Err(super::NONE_HERE.into())
        }
    }
}

#[cfg(target_os = "android")]
pub use android::{available, print};
