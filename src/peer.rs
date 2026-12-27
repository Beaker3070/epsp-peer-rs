//! ピア接続管理。C# Client/Peer/Manager/PeerManager.cs・Peer.cs・
//! Client/Peer/State/AbstractState.cs に対応。

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use crate::dedup::{DuplicateRemover, UserquakeDuplicateRemover};
use crate::events::{self, EpspEvent};
use crate::packet::Packet;
use crate::state::SharedState;

pub const PROTOCOL_VERSION: &str = "0.38";
pub const SOFTWARE_NAME: &str = "P2PQ_SharpClient";
pub const SOFTWARE_VERSION: &str = "compatible_0.35.013";
pub const ALLOW_PROTOCOL_VERSION: f64 = 0.30;

#[derive(Clone, Debug)]
pub struct PeerData {
    pub address: String,
    pub port: u16,
    pub peer_id: i32,
}

pub struct PeerConn {
    pub peer_data: Mutex<PeerData>,
    writer: Mutex<TcpStream>,
    pub last_echo: Mutex<Instant>,
    pub closed: AtomicBool,
}
impl PeerConn {
    pub fn send(&self, packet: &Packet) {
        if self.closed.load(Ordering::SeqCst) {
            return;
        }
        if let Ok(mut w) = self.writer.lock() {
            let mut bytes = packet.to_bytes();
            bytes.extend_from_slice(b"\r\n");
            if w.write_all(&bytes).is_err() {
                self.closed.store(true, Ordering::SeqCst);
            }
        }
    }
    pub fn disconnect(&self) {
        self.closed.store(true, Ordering::SeqCst);
        if let Ok(w) = self.writer.lock() {
            let _ = w.shutdown(std::net::Shutdown::Both);
        }
    }
    pub fn peer_id(&self) -> i32 {
        self.peer_data.lock().unwrap().peer_id
    }
}

pub struct PeerManager {
    pub state: Arc<SharedState>,
    peers: Mutex<Vec<Arc<PeerConn>>>,
    duplicate: DuplicateRemover,
    userquake_duplicate: UserquakeDuplicateRemover,
    inquiry: Mutex<HashMap<(String, String), Arc<PeerConn>>>,
    event_tx: Option<mpsc::Sender<EpspEvent>>,
}

impl PeerManager {
    pub fn new(state: Arc<SharedState>) -> Arc<Self> {
        Self::new_with_events(state, None)
    }
    pub fn new_with_events(
        state: Arc<SharedState>,
        event_tx: Option<mpsc::Sender<EpspEvent>>,
    ) -> Arc<Self> {
        Arc::new(Self {
            state,
            peers: Mutex::new(Vec::new()),
            duplicate: DuplicateRemover::default(),
            userquake_duplicate: UserquakeDuplicateRemover::default(),
            inquiry: Mutex::new(HashMap::new()),
            event_tx,
        })
    }

    pub fn connections(&self) -> usize {
        self.peers
            .lock()
            .unwrap()
            .iter()
            .filter(|p| !p.closed.load(Ordering::SeqCst))
            .count()
    }

    /// 待ち受け開始。成功したら true。
    pub fn start_listener(self: &Arc<Self>) -> bool {
        let port = self.state.config.port;
        match TcpListener::bind(("0.0.0.0", port)) {
            Ok(listener) => {
                self.state.is_port_listening.store(true, Ordering::SeqCst);
                let mgr = self.clone();
                std::thread::spawn(move || {
                    for stream in listener.incoming() {
                        match stream {
                            Ok(s) => mgr.add_from_socket(s),
                            Err(e) => eprintln!("[peer] accept error: {}", e),
                        }
                    }
                });
                true
            }
            Err(e) => {
                eprintln!("[peer] listen {} failed: {}", port, e);
                false
            }
        }
    }

    fn add_from_socket(self: &Arc<Self>, stream: TcpStream) {
        let remote = match stream.peer_addr() {
            Ok(a) => a,
            Err(_) => return,
        };
        // 最大接続数 (localhost除く)
        if self.connections() >= self.state.config.max_connections && !remote.ip().is_loopback() {
            return;
        }
        // 同一アドレス多重接続チェック
        {
            let peers = self.peers.lock().unwrap();
            if peers.iter().any(|p| {
                !p.closed.load(Ordering::SeqCst)
                    && p.peer_data.lock().unwrap().address == remote.ip().to_string()
            }) {
                return;
            }
        }
        let peer = self.register(
            stream,
            PeerData {
                address: remote.ip().to_string(),
                port: remote.port(),
                peer_id: -1,
            },
        );
        // 初期通信はAcceptした側から開始する (614)
        peer.send(&Packet::from_strs(
            614,
            1,
            &[PROTOCOL_VERSION, SOFTWARE_NAME, SOFTWARE_VERSION],
        ));
    }

