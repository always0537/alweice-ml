//! Puts the icon and the version information into the program.

fn main() {
    println!("cargo::rerun-if-changed=assets/icon.ico");

    // No manifest here: GPUI already adds one, and a program can only have one.
    winresource::WindowsResource::new()
        .set_icon("assets/icon.ico")
        .set("ProductName", "Alweice-ML")
        .set("FileDescription", "Alweice-ML")
        .set("LegalCopyright", "Copyright (c) 2026 Alweice")
        .compile()
        .expect("the icon and version information cannot be compiled");
}
