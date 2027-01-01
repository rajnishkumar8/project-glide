use std::path::PathBuf;

fn main() {
    let source = "../../assets/logo.png";
    println!("cargo:rerun-if-changed={source}");
    println!("cargo:rerun-if-changed=../../assets/App.ico");
    println!("cargo:rerun-if-changed=../../assets/Tray-light.ico");
    println!("cargo:rerun-if-changed=../../assets/Tray-dark.ico");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let logo = image::open(source).unwrap().thumbnail(256, 256).into_rgba8();
    std::fs::write(out.join("logo.rgba"), logo.as_raw()).unwrap();
    #[cfg(windows)]
    windows_resources(&out);
}

#[cfg(windows)]
fn windows_resources(out: &std::path::Path) {
    let app_ico = std::fs::canonicalize("../../assets/App.ico").unwrap();
    let tray_light = out.join("Tray-light.ico");
    let tray_dark = out.join("Tray-dark.ico");
    std::fs::copy("../../assets/Tray-light.ico", &tray_light).unwrap();
    std::fs::copy("../../assets/Tray-dark.ico", &tray_dark).unwrap();
    let light_rc = tray_light.to_string_lossy().replace('\\', "/");
    let dark_rc = tray_dark.to_string_lossy().replace('\\', "/");
    let app_path = app_ico.to_string_lossy().trim_start_matches(r"\\?\").to_string();
    let mut res = winresource::WindowsResource::new();
    res.set_icon(&app_path)
        .set("ProductName", "GlideForth")
        .set("FileDescription", "GlideForth — Your intent. Effortless execution.")
        .append_rc_content(&format!(
            "2 ICON \"{light_rc}\"\n3 ICON \"{dark_rc}\"\n"
        ));
    res.compile().unwrap();
}
