fn main() {
    let library = std::env::var("RN_WIDGET_LIBRARY").expect("build with realnative build");
    println!("cargo:rerun-if-env-changed=RN_WIDGET_LIBRARY");
    println!("cargo:rerun-if-changed={library}/librealnative_widgets.so");
    println!("cargo:rustc-link-search=native={library}");
    println!("cargo:rustc-link-lib=dylib=realnative_widgets");
    println!("cargo:rustc-link-arg=-Wl,-rpath,$ORIGIN");
}
