#include "widgets.h"

#include <QApplication>
#include <QBoxLayout>
#include <QFont>
#include <QGraphicsOpacityEffect>
#include <QLabel>
#include <QLineEdit>
#include <QPalette>
#include <QProgressBar>
#include <QPushButton>
#include <QScrollArea>
#include <QScrollBar>
#include <QTimer>
#include <QWidget>
#include <algorithm>
#include <unordered_map>

namespace {

struct Window : QWidget {
    void *context;
    Draw render;
    Dispatch dispatch;
    QVBoxLayout *content;
    QWidget *root = nullptr;
    bool redraw = false;
    unsigned serial = 0;
    std::unordered_map<std::string, QWidget *> widgets;
    std::unordered_map<std::string, std::pair<QString, QString>> inputs;

    Window(void *context, Draw render, Dispatch dispatch)
        : context(context), render(render), dispatch(dispatch), content(new QVBoxLayout(this)) {
        content->setContentsMargins(0, 0, 0, 0);
        resize(480, 360);
    }

    void draw() {
        std::string focused;
        int cursor = -1, anchor = -1;
        for (auto *w = focusWidget(); w; w = w->parentWidget()) {
            focused = w->property("rnKey").toString().toStdString();
            if (focused.empty()) continue;
            if (auto *edit = qobject_cast<QLineEdit *>(w)) {
                cursor = edit->cursorPosition();
                const int start = edit->selectionStart();
                const int end = start + edit->selectedText().size();
                anchor = start < 0 ? cursor : (cursor == start ? end : start);
            }
            break;
        }
        std::unordered_map<std::string, QPoint> offsets;
        for (const auto &[key, widget] : widgets) {
            if (auto *edit = qobject_cast<QLineEdit *>(widget)) {
                inputs.emplace(key, std::make_pair(edit->property("rnInputValue").toString(), edit->text()));
            }
            if (auto *scroll = qobject_cast<QScrollArea *>(widget)) {
                offsets.emplace(key, QPoint(scroll->horizontalScrollBar()->value(), scroll->verticalScrollBar()->value()));
            }
        }
        widgets.clear();
        const bool dark = palette().color(QPalette::Window).lightness() < 128;
        auto *next = static_cast<QWidget *>(render(context, this, dark));
        inputs.clear();
        delete root;
        root = next;
        content->addWidget(root, 1);
        if (isVisible()) {
            root->show();
            content->activate();
        }
        auto focus = widgets.find(focused);
        if (focus != widgets.end() && focus->second->isEnabled()) {
            focus->second->setFocus();
            if (auto *edit = qobject_cast<QLineEdit *>(focus->second); edit && cursor >= 0) {
                const int length = edit->text().size();
                const int start = std::min(anchor, length);
                edit->setSelection(start, std::min(cursor, length) - start);
            }
        }
        for (const auto &[key, point] : offsets) {
            auto found = widgets.find(key);
            if (found == widgets.end()) continue;
            if (auto *scroll = qobject_cast<QScrollArea *>(found->second)) {
                scroll->horizontalScrollBar()->setValue(point.x());
                scroll->verticalScrollBar()->setValue(point.y());
            }
        }
    }

