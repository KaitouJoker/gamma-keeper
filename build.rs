fn main() {
    println!("cargo:rerun-if-changed=assets/gamma-keeper.ico");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/gamma-keeper.ico");
        res.compile()
            .expect("failed to compile Windows icon resource");
    }
}
