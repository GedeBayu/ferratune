fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/ferratune.ico");
        res.set("ProductName", "FerraTune");
        res.set("FileDescription", "FerraTune");
        if let Err(e) = res.compile() {
            eprintln!("warning: failed to embed Windows resources: {e}");
        }
    }
}