    void send(int32_t action, const char *text = nullptr) {
        if (action && dispatch(context, action, text) && !redraw) {
            redraw = true;
            QTimer::singleShot(0, this, [this] {
                redraw = false;
                draw();
            });
        }
    }
};

Qt::Alignment cross_alignment(Alignment align, bool row) {
    switch (align) {
    case Start: return row ? Qt::AlignTop : Qt::AlignLeading;
    case End: return row ? Qt::AlignBottom : Qt::AlignTrailing;
    case Center: return row ? Qt::AlignVCenter : Qt::AlignHCenter;
    default: return {};
    }
}

std::string color(uint32_t argb) {
    if (!(argb >> 24)) argb |= 0xff000000;
    return QColor::fromRgba(argb).name(QColor::HexArgb).toStdString();
}

void style(Window &host, QWidget *widget, const Properties &props) {
    const auto &a = props.appearance;
    widget->setMinimumSize(std::max(0, a.width), std::max(0, a.height));
    std::string css;
    if ((a.padding_h || a.padding_v) && !widget->layout()) {
        css += "padding:" + std::to_string(a.padding_v) + "px " + std::to_string(a.padding_h) + "px;";
    }
    if (a.background) css += "background-color:" + color(a.background) + ";";
    if (a.foreground) css += "color:" + color(a.foreground) + ";";
    if (a.radius) css += "border-radius:" + std::to_string(a.radius) + "px;";
    if (!css.empty()) {
        auto serial = QString::number(++host.serial);
        widget->setProperty("rnSurface", serial);
        widget->setAttribute(Qt::WA_StyledBackground);
        widget->setStyleSheet(QString("[rnSurface=\"%1\"]{%2}").arg(serial, QString::fromStdString(css)));
    }
    if (props.tint) {
        auto palette = widget->palette();
        palette.setColor(QPalette::Highlight, QColor(color(props.tint).c_str()));
        widget->setPalette(palette);
    }
    if (a.font_size || a.font_weight) {
        auto font = widget->font();
        if (a.font_size) font.setPixelSize(a.font_size);
        if (a.font_weight) font.setWeight(static_cast<QFont::Weight>(a.font_weight));
        widget->setFont(font);
    }
    if (a.opacity != 1.0) {
        auto *effect = new QGraphicsOpacityEffect(widget);
        effect->setOpacity(a.opacity);
        widget->setGraphicsEffect(effect);
    }
}

}  // namespace

extern "C" int32_t rn_run(const char *app_id, const char *title, void *context, Draw render, Dispatch dispatch) {
    // Give the Qt client an explicit QPA selection, even if the session defaults to X11.
    int argc = 3;
    char name[] = "realnative-app";
    char option[] = "-platform";
    char platform[] = "wayland";
    char *argv[] = {name, option, platform, nullptr};
    QApplication app(argc, argv);
    app.setDesktopFileName(QString::fromUtf8(app_id));
    app.setApplicationDisplayName(QString::fromUtf8(title));
    Window host(context, render, dispatch);
    host.setWindowTitle(QString::fromUtf8(title));
    host.draw();
    host.show();
    return app.exec();
}

