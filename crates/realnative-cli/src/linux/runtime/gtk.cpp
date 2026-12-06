#include "widgets.h"

#include <gtk/gtk.h>
#include <unordered_map>
#include <vector>

namespace {

struct Window {
    const char *title;
    void *context;
    Draw draw;
    Dispatch dispatch;
    GtkWindow *window = nullptr;
    guint redraw = 0;
    std::unordered_map<std::string, GtkWidget *> widgets{};
    std::unordered_map<std::string, std::pair<std::string, std::string>> inputs{};
    GtkCssProvider *styles = nullptr;
    std::string css{};
    unsigned serial = 0;
};

struct ScrollPosition {
    GtkScrolledWindow *widget;
    double x, y;
};

struct ScrollRestore {
    std::vector<ScrollPosition> positions;
    bool allocated = false;
};

struct Stack {
    bool row;
    Alignment align;
    GtkWidget *tail = nullptr;
};

GtkAlign alignment(Alignment align) {
    switch (align) {
    case Start: return GTK_ALIGN_START;
    case Center: return GTK_ALIGN_CENTER;
    case End: return GTK_ALIGN_END;
    default: return GTK_ALIGN_FILL;
    }
}

GtkWidget *spacer(GtkBox *box, bool row) {
    auto *space = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 0);
    gtk_widget_set_hexpand(space, row);
    gtk_widget_set_vexpand(space, !row);
    gtk_box_append(box, space);
    return space;
}

void draw(Window &host) {
    std::string focused;
    int cursor = -1, anchor = -1;
    for (auto *w = gtk_window_get_focus(host.window); w; w = gtk_widget_get_parent(w)) {
        auto *key = static_cast<const char *>(g_object_get_data(G_OBJECT(w), "rn-key"));
        if (!key) continue;
        focused = key;
        if (GTK_IS_ENTRY(w)) {
            auto *edit = GTK_EDITABLE(w);
            cursor = gtk_editable_get_position(edit);
            int start, end;
            anchor = gtk_editable_get_selection_bounds(edit, &start, &end)
                ? (cursor == start ? end : start) : cursor;
        }
        break;
    }
    std::unordered_map<std::string, std::pair<double, double>> offsets;
    for (const auto &[key, widget] : host.widgets) {
        if (GTK_IS_ENTRY(widget)) {
            auto *model = static_cast<const char *>(g_object_get_data(G_OBJECT(widget), "rn-input-value"));
            host.inputs.emplace(key, std::make_pair(model, gtk_editable_get_text(GTK_EDITABLE(widget))));
        }
        if (!GTK_IS_SCROLLED_WINDOW(widget)) continue;
        auto *scroll = GTK_SCROLLED_WINDOW(widget);
        offsets.emplace(key, std::make_pair(
            gtk_adjustment_get_value(gtk_scrolled_window_get_hadjustment(scroll)),
            gtk_adjustment_get_value(gtk_scrolled_window_get_vadjustment(scroll))));
    }
    host.widgets.clear();
    host.css.clear();
    host.serial = 0;
    GdkRGBA foreground;
#if GTK_CHECK_VERSION(4, 10, 0)
    gtk_widget_get_color(GTK_WIDGET(host.window), &foreground);
#else
    gtk_style_context_get_color(gtk_widget_get_style_context(GTK_WIDGET(host.window)), &foreground);
#endif
    const bool dark = 0.2126 * foreground.red + 0.7152 * foreground.green + 0.0722 * foreground.blue > 0.5;
    auto *root = GTK_WIDGET(host.draw(host.context, &host, dark));
    host.inputs.clear();
    if (!GTK_IS_SCROLLED_WINDOW(root) && !gtk_widget_compute_expand(root, GTK_ORIENTATION_VERTICAL)) {
        gtk_widget_set_valign(root, GTK_ALIGN_START);
    }
    gtk_window_set_child(host.window, root);
#if GTK_CHECK_VERSION(4, 12, 0)
    gtk_css_provider_load_from_string(host.styles, host.css.c_str());
#else
    gtk_css_provider_load_from_data(host.styles, host.css.c_str(), host.css.size());
#endif
    auto focus = host.widgets.find(focused);
    if (focus != host.widgets.end() && gtk_widget_is_sensitive(focus->second)) {
        gtk_widget_grab_focus(focus->second);
        if (cursor >= 0 && GTK_IS_ENTRY(focus->second)) {
            gtk_editable_select_region(GTK_EDITABLE(focus->second), anchor, cursor);
        }
    }
    auto *restore = new ScrollRestore;
    for (const auto &[key, position] : offsets) {
        auto found = host.widgets.find(key);
        if (found != host.widgets.end() && GTK_IS_SCROLLED_WINDOW(found->second)) {
            restore->positions.push_back({GTK_SCROLLED_WINDOW(found->second), position.first, position.second});
        }
    }
    if (restore->positions.empty()) {
        delete restore;
        return;
    }
    // The first frame allocates the replacement content and computes its scroll range.
    gtk_widget_add_tick_callback(root, [](GtkWidget *, GdkFrameClock *, gpointer data) -> gboolean {
        auto &restore = *static_cast<ScrollRestore *>(data);
        if (!restore.allocated) {
            restore.allocated = true;
            return G_SOURCE_CONTINUE;
        }
        for (const auto &position : restore.positions) {
            gtk_adjustment_set_value(gtk_scrolled_window_get_hadjustment(position.widget), position.x);
            gtk_adjustment_set_value(gtk_scrolled_window_get_vadjustment(position.widget), position.y);
        }
        return G_SOURCE_REMOVE;
    }, restore, [](gpointer data) { delete static_cast<ScrollRestore *>(data); });
}

