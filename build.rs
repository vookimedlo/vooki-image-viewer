fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    // Ladicí build WinUI potřebuje větší zásobník než výchozí 1 MB.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/STACK:8388608");
    }
}
