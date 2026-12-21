fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    winresource::WindowsResource::new().set_icon("assets/icon.ico").set("ProductName", "TurtleBoot").set("FileDescription", "TurtleBoot")
        .compile().expect("could not add the icon");
}
