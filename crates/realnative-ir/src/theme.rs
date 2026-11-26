//! Design tokens (`const` colors, fonts, numbers, animations) and `#[rn::style]` functions
//! (ADR-0014), from any file of `app-ui` (`theme/` and next to the screens). The CLI installs the app's theme
//! before parsing views; the attribute macros run without one and accept any token path.
use crate::{Span, err};
use std::cell::RefCell;
use std::collections::BTreeMap;
use syn::spanned::Spanned;
use syn::{Expr, Lit};

/// A font token: size and line height in points (= dp), weight 100–900, and a family from
/// `assets/fonts` (`None`: the bundled Inter).
#[derive(Debug, Clone, PartialEq)]
pub struct FontSpec {
    pub size: f64,
    pub line_height: f64,
    pub weight: u16,
    pub family: Option<String>,
}

/// CSS / OpenType weight names, as in font file names (`Lora-SemiBold.ttf`) and `Weight::..`.
pub const WEIGHTS: [(&str, u16); 9] = [
    ("Thin", 100),
    ("ExtraLight", 200),
    ("Light", 300),
    ("Regular", 400),
    ("Medium", 500),
    ("SemiBold", 600),
    ("Bold", 700),
    ("ExtraBold", 800),
    ("Black", 900),
];

/// `Weight::Semibold` (Rust enum spelling) or `SemiBold` (file spelling) → 600.
pub fn weight_value(name: &str) -> Option<u16> {
    WEIGHTS
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case(name))
        .map(|(_, w)| *w)
}

#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    Num(f64),
    /// light, dark
    Color(u32, Option<u32>),
    Font(FontSpec),
    Anim(crate::Anim),
    /// `&str`: fixed text that is not translated (icon glyphs, symbols).
    Str(String),
}

/// A `#[rn::style]` function: `fn name(v: View) -> View { v.a(..).b(..) }`.
#[derive(Debug, Clone)]
pub struct StyleFn {
    pub param: String,
    pub body: Expr,
}

#[derive(Debug, Clone, Default)]
pub struct Theme {
    /// const name → value
    pub tokens: BTreeMap<String, Token>,
    pub styles: BTreeMap<String, StyleFn>,
    /// token or style name → (file, line) of its definition.
    pub defined: BTreeMap<String, (String, usize)>,
}

thread_local! {
    static THEME: RefCell<Option<Theme>> = const { RefCell::new(None) };
}

/// Generated code writes a color token with a dark variant as `TOKEN_BASE + index` (index in
/// [`Theme::dark_colors`] order); the runtimes resolve it to a dynamic color.
pub const TOKEN_BASE: u32 = 0x0100_0000;

/// Built-in roles a theme may redefine.
pub const COLOR_ROLES: [&str; 9] = [
    "PAGE",
    "TEXT",
    "PRIMARY",
    "ON_PRIMARY",
    "DISABLED",
    "ON_DISABLED",
    "INPUT_BACKGROUND",
    "BORDER",
    "PLACEHOLDER",
];
pub const TEXT_ROLES: [&str; 5] = ["TITLE", "HEADLINE", "BODY", "CAPTION", "BUTTON"];

impl Theme {
    /// Color tokens with a dark variant, in index order: (name, light, dark).
    pub fn dark_colors(&self) -> Vec<(String, u32, u32)> {
        self.tokens
            .iter()
            .filter_map(|(n, t)| match t {
                Token::Color(l, Some(d)) => Some((n.clone(), *l, *d)),
                _ => None,
            })
            .collect()
    }

    /// The value generated code uses for a color token.
    pub fn color_value(&self, name: &str) -> Option<u32> {
        match self.tokens.get(name)? {
            Token::Color(l, None) => Some(*l),
            Token::Color(_, Some(_)) => {
                let i = self.dark_colors().iter().position(|(n, ..)| n == name)?;
                Some(TOKEN_BASE + i as u32)
            }
            _ => None,
        }
    }
}

/// Installs the app's theme for the following parses (`None`: macro mode, tokens unchecked).
pub fn set_theme(t: Option<Theme>) {
    THEME.with(|c| *c.borrow_mut() = t);
}

fn last_ident(e: &Expr) -> Option<String> {
    match e {
        Expr::Path(p) => p.path.segments.last().map(|s| s.ident.to_string()),
        _ => None,
    }
}

