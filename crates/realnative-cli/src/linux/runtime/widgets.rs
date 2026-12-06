//! Synchronous ABI used by the generated desktop screen. Widget pointers belong to the toolkit.
use std::ffi::{CString, c_char, c_void};

#[repr(C)]
pub struct Appearance {
    pub width: i32,
    pub height: i32,
    pub padding_h: i32,
    pub padding_v: i32,
    pub margin_h: i32,
    pub margin_v: i32,
    pub radius: i32,
    pub background: i32,
    pub foreground: i32,
    pub font_size: i32,
    pub font_weight: i32,
    pub opacity: f64,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            width: -1,
            height: -1,
            padding_h: 0,
            padding_v: 0,
            margin_h: 0,
            margin_v: 0,
            radius: 0,
            background: 0,
            foreground: 0,
            font_size: 0,
            font_weight: 0,
            opacity: 1.0,
        }
    }
}

#[repr(i32)]
#[allow(dead_code)]
#[derive(Clone, Copy)]
pub enum Kind {
    Column,
    Row,
    Text,
    Button,
    Pressable,
    Empty,
    Input,
    Scroll,
    Progress,
    Spinner,
}

#[repr(i32)]
#[allow(dead_code)]
#[derive(Clone, Copy, Default)]
pub enum Alignment {
    #[default]
    Default,
    Start,
    Center,
    End,
    Stretch,
}

#[repr(i32)]
#[allow(dead_code)]
#[derive(Default)]
pub enum Justify {
    #[default]
    Start,
    Center,
    End,
}

#[repr(C)]
pub struct Properties {
    pub kind: Kind,
    pub gap: i32,
    pub align: Alignment,
    pub justify: Justify,
    pub action: i32,
    pub enabled: i32,
    pub submit: i32,
    pub max_length: i32,
    pub secure: i32,
    pub horizontal: i32,
    pub indicators: i32,
    pub tint: i32,
    pub fraction: f64,
    pub appearance: Appearance,
}

impl Properties {
    pub fn new(kind: Kind, appearance: Appearance) -> Self {
        Self {
            kind,
            appearance,
            gap: 0,
            align: Alignment::Default,
            justify: Justify::Start,
            action: 0,
            enabled: 1,
            submit: 0,
            max_length: 0,
            secure: 0,
            horizontal: 0,
            indicators: 1,
            tint: 0,
            fraction: 0.0,
        }
    }
}

type Draw = unsafe extern "C" fn(*mut c_void, *mut c_void, i32) -> *mut c_void;
type Dispatch = unsafe extern "C" fn(*mut c_void, i32, *const c_char) -> i32;

unsafe extern "C" {
    fn rn_run(
        app_id: *const c_char,
        title: *const c_char,
        context: *mut c_void,
        draw: Draw,
        dispatch: Dispatch,
    ) -> i32;
    fn rn_widget(
        host: *mut c_void,
        props: *const Properties,
        text: *const c_char,
        label: *const c_char,
        test_id: *const c_char,
        key: *const c_char,
        placeholder: *const c_char,
    ) -> *mut c_void;
    fn rn_add(parent: *mut c_void, child: *mut c_void, flex: i32, align: Alignment);
    fn rn_title(host: *mut c_void, title: *const c_char);
    fn rn_direction(host: *mut c_void, rtl: i32);
}

fn string(text: &str) -> CString {
    // Native text APIs are NUL terminated.
    CString::new(text).unwrap_or_else(|_| CString::new(text.replace('\0', "\u{fffd}")).unwrap())
}

pub struct Widget {
    raw: *mut c_void,
    flex: i32,
    align: Alignment,
}
pub struct Host(*mut c_void);

impl Widget {
    pub fn into_raw(self) -> *mut c_void {
        self.raw
    }

    pub fn placement(mut self, flex: i32, align: Alignment) -> Self {
        self.flex = flex;
        self.align = align;
        self
    }

    pub fn add(&self, child: Self) {
        unsafe { rn_add(self.raw, child.raw, child.flex, child.align) };
    }
}

impl Host {
    // Used only while a toolkit callback has supplied a live host.
    pub unsafe fn from_raw(host: *mut c_void) -> Self {
        Self(host)
    }

    pub fn widget(&self, props: Properties, text: &str, label: &str, test_id: &str) -> Widget {
        self.tracked_widget(props, text, label, test_id, "", "")
    }

    pub fn tracked_widget(
        &self,
        props: Properties,
        text: &str,
        label: &str,
        test_id: &str,
        key: &str,
        placeholder: &str,
    ) -> Widget {
        let (text, label, test_id, key, placeholder) = (
            string(text),
            string(label),
            string(test_id),
            string(key),
            string(placeholder),
        );
        let raw = unsafe {
            rn_widget(
                self.0,
                &props,
                text.as_ptr(),
                label.as_ptr(),
                test_id.as_ptr(),
                key.as_ptr(),
                placeholder.as_ptr(),
            )
        };
        Widget {
            raw,
            flex: 0,
            align: Alignment::Default,
        }
    }

    pub fn title(&self, title: &str) {
        unsafe { rn_title(self.0, string(title).as_ptr()) };
    }

    pub fn direction(&self, rtl: bool) {
        unsafe { rn_direction(self.0, i32::from(rtl)) };
    }
}

// The toolkit invokes callbacks on this thread, inside the run call. The borrowed app
// state and string arguments stay alive until the event loop exits.
pub unsafe fn run<T>(
    app_id: &str,
    title: &str,
    context: &mut T,
    draw: Draw,
    dispatch: Dispatch,
) -> i32 {
    let (app_id, title) = (string(app_id), string(title));
    unsafe {
        rn_run(
            app_id.as_ptr(),
            title.as_ptr(),
            std::ptr::from_mut(context).cast(),
            draw,
            dispatch,
        )
    }
}
