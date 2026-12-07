//! Build script: embeds the application icon into the Windows executable.

fn main() {
    println!("cargo:rerun-if-changed=assets/icons/app.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut resource = winres::WindowsResource::new();
    resource.set_icon("assets/icons/app.ico");
    if let Err(err) = resource.compile() {
        eprintln!("Windows-Icon konnte nicht eingebettet werden: {err}");
        std::process::exit(1);
    }
}