/// The generated value of a color token (`theme::NAME`); `None` in macro mode.
pub(crate) fn color_token(e: &Expr) -> syn::Result<Option<u32>> {
    let Some(name) = last_ident(e) else {
        return err(
            e,
            "expected a color literal or a theme token (`theme::NAME`)",
        );
    };
    THEME.with(|c| match c.borrow().as_ref() {
        None => Ok(None),
        Some(t) => match t.color_value(&name) {
            Some(v) => Ok(Some(v)),
            None if t.tokens.contains_key(&name) => err(e, "this theme constant is not a `Color`"),
            None => err(
                e,
                format!("`{name}` is not a design token (a `const` of type `Color`, `Font`, `f64` or `Animation` in app-ui)"),
            ),
        },
    })
}

/// `theme::NAME` (or `NAME`): the token, `None` in macro mode, an error when unknown.
pub(crate) fn token(e: &Expr, kind: &str) -> syn::Result<Option<Token>> {
    let Some(name) = last_ident(e) else {
        return err(
            e,
            format!("expected a {kind} literal or a theme token (`theme::NAME`)"),
        );
    };
    THEME.with(|c| match c.borrow().as_ref() {
        None => Ok(None),
        Some(t) => match t.tokens.get(&name) {
            Some(v) => Ok(Some(v.clone())),
            None => err(
                e,
                format!("`{name}` is not a design token (a `const` of type `Color`, `Font`, `f64` or `Animation` in app-ui)"),
            ),
        },
    })
}

/// The style function a `.apply(name)` refers to; `None` in macro mode.
pub(crate) fn style(e: &Expr) -> syn::Result<Option<StyleFn>> {
    let Some(name) = last_ident(e) else {
        return err(e, "expected a `#[rn::style]` function: `.apply(card)`");
    };
    THEME.with(|c| match c.borrow().as_ref() {
        None => Ok(None),
        Some(t) => match t.styles.get(&name) {
            Some(s) => Ok(Some(s.clone())),
            None => err(
                e,
                format!("`{name}` is not a `#[rn::style]` function in app-ui"),
            ),
        },
    })
}

fn has_attr(attrs: &[syn::Attribute], name: &str) -> bool {
    attrs
        .iter()
        .any(|a| a.path().segments.last().is_some_and(|s| s.ident == name))
}

fn hex(e: &Expr) -> syn::Result<u32> {
    if let Expr::Lit(syn::ExprLit {
        lit: Lit::Int(i), ..
    }) = e
    {
        let v: u32 = i.base10_parse()?;
        if v <= 0xFF_FF_FF {
            return Ok(v);
        }
    }
    err(e, "expected 0xRRGGBB")
}

fn num(e: &Expr) -> syn::Result<f64> {
    match e {
        Expr::Unary(u) if matches!(u.op, syn::UnOp::Neg(_)) => num(&u.expr).map(|v| -v),
        Expr::Lit(syn::ExprLit {
            lit: Lit::Float(f), ..
        }) => f.base10_parse(),
        Expr::Lit(syn::ExprLit {
            lit: Lit::Int(i), ..
        }) => Ok(i.base10_parse::<i64>()? as f64),
        _ => err(e, "expected a number literal"),
    }
}

/// A see-through color: the alpha in the top byte (0 there means opaque, as for every other color).
fn with_alpha(rgb: u32, a: &Expr) -> syn::Result<u32> {
    let alpha = num(a)?;
    if !(0.0..=1.0).contains(&alpha) {
        return err(a, "alpha is between 0.0 and 1.0");
    }
    let byte = ((alpha * 255.0).round() as u32).max(1);
    Ok((byte << 24) | rgb)
}

fn color(e: &Expr) -> syn::Result<Token> {
    match e {
        Expr::MethodCall(m) if (m.method == "dark" && m.args.len() == 1) || (m.method == "dark_rgba" && m.args.len() == 2) => {
            let dark = if m.method == "dark" { hex(&m.args[0])? } else { with_alpha(hex(&m.args[0])?, &m.args[1])? };
            match color(&m.receiver)? {
                Token::Color(l, None) => Ok(Token::Color(l, Some(dark))),
                // `rgba(..)` alone has the same value in dark mode: the dark one replaces it.
                Token::Color(l, Some(d)) if l == d && l >> 24 != 0 => Ok(Token::Color(l, Some(dark))),
                _ => err(m, "`.dark(..)` follows `rgb(..)` / `rgba(..)` once"),
            }
        }
        Expr::Call(c) if last_ident(&c.func).as_deref() == Some("rgb") && c.args.len() == 1 => {
            Ok(Token::Color(hex(&c.args[0])?, None))
        }
        // Always in the theme table (a light/dark pair): generated literals have no alpha.
        Expr::Call(c) if last_ident(&c.func).as_deref() == Some("rgba") && c.args.len() == 2 => {
            let v = with_alpha(hex(&c.args[0])?, &c.args[1])?;
            Ok(Token::Color(v, Some(v)))
        }
        _ => err(
            e,
            "expected `rgb(0xRRGGBB)`, `rgba(0xRRGGBB, alpha)`, optionally `.dark(0xRRGGBB)` / `.dark_rgba(0xRRGGBB, alpha)`",
        ),
    }
}

