//! Current keyboard input source (Carbon TIS). TIS must be used on the main thread, so the
//! change notification is observed there and the value is read in the same callback.
//!
//! Limitation: EVKey / OpenKey / GoTiengViet are not TIS input sources (they switch VI/EN
//! internally), so only Apple's Vietnamese layouts and real IMK input methods are seen.

use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Source {
    pub id: String,
    pub name: String,
    pub label: String,
}

/// Short label for the notch ("VI", "EN", ...). Falls back to the localized name.
pub fn label_for(id: &str, name: &str) -> String {
    let l = id.to_ascii_lowercase();
    const VI: &[&str] = &["vietnamese", "telex", "vni", "unikey", "evkey", "openkey", "gotiengviet"];
    const TABLE: &[(&str, &str)] = &[
        ("japanese", "JA"),
        ("kotoeri", "JA"),
        ("korean", "KO"),
        ("pinyin", "ZH"),
        ("chinese", "ZH"),
        ("scim", "ZH"),
        ("tcim", "ZH"),
        ("french", "FR"),
        ("german", "DE"),
        ("spanish", "ES"),
        ("russian", "RU"),
        ("thai", "TH"),
    ];
    if VI.iter().any(|k| l.contains(k)) {
        return "VI".into();
    }
    if let Some((_, lab)) = TABLE.iter().find(|(k, _)| l.contains(k)) {
        return (*lab).into();
    }
    let layout = l.strip_prefix("com.apple.keylayout.").unwrap_or("");
    if ["abc", "us", "british", "australian", "canadian", "irish", "usinternational", "dvorak", "colemak"]
        .iter()
        .any(|k| layout.starts_with(k))
    {
        return "EN".into();
    }
    let short: String = name.chars().filter(|c| c.is_alphanumeric()).take(2).collect();
    if short.is_empty() { "?".into() } else { short.to_uppercase() }
}

#[cfg(target_os = "macos")]
pub mod sys {
    use super::{Source, label_for};
    use objc2_foundation::NSString;
    use std::cell::RefCell;
    use std::ffi::c_void;

    type CFTypeRef = *const c_void;

    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        fn TISCopyCurrentKeyboardInputSource() -> CFTypeRef;
        fn TISGetInputSourceProperty(src: CFTypeRef, key: CFTypeRef) -> CFTypeRef;
        static kTISPropertyInputSourceID: CFTypeRef;
        static kTISPropertyLocalizedName: CFTypeRef;
    }
    type Callback = extern "C" fn(center: CFTypeRef, observer: *const c_void, name: CFTypeRef, object: CFTypeRef, info: CFTypeRef);

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFRelease(cf: CFTypeRef);
        fn CFNotificationCenterGetDistributedCenter() -> CFTypeRef;
        fn CFNotificationCenterAddObserver(center: CFTypeRef, observer: *const c_void, cb: Callback, name: CFTypeRef, object: CFTypeRef, behavior: isize);
        fn CFNotificationCenterRemoveObserver(center: CFTypeRef, observer: *const c_void, name: CFTypeRef, object: CFTypeRef);
    }

    /// CFNotificationSuspensionBehaviorDeliverImmediately: the island app is almost never
    /// active, and NSApplication suspends (coalesces) distributed notifications while inactive.
    const DELIVER_IMMEDIATELY: isize = 4;
    /// Address used as the observer identity.
    static OBSERVER_ID: u8 = 0;

    const NOTE: &str = "com.apple.Carbon.TISNotifySelectedKeyboardInputSourceChanged";

    thread_local! {
        /// Change handler; only touched on the main thread (where CF delivers the callback).
        static HANDLER: RefCell<Option<Box<dyn Fn(Source)>>> = const { RefCell::new(None) };
    }

    unsafe fn cf_str(v: CFTypeRef) -> Option<String> {
        if v.is_null() {
            return None;
        }
        // CFStringRef is toll-free bridged to NSString.
        let s: &NSString = unsafe { &*(v as *const NSString) };
        Some(s.to_string())
    }

    /// Main thread only.
    pub fn current() -> Option<Source> {
        unsafe {
            let src = TISCopyCurrentKeyboardInputSource();
            if src.is_null() {
                return None;
            }
            let id = cf_str(TISGetInputSourceProperty(src, kTISPropertyInputSourceID)).unwrap_or_default();
            let name = cf_str(TISGetInputSourceProperty(src, kTISPropertyLocalizedName)).unwrap_or_default();
            CFRelease(src);
            let label = label_for(&id, &name);
            Some(Source { id, name, label })
        }
    }

    extern "C" fn on_change(_c: CFTypeRef, _o: *const c_void, _n: CFTypeRef, _obj: CFTypeRef, _i: CFTypeRef) {
        if let Some(s) = current() {
            HANDLER.with(|h| {
                if let Some(cb) = h.borrow().as_ref() {
                    cb(s);
                }
            });
        }
    }

    fn observer() -> *const c_void {
        &OBSERVER_ID as *const u8 as *const c_void
    }

    /// Main thread only. Calls `cb` with the new source on every change (on the main thread).
    pub fn observe(cb: impl Fn(Source) + 'static) {
        stop();
        HANDLER.with(|h| *h.borrow_mut() = Some(Box::new(cb)));
        let name = NSString::from_str(NOTE);
        unsafe {
            let center = CFNotificationCenterGetDistributedCenter();
            let name_ref = &*name as *const NSString as CFTypeRef;
            CFNotificationCenterAddObserver(center, observer(), on_change, name_ref, std::ptr::null(), DELIVER_IMMEDIATELY);
        }
    }

    /// Main thread only.
    pub fn stop() {
        if HANDLER.with(|h| h.borrow_mut().take()).is_some() {
            let name = NSString::from_str(NOTE);
            unsafe {
                let name_ref = &*name as *const NSString as CFTypeRef;
                CFNotificationCenterRemoveObserver(CFNotificationCenterGetDistributedCenter(), observer(), name_ref, std::ptr::null());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::label_for;

    #[test]
    fn labels() {
        assert_eq!(label_for("com.apple.keylayout.ABC", "ABC"), "EN");
        assert_eq!(label_for("com.apple.keylayout.US", "U.S."), "EN");
        assert_eq!(label_for("com.apple.inputmethod.VietnameseIM.VietnameseTelex", "Telex"), "VI");
        assert_eq!(label_for("com.apple.keylayout.Vietnamese", "Vietnamese"), "VI");
        assert_eq!(label_for("org.unikey.inputmethod.Unikey", "Unikey"), "VI");
        assert_eq!(label_for("com.apple.inputmethod.Kotoeri.RomajiTyping.Japanese", "Romaji"), "JA");
        assert_eq!(label_for("com.apple.inputmethod.SCIM.ITABC", "Pinyin - Simplified"), "ZH");
        assert_eq!(label_for("com.example.weird", "Hebrew"), "HE");
        assert_eq!(label_for("x", ""), "?");
    }
}
