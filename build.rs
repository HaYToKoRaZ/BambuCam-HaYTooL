fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "BambuCam HaYTooL");
        res.set(
            "FileDescription",
            "BambuCam HaYTooL — Bambu Lab P1S/P1P/A1 Yerel Kamera Izleyici",
        );
        res.set("CompanyName", "HaYToKoRaZ");
        res.set("LegalCopyright", "Copyright (c) 2026 HaYToKoRaZ (MIT License)");
        res.set("OriginalFilename", "BambuCam.exe");
        res.set("InternalName", "BambuCam");
        res.set("FileVersion", "1.0.0.0");
        res.set("ProductVersion", "1.0.0.0");
        if let Err(err) = res.compile() {
            eprintln!("winresource uyarisi: {err}");
        }
    }
}
