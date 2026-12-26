fn main() {
    #[cfg(feature = "legacy")]
    tauri_build::build();
    #[cfg(all(windows, feature = "native", not(feature = "legacy")))]
    winresource::WindowsResource::new()
        .set_icon("icons/icon.ico")
        .set("ProductName", "WizTree Diff")
        .set("FileDescription", "WizTree Diff")
        .compile()
        .expect("Windows resources");
}
