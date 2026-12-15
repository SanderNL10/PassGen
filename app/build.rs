fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/passgen.ico");
        res.set("ProductName", "Passgen");
        res.set(
            "FileDescription",
            "Minimalist Cryptographic Password Generator",
        );
        res.set("LegalCopyright", "MIT License");
        if let Err(err) = res.compile() {
            println!("cargo:warning=Failed to embed Windows icon resource: {err}");
        }
    }
}
