//! Caps Lock, microphone and camera "in use" state. All three are polled: no permission is
//! needed, nothing has to be unregistered on stop (the task is simply aborted), and each
//! poll is a handful of cheap property reads.

/// Caps Lock state from the HID system flags (no Accessibility / Input Monitoring needed).
#[cfg(target_os = "macos")]
pub fn caps_on() -> bool {
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventSourceFlagsState(state: i32) -> u64;
    }
    const HID_SYSTEM_STATE: i32 = 1;
    const ALPHA_SHIFT: u64 = 0x0001_0000;
    unsafe { CGEventSourceFlagsState(HID_SYSTEM_STATE) & ALPHA_SHIFT != 0 }
}

#[cfg(target_os = "macos")]
mod ffi {
    use std::ffi::c_void;

    #[repr(C)]
    pub struct Addr {
        pub selector: u32,
        pub scope: u32,
        pub element: u32,
    }

    pub const fn fourcc(s: &[u8; 4]) -> u32 {
        ((s[0] as u32) << 24) | ((s[1] as u32) << 16) | ((s[2] as u32) << 8) | s[3] as u32
    }

    pub const SYSTEM_OBJECT: u32 = 1;
    pub const SCOPE_GLOBAL: u32 = fourcc(b"glob");
    pub const SCOPE_INPUT: u32 = fourcc(b"inpt");
    pub const ELEMENT_MAIN: u32 = 0;
    pub const DEVICES: u32 = fourcc(b"dev#");
    pub const RUNNING_SOMEWHERE: u32 = fourcc(b"gone");
    pub const DEFAULT_INPUT: u32 = fourcc(b"dIn ");
    pub const STREAMS: u32 = fourcc(b"stm#");
    /// macOS 14+: per-process audio objects.
    pub const PROCESS_LIST: u32 = fourcc(b"prs#");
    pub const PROCESS_RUNNING_INPUT: u32 = fourcc(b"piri");

    #[link(name = "CoreAudio", kind = "framework")]
    unsafe extern "C" {
        pub fn AudioObjectGetPropertyDataSize(id: u32, addr: *const Addr, qsize: u32, q: *const c_void, out: *mut u32) -> i32;
        pub fn AudioObjectGetPropertyData(id: u32, addr: *const Addr, qsize: u32, q: *const c_void, io: *mut u32, out: *mut c_void) -> i32;
    }
    #[link(name = "CoreMediaIO", kind = "framework")]
    unsafe extern "C" {
        pub fn CMIOObjectGetPropertyDataSize(id: u32, addr: *const Addr, qsize: u32, q: *const c_void, out: *mut u32) -> i32;
        pub fn CMIOObjectGetPropertyData(id: u32, addr: *const Addr, qsize: u32, q: *const c_void, size: u32, used: *mut u32, out: *mut c_void) -> i32;
    }

    pub fn addr(selector: u32, scope: u32) -> Addr {
        Addr { selector, scope, element: ELEMENT_MAIN }
    }

    /// Read an array of u32 object ids (`None` when the property is unsupported).
    pub fn audio_ids(obj: u32, a: &Addr) -> Option<Vec<u32>> {
        unsafe {
            let mut size = 0u32;
            if AudioObjectGetPropertyDataSize(obj, a, 0, std::ptr::null(), &mut size) != 0 {
                return None;
            }
            let mut v = vec![0u32; size as usize / 4];
            if AudioObjectGetPropertyData(obj, a, 0, std::ptr::null(), &mut size, v.as_mut_ptr().cast()) != 0 {
                return None;
            }
            v.truncate(size as usize / 4);
            Some(v)
        }
    }

    pub fn audio_u32(obj: u32, a: &Addr) -> Option<u32> {
        let mut v = 0u32;
        let mut size = 4u32;
        let r = unsafe { AudioObjectGetPropertyData(obj, a, 0, std::ptr::null(), &mut size, (&mut v as *mut u32).cast()) };
        (r == 0).then_some(v)
    }

    pub fn cmio_ids(obj: u32, a: &Addr) -> Option<Vec<u32>> {
        unsafe {
            let mut size = 0u32;
            if CMIOObjectGetPropertyDataSize(obj, a, 0, std::ptr::null(), &mut size) != 0 {
                return None;
            }
            let mut v = vec![0u32; size as usize / 4];
            let mut used = 0u32;
            if CMIOObjectGetPropertyData(obj, a, 0, std::ptr::null(), size, &mut used, v.as_mut_ptr().cast()) != 0 {
                return None;
            }
            v.truncate(used as usize / 4);
            Some(v)
        }
    }

    pub fn cmio_u32(obj: u32, a: &Addr) -> Option<u32> {
        let mut v = 0u32;
        let mut used = 0u32;
        let r = unsafe { CMIOObjectGetPropertyData(obj, a, 0, std::ptr::null(), 4, &mut used, (&mut v as *mut u32).cast()) };
        (r == 0).then_some(v)
    }
}

/// Some app is recording from a microphone.
#[cfg(target_os = "macos")]
pub fn mic_in_use() -> bool {
    use ffi::*;
    // Precise path (macOS 14+): any audio process with input running. A device-level check
    // would fire for AirPods while only playing music (one device for input + output).
    if let Some(procs) = audio_ids(SYSTEM_OBJECT, &addr(PROCESS_LIST, SCOPE_GLOBAL)) {
        return procs.iter().any(|p| audio_u32(*p, &addr(PROCESS_RUNNING_INPUT, SCOPE_GLOBAL)).unwrap_or(0) != 0);
    }
    // Fallback: default input device running somewhere, if it has input streams.
    let Some(dev) = audio_u32(SYSTEM_OBJECT, &addr(DEFAULT_INPUT, SCOPE_GLOBAL)).filter(|d| *d != 0) else { return false };
    let has_input = audio_ids(dev, &addr(STREAMS, SCOPE_INPUT)).is_some_and(|s| !s.is_empty());
    has_input && audio_u32(dev, &addr(RUNNING_SOMEWHERE, SCOPE_GLOBAL)).unwrap_or(0) != 0
}

/// Some app (possibly this one, see `MIRROR_ACTIVE`) is using a camera.
#[cfg(target_os = "macos")]
pub fn camera_in_use() -> bool {
    use ffi::*;
    let Some(devs) = cmio_ids(SYSTEM_OBJECT, &addr(DEVICES, SCOPE_GLOBAL)) else { return false };
    devs.iter().any(|d| cmio_u32(*d, &addr(RUNNING_SOMEWHERE, SCOPE_GLOBAL)).unwrap_or(0) != 0)
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    #[test]
    fn fourcc_matches_apple_constants() {
        assert_eq!(super::ffi::fourcc(b"glob"), 0x676c6f62);
        assert_eq!(super::ffi::fourcc(b"dev#"), 0x64657623);
    }

    #[test]
    fn probes_do_not_crash() {
        let t = std::time::Instant::now();
        let r = (super::caps_on(), super::mic_in_use(), super::camera_in_use());
        eprintln!("caps/mic/cam = {r:?} in {:?}", t.elapsed());
    }
}
