// Links the prebuilt Windows resources (icons, manifest, version info; see res/build-res.sh).
fn main() {
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if os != "windows" {
        return;
    }
    let env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    let arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    let dir = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("res");
    let f = if env == "msvc" { dir.join("goya.res") } else { dir.join(format!("goya-{arch}.o")) };
    println!("cargo:rerun-if-changed={}", f.display());
    println!("cargo:rustc-link-arg-bins={}", f.display());
}
