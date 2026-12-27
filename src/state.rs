//! 共有状態 (ピアID・鍵・地域ピア数・時刻オフセット・設定)
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64, Ordering};
use std::sync::Mutex;

use crate::timeutil;

#[derive(Clone, Debug)]
pub struct KeyData {
    pub private_key: String,
    pub public_key: String,
    pub expire: String, // EPSP日時文字列
    pub signature: String,
}
impl KeyData {
    pub fn is_expired(&self, now_naive: i64) -> bool {
        timeutil::parse_epsp_time(&self.expire)
            .map(|t| t < now_naive)
            .unwrap_or(true)
    }
}

#[derive(Clone, Debug)]
pub struct Config {
    pub area_code: i32,
    pub port: u16,
    pub max_connections: usize,
    pub is_port_open: bool, // ポート開放チェックを要求するか
    pub servers: Vec<String>,
    /// 維持接続の間隔秒。0 は接続数に応じた既定値。
    pub maintain_interval_secs: u64,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            area_code: 350,
            port: 6911,
            max_connections: 4,
            is_port_open: true,
            servers: vec![
                "p2pquake.ddo.jp:6910".into(),
                "www.p2pquake.net:6910".into(),
                "p2pquake.info:6910".into(),
                "p2pquake.xyz:6910".into(),
            ],
            maintain_interval_secs: 0,
        }
    }
}
impl Config {
    pub fn formatted_area_code(&self) -> String {
        format!("{:03}", self.area_code)
    }
}

pub struct SharedState {
    pub config: Config,
    pub peer_id: AtomicI32,
    pub key: Mutex<Option<KeyData>>,
    pub area_peers: Mutex<HashMap<String, i32>>,
    pub time_offset: AtomicI64, // protocol - local(JST壁時計)
    pub is_port_opened: AtomicBool,
    pub is_port_listening: AtomicBool,
}
impl SharedState {
    pub fn new(config: Config) -> Self {
        Self {
            config,
            peer_id: AtomicI32::new(0),
            key: Mutex::new(None),
            area_peers: Mutex::new(HashMap::new()),
            time_offset: AtomicI64::new(0),
            is_port_opened: AtomicBool::new(false),
            is_port_listening: AtomicBool::new(false),
        }
    }
    pub fn peer_id(&self) -> i32 {
        self.peer_id.load(Ordering::SeqCst)
    }
    pub fn protocol_now(&self) -> i64 {
        timeutil::now_jst_naive() + self.time_offset.load(Ordering::SeqCst)
    }
    pub fn peer_count(&self) -> i32 {
        self.area_peers.lock().unwrap().values().sum()
    }
}
