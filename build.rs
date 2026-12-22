//! Incrusta el icono y los datos de versión en el ejecutable.
fn main() {
    println!("cargo:rerun-if-changed=assets/icon.png");
    println!("cargo:rerun-if-env-changed=MOONLY_VERSION");
    println!("cargo:rerun-if-env-changed=MOONLY_UPDATES");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    let source = image::open("assets/icon.png").expect("assets/icon.png");
    let sizes = [16, 24, 32, 48, 64, 128, 256];
    let frames: Vec<_> = sizes
        .iter()
        .map(|&size| {
            let frame = source
                .resize_exact(size, size, image::imageops::FilterType::Lanczos3)
                .to_rgba8();
            image::codecs::ico::IcoFrame::as_png(
                &frame,
                size,
                size,
                image::ExtendedColorType::Rgba8,
            )
            .expect("ico")
        })
        .collect();
    let icon = out.join("icon.ico");
    let file = std::fs::File::create(&icon).expect("icon.ico");
    image::codecs::ico::IcoEncoder::new(file)
        .encode_images(&frames)
        .expect("ico");

    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon(icon.to_str().expect("ruta"))
        .set("ProductName", "Moonly Presence")
        .set("FileDescription", "Moonly Presence")
        .set("CompanyName", "TVALEJO")
        .set_manifest(include_str!("assets/app.manifest"));
    resource.compile().expect("recursos");
}
