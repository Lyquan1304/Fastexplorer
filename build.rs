fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "FastExplorer");
        res.set("FileDescription", "FastExplorer - fast file manager");
        if let Err(e) = res.compile() {
            // never break the build over the icon
            println!("cargo:warning=could not embed icon/version info: {e}");
        }
    }
}
