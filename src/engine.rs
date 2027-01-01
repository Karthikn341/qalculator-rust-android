//! Safe Rust wrapper around the C ABI shim that embeds libqalculate.

use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int, c_void};

extern "C" {
    fn qalc_engine_new() -> *mut c_void;
    fn qalc_engine_free(handle: *mut c_void);
    fn qalc_string_free(s: *mut c_char);
    fn qalc_library_version() -> *const c_char;
    fn qalc_set_precision(handle: *mut c_void, precision: c_int);
    fn qalc_set_decimal_comma(handle: *mut c_void, comma: c_int);
    fn qalc_set_angle_unit(handle: *mut c_void, unit: c_int);
    fn qalc_calculate(
        handle: *mut c_void,
        expression: *const c_char,
        out_result: *mut *mut c_char,
        out_messages: *mut *mut c_char,
    ) -> c_int;
}

/// Owns a libqalculate `Calculator` instance (via the C++ shim).
pub struct QalcEngine {
    handle: *mut c_void,
}

// The engine is only ever touched from the dedicated calculation thread.
unsafe impl Send for QalcEngine {}

#[derive(Clone, Debug, Default)]
pub struct CalcOutcome {
    pub result: String,
    pub messages: String,
    pub is_error: bool,
}

impl QalcEngine {
    pub fn new() -> Option<Self> {
        let handle = unsafe { qalc_engine_new() };
        if handle.is_null() {
            None
        } else {
            Some(Self { handle })
        }
    }

    pub fn library_version() -> String {
        unsafe {
            let p = qalc_library_version();
            if p.is_null() {
                String::from("unknown")
            } else {
                CStr::from_ptr(p).to_string_lossy().into_owned()
            }
        }
    }

    pub fn set_precision(&mut self, precision: i32) {
        unsafe { qalc_set_precision(self.handle, precision as c_int) }
    }

    pub fn set_decimal_comma(&mut self, comma: bool) {
        unsafe { qalc_set_decimal_comma(self.handle, comma as c_int) }
    }

    /// 0 = radians, 1 = degrees, 2 = gradians, other = library default.
    pub fn set_angle_unit(&mut self, unit: u8) {
        unsafe { qalc_set_angle_unit(self.handle, unit as c_int) }
    }

    pub fn calculate(&mut self, expression: &str) -> CalcOutcome {
        let c_expr = match CString::new(expression) {
            Ok(c) => c,
            Err(_) => {
                return CalcOutcome {
                    result: String::new(),
                    messages: String::from("Invalid input (contains a NUL byte)"),
                    is_error: true,
                }
            }
        };
        let mut res_ptr: *mut c_char = std::ptr::null_mut();
        let mut msg_ptr: *mut c_char = std::ptr::null_mut();
        let is_error = unsafe {
            qalc_calculate(self.handle, c_expr.as_ptr(), &mut res_ptr, &mut msg_ptr)
        } != 0;
        let result = unsafe { take_string(res_ptr) };
        let messages = unsafe { take_string(msg_ptr) };
        CalcOutcome {
            result,
            messages,
            is_error,
        }
    }
}

impl Drop for QalcEngine {
    fn drop(&mut self) {
        unsafe { qalc_engine_free(self.handle) }
    }
}

unsafe fn take_string(p: *mut c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    let s = CStr::from_ptr(p).to_string_lossy().into_owned();
    qalc_string_free(p);
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_arithmetic() {
        let mut engine = QalcEngine::new().expect("engine init");
        let out = engine.calculate("2 + 2");
        assert!(!out.is_error, "unexpected error: {}", out.messages);
        assert_eq!(out.result.trim(), "4");
    }

    #[test]
    fn symbolic_and_units() {
        let mut engine = QalcEngine::new().expect("engine init");
        let out = engine.calculate("5 km to m");
        assert!(!out.is_error, "unexpected error: {}", out.messages);
        assert!(out.result.contains("5000"), "got: {}", out.result);

        let out = engine.calculate("sin(pi / 2)");
        assert_eq!(out.result.trim(), "1");

        let out = engine.calculate("sqrt(144) + 3!");
        assert_eq!(out.result.trim(), "150");
    }

    #[test]
    fn syntax_error_reports_error() {
        let mut engine = QalcEngine::new().expect("engine init");
        let out = engine.calculate("2 + * 3");
        assert!(out.is_error || !out.messages.is_empty() || out.result.is_empty());
    }
}