    pub fn connect(self: &Arc<Self>, peer_data: PeerData) -> bool {
        let addr = format!("{}:{}", peer_data.address, peer_data.port);
        let sock_addr = match addr.parse() {
            Ok(a) => a,
            Err(_) => return false,
        };
        match TcpStream::connect_timeout(&sock_addr, Duration::from_secs(5)) {
            Ok(stream) => {
                self.register(stream, peer_data);
                true
            }
            Err(e) => {
                eprintln!("[peer] connect {} failed: {}", addr, e);
                false
            }
        }
    }

    fn register(self: &Arc<Self>, stream: TcpStream, peer_data: PeerData) -> Arc<PeerConn> {
        let _ = stream.set_nodelay(true);
        let reader_stream = stream.try_clone().expect("clone stream");
        let peer = Arc::new(PeerConn {
            peer_data: Mutex::new(peer_data),
            writer: Mutex::new(stream),
            last_echo: Mutex::new(Instant::now()),
            closed: AtomicBool::new(false),
        });
        self.peers.lock().unwrap().push(peer.clone());
        {
            let pd = peer.peer_data.lock().unwrap();
            println!(
                "[peer] connected: {}:{} peer_id={}",
                pd.address, pd.port, pd.peer_id
            );
        }
        let mgr = self.clone();
        let p = peer.clone();
        std::thread::spawn(move || mgr.read_loop(p, reader_stream));
        peer
    }