void dispatch(Window &host, GObject *widget, const char *signal, const char *text = nullptr) {
    const auto action = GPOINTER_TO_INT(g_object_get_data(widget, signal));
    if (action && host.dispatch(host.context, action, text) && !host.redraw) {
        host.redraw = g_idle_add_full(G_PRIORITY_HIGH_IDLE, [](gpointer data) -> gboolean {
            auto &host = *static_cast<Window *>(data);
            host.redraw = 0;
            draw(host);
            return G_SOURCE_REMOVE;
        }, &host, nullptr);
    }
}

void style(Window &host, GtkWidget *widget, const Properties &props) {
    const auto &a = props.appearance;
    gtk_widget_set_size_request(widget, a.width, a.height);
    gtk_widget_set_margin_start(widget, a.margin_h);
    gtk_widget_set_margin_end(widget, a.margin_h);
    gtk_widget_set_margin_top(widget, a.margin_v);
    gtk_widget_set_margin_bottom(widget, a.margin_v);
    gtk_widget_set_opacity(widget, a.opacity);
    std::string css;
    if (a.padding_h || a.padding_v) {
        css += "padding:" + std::to_string(a.padding_v) + "px " + std::to_string(a.padding_h) + "px;";
    }
    if (a.background && props.kind != Progress) css += "background-color:" + color_css(a.background) + ";";
    if (a.foreground) css += "color:" + color_css(a.foreground) + ";";
    if (a.radius) css += "border-radius:" + std::to_string(a.radius) + "px;";
    if (a.font_size) css += "font-size:" + std::to_string(a.font_size) + "px;";
    if (a.font_weight) css += "font-weight:" + std::to_string(a.font_weight) + ";";
    if (!css.empty() || props.tint || props.kind == Progress) {
        auto selector = "rn-widget-" + std::to_string(++host.serial);
        gtk_widget_add_css_class(widget, selector.c_str());
        host.css += "." + selector + "{" + css + "}\n";
        if (props.kind == Progress) {
            if (a.height > 0) {
                host.css += "." + selector + " > trough, ." + selector + " > trough > progress{min-height:"
                    + std::to_string(a.height) + "px;}\n";
            }
            if (a.background) host.css += "." + selector + " > trough{background-color:" + color_css(a.background) + ";}\n";
            if (props.tint) host.css += "." + selector + " > trough > progress{background-color:" + color_css(props.tint) + ";}\n";
        } else if (props.kind == Spinner && props.tint) {
            host.css += "." + selector + "{color:" + color_css(props.tint) + ";}\n";
        }
    }
}

}  // namespace

