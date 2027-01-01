//! Calculation, parsing and printing settings ported from Qalculate! for Android.
// SPDX-License-Identifier: GPL-2.0-or-later

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DecimalSeparator {
    #[default]
    Dot,
    Comma,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AngleUnit {
    Degrees,
    #[default]
    Radians,
    Gradians,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MultiplicationSign {
    Dot,
    #[default]
    X,
    Asterisk,
    AltDot,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DivisionSign {
    #[default]
    Division,
    Slash,
    DivisionSlash,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ApproximationMode {
    Exact,
    #[default]
    TryExact,
    Approximate,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum NumericalDisplayMode {
    #[default]
    Normal,
    Scientific,
    Engineering,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum NumberFractionFormat {
    #[default]
    FractionDecimal,
    FractionDecimalExact,
    FractionFractional,
    FractionCombined,
    FractionPercent,
    FractionPermille,
    FractionPermyriad,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExpDisplay {
    #[default]
    PowerOf10,
    LowercaseE,
    UppercaseE,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum IntervalDisplay {
    #[default]
    Concise,
    Interval,
    PlusMinus,
    Midpoint,
    Relative,
    SignificantDigits,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub active_keypad_index: usize,
    pub decimal_separator: DecimalSeparator,
    pub angle_unit: AngleUnit,
    pub multiplication_sign: MultiplicationSign,
    pub division_sign: DivisionSign,
    pub abbreviate_names: bool,
    pub negative_exponents: bool,
    pub spacious_output: bool,
    pub approximation_mode: ApproximationMode,
    pub numerical_display_mode: NumericalDisplayMode,
    pub number_fraction_format: NumberFractionFormat,
    pub use_denominator_prefix: bool,
    pub place_units_separately: bool,
    pub preserve_format: bool,
    pub exp_display: ExpDisplay,
    pub interval_display: IntervalDisplay,
    pub digit_grouping: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            active_keypad_index: 0,
            decimal_separator: DecimalSeparator::Dot,
            angle_unit: AngleUnit::Radians,
            multiplication_sign: MultiplicationSign::X,
            division_sign: DivisionSign::Division,
            abbreviate_names: true,
            negative_exponents: true,
            spacious_output: true,
            approximation_mode: ApproximationMode::TryExact,
            numerical_display_mode: NumericalDisplayMode::Engineering,
            number_fraction_format: NumberFractionFormat::FractionDecimal,
            use_denominator_prefix: false,
            place_units_separately: true,
            preserve_format: true,
            exp_display: ExpDisplay::PowerOf10,
            interval_display: IntervalDisplay::Concise,
            digit_grouping: true,
        }
    }
}

impl Settings {
    pub fn division_sign_string(&self) -> &'static str {
        match self.division_sign {
            DivisionSign::Division => "÷",
            DivisionSign::DivisionSlash => "∕",
            DivisionSign::Slash => "/",
        }
    }

    pub fn multiplication_sign_string(&self) -> &'static str {
        match self.multiplication_sign {
            MultiplicationSign::Dot => "∙",
            MultiplicationSign::X => "×",
            MultiplicationSign::Asterisk => "*",
            MultiplicationSign::AltDot => ".",
        }
    }

    pub fn decimal_separator_string(&self) -> &'static str {
        match self.decimal_separator {
            DecimalSeparator::Dot => ".",
            DecimalSeparator::Comma => ",",
        }
    }

    pub fn angle_chip(&self) -> &'static str {
        match self.angle_unit {
            AngleUnit::Degrees => "DEG",
            AngleUnit::Radians => "RAD",
            AngleUnit::Gradians => "GRA",
        }
    }

    pub fn numerical_chip(&self) -> &'static str {
        match self.numerical_display_mode {
            NumericalDisplayMode::Normal => "NORM",
            NumericalDisplayMode::Scientific => "SCI",
            NumericalDisplayMode::Engineering => "ENG",
        }
    }

    pub fn fraction_chip(&self) -> &'static str {
        match self.number_fraction_format {
            NumberFractionFormat::FractionDecimal
            | NumberFractionFormat::FractionDecimalExact => "0.00",
            NumberFractionFormat::FractionFractional => "1/2",
            NumberFractionFormat::FractionCombined => "1+1/2",
            NumberFractionFormat::FractionPercent => "%",
            NumberFractionFormat::FractionPermille => "‰",
            NumberFractionFormat::FractionPermyriad => "‱",
        }
    }

    pub fn approximation_chip(&self) -> &'static str {
        match self.approximation_mode {
            ApproximationMode::Exact | ApproximationMode::TryExact => "EXACT",
            ApproximationMode::Approximate => "APPROX",
        }
    }
}