extern "C" void *rn_widget(void *data, const Properties *props, const char *text,
                            const char *label, const char *test_id, const char *key, const char *placeholder) {
    auto &host = *static_cast<Window *>(data);
    QWidget *widget;
    switch (props->kind) {
    case Row:
    case Column: {
        widget = new QWidget();
        const bool row = props->kind == Row;
        auto *layout = new QBoxLayout(row ? QBoxLayout::LeftToRight : QBoxLayout::TopToBottom, widget);
        const auto &a = props->appearance;
        layout->setContentsMargins(a.padding_h, a.padding_v, a.padding_h, a.padding_v);
        layout->setSpacing(props->gap);
        if (props->justify != MainStart) layout->addStretch();
        if (props->justify != MainEnd) layout->addStretch();
        widget->setProperty("rnRow", row);
        widget->setProperty("rnAlign", props->align);
        widget->setProperty("rnTail", props->justify != MainEnd);
        widget->setProperty("rnStart", props->justify == MainStart);
        break;
    }
    case Text: {
        auto *text_widget = new QLabel(QString::fromUtf8(text));
        text_widget->setTextFormat(Qt::PlainText);
        text_widget->setWordWrap(true);
        widget = text_widget;
        break;
    }
    case Button:
    case Pressable: {
        auto *button = new QPushButton(QString::fromUtf8(text));
        if (props->kind == Pressable) {
            auto *layout = new QVBoxLayout(button);
            const auto &a = props->appearance;
            layout->setContentsMargins(a.padding_h + 4, a.padding_v + 4, a.padding_h + 4, a.padding_v + 4);
        }
        if (props->action) {
            const auto action = props->action;
            QObject::connect(button, &QPushButton::clicked, &host, [&host, action] {
                host.send(action);
            });
        }
        widget = button;
        break;
    }
    case Input: {
        auto *edit = new QLineEdit();
        if (props->max_length) edit->setMaxLength(props->max_length);
        if (props->secure) edit->setEchoMode(QLineEdit::Password);
        const auto model = QString::fromUtf8(text);
        auto previous = host.inputs.find(key);
        edit->setText(previous != host.inputs.end() && previous->second.first == model
            ? previous->second.second : model);
        edit->setProperty("rnInputValue", model);
        edit->setPlaceholderText(QString::fromUtf8(placeholder));
        if (props->action) {
            const auto action = props->action;
            QObject::connect(edit, &QLineEdit::textChanged, &host, [&host, action](const QString &value) {
                host.send(action, value.toUtf8().constData());
            });
        }
        if (props->submit) {
            const auto submit = props->submit;
            QObject::connect(edit, &QLineEdit::returnPressed, &host, [&host, submit] { host.send(submit); });
        }
        widget = edit;
        break;
    }
    case Scroll: {
        auto *scroll = new QScrollArea();
        const auto bar = props->indicators ? Qt::ScrollBarAsNeeded : Qt::ScrollBarAlwaysOff;
        scroll->setHorizontalScrollBarPolicy(props->horizontal ? bar : Qt::ScrollBarAlwaysOff);
        scroll->setVerticalScrollBarPolicy(props->horizontal ? Qt::ScrollBarAlwaysOff : bar);
        scroll->setWidgetResizable(true);
        scroll->setFrameShape(QFrame::NoFrame);
        widget = scroll;
        break;
    }
    case Progress:
    case Spinner: {
        auto *progress = new QProgressBar();
        progress->setTextVisible(false);
        progress->setRange(0, props->kind == Spinner ? 0 : 1000);
        if (props->kind == Progress) progress->setValue(std::lround(unit_fraction(props->fraction) * 1000));
        widget = progress;
        break;
    }
    default:
        widget = new QWidget();
        widget->hide();
        break;
    }
    if (*label) widget->setAccessibleName(QString::fromUtf8(label));
    if (*test_id) widget->setObjectName(QString::fromUtf8(test_id));
    if (*key) {
        host.widgets.emplace(key, widget);
        widget->setProperty("rnKey", QString::fromUtf8(key));
    }
    widget->setEnabled(props->enabled);
    style(host, widget, *props);
    if (props->appearance.margin_h || props->appearance.margin_v) {
        auto *wrapper = new QWidget();
        auto *layout = new QVBoxLayout(wrapper);
        const auto &a = props->appearance;
        layout->setContentsMargins(a.margin_h, a.margin_v, a.margin_h, a.margin_v);
        layout->addWidget(widget);
        wrapper->setProperty("rnInner", QVariant::fromValue(widget));
        widget = wrapper;
    }
    return widget;
}

extern "C" void rn_add(void *parent, void *child, int32_t flex, int32_t align) {
    auto *widget = static_cast<QWidget *>(parent);
    auto *view = static_cast<QWidget *>(child);
    if (auto *inner = widget->property("rnInner").value<QWidget *>()) widget = inner;
    if (auto *scroll = qobject_cast<QScrollArea *>(widget)) {
        scroll->setWidget(view);
        return;
    }
    auto *layout = static_cast<QBoxLayout *>(widget->layout());
    if (qobject_cast<QPushButton *>(widget)) {
        view->setAttribute(Qt::WA_TransparentForMouseEvents);
    }
    if (flex > 0 && widget->property("rnStart").toBool() && widget->property("rnTail").toBool()) {
        delete layout->takeAt(layout->count() - 1);
        widget->setProperty("rnTail", false);
    }
    const bool row = widget->property("rnRow").toBool();
    const auto cross = static_cast<Alignment>(align == Default ? widget->property("rnAlign").toInt() : align);
    layout->insertWidget(layout->count() - widget->property("rnTail").toInt(), view, flex, cross_alignment(cross, row));
}

extern "C" void rn_title(void *host, const char *title) {
    static_cast<Window *>(host)->setWindowTitle(QString::fromUtf8(title));
}

extern "C" void rn_direction(void *, int32_t rtl) {
    QApplication::setLayoutDirection(rtl ? Qt::RightToLeft : Qt::LeftToRight);
}
