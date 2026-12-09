fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");
    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        if std::path::Path::new("assets/app.ico").exists() {
            res.set_icon("assets/app.ico");
        }
        // Only fail hard if compilation fails when a resource compiler is expected;
        // on environments with llvm-windres / rc.exe, winresource auto-detects it.
        if let Err(err) = res.compile() {
            println!("cargo:warning=Skipping Windows resource embedding: {err}");
        }
    }
}
