fn main() {
    let status = std::process::Command::new("python")
        .arg("../scripts/build-ui.py")
        .status()
        .expect("Python 3 is required to generate desktop UI assets");
    assert!(status.success(), "desktop UI asset generation failed");
    println!("cargo:rerun-if-changed=../scripts/build-ui.py");
    println!("cargo:rerun-if-changed=../ui/app.js");
    println!("cargo:rerun-if-changed=../ui/status.js");
    println!("cargo:rerun-if-changed=../ui/titlebar.css");
    println!("cargo:rerun-if-changed=../ui/assets");
    println!("cargo:rerun-if-changed=../ui/fonts");
    println!("cargo:rerun-if-changed=../ui/index.html");
    println!("cargo:rerun-if-changed=../design");
    tauri_build::build()
}
