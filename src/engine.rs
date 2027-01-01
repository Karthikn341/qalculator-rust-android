//! Safe Rust wrapper around the C ABI shim that embeds libqalculate.

use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int, c_void};

use crate::settings::{
    AngleUnit, ApproximationMode, DecimalSeparator, DivisionSign, ExpDisplay, IntervalDisplay,
    MultiplicationSign, NumberFractionFormat, NumericalDisplayMode, Settings,
};

extern "C" {
    fn qalc_engine_new() -> *mut c_void;
    fn qalc_engine_free(handle: *mut c_void);
    fn qalc_string_free(s: *mut c_char);
    fn qalc_library_version() -> *const c_char;
    fn qalc_apply_options(handle: *mut c_void, options: *const QalcOptions);
    fn qalc_evaluate(
        handle: *mut c_void,
        expression: *const c_char,
        out_parsed: *mut *mut c_char,
        out_result: *mut *mut c_char,
        out_messages: *mut *mut c_char,
    ) -> c_int;
    fn qalc_set_ans(handle: *mut c_void, expression: *const c_char);
    fn qalc_complete(handle: *mut c_void, prefix: *const c_char, out: *mut *mut c_char) -> c_int;
}

/// Must mirror `QalcOptions` in `native/src/qalc_shim.cpp`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct QalcOptions {
    precision: c_int,
    decimal_separator: c_int,
    angle_unit: c_int,
    multiplication_sign: c_int,
    division_sign: c_int,
    abbreviate_names: c_int,
    negative_exponents: c_int,
    spacious_output: c_int,
    approximation_mode: c_int,
    numerical_display_mode: c_int,
    number_fraction_format: c_int,
    use_denominator_prefix: c_int,
    place_units_separately: c_int,
    preserve_format: c_int,
    exp_display: c_int,
    interval_display: c_int,
    digit_grouping: c_int,
}

impl QalcOptions {
    fn from_settings(settings: &Settings, precision: i32) -> Self {
        Self {
            precision: precision as c_int,
            decimal_separator: match settings.decimal_separator {
                DecimalSeparator::Dot => 0,
                DecimalSeparator::Comma => 1,
            },
            angle_unit: match settings.angle_unit {
                AngleUnit::Radians => 0,
                AngleUnit::Degrees => 1,
                AngleUnit::Gradians => 2,
            },
            multiplication_sign: match settings.multiplication_sign {
                MultiplicationSign::Dot => 0,
                MultiplicationSign::X => 1,
                MultiplicationSign::Asterisk => 2,
                MultiplicationSign::AltDot => 3,
            },
            division_sign: match settings.division_sign {
                DivisionSign::Division => 0,
                DivisionSign::Slash => 1,
                DivisionSign::DivisionSlash => 2,
            },
            abbreviate_names: settings.abbreviate_names as c_int,
            negative_exponents: settings.negative_exponents as c_int,
            spacious_output: settings.spacious_output as c_int,
            approximation_mode: match settings.approximation_mode {
                ApproximationMode::Exact => 0,
                ApproximationMode::TryExact => 1,
                ApproximationMode::Approximate => 2,
            },
            numerical_display_mode: match settings.numerical_display_mode {
                NumericalDisplayMode::Normal => 0,
                NumericalDisplayMode::Scientific => 1,
                NumericalDisplayMode::Engineering => 2,
            },
            number_fraction_format: match settings.number_fraction_format {
                NumberFractionFormat::FractionDecimal => 0,
                NumberFractionFormat::FractionDecimalExact => 1,
                NumberFractionFormat::FractionFractional => 2,
                NumberFractionFormat::FractionCombined => 3,
                NumberFractionFormat::FractionPercent => 4,
                NumberFractionFormat::FractionPermille => 5,
                NumberFractionFormat::FractionPermyriad => 6,
            },
            use_denominator_prefix: settings.use_denominator_prefix as c_int,
            place_units_separately: settings.place_units_separately as c_int,
            preserve_format: settings.preserve_format as c_int,
            exp_display: match settings.exp_display {
                ExpDisplay::PowerOf10 => 0,
                ExpDisplay::LowercaseE => 1,
                ExpDisplay::UppercaseE => 2,
            },
            interval_display: match settings.interval_display {
                IntervalDisplay::Concise => 0,
                IntervalDisplay::Interval => 1,
                IntervalDisplay::PlusMinus => 2,
                IntervalDisplay::Midpoint => 3,
                IntervalDisplay::Relative => 4,
                IntervalDisplay::SignificantDigits => 5,
            },
            digit_grouping: settings.digit_grouping as c_int,
        }
    }
}

/// Owns a libqalculate `Calculator` instance (via the C++ shim).
pub struct QalcEngine {
    handle: *mut c_void,
}