/// `linear(ms)` / `ease_in(ms)` / `ease_out(ms)` / `ease_in_out(ms)` / `spring(response, damping)`.
pub(crate) fn anim_literal(e: &Expr) -> syn::Result<crate::Anim> {
    use crate::Anim;
    let Expr::Call(c) = e else {
        return err(
            e,
            "expected `ease_in_out(ms)`, `linear(ms)`, `ease_in(ms)`, `ease_out(ms)` or `spring(response, damping)`",
        );
    };
    let args: Vec<&Expr> = c.args.iter().collect();
    let pos = |x: &Expr| -> syn::Result<f64> {
        let v = num(x)?;
        if v <= 0.0 {
            return err(x, "must be > 0");
        }
        Ok(v)
    };
    match (last_ident(&c.func).as_deref(), args.as_slice()) {
        (Some("linear"), [ms]) => Ok(Anim::Linear(pos(ms)?)),
        (Some("ease_in"), [ms]) => Ok(Anim::EaseIn(pos(ms)?)),
        (Some("ease_out"), [ms]) => Ok(Anim::EaseOut(pos(ms)?)),
        (Some("ease_in_out"), [ms]) => Ok(Anim::EaseInOut(pos(ms)?)),
        (Some("spring"), [r, d]) => {
            let damping = num(d)?;
            if !(0.0..=1.0).contains(&damping) || damping == 0.0 {
                return err(d, "damping fraction: 0 < damping <= 1 (1 = no bounce)");
            }
            Ok(Anim::Spring {
                response: pos(r)?,
                damping,
            })
        }
        _ => err(
            e,
            "expected `ease_in_out(ms)`, `linear(ms)`, `ease_in(ms)`, `ease_out(ms)` or `spring(response, damping)`",
        ),
    }
}

fn font(e: &Expr) -> syn::Result<FontSpec> {
    match e {
        Expr::MethodCall(m) if m.method == "weight" && m.args.len() == 1 => {
            let mut f = font(&m.receiver)?;
            f.weight = match last_ident(&m.args[0]).as_deref().and_then(weight_value) {
                Some(w) => w,
                None => {
                    return err(
                        &m.args[0],
                        "expected `Weight::Thin` … `Weight::Black` (Thin, ExtraLight, Light, Regular, Medium, Semibold, Bold, ExtraBold, Black)",
                    );
                }
            };
            Ok(f)
        }
        Expr::MethodCall(m) if m.method == "family" && m.args.len() == 1 => {
            let mut f = font(&m.receiver)?;
            match &m.args[0] {
                Expr::Lit(syn::ExprLit {
                    lit: Lit::Str(s), ..
                }) if !s.value().is_empty() => f.family = Some(s.value()),
                other => {
                    return err(
                        other,
                        "expected the family name as a string literal: `.family(\"Lora\")`",
                    );
                }
            }
            Ok(f)
        }
        Expr::Call(c) if last_ident(&c.func).as_deref() == Some("font") && c.args.len() == 2 => {
            let size = num(&c.args[0])?;
            let line_height = num(&c.args[1])?;
            if size <= 0.0 || line_height < size {
                return err(
                    c,
                    "font(size, line_height): line height at least the size, both > 0",
                );
            }
            Ok(FontSpec {
                size,
                line_height,
                weight: 400,
                family: None,
            })
        }
        _ => err(
            e,
            "expected `font(size, line_height)` with optional `.weight(Weight::..)` and `.family(\"..\")`",
        ),
    }
}

