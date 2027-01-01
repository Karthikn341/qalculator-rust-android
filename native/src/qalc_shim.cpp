// Minimal C ABI shim around libqalculate's C++ Calculator, consumed by Rust.
// SPDX-License-Identifier: GPL-2.0-or-later

#include <algorithm>
#include <cstdlib>
#include <cstring>
#include <string>
#include <vector>

#include "libqalculate/qalculate.h"

typedef struct QalcOptions {
    int precision;
    int decimal_separator;      // 0 dot, 1 comma
    int angle_unit;             // 0 radians, 1 degrees, 2 gradians
    int multiplication_sign;    // 0 dot, 1 x, 2 asterisk, 3 altdot
    int division_sign;          // 0 division, 1 slash, 2 division_slash
    int abbreviate_names;
    int negative_exponents;
    int spacious_output;
    int approximation_mode;     // 0 exact, 1 try_exact, 2 approximate
    int numerical_display_mode; // 0 normal, 1 scientific, 2 engineering
    int number_fraction_format; // 0..6
    int use_denominator_prefix;
    int place_units_separately;
    int preserve_format;
    int exp_display;            // 0 power_of_10, 1 lowercase_e, 2 uppercase_e
    int interval_display;       // 0 concise, 1 interval, 2 plusminus, 3 midpoint, 4 relative, 5 significant_digits
    int digit_grouping;
} QalcOptions;

struct QalcEngine {
    Calculator *calc;
    Variable *ans;
    EvaluationOptions eo;
    PrintOptions po;
    QalcOptions options;
};

static char *dup_str(const std::string &s) {
    char *p = static_cast<char *>(std::malloc(s.size() + 1));
    if (!p) return nullptr;
    std::memcpy(p, s.c_str(), s.size() + 1);
    return p;
}

static void apply_options(QalcEngine *eng) {
    const QalcOptions &o = eng->options;
    int precision = o.precision;
    if (precision < 1) precision = 1;
    if (precision > 100) precision = 100;
    eng->calc->setPrecision(precision);

    if (o.decimal_separator == 1) eng->calc->useDecimalComma();
    else eng->calc->useDecimalPoint();

    ParseOptions parse_options = default_parse_options;
    parse_options.preserve_format = o.preserve_format != 0;
    switch (o.angle_unit) {
        case 1: parse_options.angle_unit = ANGLE_UNIT_DEGREES; break;
        case 2: parse_options.angle_unit = ANGLE_UNIT_GRADIANS; break;
        default: parse_options.angle_unit = ANGLE_UNIT_RADIANS; break;
    }
    parse_options.comma_as_separator = (o.decimal_separator == 0);
    parse_options.dot_as_separator = (o.decimal_separator == 1);

    EvaluationOptions eo = default_user_evaluation_options;
    eo.sync_units = true;
    switch (o.approximation_mode) {
        case 0: eo.approximation = APPROXIMATION_EXACT; break;
        case 2: eo.approximation = APPROXIMATION_APPROXIMATE; break;
        default: eo.approximation = APPROXIMATION_TRY_EXACT; break;
    }
    eo.parse_options = parse_options;
    eo.allow_complex = true;
    eng->eo = eo;

    PrintOptions po = default_print_options;
    po.use_unicode_signs = 1;
    po.spell_out_logical_operators = true;
    switch (o.exp_display) {
        case 1:
            po.lower_case_e = true;
#if QALCULATE_MAJOR_VERSION >= 5
            po.exp_display = EXP_LOWERCASE_E;
#endif
            break;
        case 2:
            po.lower_case_e = false;
#if QALCULATE_MAJOR_VERSION >= 5
            po.exp_display = EXP_UPPERCASE_E;
#endif
            break;
        default:
#if QALCULATE_MAJOR_VERSION >= 5
            po.exp_display = EXP_POWER_OF_10;
#endif
            break;
    }
    switch (o.interval_display) {
        case 1: po.interval_display = INTERVAL_DISPLAY_INTERVAL; break;
        case 2: po.interval_display = INTERVAL_DISPLAY_PLUSMINUS; break;
        case 3: po.interval_display = INTERVAL_DISPLAY_MIDPOINT; break;
        case 4: po.interval_display = INTERVAL_DISPLAY_RELATIVE; break;
        case 5: po.interval_display = INTERVAL_DISPLAY_SIGNIFICANT_DIGITS; break;
        default: po.interval_display = INTERVAL_DISPLAY_CONCISE; break;
    }
    po.negative_exponents = o.negative_exponents != 0;
    po.abbreviate_names = o.abbreviate_names != 0;
    po.spacious = o.spacious_output != 0;
    po.decimalpoint_sign = (o.decimal_separator == 1) ? "," : ".";
    po.digit_grouping = (o.digit_grouping != 0) ? DIGIT_GROUPING_STANDARD : DIGIT_GROUPING_NONE;
    switch (o.numerical_display_mode) {
        case 0: po.min_exp = -1; break;
        case 1: po.min_exp = 3; break;
        default: po.min_exp = -3; break;
    }
    switch (o.multiplication_sign) {
        case 0: po.multiplication_sign = MULTIPLICATION_SIGN_DOT; break;
        case 2: po.multiplication_sign = MULTIPLICATION_SIGN_ASTERISK; break;
        case 3: po.multiplication_sign = MULTIPLICATION_SIGN_ALTDOT; break;
        default: po.multiplication_sign = MULTIPLICATION_SIGN_X; break;
    }
    switch (o.division_sign) {
        case 1: po.division_sign = DIVISION_SIGN_SLASH; break;
        case 2: po.division_sign = DIVISION_SIGN_DIVISION_SLASH; break;
        default: po.division_sign = DIVISION_SIGN_DIVISION; break;
    }
    po.place_units_separately = o.place_units_separately != 0;
    po.use_denominator_prefix = o.use_denominator_prefix != 0;
    switch (o.number_fraction_format) {
        case 1: po.number_fraction_format = FRACTION_DECIMAL_EXACT; break;
        case 2: po.number_fraction_format = FRACTION_FRACTIONAL; break;
        case 3: po.number_fraction_format = FRACTION_COMBINED; break;
        case 4: po.number_fraction_format = FRACTION_PERCENT; break;
        case 5: po.number_fraction_format = FRACTION_PERMILLE; break;
        case 6: po.number_fraction_format = FRACTION_PERMYRIAD; break;
        default: po.number_fraction_format = FRACTION_DECIMAL; break;
    }
    eng->po = po;
}

