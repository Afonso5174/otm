// Network latency monitor and DNS switcher.
//
// Latency is measured with plain TCP handshakes to public reference endpoints
// (no ICMP privileges required in the webview, works through most firewalls).
// Every target runs on its own thread so the UI never blocks.

use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

use serde::Serialize;

const SAMPLES: usize = 5;
const CONNECT_TIMEOUT: Duration = Duration::from_millis(1_200);
const SAMPLE_GAP: Duration = Duration::from_millis(80);

struct Target {
    id: &'static str,
    name: &'static str,
    region: &'static str,
    host: &'static str,
    port: u16,
}

const TARGETS: &[Target] = &[
    Target {
        id: "cloudflare",
        name: "Cloudflare",
        region: "Anycast · Europa",
        host: "1.1.1.1",
        port: 443,
    },
    Target {
        id: "google",
        name: "Google",
        region: "Anycast · Europa",
        host: "8.8.8.8",
        port: 443,
    },
    Target {
        id: "valve",
        name: "Valve / Steam",
        region: "EU West",
        host: "store.steampowered.com",
        port: 443,
    },
    Target {
        id: "riot",
        name: "Riot Games",
        region: "EU West",
        host: "euw1.api.riotgames.com",
        port: 443,
    },
];

#[derive(Debug, Clone, Serialize)]
pub struct NetworkTargetResult {
    pub id: String,
    pub name: String,
    pub region: String,
    pub ok: bool,
    pub avg_ms: f64,
    pub min_ms: f64,
    pub jitter_ms: f64,
    pub samples: usize,
    pub error: Option<String>,
}

impl NetworkTargetResult {
    fn failure(target: &Target, error: String) -> Self {
        Self {
            id: target.id.to_string(),
            name: target.name.to_string(),
            region: target.region.to_string(),
            ok: false,
            avg_ms: 0.0,
            min_ms: 0.0,
            jitter_ms: 0.0,
            samples: 0,
            error: Some(error),
        }
    }
}

fn measure(target: &Target) -> NetworkTargetResult {
    let address = match (target.host, target.port).to_socket_addrs() {
        Ok(mut addresses) => match addresses.next() {
            Some(address) => address,
            None => {
                return NetworkTargetResult::failure(
                    target,
                    "Não foi possível resolver o endereço.".to_string(),
                )
            }
        },
        Err(error) => {
            return NetworkTargetResult::failure(
                target,
                format!("Falha de DNS: {}", error),
            )
        }
    };

    let mut latencies: Vec<f64> = Vec::with_capacity(SAMPLES);

    for index in 0..SAMPLES {
        let started = Instant::now();
        match TcpStream::connect_timeout(&address, CONNECT_TIMEOUT) {
            Ok(stream) => {
                latencies.push(started.elapsed().as_secs_f64() * 1_000.0);
                drop(stream);
            }
            Err(_) if index == 0 => {
                return NetworkTargetResult::failure(
                    target,
                    "Sem resposta (porta 443 bloqueada ou servidor indisponível).".to_string(),
                )
            }
            Err(_) => {}
        }

        if index + 1 < SAMPLES {
            std::thread::sleep(SAMPLE_GAP);
        }
    }

    if latencies.is_empty() {
        return NetworkTargetResult::failure(target, "Sem amostras válidas.".to_string());
    }

    let avg = latencies.iter().sum::<f64>() / latencies.len() as f64;
    let min = latencies.iter().cloned().fold(f64::INFINITY, f64::min);
    let jitter = if latencies.len() > 1 {
        latencies
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).abs())
            .sum::<f64>()
            / (latencies.len() - 1) as f64
    } else {
        0.0
    };

    NetworkTargetResult {
        id: target.id.to_string(),
        name: target.name.to_string(),
        region: target.region.to_string(),
        ok: true,
        avg_ms: (avg * 10.0).round() / 10.0,
        min_ms: (min * 10.0).round() / 10.0,
        jitter_ms: (jitter * 10.0).round() / 10.0,
        samples: latencies.len(),
        error: None,
    }
}

