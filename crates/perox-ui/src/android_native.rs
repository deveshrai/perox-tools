//! Android's own message boxes, toasts and notifications, through perox-ui's Java class
//! (`crates/perox-ui/java`, `dev.perox.ui.Native`), which PeroxIDE's packager adds to
//! every app's APK. The activity and the Java VM come from android-activity's
//! `AndroidApp`, which `include_ui!` hands to [`crate::android::set_activity`].
#![allow(unsafe_code)]

use jni::objects::{GlobalRef, JClass, JObject, JValue};
use jni::{JNIEnv, JavaVM};
use std::sync::OnceLock;

static CLASS: OnceLock<GlobalRef> = OnceLock::new();

/// Runs `f` with a JNI environment for this thread, the activity and the Java class.
fn with_native<R>(
    f: impl FnOnce(&mut JNIEnv, &JObject, &JClass) -> jni::errors::Result<R>,
) -> Result<R, String> {
    // The activity itself: a dialog needs one (ndk-context's object is the Application).
    let (vm, activity) = crate::android::activity().ok_or("the app wasn't started by perox_ui")?;
    // SAFETY: android-activity's VM and activity (a global reference) live as long as
    // the app.
    let vm = unsafe { JavaVM::from_raw(vm.cast()) }.map_err(|e| e.to_string())?;
    let mut env = vm.attach_current_thread().map_err(|e| e.to_string())?;
    let activity = unsafe { JObject::from_raw(activity.cast()) };
    let result = (|| {
        let class = match CLASS.get() {
            Some(c) => c.clone(),
            None => {
                // The app's own classes need the activity's class loader (this thread
                // isn't a Java one, so FindClass only sees the system's).
                let loader = env
                    .call_method(
                        &activity,
                        "getClassLoader",
                        "()Ljava/lang/ClassLoader;",
                        &[],
                    )?
                    .l()?;
                let name = env.new_string("dev.perox.ui.Native")?;
                let class = env
                    .call_method(
                        &loader,
                        "loadClass",
                        "(Ljava/lang/String;)Ljava/lang/Class;",
                        &[JValue::Object(&name)],
                    )?
                    .l()?;
                let global = env.new_global_ref(class)?;
                CLASS.get_or_init(|| global).clone()
            }
        };
        // SAFETY: the global reference holds a java.lang.Class.
        let class = unsafe { JClass::from_raw(class.as_obj().as_raw()) };
        f(&mut env, &activity, &class)
    })();
    result.map_err(|e| {
        if env.exception_check().unwrap_or(false) {
            let _ = env.exception_describe();
            let _ = env.exception_clear();
        }
        e.to_string()
    })
}

/// Shows a message box and waits for it: the index of the button (in `buttons`, which
/// are positive, negative, neutral), or `None` when it was dismissed.
///
/// The box is shown from a helper thread, and this (the app's main) thread answers the
/// input Android still sends to the app's window meanwhile: the key-ups after a
/// keyboard shortcut, for one. Unanswered for 5 s, Android says the app isn't responding.
pub fn message(title: &str, text: &str, buttons: &[String]) -> Result<Option<usize>, String> {
    use std::sync::mpsc::{RecvTimeoutError, channel};
    let (title, text, buttons) = (title.to_owned(), text.to_owned(), buttons.to_vec());
    let (tx, rx) = channel();
    std::thread::Builder::new()
        .name("message-box".into())
        .spawn(move || {
            let _ = tx.send(show_message(&title, &text, &buttons));
        })
        .map_err(|e| e.to_string())?;
    loop {
        match rx.recv_timeout(std::time::Duration::from_millis(20)) {
            Ok(answer) => return answer,
            Err(RecvTimeoutError::Timeout) => crate::android::answer_input(),
            Err(RecvTimeoutError::Disconnected) => {
                return Err("the message box stopped without an answer".into());
            }
        }
    }
}

/// Shows the message box and waits for the answer (on the calling thread).
fn show_message(title: &str, text: &str, buttons: &[String]) -> Result<Option<usize>, String> {
    with_native(|env, activity, class| {
        let title = env.new_string(title)?;
        let text = env.new_string(text)?;
        let labels =
            env.new_object_array(buttons.len() as i32, "java/lang/String", JObject::null())?;
        for (i, b) in buttons.iter().enumerate() {
            let s = env.new_string(b)?;
            env.set_object_array_element(&labels, i as i32, s)?;
        }
        let i = env
            .call_static_method(
                class,
                "message",
                "(Landroid/app/Activity;Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;)I",
                &[
                    JValue::Object(activity),
                    JValue::Object(&title),
                    JValue::Object(&text),
                    JValue::Object(&labels),
                ],
            )?
            .i()?;
        Ok(usize::try_from(i).ok())
    })
}

/// Android's own toast.
pub fn toast(text: &str, longer: bool) -> Result<(), String> {
    with_native(|env, activity, class| {
        let text = env.new_string(text)?;
        env.call_static_method(
            class,
            "toast",
            "(Landroid/app/Activity;Ljava/lang/String;Z)V",
            &[
                JValue::Object(activity),
                JValue::Object(&text),
                JValue::Bool(longer.into()),
            ],
        )?;
        Ok(())
    })
}

/// A notification in the shade. `false` when the user has turned them off.
pub fn notify(id: i32, title: &str, text: &str) -> Result<bool, String> {
    with_native(|env, activity, class| {
        let title = env.new_string(title)?;
        let text = env.new_string(text)?;
        let shown = env
            .call_static_method(
                class,
                "notify",
                "(Landroid/app/Activity;ILjava/lang/String;Ljava/lang/String;)Z",
                &[
                    JValue::Object(activity),
                    JValue::Int(id),
                    JValue::Object(&title),
                    JValue::Object(&text),
                ],
            )?
            .z()?;
        Ok(shown)
    })
}
