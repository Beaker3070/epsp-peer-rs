//! サーバ通信。C# Client/Client/State/* の参加・維持・終了シーケンスに対応。
//! 1回のサーバ接続で1プロセス (Join/Maintain/Part) を実行し、119/239で終了する。

use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use crate::packet::Packet;
use crate::peer::{PeerData, PeerManager, PROTOCOL_VERSION, SOFTWARE_NAME, SOFTWARE_VERSION};
use crate::state::{KeyData, SharedState};
use crate::timeutil;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProcessType {
    Join,
    Maintain,
    Part,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OperationResult {
    Successful,
    Retryable,
    Restartable,
    Fatal,
}

pub struct ServerClient {
    pub state: Arc<SharedState>,
    pub peers: Arc<PeerManager>,
}

struct Conn {
    reader: BufReader<TcpStream>,
    writer: TcpStream,
}
impl Conn {
    fn send_line(&mut self, line: &str) -> std::io::Result<()> {
        self.writer.write_all(line.as_bytes())?;
        self.writer.write_all(b"\r\n")
    }
    fn recv(&mut self) -> Option<Packet> {
        let mut line = Vec::new();
        match self.reader.read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => None,
            Ok(_) => Packet::parse(&line),
        }
    }
    /// 期待コードのいずれかが来るまで読む。エラーコードは Err(code)。
    fn expect(&mut self, codes: &[i32]) -> Result<Packet, i32> {
        loop {
            let p = self.recv().ok_or(-1)?;
            println!(
                "[server] recv {} hop={} fields={}",
                p.code,
                p.hop,
                p.data.len()
            );
            if codes.contains(&p.code) {
                return Ok(p);
            }
            if (291..=299).contains(&p.code) {
                return Err(p.code);
            }
            eprintln!("[server] unexpected code {} (waiting {:?})", p.code, codes);
        }
    }
}

impl ServerClient {
    /// サーバ一覧を順に試して1プロセス実行
    pub fn run(&self, process: ProcessType) -> OperationResult {
        for server in &self.state.config.servers {
            match self.run_once(server, process) {
                Ok(r) => return r,
                Err(e) => eprintln!("[server] {} failed: {}", server, e),
            }
        }
        OperationResult::Retryable
    }

    fn run_once(&self, server: &str, process: ProcessType) -> Result<OperationResult, String> {
        let addr: std::net::SocketAddr = {
            use std::net::ToSocketAddrs;
            server
                .to_socket_addrs()
                .map_err(|e| e.to_string())?
                .next()
                .ok_or("dns empty")?
        };
        let stream = TcpStream::connect_timeout(&addr, Duration::from_secs(10))
            .map_err(|e| e.to_string())?;
        let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
        let mut conn = Conn {
            reader: BufReader::new(stream.try_clone().map_err(|e| e.to_string())?),
            writer: stream,
        };
        println!("[server] connected {} process={:?}", server, process);

        // 211 RequireAllowVersion -> 131 プロトコルバージョン通知 -> 212
        conn.expect(&[211])
            .map_err(|c| format!("expect 211 got {}", c))?;
        conn.send_line(&format!(
            "131 1 {}:{}:{}",
            PROTOCOL_VERSION, SOFTWARE_NAME, SOFTWARE_VERSION
        ))
        .map_err(|e| e.to_string())?;
        let notice = conn
            .expect(&[212])
            .map_err(|c| format!("expect 212 got {}", c))?;
        println!(
            "[server] server protocol version: {}",
            notice.data_str(0).unwrap_or_default()
        );

        let result = match process {
            ProcessType::Join => self.join(&mut conn),
            ProcessType::Maintain => self.maintain(&mut conn),
            ProcessType::Part => self.part(&mut conn),
        };

        // 119 終了要求 -> 239
        let _ = conn.send_line("119 1");
        let _ = conn.expect(&[239]);
        result
    }

