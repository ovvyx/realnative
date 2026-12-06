#pragma once

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <string>

enum Kind { Column, Row, Text, Button, Pressable, Empty, Input, Scroll, Progress, Spinner };
enum Alignment { Default, Start, Center, End, Stretch };
enum Justify { MainStart, MainCenter, MainEnd };

struct Appearance {
    int32_t width, height, padding_h, padding_v, margin_h, margin_v, radius;
    int32_t background, foreground, font_size, font_weight;
    double opacity;
};

struct Properties {
    int32_t kind, gap, align, justify, action, enabled;
    int32_t submit, max_length, secure, horizontal, indicators, tint;
    double fraction;
    Appearance appearance;
};

using Draw = void *(*)(void *context, void *host, int32_t dark);
using Dispatch = int32_t (*)(void *context, int32_t action, const char *text);

extern "C" {
int32_t rn_run(const char *app_id, const char *title, void *context, Draw draw, Dispatch dispatch);
void *rn_widget(void *host, const Properties *props, const char *text,
                const char *label, const char *test_id, const char *key, const char *placeholder);
void rn_add(void *parent, void *child, int32_t flex, int32_t align);
void rn_title(void *host, const char *title);
void rn_direction(void *host, int32_t rtl);
}

inline std::string color_css(uint32_t argb) {
    const auto alpha = argb >> 24;
    return "rgba(" + std::to_string((argb >> 16) & 255) + ","
        + std::to_string((argb >> 8) & 255) + "," + std::to_string(argb & 255) + ","
        + std::to_string((alpha ? alpha : 255) / 255.0) + ")";
}

inline double unit_fraction(double value) {
    return std::isnan(value) ? 0.0 : std::clamp(value, 0.0, 1.0);
}
