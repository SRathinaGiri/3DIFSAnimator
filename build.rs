//! Puts the icon and version details into the Windows program file.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/app_icon.ico");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/app_icon.ico");
        res.set("ProductName", "IFS Animator");
        res.set("FileDescription", "IFS Animator");
        res.set("LegalCopyright", "Copyright (c) 2026 S Rathinagiri, MIT licence");
        // Without the Windows SDK the program still builds, only without its icon.
        if let Err(e) = res.compile_for("ifs-animator") {
            println!("cargo:warning=no icon in the program file: {e}");
        }
    }
}
