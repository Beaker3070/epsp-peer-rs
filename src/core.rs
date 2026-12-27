//! ピア参加・維持ループ。CLIとGUIで共用し、イベントをチャネルで渡す。
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;

use crate::crypto;
use crate::events::EpspEvent;
use crate::packet::Packet;
use crate::peer::PeerManager;
use crate::server::{OperationResult, ProcessType, ServerClient};
use crate::state::{Config, SharedState};

#[derive(Clone, Debug, Default)]
pub struct StatusSnapshot {
    pub joined: bool,
    pub peer_id: i32,
    pub connections: usize,
    pub port_opened: bool,
    pub port_listening: bool,
    pub has_key: bool,
    pub area_peer_total: i32,
}

pub struct CoreHandle {
    pub state: Arc<SharedState>,
    pub peers: Arc<PeerManager>,
    pub events: mpsc::Receiver<EpspEvent>,
    stop: Arc<AtomicBool>,
    joined: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}
impl CoreHandle {
    pub fn start(config: Config) -> Self {
        let state = Arc::new(SharedState::new(config));
        let (tx, rx) = mpsc::channel::<EpspEvent>();
        let peers = PeerManager::new_with_events(state.clone(), Some(tx));
        peers.start_listener();
        let stop = Arc::new(AtomicBool::new(false));
        let joined = Arc::new(AtomicBool::new(false));
        let (st, pr, sp, jn) = (state.clone(), peers.clone(), stop.clone(), joined.clone());
        let thread = std::thread::spawn(move || run_loop(st, pr, sp, jn));
        Self {
            state,
            peers,
            events: rx,
            stop,
            joined,
            thread: Some(thread),
        }
    }
    pub fn status(&self) -> StatusSnapshot {
        StatusSnapshot {
            joined: self.joined.load(Ordering::SeqCst),
            peer_id: self.state.peer_id(),
            connections: self.peers.connections(),
            port_opened: self.state.is_port_opened.load(Ordering::SeqCst),
            port_listening: self.state.is_port_listening.load(Ordering::SeqCst),
            has_key: self.state.key.lock().unwrap().is_some(),
            area_peer_total: self.state.peer_count(),
        }
    }
    /// 地震感知情報 (555) を接続中ピア全員へ送信する。
    /// 本家 MediatorContext.SendUserquake と同じ条件・フィールド順。
    pub fn send_userquake(&self) -> bool {
        let Some(packet) = build_userquake_packet(&self.state) else {
            return false;
        };
        if self.peers.connections() == 0 {
            return false;
        }
        self.peers.send_all(&packet);
        println!(
            "[core] userquake sent area={}",
            self.state.config.formatted_area_code()
        );
        true
    }
    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn run_loop(
    state: Arc<SharedState>,
    peers: Arc<PeerManager>,
    stop: Arc<AtomicBool>,
    joined: Arc<AtomicBool>,
) {
    let client = ServerClient {
        state: state.clone(),
        peers: peers.clone(),
    };
    // 参加 (失敗したら間隔を空けて再試行。停止要求で中断)
    let mut ok = false;
    for attempt in 1..=5 {
        if stop.load(Ordering::SeqCst) {
            break;
        }
        match client.run(ProcessType::Join) {
            OperationResult::Successful => {
                ok = true;
                break;
            }
            r => {
                eprintln!("[core] join attempt {} result={:?}", attempt, r);
                for _ in 0..10 {
                    if stop.load(Ordering::SeqCst) {
                        break;
                    }
                    std::thread::sleep(Duration::from_secs(1));
                }
            }
        }
    }
    if !ok {
        eprintln!("[core] join failed");
        peers.disconnect_all();
        return;
    }
    joined.store(true, Ordering::SeqCst);
    println!(
        "[core] joined: peer_id={} connections={} port_opened={}",
        state.peer_id(),
        peers.connections(),
        state.is_port_opened.load(Ordering::SeqCst)
    );

    let (mut tick, mut last_echo_tick) = (0u64, 0u64);
    while !stop.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_secs(1));
        tick += 1;
        if tick % 120 == 0 {
            peers.echo_tick();
        }
        let threshold = if state.config.maintain_interval_secs > 0 {
            state.config.maintain_interval_secs
        } else if peers.connections() < 2 {
            60
        } else {
            600
        };
        if tick - last_echo_tick > threshold {
            match client.run(ProcessType::Maintain) {
                OperationResult::Successful => last_echo_tick = tick,
                r => {
                    eprintln!("[core] maintain result={:?}, rejoining", r);
                    if client.run(ProcessType::Join) == OperationResult::Successful {
                        last_echo_tick = tick;
                    }
                }
            }
        }
    }
    let _ = client.run(ProcessType::Part);
    peers.disconnect_all();
    joined.store(false, Ordering::SeqCst);
    println!("[core] done");
}

/// 鍵・ピアID・地域コードが揃っている場合だけ 555 パケットを作る。
pub fn build_userquake_packet(state: &SharedState) -> Option<Packet> {
    let peer_id = state.peer_id();
    if peer_id <= 0 || state.config.area_code < 0 {
        return None;
    }
    let key = state.key.lock().unwrap().clone()?;
    if key.private_key.is_empty() || key.is_expired(state.protocol_now()) {
        return None;
    }
    let result = crypto::sign_userquake(
        peer_id,
        &key.private_key,
        &state.config.formatted_area_code(),
        state.protocol_now(),
    )?;
    Some(Packet::from_strs(
        555,
        1,
        &[
            &result.signature,
            &result.expire,
            &key.public_key,
            &key.signature,
            &key.expire,
            &result.data,
        ],
    ))
}
