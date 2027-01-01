//! Panics that must not end the host: those of a light frame and of a broken audio file.

use std::cell::{Cell, RefCell};
use std::panic::{self, AssertUnwindSafe, PanicHookInfo};

thread_local! {
    /// Set while [`catch_panic`] runs. A panic there is caught; anywhere else it ends the host.
    static CATCHES_PANICS: Cell<bool> = const { Cell::new(false) };
    /// Message and place of the last caught panic, from the panic hook.
    static CAUGHT_PANIC: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// For the panic hook: whether the current panic will be caught.
pub(crate) fn catches_panics_here() -> bool {
    CATCHES_PANICS.get()
}

/// For the Log line.
pub(crate) fn note_caught_panic(info: &PanicHookInfo) {
    let message = info.payload_as_str().unwrap_or("a panic without a message");
    let noted = match info.location() {
        Some(location) => format!("{message} ({location})"),
        None => message.to_string(),
    };
    CAUGHT_PANIC.set(Some(noted));
}

/// Turns a panic in `compute` into its message. Free while nothing panics. What `compute` changes
/// may be left half done, so the caller must not use it as it is.
pub(crate) fn catch_panic<T>(compute: impl FnOnce() -> T) -> Result<T, String> {
    CATCHES_PANICS.set(true);
    let result = panic::catch_unwind(AssertUnwindSafe(compute));
    CATCHES_PANICS.set(false);
    result.map_err(|payload| {
        CAUGHT_PANIC.take().unwrap_or_else(|| {
            // Without the host's panic hook, as in tests, only the message is known.
            payload
                .downcast_ref::<&str>()
                .map(ToString::to_string)
                .or_else(|| payload.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "a panic without a message".to_string())
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_in_the_computation_comes_back_as_its_message_and_the_thread_goes_on() {
        assert_eq!(catch_panic(|| 7), Ok(7));
        let failed: Result<(), String> = catch_panic(|| panic!("index out of bounds"));
        assert_eq!(failed, Err("index out of bounds".to_string()));
        assert!(!catches_panics_here());
    }
}
