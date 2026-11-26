//! Locon localization in the CLI: `tr!` phrases → keys for the generators, and the locale-file audit.
use std::cell::RefCell;

thread_local! {
    static LOCON: RefCell<Option<locon::Locon>> = const { RefCell::new(None) };
    static USED: RefCell<Vec<(String, String)>> = const { RefCell::new(Vec::new()) };
}

/// Loads the app's locale files for this run of `check` / `generate`.
pub fn start(assets: &locon::Assets, source: &str) {
    LOCON.with(|l| *l.borrow_mut() = Some(locon::Locon::new(assets.clone(), source)));
    USED.with(|u| u.borrow_mut().clear());
}

/// The key of a `tr!` key or phrase.
pub fn resolve(input: &str) -> Option<String> {
    LOCON.with(|l| l.borrow().as_ref().and_then(|l| l.resolve_static(input)))
}

/// The key the generated code reads (the input itself when unresolved: `check` already failed).
pub fn key(input: &str) -> String {
    resolve(input).unwrap_or_else(|| input.to_string())
}

pub fn use_phrase(phrase: &str, file: &str) {
    USED.with(|u| u.borrow_mut().push((phrase.to_string(), file.to_string())));
}

pub fn used() -> Vec<(String, String)> {
    USED.with(|u| u.borrow().clone())
}

/// `t!("phrase", ..)` literals in app-logic sources (also `locon::t!`).
pub fn logic_phrases(file: &syn::File) -> Vec<String> {
    struct V(Vec<String>);
    impl<'ast> syn::visit::Visit<'ast> for V {
        fn visit_macro(&mut self, m: &'ast syn::Macro) {
            if m.path.segments.last().is_some_and(|s| s.ident == "t")
                && let Ok(args) = m.parse_body_with(
                    syn::punctuated::Punctuated::<syn::Expr, syn::Token![,]>::parse_terminated,
                )
                && let Some(syn::Expr::Lit(syn::ExprLit {
                    lit: syn::Lit::Str(s),
                    ..
                })) = args.first()
            {
                self.0.push(s.value());
            }
            syn::visit::visit_macro(self, m);
        }
    }
    let mut v = V(vec![]);
    syn::visit::visit_file(&mut v, file);
    v.0
}