extern "C" int32_t rn_run(const char *app_id, const char *title, void *context, Draw render, Dispatch dispatch) {
    gdk_set_allowed_backends("wayland");
    if (!gtk_init_check()) {
        g_printerr("RealNative GTK requires access to a Wayland display.\n");
        return 1;
    }
    auto *app = gtk_application_new(g_application_id_is_valid(app_id) ? app_id : nullptr,
        G_APPLICATION_NON_UNIQUE);
    Window host{title, context, render, dispatch};
    host.styles = gtk_css_provider_new();
    auto *display = gdk_display_get_default();
    gtk_style_context_add_provider_for_display(display, GTK_STYLE_PROVIDER(host.styles),
        GTK_STYLE_PROVIDER_PRIORITY_APPLICATION);
    g_signal_connect(app, "activate", G_CALLBACK(+[](GtkApplication *app, gpointer data) {
        auto &host = *static_cast<Window *>(data);
        if (!host.window) {
            host.window = GTK_WINDOW(gtk_application_window_new(app));
            g_object_ref(host.window);
            gtk_window_set_title(host.window, host.title);
            gtk_window_set_default_size(host.window, 480, 360);
            draw(host);
        }
        gtk_window_present(host.window);
    }), &host);
    const auto result = g_application_run(G_APPLICATION(app), 0, nullptr);
    if (host.redraw) g_source_remove(host.redraw);
    if (host.window) g_object_unref(host.window);
    gtk_style_context_remove_provider_for_display(display, GTK_STYLE_PROVIDER(host.styles));
    g_object_unref(host.styles);
    g_object_unref(app);
    return result;
}

