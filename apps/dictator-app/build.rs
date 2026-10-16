fn main() {
    #[cfg(target_os = "windows")]
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../packaging/assets/dictator-desktop.ico");
        res.set("ProductName", "Dictator Desktop");
        res.set("FileDescription", "Dictator Local AI Assistant and Voice Dictation");
        res.set("LegalCopyright", "Copyright (c) 2026 Arean-Max (MIT)");
        if let Err(err) = res.compile() {
            println!("cargo:warning=winresource skipped: {err}");
        }
    }
}
