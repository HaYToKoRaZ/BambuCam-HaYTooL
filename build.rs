fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "BambuCam HaYTooL");
        res.set("FileDescription", "BambuCam HaYTooL — Bambu Lab P1/A1 Native Camera Viewer");
        if let Err(err) = res.compile() {
            eprintln!("winresource uyarisi: {err}");
        }
    }
}