extern "C" void *rn_widget(void *data, const Properties *props, const char *text,
                            const char *label, const char *test_id, const char *key, const char *placeholder) {
    auto &host = *static_cast<Window *>(data);
    GtkWidget *widget;
    switch (props->kind) {
    case Column:
    case Row: {
        const bool row = props->kind == Row;
        widget = gtk_box_new(row ? GTK_ORIENTATION_HORIZONTAL : GTK_ORIENTATION_VERTICAL, props->gap);
        auto *stack = new Stack{row, static_cast<Alignment>(props->align)};
        g_object_set_data_full(G_OBJECT(widget), "rn-stack", stack, [](gpointer data) {
            delete static_cast<Stack *>(data);
        });
        if (props->justify != MainStart) spacer(GTK_BOX(widget), row);
        if (props->justify == MainCenter) stack->tail = spacer(GTK_BOX(widget), row);
        break;
    }
    case Text:
        widget = gtk_label_new(text);
        gtk_label_set_xalign(GTK_LABEL(widget), gtk_widget_get_direction(widget) == GTK_TEXT_DIR_RTL ? 1.0f : 0.0f);
        gtk_label_set_wrap(GTK_LABEL(widget), TRUE);
        break;
    case Button:
        widget = gtk_button_new_with_label(text);
        break;
    case Pressable:
        widget = gtk_button_new();
        break;
    case Input: {
        widget = gtk_entry_new();
        auto *entry = GTK_ENTRY(widget);
        gtk_entry_set_max_length(entry, props->max_length);
        gtk_entry_set_visibility(entry, !props->secure);
        gtk_entry_set_placeholder_text(entry, placeholder);
        auto previous = host.inputs.find(key);
        const char *value = previous != host.inputs.end() && previous->second.first == text
            ? previous->second.second.c_str() : text;
        gtk_editable_set_text(GTK_EDITABLE(entry), value);
        g_object_set_data_full(G_OBJECT(entry), "rn-input-value", g_strdup(text), g_free);
        g_object_set_data(G_OBJECT(entry), "rn-submit", GINT_TO_POINTER(props->submit));
        if (props->action) g_signal_connect(entry, "changed", G_CALLBACK(+[](GtkEditable *edit, gpointer data) {
            dispatch(*static_cast<Window *>(data), G_OBJECT(edit), "rn-action", gtk_editable_get_text(edit));
        }), &host);
        if (props->submit) g_signal_connect(entry, "activate", G_CALLBACK(+[](GtkEntry *entry, gpointer data) {
            dispatch(*static_cast<Window *>(data), G_OBJECT(entry), "rn-submit");
        }), &host);
        break;
    }
    case Scroll: {
        widget = gtk_scrolled_window_new();
        const auto bar = props->indicators ? GTK_POLICY_AUTOMATIC : GTK_POLICY_EXTERNAL;
        gtk_scrolled_window_set_policy(GTK_SCROLLED_WINDOW(widget),
            props->horizontal ? bar : GTK_POLICY_NEVER, props->horizontal ? GTK_POLICY_NEVER : bar);
        break;
    }
    case Progress:
        widget = gtk_progress_bar_new();
        gtk_progress_bar_set_fraction(GTK_PROGRESS_BAR(widget), unit_fraction(props->fraction));
        break;
    case Spinner:
        widget = gtk_spinner_new();
        gtk_spinner_start(GTK_SPINNER(widget));
        break;
    default:
        widget = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 0);
        gtk_widget_set_visible(widget, FALSE);
        break;
    }
    if (*label) {
        gtk_accessible_update_property(GTK_ACCESSIBLE(widget), GTK_ACCESSIBLE_PROPERTY_LABEL, label, -1);
    }
    if (*test_id) gtk_widget_set_name(widget, test_id);
    if (*key) {
        host.widgets.emplace(key, widget);
        g_object_set_data_full(G_OBJECT(widget), "rn-key", g_strdup(key), g_free);
    }
    gtk_widget_set_sensitive(widget, props->enabled);
    g_object_set_data(G_OBJECT(widget), "rn-action", GINT_TO_POINTER(props->action));
    if (GTK_IS_BUTTON(widget) && props->action) g_signal_connect(widget, "clicked",
        G_CALLBACK(+[](GtkButton *button, gpointer data) {
            dispatch(*static_cast<Window *>(data), G_OBJECT(button), "rn-action");
        }), &host);
    style(host, widget, *props);
    return widget;
}

extern "C" void rn_add(void *parent, void *child, int32_t flex, int32_t align) {
    auto *widget = GTK_WIDGET(child);
    if (GTK_IS_SCROLLED_WINDOW(parent)) {
        gtk_scrolled_window_set_child(GTK_SCROLLED_WINDOW(parent), widget);
        return;
    }
    if (GTK_IS_BUTTON(parent)) {
        gtk_button_set_child(GTK_BUTTON(parent), widget);
        return;
    }
    auto *stack = static_cast<Stack *>(g_object_get_data(G_OBJECT(parent), "rn-stack"));
    const auto cross = alignment(align == Default ? stack->align : static_cast<Alignment>(align));
    if (stack->row) {
        gtk_widget_set_hexpand(widget, flex > 0);
        gtk_widget_set_valign(widget, cross);
    } else {
        gtk_widget_set_vexpand(widget, flex > 0);
        gtk_widget_set_halign(widget, cross);
    }
    if (stack->tail) {
        gtk_box_insert_child_after(GTK_BOX(parent), widget, gtk_widget_get_prev_sibling(stack->tail));
    } else {
        gtk_box_append(GTK_BOX(parent), widget);
    }
}

extern "C" void rn_title(void *host, const char *title) {
    gtk_window_set_title(static_cast<Window *>(host)->window, title);
}

extern "C" void rn_direction(void *host, int32_t rtl) {
    // The default applies to children created after the locale has been selected, too.
    const auto direction = rtl ? GTK_TEXT_DIR_RTL : GTK_TEXT_DIR_LTR;
    gtk_widget_set_default_direction(direction);
    gtk_widget_set_direction(GTK_WIDGET(static_cast<Window *>(host)->window), direction);
}