    fn join(&self, conn: &mut Conn) -> Result<OperationResult, String> {
        // 113 一時ピアID要求 -> 233
        conn.send_line("113 1").map_err(|e| e.to_string())?;
        let p = conn
            .expect(&[233])
            .map_err(|c| format!("expect 233 got {}", c))?;
        let peer_id: i32 = p
            .data_str(0)
            .and_then(|s| s.parse().ok())
            .ok_or("bad peer id")?;
        self.state.peer_id.store(peer_id, Ordering::SeqCst);
        println!("[server] temporary peer_id={}", peer_id);

        // ポート開放チェック (114 -> 234)。待ち受け中かつ設定有効な場合のみ
        if self.state.config.is_port_open && self.state.is_port_listening.load(Ordering::SeqCst) {
            conn.send_line(&format!("114 1 {}:{}", peer_id, self.state.config.port))
                .map_err(|e| e.to_string())?;
            let p = conn
                .expect(&[234])
                .map_err(|c| format!("expect 234 got {}", c))?;
            let opened = p.data_str(0).as_deref() == Some("1");
            self.state.is_port_opened.store(opened, Ordering::SeqCst);
            println!("[server] port {} opened={}", self.state.config.port, opened);
        } else {
            self.state.is_port_opened.store(false, Ordering::SeqCst);
            println!(
                "[server] port check skipped (open={} listening={})",
                self.state.config.is_port_open,
                self.state.is_port_listening.load(Ordering::SeqCst)
            );
        }

        self.require_peer_data(conn, true)?;
        self.require_peer_id(conn)?;
        self.require_allocate_key(conn)?;
        self.require_area_peers(conn)?;
        self.require_protocol_time(conn)?;
        Ok(OperationResult::Successful)
    }

    fn maintain(&self, conn: &mut Conn) -> Result<OperationResult, String> {
        // 123 エコー -> 243
        conn.send_line(&format!(
            "123 1 {}:{}",
            self.state.peer_id(),
            self.peers.connections()
        ))
        .map_err(|e| e.to_string())?;
        conn.expect(&[243])
            .map_err(|c| format!("expect 243 got {}", c))?;

        let key_expired = {
            let key = self.state.key.lock().unwrap();
            key.as_ref()
                .map(|k| k.is_expired(self.state.protocol_now()))
                .unwrap_or(true)
        };
        if key_expired {
            self.require_reallocate_key(conn)?;
        }
        if self.peers.connections() <= 2 {
            self.require_peer_data(conn, false)?;
        }
        self.require_protocol_time(conn)?;
        Ok(OperationResult::Successful)
    }

    fn part(&self, conn: &mut Conn) -> Result<OperationResult, String> {
        let pubkey = self
            .state
            .key
            .lock()
            .unwrap()
            .as_ref()
            .map(|k| k.public_key.clone())
            .unwrap_or_else(|| "Unknown".into());
        conn.send_line(&format!("128 1 {}:{}", self.state.peer_id(), pubkey))
            .map_err(|e| e.to_string())?;
        match conn.expect(&[248]) {
            Ok(_) => Ok(OperationResult::Successful),
            Err(299) | Err(293) => Ok(OperationResult::Restartable),
            Err(c) => Err(format!("expect 248 got {}", c)),
        }
    }

