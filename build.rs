fn main() {
    println!("cargo:rerun-if-changed=icon.ico");
    let target = std::env::var("TARGET").expect("TARGET doit être défini par Cargo");
    if target.contains("windows") {
        assert!(
            target.starts_with("x86_64-"),
            "CentraliNox ne peut être compilé que pour Windows 64 bits"
        );
        winresource::WindowsResource::new()
            .set_icon("icon.ico")
            .compile()
            .unwrap();
    }
}
