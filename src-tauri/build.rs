fn main() {
    // Both the embedded application assets and EXE icon must refresh on rebuild.
    println!("cargo:rerun-if-changed=../src");
    println!("cargo:rerun-if-changed=icons/icon.ico");
    tauri_build::build()
}