    /// 115 ピアデータ要求 -> 235、接続して 155 で接続済みピアIDを通知
    fn require_peer_data(&self, conn: &mut Conn, _join: bool) -> Result<(), String> {
        conn.send_line(&format!("115 1 {}", self.state.peer_id()))
            .map_err(|e| e.to_string())?;
        let p = conn
            .expect(&[235])
            .map_err(|c| format!("expect 235 got {}", c))?;
        let mut connected_ids: Vec<String> = Vec::new();
        for field in &p.data {
            let s = crate::packet::decode_sjis(field);
            let parts: Vec<&str> = s.split(',').collect();
            if parts.len() < 3 {
                continue;
            }
            let (addr, port, id) = (
                parts[0].to_string(),
                parts[1].parse::<u16>().unwrap_or(0),
                parts[2].parse::<i32>().unwrap_or(-1),
            );
            if self.peers.connections() >= self.state.config.max_connections {
                break;
            }
            if self.peers.connect(PeerData {
                address: addr,
                port,
                peer_id: id,
            }) {
                connected_ids.push(id.to_string());
            }
        }
        println!(
            "[server] peer candidates={} connected={:?}",
            p.data.len(),
            connected_ids
        );
        conn.send_line(&format!("155 1 {}", connected_ids.join(":")))
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// 116 ピアID本割り当て要求 -> 236
    fn require_peer_id(&self, conn: &mut Conn) -> Result<(), String> {
        let datas = format!(
            "{}:{}:{}:{}:{}",
            self.state.peer_id(),
            self.state.config.port,
            self.state.config.formatted_area_code(),
            self.peers.connections(),
            self.state.config.max_connections
        );
        conn.send_line(&format!("116 1 {}", datas))
            .map_err(|e| e.to_string())?;
        conn.expect(&[236])
            .map_err(|c| format!("expect 236 got {}", c))?;
        println!("[server] peer_id allocated: {}", self.state.peer_id());
        Ok(())
    }

    /// 117 鍵割当要求 -> 237 (295は鍵なしで続行)
    fn require_allocate_key(&self, conn: &mut Conn) -> Result<(), String> {
        conn.send_line(&format!("117 1 {}", self.state.peer_id()))
            .map_err(|e| e.to_string())?;
        match conn.expect(&[237]) {
            Ok(p) => {
                self.store_key(&p);
                Ok(())
            }
            Err(295) => {
                eprintln!("[server] key cannot allocate (295), continue without key");
                Ok(())
            }
            Err(c) => Err(format!("expect 237 got {}", c)),
        }
    }

    /// 124 鍵再割当要求 -> 244 (295は続行)
    fn require_reallocate_key(&self, conn: &mut Conn) -> Result<(), String> {
        let privkey = self
            .state
            .key
            .lock()
            .unwrap()
            .as_ref()
            .map(|k| k.private_key.clone())
            .unwrap_or_else(|| "Unknown".into());
        conn.send_line(&format!("124 1 {}:{}", self.state.peer_id(), privkey))
            .map_err(|e| e.to_string())?;
        match conn.expect(&[244]) {
            Ok(p) => {
                self.store_key(&p);
                Ok(())
            }
            Err(295) => {
                eprintln!("[server] key cannot reallocate (295)");
                Ok(())
            }
            Err(c) => Err(format!("expect 244 got {}", c)),
        }
    }

    fn store_key(&self, p: &Packet) {
        if p.data.len() >= 4 {
            let key = KeyData {
                private_key: p.data_str(0).unwrap_or_default(),
                public_key: p.data_str(1).unwrap_or_default(),
                expire: p.data_str(2).unwrap_or_default(),
                signature: p.data_str(3).unwrap_or_default(),
            };
            println!("[server] key allocated, expire={}", key.expire);
            *self.state.key.lock().unwrap() = Some(key);
        }
    }

    /// 127 地域ピア数要求 -> 247
    fn require_area_peers(&self, conn: &mut Conn) -> Result<(), String> {
        conn.send_line("127 1").map_err(|e| e.to_string())?;
        let p = conn
            .expect(&[247])
            .map_err(|c| format!("expect 247 got {}", c))?;
        if let Some(body) = p.data_str(0) {
            let mut map = std::collections::HashMap::new();
            for item in body.split(';') {
                let mut it = item.split(',');
                if let (Some(k), Some(v)) = (it.next(), it.next()) {
                    if let Ok(n) = v.parse::<i32>() {
                        map.insert(k.to_string(), n);
                    }
                }
            }
            println!("[server] area peers total={}", map.values().sum::<i32>());
            *self.state.area_peers.lock().unwrap() = map;
        }
        Ok(())
    }

    /// 118 プロトコル時刻要求 -> 238
    fn require_protocol_time(&self, conn: &mut Conn) -> Result<(), String> {
        conn.send_line("118 1").map_err(|e| e.to_string())?;
        let p = conn
            .expect(&[238])
            .map_err(|c| format!("expect 238 got {}", c))?;
        if let Some(t) = p.data_str(0).and_then(|s| timeutil::parse_epsp_time(&s)) {
            let offset = t - timeutil::now_jst_naive();
            self.state.time_offset.store(offset, Ordering::SeqCst);
            println!("[server] protocol time offset={}s", offset);
        }
        Ok(())
    }
}