/// Reads the design tokens and styles of one `app-ui` file into `into`:
/// - every top-level `const` of type `Color`, `Font`, `f64` or `Animation` (a theme file such as
///   `theme/colors.rs`, or the constants a screen module keeps for itself),
/// - the constants of an inline `#[rn::theme] mod theme { .. }`,
/// - every `#[rn::style]` function (top level or inside that module).
///
/// Views refer to a token by its name (`theme::PRIMARY`, `styles::THUMB`, `THUMB`): names are
/// unique across `app-ui`; a second definition is an error that names the first one. `file` labels
/// the definitions for that message (`app-ui/src/theme/colors.rs`).
pub fn scan_theme(file: &syn::File, path: &str, into: &mut Theme) -> Vec<syn::Error> {
    let mut errors = vec![];
    for item in &file.items {
        match item {
            syn::Item::Mod(m) if has_attr(&m.attrs, "theme") => {
                for i in m.content.iter().flat_map(|(_, items)| items) {
                    match i {
                        syn::Item::Const(c) => add_const(c, path, true, into, &mut errors),
                        syn::Item::Fn(f) if has_attr(&f.attrs, "style") => {
                            add_style(f, path, into, &mut errors)
                        }
                        _ => {}
                    }
                }
            }
            syn::Item::Const(c) => add_const(c, path, false, into, &mut errors),
            syn::Item::Fn(f) if has_attr(&f.attrs, "style") => {
                add_style(f, path, into, &mut errors)
            }
            _ => {}
        }
    }
    errors
}

/// Where a token or style is defined: file and line.
fn origin(path: &str, span: proc_macro2::Span) -> (String, usize) {
    (path.to_string(), span.start().line)
}

fn claim(
    name: &str,
    path: &str,
    span: proc_macro2::Span,
    into: &mut Theme,
) -> syn::Result<()> {
    match into.defined.get(name) {
        Some((f, l)) if (f.as_str(), *l) != (path, span.start().line) => Err(syn::Error::new(
            span,
            format!("`{name}` is already defined in {f}:{l}; theme tokens and styles need unique names"),
        )),
        _ => {
            into.defined.insert(name.to_string(), origin(path, span));
            Ok(())
        }
    }
}

/// A design token, when the constant has a token type. Other constants are left to rustc, except
/// inside `#[rn::theme]`, where only token types are allowed.
fn add_const(
    c: &syn::ItemConst,
    path: &str,
    in_theme: bool,
    into: &mut Theme,
    errors: &mut Vec<syn::Error>,
) {
    let t = &c.ty;
    let ty = quote::quote!(#t).to_string();
    let ty = ty.split_whitespace().last().unwrap_or_default().to_string();
    let name = c.ident.to_string();
    let v = match ty.as_str() {
        "f64" | "f32" => num(&c.expr).map(Token::Num),
        "Color" => color(&c.expr),
        "Font" => font(&c.expr).map(Token::Font),
        "Animation" => anim_literal(&c.expr).map(Token::Anim),
        "str" => match &*c.expr {
            Expr::Lit(syn::ExprLit { lit: Lit::Str(v), .. }) => Ok(Token::Str(v.value())),
            other => err(other, "expected a string literal"),
        },
        other if in_theme => err(
            &c.ty,
            format!("theme constants are `f64`, `Color`, `Font`, `Animation` or `&str`, not `{other}`"),
        ),
        _ => return,
    };
    match v.and_then(|v| claim(&name, path, c.ident.span(), into).map(|()| v)) {
        Ok(v) => {
            into.tokens.insert(name, v);
        }
        Err(e) => errors.push(e),
    }
}

fn add_style(f: &syn::ItemFn, path: &str, into: &mut Theme, errors: &mut Vec<syn::Error>) {
    match parse_style(f).and_then(|s| claim(&f.sig.ident.to_string(), path, f.sig.ident.span(), into).map(|()| s)) {
        Ok(s) => {
            into.styles.insert(f.sig.ident.to_string(), s);
        }
        Err(e) => errors.push(e),
    }
}

/// `fn name(v: View) -> View { v.modifier(..)... }`
pub fn parse_style(f: &syn::ItemFn) -> syn::Result<StyleFn> {
    let param = match f.sig.inputs.iter().collect::<Vec<_>>().as_slice() {
        [syn::FnArg::Typed(t)] => match &*t.pat {
            syn::Pat::Ident(i) => i.ident.to_string(),
            other => return err(other, "expected a simple name"),
        },
        _ => return err(&f.sig, "a style takes the view: `fn card(v: View) -> View`"),
    };
    let body = match f.block.stmts.as_slice() {
        [syn::Stmt::Expr(e, None)] => e.clone(),
        _ => {
            return err(
                &f.block,
                "a style body is one modifier chain on its parameter: `v.padding(16.0)`",
            );
        }
    };
    // Every link is a method call; the chain starts at the parameter.
    let mut cur = &body;
    loop {
        match cur {
            Expr::MethodCall(m) => cur = &m.receiver,
            Expr::Path(p) if p.path.is_ident(&param) => break,
            other => return err(other, format!("a style is a modifier chain on `{param}`")),
        }
    }
    let _: Span = body.span();
    Ok(StyleFn { param, body })
}
