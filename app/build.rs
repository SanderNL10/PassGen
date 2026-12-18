use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed=assets/passgen.ico");
    println!("cargo:rerun-if-changed=assets/passgen_icon.png");
    println!("cargo:rerun-if-changed=ui/app.slint");

    slint_build::compile("ui/app.slint")?;

    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon_with_id("assets/passgen.ico", "1");
        res.set("ProductName", "PassGen");
        res.set(
            "FileDescription",
            "PassGen — Minimalist Cryptographic Password Generator",
        );
        res.set("LegalCopyright", "Copyright (c) 2026 SanderNL10");
        if let Err(err) = res.compile() {
            println!("cargo:warning=Failed to embed Windows icon resource: {err}");
        }
    }

    Ok(())
}