/// Tests every reference endpoint in parallel.
pub fn test_all() -> Vec<NetworkTargetResult> {
    std::thread::scope(|scope| {
        let handles: Vec<_> = TARGETS
            .iter()
            .map(|target| scope.spawn(move || measure(target)))
            .collect();

        handles
            .into_iter()
            .map(|handle| {
                handle.join().unwrap_or_else(|_| NetworkTargetResult {
                    id: "unknown".to_string(),
                    name: "Unknown".to_string(),
                    region: "-".to_string(),
                    ok: false,
                    avg_ms: 0.0,
                    min_ms: 0.0,
                    jitter_ms: 0.0,
                    samples: 0,
                    error: Some("A medição falhou inesperadamente.".to_string()),
                })
            })
            .collect()
    })
}

fn run_hidden(program: &str, args: &[&str]) -> Result<std::process::Output, String> {
    super::hidden_command(program)
        .args(args)
        .output()
        .map_err(|e| format!("Não foi possível executar {}: {}", program, e))
}

fn command_failed(program: &str, output: &std::process::Output) -> String {
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let detail = if !stderr.is_empty() { stderr } else { stdout };
    if detail.is_empty() {
        format!("{} falhou (código {}).", program, output.status)
    } else {
        format!("{}: {}", program, detail)
    }
}

/// Physical adapters that are currently up, via PowerShell's NetAdapter module.
fn active_adapters() -> Result<Vec<String>, String> {
    let script = "Get-NetAdapter -Physical | Where-Object Status -eq 'Up' | ForEach-Object { $_.Name }";
    let output = run_hidden(
        "powershell",
        &[
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ],
    )?;

    if !output.status.success() {
        return Err(command_failed("powershell", &output));
    }

    let adapters: Vec<String> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect();

    if adapters.is_empty() {
        return Err("Nenhum adaptador de rede físico ativo foi encontrado.".to_string());
    }

    Ok(adapters)
}

fn dns_pair(provider: &str) -> Option<(&'static str, &'static str, &'static str)> {
    match provider {
        "cloudflare" => Some(("Cloudflare", "1.1.1.1", "1.0.0.1")),
        "google" => Some(("Google", "8.8.8.8", "8.8.4.4")),
        "quad9" => Some(("Quad9", "9.9.9.9", "149.112.112.112")),
        _ => None,
    }
}

/// Applies a DNS provider to every active physical adapter.
/// `provider` = cloudflare | google | quad9 | dhcp (Automatic).
pub fn set_dns(provider: &str) -> Result<String, String> {
    let adapters = active_adapters()?;
    let pair = dns_pair(provider);

    if pair.is_none() && provider != "dhcp" {
        return Err("Fornecedor de DNS desconhecido.".to_string());
    }

    let mut failures: Vec<String> = Vec::new();

    for adapter in &adapters {
        let name_arg = format!("name={}", adapter);
        let result = match pair {
            Some((_, primary, secondary)) => {
                let primary_output = run_hidden(
                    "netsh",
                    &["interface", "ipv4", "set", "dns", &name_arg, "static", primary, "primary"],
                )?;
                if !primary_output.status.success() {
                    Err(command_failed("netsh", &primary_output))
                } else {
                    let secondary_output = run_hidden(
                        "netsh",
                        &[
                            "interface", "ipv4", "add", "dns", &name_arg, secondary, "index=2",
                        ],
                    )?;
                    if secondary_output.status.success() {
                        Ok(())
                    } else {
                        Err(command_failed("netsh", &secondary_output))
                    }
                }
            }
            None => {
                let output = run_hidden(
                    "netsh",
                    &["interface", "ipv4", "set", "dns", &name_arg, "dhcp"],
                )?;
                if output.status.success() {
                    Ok(())
                } else {
                    Err(command_failed("netsh", &output))
                }
            }
        };

        if let Err(error) = result {
            failures.push(format!("{}: {}", adapter, error));
        }
    }

    // Flush the resolver cache even if some adapter failed.
    if let Ok(output) = run_hidden("ipconfig", &["/flushdns"]) {
        let _ = output.status.success();
    }

    if !failures.is_empty() {
        return Err(format!(
            "Alguns adaptadores não foram alterados (executa o OTM como administrador): {}",
            failures.join(" | ")
        ));
    }

    let label = pair.map(|(name, _, _)| name).unwrap_or("Automático (DHCP)");
    Ok(format!(
        "DNS definido para {} em {} adaptador(es): {}.",
        label,
        adapters.len(),
        adapters.join(", ")
    ))
}
