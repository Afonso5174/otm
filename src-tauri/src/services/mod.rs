pub mod backup;
pub mod cpu_affinity;
pub mod dpapi;
pub mod hwid;
pub mod network;
pub mod optimizations;
pub mod power;
pub mod process_manager;
pub mod settings;
pub mod socd;
pub mod registry_optimizer;
pub mod service_manager;
pub mod storage;
pub mod timer_resolution;
pub mod whitelist;

pub use process_manager::ProcessManager;
pub use registry_optimizer::RegistryOptimizer;
pub use service_manager::ServiceManager;

/// Converte erros de I/O do Windows numa mensagem clara para a UI.
pub fn friendly_io(context: &str, error: &std::io::Error) -> String {
    if error.raw_os_error() == Some(5) {
        format!(
            "{}: acesso negado. Executa o OTM como administrador (UAC).",
            context
        )
    } else {
        format!("{}: {}", context, error)
    }
}

/// `Command` configured to never flash a console window in the release build.
pub fn hidden_command(program: &str) -> std::process::Command {
    let mut command = std::process::Command::new(program);

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW
        command.creation_flags(0x0800_0000);
    }

    command
}
