fn main() {
    println!("cargo:rerun-if-changed=src/ort_bridge.c");
    cc::Build::new()
        .file("src/ort_bridge.c")
        .include("/usr/include/onnxruntime")
        .include("/usr/include/onnxruntime/core/session")
        .warnings(true)
        .compile("ort_bridge");
    println!("cargo:rustc-link-lib=dl");
}
