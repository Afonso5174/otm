fn main() {
    let mut attributes = tauri_build::Attributes::new();

    // Em produção o executável pede elevação (UAC) para poder alterar
    // serviços e registo do Windows. Em desenvolvimento mantemos o manifest
    // padrão, porque o `tauri dev` não consegue lançar um binário que exige
    // elevação (erro 740).
    if std::env::var("PROFILE").as_deref() == Ok("release") {
        let windows = tauri_build::WindowsAttributes::new()
            .app_manifest(include_str!("app.manifest"));
        attributes = attributes.windows_attributes(windows);
    }

    tauri_build::try_build(attributes).expect("failed to run tauri-build");
}
