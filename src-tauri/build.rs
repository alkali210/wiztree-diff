fn main() {
    println!("cargo:rerun-if-changed=icons/icon.ico");
    println!("cargo:rerun-if-changed=Cargo.toml");
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set_icon("icons/icon.ico")
        .set("ProductName", "WizTree Diff")
        .set("CompanyName", "wiztreediff")
        .set("OriginalFilename", "wiztree-diff.exe")
        .set("FileDescription", "WizTree Diff")
        .compile()
        .expect("Windows resources");
}
