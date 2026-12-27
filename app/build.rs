fn main() {
    println!("cargo:rerun-if-changed=assets");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("assets/icon.ico")
        .set("ProductName", "Aquadimension Neptunia Launcher")
        .set("FileDescription", "Aquadimension Neptunia Launcher")
        .set("LegalCopyright", "Unofficial fan-made modification");
    r.compile().expect("Windows resources");
}
