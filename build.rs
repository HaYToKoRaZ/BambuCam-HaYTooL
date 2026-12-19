fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "BambuCam HaYTooL");
        res.set(
            "FileDescription",
            "BambuCam HaYTooL — Bambu Lab Yerel Kamera Izleyici",
        );
        res.set("CompanyName", "HaYTooL");
        res.set("LegalCopyright", "Copyright (c) 2026 HaYTooL (MIT License)");
        res.set("OriginalFilename", "BambuCam-HaYTooL.exe");
        res.set("InternalName", "BambuCam-HaYTooL");
        res.set("FileVersion", "1.0.9");
        res.set("ProductVersion", "1.0.9");
        if let Err(err) = res.compile() {
            eprintln!("winresource uyarisi: {err}");
        }
    }
}
