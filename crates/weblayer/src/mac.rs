use objc2::encode::Encode;
use objc2::runtime::{AnyClass, AnyObject, AnyProtocol, Bool, Imp, Sel};
use objc2::{class, ffi, msg_send, sel};
use std::ffi::CString;
use std::sync::atomic::{AtomicBool, Ordering};

static HANDLING: AtomicBool = AtomicBool::new(false);

extern "C-unwind" fn is_handling(_: &AnyObject, _: Sel) -> Bool {
    Bool::new(HANDLING.load(Ordering::Relaxed))
}

extern "C-unwind" fn set_handling(_: &AnyObject, _: Sel, handling: Bool) {
    HANDLING.store(handling.as_bool(), Ordering::Relaxed);
}

pub fn adopt_app() {
    let bool_enc = Bool::ENCODING.to_string();
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let cls = (*app).class() as *const AnyClass as *mut AnyClass;
        let get = CString::new(format!("{bool_enc}@:")).unwrap();
        let set = CString::new(format!("v@:{bool_enc}")).unwrap();
        ffi::class_addMethod(cls, sel!(isHandlingSendEvent), std::mem::transmute::<extern "C-unwind" fn(&AnyObject, Sel) -> Bool, Imp>(is_handling), get.as_ptr());
        ffi::class_addMethod(cls, sel!(setHandlingSendEvent:), std::mem::transmute::<extern "C-unwind" fn(&AnyObject, Sel, Bool), Imp>(set_handling), set.as_ptr());
        for name in [c"CrAppProtocol", c"CrAppControlProtocol", c"CefAppProtocol"] {
            let protocol = match AnyProtocol::get(name) {
                Some(p) => p as *const AnyProtocol,
                None => {
                    let p = ffi::objc_allocateProtocol(name.as_ptr());
                    if p.is_null() {
                        continue;
                    }
                    ffi::objc_registerProtocol(p);
                    p as *const AnyProtocol
                }
            };
            ffi::class_addProtocol(cls, protocol);
        }
    }
}