    fn read_loop(self: Arc<Self>, peer: Arc<PeerConn>, stream: TcpStream) {
        let mut reader = BufReader::new(stream);
        loop {
            let mut line = Vec::new();
            match reader.read_until(b'\n', &mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    if let Some(packet) = Packet::parse(&line) {
                        self.handle_packet(&peer, packet);
                    }
                }
            }
            if peer.closed.load(Ordering::SeqCst) {
                break;
            }
        }
        peer.closed.store(true, Ordering::SeqCst);
        self.peers
            .lock()
            .unwrap()
            .retain(|p| !Arc::ptr_eq(p, &peer));
        println!(
            "[peer] disconnected: peer_id={} (connections={})",
            peer.peer_id(),
            self.connections()
        );
    }

    fn handle_packet(&self, peer: &Arc<PeerConn>, packet: Packet) {
        match packet.code {
            // 通知系: データ数チェック後に中継処理へ
            551 if packet.data.len() == 4 => self.relay(peer, packet),
            552 if packet.data.len() == 3 => self.relay(peer, packet),
            555 if packet.data.len() == 6 => self.relay(peer, packet),
            556 if packet.data.len() == 6 => self.relay(peer, packet),
            561 if packet.data.len() == 3 => self.relay(peer, packet),
            615 if packet.data.len() == 2 => self.relay(peer, packet),
            635 if packet.data.len() == 5 => self.relay(peer, packet),
            614 => {
                // RequireProtocolVersion (server->client側として受信)
                if packet.data.len() != 3 {
                    return;
                }
                if !self.check_version(peer, &packet) {
                    peer.disconnect();
                    return;
                }
                peer.send(&Packet::from_strs(
                    634,
                    1,
                    &[PROTOCOL_VERSION, SOFTWARE_NAME, SOFTWARE_VERSION],
                ));
            }
            634 => {
                // ReplyProtocolVersion
                if packet.data.len() != 3 {
                    return;
                }
                if !self.check_version(peer, &packet) {
                    peer.disconnect();
                    return;
                }
                peer.send(&Packet::simple(612));
            }
            612 => peer.send(&Packet::from_strs(
                632,
                1,
                &[&self.state.peer_id().to_string()],
            )),
            632 => {
                if let Some(id) = packet.data_str(0).and_then(|s| s.parse::<i32>().ok()) {
                    peer.peer_data.lock().unwrap().peer_id = id;
                    println!("[peer] peer_id identified: {}", id);
                }
            }
            611 => peer.send(&Packet::simple(631)),
            631 => {
                *peer.last_echo.lock().unwrap() = Instant::now();
            }
            694 | 698 => peer.disconnect(),
            // 予約コード: データがあれば中継
            550 | 553..=554 | 557..=560 | 562..=589 | 620..=629 | 640..=649
                if !packet.data.is_empty() =>
            {
                self.relay(peer, packet);
            }
            _ => {}
        }
    }

    fn check_version(&self, peer: &Arc<PeerConn>, packet: &Packet) -> bool {
        match packet.data_str(0).and_then(|s| s.parse::<f64>().ok()) {
            Some(v) if v >= ALLOW_PROTOCOL_VERSION => true,
            _ => {
                peer.send(&Packet::from_strs(
                    694,
                    1,
                    &["Protocol_version_incompatible"],
                ));
                false
            }
        }
    }

    /// 重複除去・ホップ制限・イベント発火・中継 (PeerManager.Peer_ReadLine)
    fn relay(&self, sender: &Arc<PeerConn>, mut packet: Packet) {
        if self.duplicate.is_duplicate(&packet) {
            return;
        }
        let peer_count = self.state.peer_count() as f64;
        if (packet.hop as f64) > 10f64.max(peer_count.sqrt()) {
            return;
        }

        if let Some(mut event) = events::parse_event(&packet, &self.state) {
            if !event.is_valid() {
                // 本家 MediatorContext は Verification 有効時、無効署名・期限切れを
                // UIへ渡さない。中継自体は本家通り続ける。
                println!(
                    "[event] dropped invalid/expired code={} hop={}",
                    packet.code, packet.hop
                );
            } else {
                if packet.code == 555 {
                    let key = packet.data_str(2).unwrap_or_default();
                    if self
                        .userquake_duplicate
                        .is_duplicate(&key, self.state.protocol_now())
                    {
                        if let EpspEvent::Userquake { duplicate, .. } = &mut event {
                            *duplicate = true;
                        }
                    }
                }
                println!("[event] {} {}", event.kind_label(), event.title());
                if let Some(tx) = &self.event_tx {
                    let _ = tx.send(event);
                }
            }
        } else {
            println!(
                "[event] code={} hop={} data_fields={}",
                packet.code,
                packet.hop,
                packet.data.len()
            );
        }

        packet.hop += 1;

        // ネットワーク調査エコー
        if packet.code == 615 {
            self.send_except(&packet, sender);
            let reply = Packet::from_strs(
                635,
                1,
                &[
                    &packet.data_str(0).unwrap_or_default(),
                    &packet.data_str(1).unwrap_or_default(),
                    &self.state.peer_id().to_string(),
                    &self
                        .peers
                        .lock()
                        .unwrap()
                        .iter()
                        .map(|p| p.peer_id().to_string())
                        .collect::<Vec<_>>()
                        .join(","),
                    &(packet.hop - 2).to_string(),
                ],
            );
            sender.send(&reply);
            return;
        }
        if packet.code == 635 {
            let key = (
                packet.data_str(0).unwrap_or_default(),
                packet.data_str(1).unwrap_or_default(),
            );
            let target = self.inquiry.lock().unwrap().get(&key).cloned();
            match target {
                Some(p) if !p.closed.load(Ordering::SeqCst) => p.send(&packet),
                _ => self.send_except(&packet, sender),
            }
            return;
        }
        self.send_except(&packet, sender);
    }

    pub fn send_all(&self, packet: &Packet) {
        for p in self.peers.lock().unwrap().iter() {
            p.send(packet);
        }
    }
    fn send_except(&self, packet: &Packet, except: &Arc<PeerConn>) {
        for p in self.peers.lock().unwrap().iter() {
            if !Arc::ptr_eq(p, except) {
                p.send(packet);
            }
        }
    }

    /// 2分周期: 5分無応答ピア切断 + 611 ping (EchoTimer_Tick)
    pub fn echo_tick(&self) {
        let stale: Vec<Arc<PeerConn>> = self
            .peers
            .lock()
            .unwrap()
            .iter()
            .filter(|p| p.last_echo.lock().unwrap().elapsed() >= Duration::from_secs(300))
            .cloned()
            .collect();
        for p in stale {
            p.disconnect();
        }
        self.send_all(&Packet::simple(611));
    }

    pub fn disconnect_all(&self) {
        for p in self.peers.lock().unwrap().iter() {
            p.disconnect();
        }
        self.peers.lock().unwrap().clear();
    }
}

// AtomicI32 未使用警告回避
#[allow(dead_code)]
fn _unused(_: &AtomicI32) {}
