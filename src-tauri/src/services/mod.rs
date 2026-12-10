pub mod dpapi;
pub mod hwid;
pub mod optimizations;
pub mod process_manager;
pub mod socd;
pub mod registry_optimizer;
pub mod service_manager;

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
