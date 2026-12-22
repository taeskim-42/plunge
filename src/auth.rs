use crate::cf::{self, Cf};
use crate::sys;
use block2::RcBlock;
use objc2::encode::{Encode, Encoding};
use objc2::msg_send;
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{AnyClass, AnyObject, Bool};
use std::ffi::c_void;
use std::sync::mpsc;
use std::time::{Duration, Instant};

#[link(name = "LocalAuthentication", kind = "framework")]
unsafe extern "C" {}

const DEVICE_OWNER_AUTHENTICATION: isize = 2;
const USE_ITEM: isize = 1;
const ANSWER_WAIT: Duration = Duration::from_secs(60);

#[repr(transparent)]
struct AccessControlRef(*const c_void);

unsafe impl Encode for AccessControlRef {
    const ENCODING: Encoding = Encoding::Pointer(&Encoding::Struct("__SecAccessControl", &[]));
}

pub fn owner(reason: &str) -> Result<Retained<AnyObject>, String> {
    evaluate(reason, None, ANSWER_WAIT)
}

pub fn item(reason: &str, access: &Cf, left: Duration) -> Result<Retained<AnyObject>, String> {
    evaluate(reason, Some(access), left.min(ANSWER_WAIT))
}

pub fn release(context: &AnyObject) {
    unsafe {
        let _: () = msg_send![context, invalidate];
    }
}

fn evaluate(
    reason: &str,
    access: Option<&Cf>,
    limit: Duration,
) -> Result<Retained<AnyObject>, String> {
    autoreleasepool(|_| {
        let class = AnyClass::get(c"LAContext").ok_or("LocalAuthentication is not available")?;
        let context: Retained<AnyObject> = unsafe { msg_send![class, new] };
        let reason = cf::string(reason);
        let reason_obj = reason.raw() as *const AnyObject;
        let (tx, rx) = mpsc::channel::<bool>();
        let reply = RcBlock::new(move |ok: Bool, _error: *mut AnyObject| {
            let _ = tx.send(ok.as_bool());
        });
        unsafe {
            match access {
                Some(access) => {
                    let access = AccessControlRef(access.raw());
                    let _: () = msg_send![&*context, evaluateAccessControl: access, operation: USE_ITEM, localizedReason: reason_obj, reply: &*reply];
                }
                None => {
                    let _: () = msg_send![&*context, evaluatePolicy: DEVICE_OWNER_AUTHENTICATION, localizedReason: reason_obj, reply: &*reply];
                }
            }
        }
        let start = Instant::now();
        let outcome = loop {
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(true) => break Ok(()),
                Ok(false) => {
                    break Err(
                        "the user did not confirm with Touch ID or the login password".to_string(),
                    );
                }
                Err(mpsc::RecvTimeoutError::Timeout) if sys::cancelled() => {
                    break Err("stopped by the user".into());
                }
                Err(mpsc::RecvTimeoutError::Timeout) if start.elapsed() > limit => {
                    break Err("no answer to the Touch ID request".into());
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    break Err("the Touch ID request failed".into());
                }
            }
        };
        match outcome {
            Ok(()) => {
                unsafe {
                    let _: () = msg_send![&*context, setInteractionNotAllowed: Bool::YES];
                }
                Ok(context)
            }
            Err(e) => {
                release(&context);
                Err(e)
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2::sel;

    #[test]
    fn access_control_argument_matches_the_runtime() {
        let class = AnyClass::get(c"LAContext").unwrap();
        let method = class
            .instance_method(sel!(evaluateAccessControl:operation:localizedReason:reply:))
            .unwrap();
        let text = |i: usize| {
            method
                .argument_type(i)
                .unwrap()
                .to_str()
                .unwrap()
                .to_string()
        };
        assert!(
            AccessControlRef::ENCODING.equivalent_to_str(&text(2)),
            "runtime says {}",
            text(2)
        );
        assert!(
            isize::ENCODING.equivalent_to_str(&text(3)),
            "runtime says {}",
            text(3)
        );
        assert!(
            class
                .instance_method(sel!(setInteractionNotAllowed:))
                .is_some()
        );
    }
}
