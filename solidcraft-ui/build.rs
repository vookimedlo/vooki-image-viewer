fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(windows)]
    windows();
}

/// Ikona a popis programu v Průzkumníku.
#[cfg(windows)]
fn windows() {
    let icon = "../packaging/icon/vookiimageviewericon.ico";
    println!("cargo:rerun-if-changed={icon}");
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon(icon)
        .set("ProductName", "VookiImageViewer")
        .set("FileDescription", "VookiImageViewer")
        .set("LegalCopyright", "Michal Duda, GPL-3.0-or-later");
    resource.compile().expect("prostředky programu");
}