static QalcOptions default_options() {
    QalcOptions o;
    o.precision = 12;
    o.decimal_separator = 0;
    o.angle_unit = 0;
    o.multiplication_sign = 1;
    o.division_sign = 0;
    o.abbreviate_names = 1;
    o.negative_exponents = 1;
    o.spacious_output = 1;
    o.approximation_mode = 1;
    o.numerical_display_mode = 2;
    o.number_fraction_format = 0;
    o.use_denominator_prefix = 0;
    o.place_units_separately = 1;
    o.preserve_format = 1;
    o.exp_display = 0;
    o.interval_display = 0;
    o.digit_grouping = 1;
    return o;
}

static std::string parse_and_print(Calculator *calc, const std::string &input,
                                   const ParseOptions &parse_options,
                                   const PrintOptions &print_options) {
    std::string out;
    size_t pos = 0;
    while (pos <= input.size()) {
        size_t next_to = input.find(" to ", pos);
        size_t next_where = input.find(" where ", pos);
        if (next_to == std::string::npos && next_where == std::string::npos) {
            std::string part = input.substr(pos);
            if (!part.empty()) {
                calc->clearMessages();
                MathStructure parsed = calc->parse(part, parse_options);
                out += calc->print(parsed, 2000, print_options, true, 1, TAG_TYPE_HTML);
            }
            break;
        }
        size_t next = std::string::npos;
        std::string connector;
        if (next_to != std::string::npos &&
            (next_where == std::string::npos || next_to < next_where)) {
            next = next_to;
            connector = " to ";
        } else {
            next = next_where;
            connector = " where ";
        }
        std::string part = input.substr(pos, next - pos);
        if (!part.empty()) {
            calc->clearMessages();
            MathStructure parsed = calc->parse(part, parse_options);
            out += calc->print(parsed, 2000, print_options, true, 1, TAG_TYPE_HTML);
        }
        out += connector;
        pos = next + connector.size();
        if (pos >= input.size()) break;
    }
    return out;
}

