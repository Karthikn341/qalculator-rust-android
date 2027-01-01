// Minimal C ABI shim around libqalculate's C++ Calculator, consumed by Rust.
// SPDX-License-Identifier: GPL-2.0-or-later

#include <cstdlib>
#include <cstring>
#include <string>
#include <vector>

#include "libqalculate/qalculate.h"

struct QalcEngine {
    Calculator *calc;
    EvaluationOptions eo;
    PrintOptions po;
    int precision;
};

static char *dup_str(const std::string &s) {
    char *p = static_cast<char *>(std::malloc(s.size() + 1));
    if (!p) return nullptr;
    std::memcpy(p, s.c_str(), s.size() + 1);
    return p;
}

extern "C" {

void *qalc_engine_new(void) {
    auto *eng = new QalcEngine();
    eng->calc = new Calculator();
    eng->calc->loadGlobalDefinitions();
    eng->precision = 12;
    eng->calc->setPrecision(eng->precision);
    eng->calc->useDecimalPoint();
    eng->eo = default_user_evaluation_options;
    eng->po = default_print_options;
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

void qalc_set_precision(void *handle, int precision) {
    auto *eng = static_cast<QalcEngine *>(handle);
    if (!eng || precision < 1) return;
    if (precision > 100) precision = 100;
    eng->precision = precision;
    eng->calc->setPrecision(precision);
}

void qalc_set_decimal_comma(void *handle, int comma) {
    auto *eng = static_cast<QalcEngine *>(handle);
    if (!eng) return;
    if (comma) eng->calc->useDecimalComma();
    else eng->calc->useDecimalPoint();
}

// 0 = radians, 1 = degrees, 2 = gradians
void qalc_set_angle_unit(void *handle, int unit) {
    auto *eng = static_cast<QalcEngine *>(handle);
    if (!eng) return;
    switch (unit) {
        case 0: eng->eo.parse_options.angle_unit = ANGLE_UNIT_RADIANS; break;
        case 1: eng->eo.parse_options.angle_unit = ANGLE_UNIT_DEGREES; break;
        case 2: eng->eo.parse_options.angle_unit = ANGLE_UNIT_GRADIANS; break;
        default: eng->eo.parse_options.angle_unit = ANGLE_UNIT_NONE; break;
    }
}

// Result is returned through out_result (malloc'd, free with qalc_string_free).
// Human-readable messages (warnings/errors) are returned through out_messages.
// Returns 1 if an error-level message was produced, 0 otherwise.
int qalc_calculate(void *handle, const char *expression,
                   char **out_result, char **out_messages) {
    if (out_result) *out_result = nullptr;
    if (out_messages) *out_messages = nullptr;
    auto *eng = static_cast<QalcEngine *>(handle);
    if (!eng || !expression) return 1;

    eng->calc->clearMessages();
    std::string input(expression);
    std::string unlocalized = eng->calc->unlocalizeExpression(input, eng->eo.parse_options);
    std::string result = eng->calc->calculateAndPrint(
        unlocalized, 5000, eng->eo, eng->po,
        AUTOMATIC_FRACTION_OFF, AUTOMATIC_APPROXIMATION_OFF);

    std::string messages;
    int is_error = 0;
    for (CalculatorMessage *m = eng->calc->message(); m != nullptr;
         m = eng->calc->nextMessage()) {
        if (m->type() == MESSAGE_ERROR) is_error = 1;
        if (!messages.empty()) messages += "\n";
        messages += m->message();
    }
    if (out_result) *out_result = dup_str(result);
    if (out_messages) *out_messages = dup_str(messages);
    return is_error;
}

} // extern "C"
