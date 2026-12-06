use std::alloc::{alloc, dealloc, Layout};

static mut OUTPUT: Vec<u8> = Vec::new();

#[no_mangle]
pub extern "C" fn naga_alloc(size: usize) -> *mut u8 {
    unsafe { alloc(Layout::from_size_align(size.max(1), 4).unwrap()) }
}

#[no_mangle]
pub extern "C" fn naga_free(ptr: *mut u8, size: usize) {
    unsafe { dealloc(ptr, Layout::from_size_align(size.max(1), 4).unwrap()) }
}

fn translate(spv: &[u8]) -> Result<String, String> {
    let options = naga::front::spv::Options::default();
    let module = naga::front::spv::parse_u8_slice(spv, &options).map_err(|e| format!("spv-in: {e}"))?;
    let info = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty())
        .validate(&module)
        .map_err(|e| format!("validate: {e:?}"))?;
    naga::back::wgsl::write_string(&module, &info, naga::back::wgsl::WriterFlags::empty()).map_err(|e| format!("wgsl-out: {e}"))
}

#[no_mangle]
pub extern "C" fn naga_spv_to_wgsl(ptr: *const u8, len: usize) -> i32 {
    let spv = unsafe { std::slice::from_raw_parts(ptr, len) };
    let (ok, text) = match translate(spv) {
        Ok(s) => (1, s),
        Err(e) => (0, e),
    };
    unsafe {
        OUTPUT = text.into_bytes();
    }
    ok
}

#[no_mangle]
pub extern "C" fn naga_output_ptr() -> *const u8 {
    unsafe { (*std::ptr::addr_of!(OUTPUT)).as_ptr() }
}

#[no_mangle]
pub extern "C" fn naga_output_len() -> usize {
    unsafe { (*std::ptr::addr_of!(OUTPUT)).len() }
}
