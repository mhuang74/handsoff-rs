//! Session signals that tell the tray when a live event tap may have stopped
//! enforcing input: macOS screen-lock state and secure-input state.
//!
//! Neither call touches the event tap. A read failure is logged and reported
//! as "unlocked"/"not secure" (the absent-key/absent-dictionary case), so a
//! transient failure can never be mistaken for permission loss.

use core_foundation::base::TCFType;
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
use core_foundation::string::CFString;

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGSessionCopyCurrentDictionary() -> CFDictionaryRef;
}

#[link(name = "Carbon", kind = "framework")]
extern "C" {
    /// Carbon `Boolean` is an `unsigned char`, not a Rust `bool`.
    fn IsSecureEventInputEnabled() -> u8;
}

/// Private session-dictionary key: present as a `CFBoolean` while the login
/// window reports the screen as locked. Absent → the screen is unlocked.
const SCREEN_LOCKED_KEY: &str = "CGSSessionScreenIsLocked";

/// Parse the screen-locked flag out of a session dictionary. Split from the
/// `CGSessionCopyCurrentDictionary` call so the Boolean/missing-key branches
/// are unit-testable without a real screen lock.
fn screen_locked_from_session_dict(dict: &CFDictionary<CFString, CFBoolean>) -> bool {
    let key = CFString::new(SCREEN_LOCKED_KEY);
    dict.find(&key)
        .map(|value| bool::from(value.clone()))
        .unwrap_or(false)
}

/// Whether the current session's screen is locked.
///
/// Returns `false` when the session dictionary is unavailable (not a GUI
/// session) or when the key is absent — both mean "not locked".
pub fn screen_is_locked() -> bool {
    unsafe {
        let raw = CGSessionCopyCurrentDictionary();
        if raw.is_null() {
            log::warn!("[session] CGSessionCopyCurrentDictionary returned null; treating as unlocked");
            return false;
        }

        // Create rule: CGSessionCopyCurrentDictionary returns +1; the
        // CFDictionary wrapper releases it on drop.
        let dict: CFDictionary<CFString, CFBoolean> = CFDictionary::wrap_under_create_rule(raw);
        screen_locked_from_session_dict(&dict)
    }
}

/// Whether secure event input is currently active (password fields, login
/// window, some terminals). While active, a session event tap receives no
/// key events even though `CGEventTapIsEnabled` may still report `true`.
pub fn secure_input_enabled() -> bool {
    unsafe { IsSecureEventInputEnabled() != 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dict_with(value: Option<bool>) -> CFDictionary<CFString, CFBoolean> {
        match value {
            Some(locked) => CFDictionary::from_CFType_pairs(&[(
                CFString::new(SCREEN_LOCKED_KEY),
                CFBoolean::from(locked),
            )]),
            None => {
                let empty: [(CFString, CFBoolean); 0] = [];
                CFDictionary::from_CFType_pairs(&empty)
            }
        }
    }

    #[test]
    fn session_dict_boolean_true_means_locked() {
        assert!(screen_locked_from_session_dict(&dict_with(Some(true))));
    }

    #[test]
    fn session_dict_boolean_false_means_unlocked() {
        assert!(!screen_locked_from_session_dict(&dict_with(Some(false))));
    }

    #[test]
    fn session_dict_missing_key_means_unlocked() {
        assert!(!screen_locked_from_session_dict(&dict_with(None)));
    }
}