// The engine is only ever touched from the dedicated calculation thread.
unsafe impl Send for QalcEngine {}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CalcOutcome {
    pub parsed: String,
    pub result: String,
    pub messages: String,
    pub is_error: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CompletionItem {
    pub title: String,
    pub before: String,
    pub after: String,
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

    pub fn apply_settings(&mut self, settings: &Settings) {
        let options = QalcOptions::from_settings(settings, 12);
        unsafe { qalc_apply_options(self.handle, &options) }
    }

    pub fn evaluate(&mut self, expression: &str) -> CalcOutcome {
        let c_expr = match CString::new(expression) {
            Ok(c) => c,
            Err(_) => {
                return CalcOutcome {
                    result: String::new(),
                    messages: String::from("Invalid input (contains a NUL byte)"),
                    is_error: true,
                    ..Default::default()
                }
            }
        };
        let mut parsed_ptr: *mut c_char = std::ptr::null_mut();
        let mut res_ptr: *mut c_char = std::ptr::null_mut();
        let mut msg_ptr: *mut c_char = std::ptr::null_mut();
        let is_error = unsafe {
            qalc_evaluate(
                self.handle,
                c_expr.as_ptr(),
                &mut parsed_ptr,
                &mut res_ptr,
                &mut msg_ptr,
            )
        } != 0;
        CalcOutcome {
            parsed: unsafe { take_string(parsed_ptr) },
            result: unsafe { take_string(res_ptr) },
            messages: unsafe { take_string(msg_ptr) },
            is_error,
        }
    }

    pub fn set_ans(&mut self, expression: &str) {
        if let Ok(c_expr) = CString::new(expression) {
            unsafe { qalc_set_ans(self.handle, c_expr.as_ptr()) }
        }
    }

    pub fn complete(&mut self, prefix: &str) -> Vec<CompletionItem> {
        let Ok(c_prefix) = CString::new(prefix) else {
            return Vec::new();
        };
        let mut ptr: *mut c_char = std::ptr::null_mut();
        unsafe {
            qalc_complete(self.handle, c_prefix.as_ptr(), &mut ptr);
            let out = take_string(ptr);
            out.lines()
                .filter_map(|line| {
                    let mut parts = line.split('\t');
                    let title = parts.next()?.to_string();
                    let before = parts.next()?.to_string();
                    let after = parts.next().unwrap_or("").to_string();
                    Some(CompletionItem {
                        title,
                        before,
                        after,
                    })
                })
                .collect()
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
    use crate::html::html_to_plain;
    use std::sync::Mutex;

    // libqalculate's global initialization is not safe when several
    // Calculator instances are created concurrently.
    static ENGINE_LOCK: Mutex<()> = Mutex::new(());

    fn lock_engine() -> std::sync::MutexGuard<'static, ()> {
        ENGINE_LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[test]
    fn basic_arithmetic() {
        let _guard = lock_engine();
        let mut engine = QalcEngine::new().expect("engine init");
        engine.apply_settings(&Settings::default());
        let out = engine.evaluate("2 + 2");
        assert!(!out.is_error, "unexpected error: {}", out.messages);
        assert_eq!(html_to_plain(&out.result).trim(), "4");
    }

    #[test]
    fn symbolic_and_units() {
        let _guard = lock_engine();
        let mut engine = QalcEngine::new().expect("engine init");
        let mut settings = Settings::default();
        settings.numerical_display_mode = NumericalDisplayMode::Normal;
        engine.apply_settings(&settings);
        let out = engine.evaluate("5 km to m");
        assert!(!out.is_error, "unexpected error: {}", out.messages);
        assert!(html_to_plain(&out.result).contains("5000"), "got: {}", out.result);

        let out = engine.evaluate("sin(pi / 2)");
        assert_eq!(html_to_plain(&out.result).trim(), "1");

        let out = engine.evaluate("sqrt(144) + 3!");
        assert_eq!(html_to_plain(&out.result).trim(), "18");
    }

    #[test]
    fn syntax_error_reports_error() {
        let _guard = lock_engine();
        let mut engine = QalcEngine::new().expect("engine init");
        engine.apply_settings(&Settings::default());
        let out = engine.evaluate("2 + * 3");
        assert!(out.is_error || !out.messages.is_empty() || out.result.is_empty());
    }

    #[test]
    fn settings_change_output_format() {
        let _guard = lock_engine();
        let mut engine = QalcEngine::new().expect("engine init");
        let mut settings = Settings::default();
        settings.number_fraction_format = NumberFractionFormat::FractionFractional;
        engine.apply_settings(&settings);
        let out = engine.evaluate("1/3");
        let plain = html_to_plain(&out.result);
        assert!(plain.contains('/') || plain.contains('÷'), "got: {}", out.result);

        settings.decimal_separator = DecimalSeparator::Comma;
        settings.number_fraction_format = NumberFractionFormat::FractionDecimal;
        engine.apply_settings(&settings);
        let out = engine.evaluate("1,5");
        assert!(html_to_plain(&out.result).contains(','), "got: {}", out.result);
    }

    #[test]
    fn autocomplete_units_and_functions() {
        let _guard = lock_engine();
        let mut engine = QalcEngine::new().expect("engine init");
        engine.apply_settings(&Settings::default());
        let items = engine.complete("sq");
        assert!(items.iter().any(|i| i.before.starts_with("sqrt")), "items: {items:?}");
    }

    #[test]
    fn ans_variable_works() {
        let _guard = lock_engine();
        let mut engine = QalcEngine::new().expect("engine init");
        engine.apply_settings(&Settings::default());
        engine.set_ans("6*7");
        let out = engine.evaluate("ans + 1");
        assert_eq!(html_to_plain(&out.result).trim(), "43");
    }
}
