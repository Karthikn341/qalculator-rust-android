//! Key library and keypad layouts ported from Qalculate! for Android.
// SPDX-License-Identifier: GPL-2.0-or-later

use crate::actions::CalculatorAction;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyRole {
    Operator,
    Number,
    System,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CalcKey {
    Default {
        click: CalculatorAction,
        long: Option<CalculatorAction>,
        role: KeyRole,
    },
    Selector {
        actions: Vec<CalculatorAction>,
        initial: usize,
        role: KeyRole,
    },
}

impl CalcKey {
    pub fn role(&self) -> KeyRole {
        match self {
            Self::Default { role, .. } | Self::Selector { role, .. } => *role,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeyId {
    Number0,
    Number1,
    Number2,
    Number3,
    Number4,
    Number5,
    Number6,
    Number7,
    Number8,
    Number9,
    FunctionLn,
    BracketOpen,
    BracketClose,
    OperatorPlus,
    OperatorMinus,
    OperatorMultiply,
    OperatorDivision,
    NumberDecimal,
    OperatorPower,
    OperatorSqrt,
    Underscore,
    OperatorEqual,
    NumberPi,
    Return,
    Backspace,
    ClearAll,
    FunctionIntegral,
    FunctionDifferential,
    FunctionSum,
    NumberInfinity,
    NumberImaginary,
    OperatorComplex,
    NumberPercent,
    VariableX,
    VariableY,
    VariableZ,
    OperatorE,
    FunctionSin,
    FunctionCos,
    FunctionTan,
    SiPrefix,
    VariableSelector,
    SiUnits,
}

fn default_key(
    click: CalculatorAction,
    long: Option<CalculatorAction>,
    role: KeyRole,
) -> CalcKey {
    CalcKey::Default { click, long, role }
}

fn digit_key(super_char: &str) -> Option<CalculatorAction> {
    Some(CalculatorAction::insert_text(
        &format!("x{super_char}"),
        super_char,
    ))
}

pub fn calc_key(id: KeyId) -> CalcKey {
    use CalculatorAction as A;
    use KeyRole::*;
    match id {
        KeyId::Number0 => default_key(A::insert_text("0", "0"), digit_key("⁰"), Number),
        KeyId::Number1 => default_key(A::insert_text("1", "1"), digit_key("¹"), Number),
        KeyId::Number2 => default_key(A::insert_text("2", "2"), digit_key("²"), Number),
        KeyId::Number3 => default_key(A::insert_text("3", "3"), digit_key("³"), Number),
        KeyId::Number4 => default_key(A::insert_text("4", "4"), digit_key("⁴"), Number),
        KeyId::Number5 => default_key(A::insert_text("5", "5"), digit_key("⁵"), Number),
        KeyId::Number6 => default_key(A::insert_text("6", "6"), digit_key("⁶"), Number),
        KeyId::Number7 => default_key(A::insert_text("7", "7"), digit_key("⁷"), Number),
        KeyId::Number8 => default_key(A::insert_text("8", "8"), digit_key("⁸"), Number),
        KeyId::Number9 => default_key(A::insert_text("9", "9"), digit_key("⁹"), Number),
        KeyId::FunctionLn => default_key(
            A::function("ln", "ln"),
            Some(A::function("log", "log")),
            Operator,
        ),
        KeyId::BracketOpen => default_key(
            A::insert_text("(", "("),
            Some(A::insert_text("[", "[")),
            Operator,
        ),
        KeyId::BracketClose => default_key(
            A::insert_text(")", ")"),
            Some(A::insert_text("]", "]")),
            Operator,
        ),
        KeyId::OperatorPlus => default_key(
            A::operator("+", "+"),
            None,
            Operator,
        ),
        KeyId::OperatorMinus => default_key(
            A::operator("−", "−"),
            None,
            Operator,
        ),
        KeyId::OperatorMultiply => default_key(A::InsertMultiplicationSymbol, None, Operator),
        KeyId::OperatorDivision => default_key(A::InsertDivisionSymbol, None, Operator),
        KeyId::NumberDecimal => default_key(
            A::InsertDecimalSymbol,
            Some(A::insert_text("␣", " ")),
            Number,
        ),
        KeyId::OperatorPower => default_key(
            A::operator("xʸ", "^"),
            None,
            Operator,
        ),
        KeyId::OperatorSqrt => default_key(
            A::function("√", "sqrt"),
            None,
            Operator,
        ),
        KeyId::Underscore => default_key(
            A::insert_text("_", "_"),
            Some(A::insert_text(";", ";")),
            Operator,
        ),
        KeyId::OperatorEqual => default_key(
            A::insert_text("=", "="),
            Some(A::insert_text(",", ",")),
            Operator,
        ),
        KeyId::NumberPi => default_key(
            A::insert_text("π", "π"),
            Some(A::insert_text("e", "e")),
            Operator,
        ),
        KeyId::Return => default_key(
            A::SubmitCalculation,
            Some(A::insert_text("ans", "ans")),
            System,
        ),
        KeyId::Backspace => default_key(A::DeleteChars(-1), None, System),
        KeyId::ClearAll => default_key(A::ClearAll, None, System),
        KeyId::FunctionIntegral => default_key(
            A::function("∫", "integral"),
            None,
            Operator,
        ),
        KeyId::FunctionDifferential => default_key(
            A::function("dx", "diff"),
            None,
            Operator,
        ),
        KeyId::FunctionSum => default_key(
            A::function("Σ", "sum"),
            Some(A::function("Π", "product")),
            Operator,
        ),
        KeyId::NumberInfinity => default_key(
            A::insert_text("∞", "∞"),
            Some(A::insert_text("!", "!")),
            Operator,
        ),
        KeyId::NumberImaginary => default_key(
            A::insert_text("i", "i"),
            Some(A::insert_text("∠", "∠")),
            Operator,
        ),
        KeyId::OperatorComplex => CalcKey::Selector {
            actions: vec![
                A::function("Abs.", "abs"),
                A::function("Arg.", "arg"),
                A::function("Real", "re"),
                A::function("Imag.", "im"),
                A::function("Conj.", "conj"),
            ],
            initial: 2,
            role: Operator,
        },
        KeyId::NumberPercent => default_key(
            A::operator("%", "%"),
            Some(A::operator("±", "±")),
            Operator,
        ),
        KeyId::VariableX => default_key(
            A::insert_text("X", "x"),
            Some(A::StoreAsVariable("x".to_string())),
            Operator,
        ),
        KeyId::VariableY => default_key(
            A::insert_text("Y", "y"),
            Some(A::StoreAsVariable("y".to_string())),
            Operator,
        ),
        KeyId::VariableZ => default_key(
            A::insert_text("Z", "z"),
            Some(A::StoreAsVariable("z".to_string())),
            Operator,
        ),
        KeyId::OperatorE => default_key(
            A::operator("E", "E"),
            None,
            Operator,
        ),
        KeyId::FunctionSin => default_key(
            A::function("sin", "sin"),
            Some(A::function("sin⁻¹", "asin")),
            Operator,
        ),
        KeyId::FunctionCos => default_key(
            A::function("cos", "cos"),
            Some(A::function("cos⁻¹", "acos")),
            Operator,
        ),
        KeyId::FunctionTan => default_key(
            A::function("tan", "tan"),
            Some(A::function("tan⁻¹", "atan")),
            Operator,
        ),
        KeyId::SiPrefix => CalcKey::Selector {
            actions: vec![
                A::operator("Giga", "G"),
                A::operator("Mega", "M"),
                A::operator("Kilo", "k"),
                A::operator("Milli", "m"),
                A::operator("Micro", "µ"),
                A::operator("Nano", "n"),
                A::operator("Pico", "p"),
            ],
            initial: 2,
            role: Operator,
        },
        KeyId::VariableSelector => CalcKey::Selector {
            actions: vec![
                A::insert_text("X", "x"),
                A::insert_text("Y", "y"),
                A::insert_text("Z", "z"),
            ],
            initial: 0,
            role: Operator,
        },
        KeyId::SiUnits => CalcKey::Selector {
            actions: vec![
                A::operator("Ampere", "A"),
                A::operator("Gram", "g"),
                A::operator("Joule", "J"),
                A::operator("Kelvin", "K"),
                A::operator("Liter", "l"),
                A::operator("Meter", "m"),
                A::operator("Newton", "N"),
                A::operator("Ohm", "Ω"),
                A::operator("Pascal", "Pa"),
                A::operator("Seconds", "s"),
                A::operator("Volt", "V"),
                A::operator("Watt", "W"),
            ],
            initial: 5,
            role: Operator,
        },
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyPositionSpec {
    pub row: usize,
    pub column: usize,
    pub row_span: usize,
    pub column_span: usize,
}

impl KeyPositionSpec {
    pub const fn new(row: usize, column: usize) -> Self {
        Self {
            row,
            column,
            row_span: 1,
            column_span: 1,
        }
    }

    pub const fn span(row: usize, column: usize, row_span: usize, column_span: usize) -> Self {
        Self {
            row,
            column,
            row_span,
            column_span,
        }
    }
}

#[derive(Clone, Debug)]
pub struct KeypadSection {
    pub rows: usize,
    pub cols: usize,
    pub keys: Vec<(KeyPositionSpec, KeyId)>,
    pub aspect_ratio: f32,
}

impl KeypadSection {
    fn from_keys(
        rows: usize,
        cols: usize,
        aspect_ratio: f32,
        keys: &[(KeyPositionSpec, KeyId)],
    ) -> Self {
        Self {
            rows,
            cols,
            keys: keys.to_vec(),
            aspect_ratio,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeypadIcon {
    Calculate,
    Science,
    Keyboard,
}

#[derive(Clone, Debug)]
pub struct KeypadDefinition {
    pub name: &'static str,
    pub icon: KeypadIcon,
    pub sections: Vec<KeypadSection>,
    pub ime_enabled: bool,
}

pub fn keypads() -> Vec<KeypadDefinition> {
    use KeyId::*;
    use KeyPositionSpec as P;

    let basic_extended = KeypadSection::from_keys(
        2,
        6,
        0.6,
        &[
            (P::new(0, 0), FunctionSin),
            (P::new(0, 1), FunctionCos),
            (P::new(0, 2), FunctionTan),
            (P::new(0, 3), FunctionLn),
            (P::new(0, 4), NumberPi),
            (P::new(0, 5), NumberPercent),
            (P::new(1, 0), VariableSelector),
            (P::new(1, 1), OperatorEqual),
            (P::new(1, 2), BracketOpen),
            (P::new(1, 3), BracketClose),
            (P::new(1, 4), OperatorPower),
            (P::new(1, 5), OperatorSqrt),
        ],
    );

    let basic_numpad = KeypadSection::from_keys(
        4,
        5,
        0.8,
        &[
            (P::new(0, 0), Number7),
            (P::new(0, 1), Number8),
            (P::new(0, 2), Number9),
            (P::new(0, 3), Backspace),
            (P::new(0, 4), ClearAll),
            (P::new(1, 0), Number4),
            (P::new(1, 1), Number5),
            (P::new(1, 2), Number6),
            (P::new(1, 3), OperatorMultiply),
            (P::new(1, 4), OperatorDivision),
            (P::new(2, 0), Number1),
            (P::new(2, 1), Number2),
            (P::new(2, 2), Number3),
            (P::new(2, 3), OperatorPlus),
            (P::new(2, 4), OperatorMinus),
            (P::new(3, 0), Number0),
            (P::new(3, 1), NumberDecimal),
            (P::new(3, 2), OperatorE),
            (P::span(3, 3, 1, 2), Return),
        ],
    );

    let primary = KeypadSection::from_keys(
        4,
        7,
        0.6,
        &[
            (P::new(0, 0), NumberPercent),
            (P::new(0, 1), NumberPi),
            (P::new(0, 2), Number7),
            (P::new(0, 3), Number8),
            (P::new(0, 4), Number9),
            (P::new(0, 5), Backspace),
            (P::new(0, 6), ClearAll),
            (P::new(1, 0), OperatorSqrt),
            (P::new(1, 1), OperatorPower),
            (P::new(1, 2), Number4),
            (P::new(1, 3), Number5),
            (P::new(1, 4), Number6),
            (P::new(1, 5), OperatorMultiply),
            (P::new(1, 6), OperatorDivision),
            (P::new(2, 0), BracketOpen),
            (P::new(2, 1), BracketClose),
            (P::new(2, 2), Number1),
            (P::new(2, 3), Number2),
            (P::new(2, 4), Number3),
            (P::new(2, 5), OperatorPlus),
            (P::new(2, 6), OperatorMinus),
            (P::new(3, 0), Underscore),
            (P::new(3, 1), OperatorEqual),
            (P::new(3, 2), Number0),
            (P::new(3, 3), NumberDecimal),
            (P::new(3, 4), OperatorE),
            (P::span(3, 5, 1, 2), Return),
        ],
    );

    let secondary = KeypadSection::from_keys(
        3,
        5,
        0.5,
        &[
            (P::new(0, 0), VariableX),
            (P::new(0, 1), VariableY),
            (P::new(0, 2), VariableZ),
            (P::new(0, 3), SiPrefix),
            (P::new(0, 4), SiUnits),
            (P::new(1, 0), FunctionIntegral),
            (P::new(1, 1), FunctionDifferential),
            (P::new(1, 2), FunctionSum),
            (P::new(1, 3), NumberImaginary),
            (P::new(1, 4), OperatorComplex),
            (P::new(2, 0), FunctionSin),
            (P::new(2, 1), FunctionCos),
            (P::new(2, 2), FunctionTan),
            (P::new(2, 3), FunctionLn),
            (P::new(2, 4), NumberInfinity),
        ],
    );

    let mut primary_08 = primary.clone();
    primary_08.aspect_ratio = 0.9;

    let mut secondary_05 = secondary.clone();
    secondary_05.aspect_ratio = 0.5;

    vec![
        KeypadDefinition {
            name: "Basic",
            icon: KeypadIcon::Calculate,
            sections: vec![basic_extended, basic_numpad],
            ime_enabled: false,
        },
        KeypadDefinition {
            name: "Advanced",
            icon: KeypadIcon::Science,
            sections: vec![secondary_05, primary_08],
            ime_enabled: false,
        },
        KeypadDefinition {
            name: "Keyboard",
            icon: KeypadIcon::Keyboard,
            sections: vec![primary],
            ime_enabled: true,
        },
    ]
}
