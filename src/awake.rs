//! Keeping the screen on while it is being played from, when no one may touch the computer for
//! a long time.

/// While one of these is kept, the computer neither switches the screen off nor goes to sleep
/// for want of input. A screen saver and the power button still work. Only Windows is asked;
/// elsewhere this does nothing.
///
/// Windows holds the request for the thread that made it, so keep it on that thread (the
/// window's).
#[must_use]
pub struct Awake {
    _this_thread: std::marker::PhantomData<*const ()>,
}

impl Awake {
    /// Asks for the screen to stay on until the value is dropped.
    pub fn new() -> Awake {
        #[cfg(windows)]
        {
            use windows_sys::Win32::System::Power::{ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED};
            ask(ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED);
        }
        Awake {
            _this_thread: std::marker::PhantomData,
        }
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        #[cfg(windows)]
        ask(0);
    }
}

/// What is needed from now until asked again (nothing, for 0).
#[cfg(windows)]
fn ask(needed: u32) {
    use windows_sys::Win32::System::Power::{ES_CONTINUOUS, SetThreadExecutionState};
    // SAFETY: takes flags only. A refusal (0) leaves the power settings in charge.
    unsafe {
        SetThreadExecutionState(ES_CONTINUOUS | needed);
    }
}
