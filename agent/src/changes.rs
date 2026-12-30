//! Asks the operating system what changed, so most backups need no full scan.
//!
//! This only gives a list when it is sure the list is whole. Any doubt means scan.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// A point in the system's change history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Marker {
    event: u64,
    /// Identifies each source's history, which the system can discard and restart.
    histories: Vec<String>,
}

/// Something happened to a path. The system merges events, so these can overstate, not understate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    pub path: PathBuf,
    /// Moved here, or away from here.
    pub renamed: bool,
    pub created: bool,
    /// Only permissions, tags, or similar changed.
    pub metadata_only: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Changes {
    Edits(Vec<Edit>),
    /// The history is missing or incomplete.
    Unknown,
}

#[cfg(target_os = "macos")]
pub use macos::{marker, since};

#[cfg(not(target_os = "macos"))]
pub fn marker(_sources: &[PathBuf]) -> Option<Marker> {
    None
}

#[cfg(not(target_os = "macos"))]
pub fn since(_sources: &[PathBuf], _marker: &Marker) -> Changes {
    Changes::Unknown
}

#[cfg(target_os = "macos")]
mod macos {
    use super::{Changes, Edit, Marker};
    use core_foundation::array::{CFArray, CFArrayRef};
    use core_foundation::base::{CFRelease, CFTypeRef, TCFType};
    use core_foundation::string::{CFString, CFStringRef};
    use std::collections::HashMap;
    use std::ffi::{CStr, OsStr, c_char, c_void};
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::MetadataExt;
    use std::path::PathBuf;
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::time::{Duration, Instant};

    /// How long to wait for the history before giving up and scanning.
    const TIMEOUT: Duration = Duration::from_secs(20);
    /// Edits reach the history a few milliseconds late. One that still slips past is seen
    /// next time, because the marker only moves when a backup runs.
    const SETTLE: Duration = Duration::from_millis(500);
    /// With this many changes a scan is needed anyway.
    const MAX_PATHS: usize = 100_000;

    const CREATE_NO_DEFER: u32 = 0x02;
    const CREATE_WATCH_ROOT: u32 = 0x04;
    const CREATE_FILE_EVENTS: u32 = 0x10;
    const HISTORY_DONE: u32 = 0x10;
    /// Must scan subfolders, dropped events, wrapped ids, source moved, volume mounted or unmounted.
    const UNSURE: u32 = 0x01 | 0x02 | 0x04 | 0x08 | 0x20 | 0x40 | 0x80;

    const CREATED: u32 = 0x100;
    const REMOVED: u32 = 0x200;
    const RENAMED: u32 = 0x800;
    const MODIFIED: u32 = 0x1000;
    const CLONED: u32 = 0x40_0000;

    #[repr(C)]
    struct Context {
        version: isize,
        info: *mut c_void,
        retain: *const c_void,
        release: *const c_void,
        describe: *const c_void,
    }

    type Callback = extern "C" fn(*const c_void, *mut c_void, usize, *const *const c_char, *const u32, *const u64);

    #[link(name = "CoreServices", kind = "framework")]
    unsafe extern "C" {
        fn FSEventsGetCurrentEventId() -> u64;
        fn FSEventsCopyUUIDForDevice(device: i32) -> CFTypeRef;
        fn CFUUIDCreateString(allocator: CFTypeRef, uuid: CFTypeRef) -> CFStringRef;
        fn FSEventStreamCreate(
            allocator: CFTypeRef,
            callback: Callback,
            context: *const Context,
            paths: CFArrayRef,
            since: u64,
            latency: f64,
            flags: u32,
        ) -> *mut c_void;
        fn FSEventStreamSetDispatchQueue(stream: *mut c_void, queue: *mut c_void);
        fn FSEventStreamStart(stream: *mut c_void) -> u8;
        fn FSEventStreamStop(stream: *mut c_void);
        fn FSEventStreamInvalidate(stream: *mut c_void);
        fn FSEventStreamRelease(stream: *mut c_void);
        fn dispatch_queue_create(label: *const c_char, attributes: *const c_void) -> *mut c_void;
        fn dispatch_sync_f(queue: *mut c_void, context: *mut c_void, work: extern "C" fn(*mut c_void));
        fn dispatch_release(queue: *mut c_void);
    }

    enum Message {
        Path(PathBuf, u32),
        Done,
        Unsure,
    }

