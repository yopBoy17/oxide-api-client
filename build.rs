#[cfg(target_os = "windows")]
fn main() {
    use std::env;
    use std::fs;
    use std::path::PathBuf;
    use std::process::Command;

    let manifest_dir = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let icon = manifest_dir.join("assets/oxide-icon.ico");
    let output_dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let resource_script = output_dir.join("oxide-icon.rc");
    let resource = output_dir.join("oxide-icon.res");
    let icon_path = icon.display().to_string().replace('\\', "\\\\");

    fs::write(&resource_script, format!("1 ICON \"{icon_path}\"\n"))
        .expect("failed to create Windows resource script");

    let status = Command::new("rc.exe")
        .arg("/nologo")
        .arg("/fo")
        .arg(&resource)
        .arg(&resource_script)
        .status()
        .expect("failed to start Windows resource compiler rc.exe");
    assert!(status.success(), "Windows resource compiler failed");

    println!("cargo:rustc-link-arg-bins={}", resource.display());
    println!("cargo:rerun-if-changed={}", icon.display());
}

#[cfg(not(target_os = "windows"))]
fn main() {
    println!("cargo:rerun-if-changed=assets/oxide-icon.ico");
}
