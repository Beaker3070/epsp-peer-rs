//! EPSP (P2P地震情報) ピアクライアント Rust移植 Phase 1: CLIデーモン。
//! 参加・維持・ピア中継・イベントログ。GUIはPhase 2。
//! 地震感知情報の送信は行わない (署名APIのみ実装)。

use std::time::Duration;

use epsp_peer_rs::core::CoreHandle;
use epsp_peer_rs::state::Config;

fn parse_config() -> (Config, Option<u64>, Option<u64>) {
    let mut config = Config::default();
    let mut run_seconds: Option<u64> = None;
    let mut send_after_seconds: Option<u64> = None;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    let env = |k: &str| std::env::var(k).ok();
    if let Some(v) = env("EPSP_AREA_CODE") {
        config.area_code = v.parse().unwrap_or(config.area_code);
    }
    if let Some(v) = env("EPSP_PORT") {
        config.port = v.parse().unwrap_or(config.port);
    }
    if let Some(v) = env("EPSP_MAX_CONNECTIONS") {
        config.max_connections = v.parse().unwrap_or(config.max_connections);
    }
    if let Some(v) = env("EPSP_SERVERS") {
        config.servers = v.split(',').map(|s| s.trim().to_string()).collect();
    }
    while i < args.len() {
        let (key, val) = match args[i].split_once('=') {
            Some((k, v)) => (k.to_string(), Some(v.to_string())),
            None => (args[i].clone(), args.get(i + 1).cloned()),
        };
        let mut consumed = 1;
        match key.as_str() {
            "--area-code" => {
                config.area_code = val.and_then(|v| v.parse().ok()).unwrap_or(config.area_code);
                consumed = 2;
            }
            "--port" => {
                config.port = val.and_then(|v| v.parse().ok()).unwrap_or(config.port);
                consumed = 2;
            }
            "--max-connections" => {
                config.max_connections = val
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(config.max_connections);
                consumed = 2;
            }
            "--servers" => {
                if let Some(v) = val {
                    config.servers = v.split(',').map(|s| s.trim().to_string()).collect();
                }
                consumed = 2;
            }
            "--run-seconds" => {
                run_seconds = val.and_then(|v| v.parse().ok());
                consumed = 2;
            }
            "--send-after-seconds" => {
                send_after_seconds = val.and_then(|v| v.parse().ok());
                consumed = 2;
            }
            "--no-port-open" => {
                config.is_port_open = false;
            }
            "--help" | "-h" => {
                println!("epsp-peer-rs [--area-code N] [--port N] [--max-connections N] [--servers host:port,...] [--no-port-open] [--run-seconds N] [--send-after-seconds N (loopback servers only)]");
                std::process::exit(0);
            }
            other => eprintln!("unknown argument: {}", other),
        }
        i += consumed;
    }
    (config, run_seconds, send_after_seconds)
}

fn main() {
    let (config, run_seconds, send_after_seconds) = parse_config();
    println!(
        "[main] epsp-peer-rs area={} port={} max_connections={} servers={:?}",
        config.formatted_area_code(),
        config.port,
        config.max_connections,
        config.servers
    );
    if send_after_seconds.is_some()
        && !config
            .servers
            .iter()
            .all(|s| s.starts_with("127.0.0.1:") || s.starts_with("localhost:"))
    {
        eprintln!("[main] --send-after-seconds is restricted to loopback servers");
        std::process::exit(2);
    }
    let mut core = CoreHandle::start(config);
    let mut sent = false;
    let start = std::time::Instant::now();
    loop {
        while let Ok(event) = core.events.try_recv() {
            println!("[main] event {} {}", event.kind_label(), event.title());
        }
        if let Some(after) = send_after_seconds {
            if !sent && start.elapsed().as_secs() >= after {
                println!("[main] send_userquake={}", core.send_userquake());
                sent = true;
            }
        }
        if let Some(limit) = run_seconds {
            if start.elapsed().as_secs() >= limit {
                println!("[main] run-seconds reached, parting");
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    core.stop();
    println!("[main] done");
}