    extern "C" fn on_events(
        _stream: *const c_void,
        info: *mut c_void,
        count: usize,
        paths: *const *const c_char,
        flags: *const u32,
        _ids: *const u64,
    ) {
        // SAFETY: `info` is the sender owned by `since`, which outlives the stream, and
        // the system passes `count` valid paths and flags.
        let (sender, paths, flags) = unsafe {
            (
                &*(info as *const Sender<Message>),
                std::slice::from_raw_parts(paths, count),
                std::slice::from_raw_parts(flags, count),
            )
        };
        for (path, flags) in paths.iter().zip(flags) {
            let message = if flags & HISTORY_DONE != 0 {
                Message::Done
            } else if flags & UNSURE != 0 {
                Message::Unsure
            } else {
                // SAFETY: each path is a valid C string for the length of this call.
                Message::Path(PathBuf::from(OsStr::from_bytes(unsafe { CStr::from_ptr(*path) }.to_bytes())), *flags)
            };
            let _ = sender.send(message);
        }
    }

    extern "C" fn nothing(_: *mut c_void) {}

    fn history_id(source: &PathBuf) -> Option<String> {
        let device = std::fs::metadata(source).ok()?.dev();
        // SAFETY: both calls follow Core Foundation's create rule, and nulls are checked.
        unsafe {
            let uuid = FSEventsCopyUUIDForDevice(device as i32);
            if uuid.is_null() {
                return None;
            }
            let text = CFUUIDCreateString(std::ptr::null(), uuid);
            CFRelease(uuid);
            (!text.is_null()).then(|| CFString::wrap_under_create_rule(text).to_string())
        }
    }

    /// Marks this moment. Take it before a backup starts, so changes made during it are seen next time.
    pub fn marker(sources: &[PathBuf]) -> Option<Marker> {
        let histories = sources.iter().map(history_id).collect::<Option<Vec<_>>>()?;
        // SAFETY: takes no arguments and has no preconditions.
        Some(Marker { event: unsafe { FSEventsGetCurrentEventId() }, histories })
    }

    /// What changed under `sources` since the marker.
    pub fn since(sources: &[PathBuf], from: &Marker) -> Changes {
        std::thread::sleep(SETTLE);
        let Some(now) = marker(sources) else { return Changes::Unknown };
        if now.histories != from.histories || now.event < from.event {
            return Changes::Unknown;
        }
        let Some(paths) = sources.iter().map(|p| p.to_str().map(CFString::new)).collect::<Option<Vec<_>>>() else {
            return Changes::Unknown;
        };
        let paths = CFArray::from_CFTypes(&paths);
        let (sender, receiver) = channel::<Message>();
        let sender = Box::new(sender);
        let context = Context {
            version: 0,
            info: &*sender as *const Sender<Message> as *mut c_void,
            retain: std::ptr::null(),
            release: std::ptr::null(),
            describe: std::ptr::null(),
        };
        // SAFETY: `context` is copied by the call; `sender` and `paths` outlive the stream.
        // The stream is stopped, and its queue drained, before `sender` is dropped.
        unsafe {
            let queue = dispatch_queue_create(c"fernback.changes".as_ptr(), std::ptr::null());
            let flags = CREATE_NO_DEFER | CREATE_WATCH_ROOT | CREATE_FILE_EVENTS;
            let stream = FSEventStreamCreate(
                std::ptr::null(),
                on_events,
                &context,
                paths.as_concrete_TypeRef(),
                from.event,
                0.0,
                flags,
            );
            if stream.is_null() {
                dispatch_release(queue);
                return Changes::Unknown;
            }
            FSEventStreamSetDispatchQueue(stream, queue);
            let started = FSEventStreamStart(stream) != 0;
            let result = if started { collect(&receiver) } else { Changes::Unknown };
            if started {
                FSEventStreamStop(stream);
            }
            FSEventStreamInvalidate(stream);
            dispatch_sync_f(queue, std::ptr::null_mut(), nothing);
            FSEventStreamRelease(stream);
            dispatch_release(queue);
            result
        }
    }

    fn collect(receiver: &Receiver<Message>) -> Changes {
        let deadline = Instant::now() + TIMEOUT;
        let mut paths = HashMap::<PathBuf, u32>::new();
        loop {
            match receiver.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                Ok(Message::Path(path, flags)) if paths.len() < MAX_PATHS => *paths.entry(path).or_default() |= flags,
                Ok(Message::Done) => break,
                _ => return Changes::Unknown,
            }
        }
        let edits = paths.into_iter().map(|(path, flags)| Edit {
            path,
            renamed: flags & RENAMED != 0,
            created: flags & (CREATED | CLONED) != 0,
            metadata_only: flags & (CREATED | REMOVED | RENAMED | MODIFIED | CLONED) == 0,
        });
        Changes::Edits(edits.collect())
    }
}