extern "C" {

void *qalc_engine_new(void) {
    auto *eng = new QalcEngine();
    eng->calc = new Calculator();
    eng->calc->loadGlobalDefinitions();
    eng->options = default_options();
    eng->ans = new KnownVariable(eng->calc->temporaryCategory(), "ans", "undefined");
    eng->calc->addVariable(eng->ans);
    apply_options(eng);
    return eng;
}

void qalc_engine_free(void *handle) {
    auto *eng = static_cast<QalcEngine *>(handle);
    if (!eng) return;
    delete eng->calc;
    delete eng;
}

void qalc_string_free(char *s) { std::free(s); }

const char *qalc_library_version(void) {
    static std::string v;
    if (v.empty()) {
        v = std::to_string(QALCULATE_MAJOR_VERSION) + "." +
            std::to_string(QALCULATE_MINOR_VERSION) + "." +
            std::to_string(QALCULATE_MICRO_VERSION);
    }
    return v.c_str();
}

void qalc_apply_options(void *handle, const QalcOptions *options) {
    auto *eng = static_cast<QalcEngine *>(handle);
    if (!eng || !options) return;
    eng->options = *options;
    apply_options(eng);
}

// Evaluate an expression. Output strings are malloc'd and freed with
// qalc_string_free. Returns 1 if an error-level message was produced.
int qalc_evaluate(void *handle, const char *expression,
                  char **out_parsed, char **out_result, char **out_messages) {
    if (out_parsed) *out_parsed = nullptr;
    if (out_result) *out_result = nullptr;
    if (out_messages) *out_messages = nullptr;
    auto *eng = static_cast<QalcEngine *>(handle);
    if (!eng || !expression) return 1;

    std::string input(expression);
    std::string unlocalized = eng->calc->unlocalizeExpression(input, eng->eo.parse_options);

    ParseOptions parse_options = eng->eo.parse_options;
    parse_options.preserve_format = true;
    PrintOptions parse_print = eng->po;
    parse_print.preserve_format = true;
    parse_print.negative_exponents = true;
    parse_print.abbreviate_names = false;
    parse_print.spacious = true;
    parse_print.improve_division_multipliers = false;
    parse_print.place_units_separately = false;

    std::string parsed = parse_and_print(eng->calc, unlocalized, parse_options, parse_print);

    eng->calc->clearMessages();
    std::string result = eng->calc->calculateAndPrint(
        unlocalized, 2000, eng->eo, eng->po,
        AUTOMATIC_FRACTION_OFF, AUTOMATIC_APPROXIMATION_OFF,
        nullptr, -1, nullptr, true, 1, TAG_TYPE_HTML);

    std::string messages;
    int is_error = 0;
    for (CalculatorMessage *m = eng->calc->message(); m != nullptr;
         m = eng->calc->nextMessage()) {
        if (m->type() == MESSAGE_ERROR) is_error = 1;
        if (!messages.empty()) messages += "\n";
        messages += m->message();
    }
    if (out_parsed) *out_parsed = dup_str(parsed);
    if (out_result) *out_result = dup_str(result);
    if (out_messages) *out_messages = dup_str(messages);
    return is_error;
}

void qalc_set_ans(void *handle, const char *expression) {
    auto *eng = static_cast<QalcEngine *>(handle);
    if (!eng || !expression) return;
    auto *ans = dynamic_cast<KnownVariable *>(eng->ans);
    if (!ans) return;
    eng->calc->clearMessages();
    MathStructure parsed = eng->calc->parse(std::string(expression), eng->eo.parse_options);
    ans->set(parsed);
}

static std::string clean_field(const std::string &s) {
    std::string out = s;
    for (char &c : out) {
        if (c == '\t' || c == '\n' || c == '\r') c = ' ';
    }
    return out;
}

// Returns newline-separated "title\tbefore\tafter" autocomplete entries.
int qalc_complete(void *handle, const char *prefix, char **out) {
    if (out) *out = nullptr;
    auto *eng = static_cast<QalcEngine *>(handle);
    if (!eng || !prefix) return 0;
    std::string p(prefix);
    if (p.empty()) return 0;
    std::vector<std::string> units;
    std::vector<std::string> functions;
    const size_t limit = 30;
    for (size_t i = 0; i < eng->calc->units.size() && units.size() < limit; ++i) {
        Unit *u = eng->calc->units[i];
        if (!u) continue;
        const std::string &name = u->name();
        if (name.rfind(p, 0) != 0) continue;
        std::string title = u->title(true);
        std::string before = u->print(false, true);
        units.push_back(clean_field(title) + "\t" + clean_field(before) + "\t");
    }
    for (size_t i = 0; i < eng->calc->functions.size() && functions.size() < limit; ++i) {
        MathFunction *f = eng->calc->functions[i];
        if (!f) continue;
        const std::string &name = f->name();
        if (name.rfind(p, 0) != 0) continue;
        std::string title = f->title(true);
        functions.push_back(clean_field(title) + "\t" + clean_field(name) + "(\t)");
    }
    std::string all;
    int count = 0;
    for (const auto &line : units) {
        if (count) all += "\n";
        all += line;
        ++count;
    }
    for (const auto &line : functions) {
        if (count) all += "\n";
        all += line;
        ++count;
    }
    if (out) *out = dup_str(all);
    return count;
}

} // extern "C"
