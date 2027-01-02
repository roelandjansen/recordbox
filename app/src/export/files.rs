//! What tells pictures and other files apart: a code of their contents (SHA-256), through the C library (`c/src/hash.h`).

use std::ffi::{c_char, c_void, CString};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

pub(crate) type Code = [u8; 32];

#[repr(C)]
#[derive(Clone)]
pub(crate) struct Hash {
    pub state: [u32; 8],
    pub len: u64,
    pub rest: [u8; 64],
}

extern "C" {
    fn hash_start(h: *mut Hash);
    fn hash_add(h: *mut Hash, data: *const c_void, len: usize);
    fn hash_end(h: *mut Hash, code: *mut u8);
    fn hash_file(path: *const c_char, code: *mut u8) -> bool;
}

#[allow(dead_code)] // c/tests/rustref only has files
impl Hash {
    pub fn new() -> Hash {
        let mut h = Hash { state: [0; 8], len: 0, rest: [0; 64] };
        // SAFETY: C only fills it in.
        unsafe { hash_start(&mut h) };
        h
    }

    pub fn add(&mut self, data: &[u8]) {
        // SAFETY: the bytes are only read, during the call.
        unsafe { hash_add(self, data.as_ptr().cast(), data.len()) }
    }

    pub fn end(mut self) -> Code {
        let mut code = [0; 32];
        // SAFETY: the code has 32 bytes.
        unsafe { hash_end(&mut self, code.as_mut_ptr()) };
        code
    }
}

pub(crate) fn sha256_file(p: &Path) -> std::io::Result<Code> {
    let path = CString::new(p.as_os_str().as_bytes())?;
    let mut code = [0; 32];
    // SAFETY: the path is there during the call, and the code has 32 bytes.
    if unsafe { hash_file(path.as_ptr(), code.as_mut_ptr()) } { Ok(code) } else { Err(std::io::Error::last_os_error()) }
}

pub(crate) fn hex(b: Code) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
