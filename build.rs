fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/app.ico");
    // CI builds each target on its native OS. MSVC embeds the resource in the PE executable.
    #[cfg(target_os = "windows")]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/app.ico");
        res.set("ProductName", "FluoDex");
        res.set("FileDescription", "FluoDex — Mineral collection");
        res.set("OriginalFilename", "FluoDex.exe");
        res.compile().expect("Could not embed Windows executable icon");
    }
}
