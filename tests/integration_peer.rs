use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use epsp_peer_rs::core::CoreHandle;
use epsp_peer_rs::packet::Packet;
use epsp_peer_rs::state::Config;
use epsp_peer_rs::timeutil;

fn read_packet(reader: &mut BufReader<TcpStream>) -> Packet {
    let mut line = Vec::new();
    reader.read_until(b'\n', &mut line).expect("read packet");
    Packet::parse(&line).expect("parse packet")
}
fn write_line(stream: &mut TcpStream, line: &str) {
    stream.write_all(line.as_bytes()).unwrap();
    stream.write_all(b"\r\n").unwrap();
}

/// 疑似サーバ。鍵割当は295、ポート開放チェックは未開放を返す。
/// 受信コードを codes_tx へ送る。接続ごとに join/maintain/part を処理。
fn spawn_fake_server(peer_ports: Vec<u16>, codes_tx: mpsc::Sender<i32>) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { break };
            let peer_ports = peer_ports.clone();
            let codes_tx = codes_tx.clone();
            std::thread::spawn(move || {
                stream
                    .set_read_timeout(Some(Duration::from_secs(15)))
                    .unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                write_line(&mut stream, "211 1");
                let _ = read_packet(&mut reader);
                write_line(&mut stream, "212 1 0.38:local-fake:1");
                loop {
                    let packet = read_packet(&mut reader);
                    let _ = codes_tx.send(packet.code);
                    match packet.code {
                        113 => write_line(&mut stream, "233 1 933"),
                        114 => write_line(&mut stream, "234 1 0"), // ポート未開放
                        115 => {
                            let fields: Vec<String> = peer_ports
                                .iter()
                                .enumerate()
                                .map(|(i, p)| format!("127.0.0.1,{p},{}", i + 2))
                                .collect();
                            write_line(&mut stream, &format!("235 1 {}", fields.join(":")));
                        }
                        155 => {}
                        116 => write_line(&mut stream, "236 1 2"),
                        117 => write_line(&mut stream, "295 1"), // 鍵割当拒否
                        124 => write_line(&mut stream, "295 1"),
                        123 => write_line(&mut stream, "243 1"),
                        127 => write_line(&mut stream, "247 1 225,2"),
                        118 => {
                            let now = timeutil::format_epsp_time(timeutil::now_jst_naive());
                            write_line(&mut stream, &format!("238 1 {now}"));
                        }
                        128 => write_line(&mut stream, "248 1"),
                        119 => {
                            write_line(&mut stream, "239 1");
                            break;
                        }
                        other => panic!("unexpected server code {other}"),
                    }
                }
            });
        }
    });
    port
}

/// 疑似ピア。ハンドシェイク後、受信行を lines_tx へ送り、
/// send_rx から受けた行をそのまま送る。
fn spawn_fake_peer(
    id: i32,
    lines_tx: mpsc::Sender<Vec<u8>>,
    send_rx: mpsc::Receiver<String>,
) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_millis(200)))
            .unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        write_line(&mut stream, "614 1 0.38:local-test:1");
        assert_eq!(read_packet(&mut reader).code, 634);
        write_line(&mut stream, "612 1");
        assert_eq!(read_packet(&mut reader).code, 632);
        let _ = id;
        loop {
            if let Ok(line) = send_rx.try_recv() {
                write_line(&mut stream, &line);
            }
            let mut line = Vec::new();
            match reader.read_until(b'\n', &mut line) {
                Ok(0) => break,
                Ok(_) => {
                    let _ = lines_tx.send(line);
                }
                Err(_) => {}
            }
        }
    });
    port
}

fn wait_joined(core: &CoreHandle, connections: usize) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let status = core.status();
        if status.joined && status.connections == connections {
            return;
        }
        assert!(Instant::now() < deadline, "join timeout: {status:?}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn key_295_and_closed_port_still_joins_maintains_and_parts() {
    let (codes_tx, codes_rx) = mpsc::channel::<i32>();
    let server_port = spawn_fake_server(vec![], codes_tx);
    let config = Config {
        area_code: 225,
        port: 0,
        max_connections: 4,
        is_port_open: true,
        servers: vec![format!("127.0.0.1:{server_port}")],
        maintain_interval_secs: 2,
    };
    let mut core = CoreHandle::start(config);
    wait_joined(&core, 0);
    let status = core.status();
    assert!(!status.has_key, "295では鍵なしで続行する");
    assert!(!status.port_opened, "ポート未開放でも参加を継続する");

    // maintain (123) が来るまで待つ
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut saw_maintain = false;
    while Instant::now() < deadline && !saw_maintain {
        if let Ok(code) = codes_rx.recv_timeout(Duration::from_millis(200)) {
            saw_maintain = code == 123;
        }
    }
    assert!(saw_maintain, "maintain echo が送られる");

    core.stop();
    // part (128) が送られる
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut saw_part = false;
    while Instant::now() < deadline && !saw_part {
        if let Ok(code) = codes_rx.recv_timeout(Duration::from_millis(200)) {
            saw_part = code == 128;
        }
    }
    assert!(saw_part, "part が送られる");
}

#[test]
fn relay_dedup_and_invalid_signature_bytes_preserved() {
    let (a_lines_tx, _a_lines_rx) = mpsc::channel::<Vec<u8>>();
    let (a_send_tx, a_send_rx) = mpsc::channel::<String>();
    let (b_lines_tx, b_lines_rx) = mpsc::channel::<Vec<u8>>();
    let (_b_send_tx, b_send_rx) = mpsc::channel::<String>();
    let peer_a = spawn_fake_peer(2, a_lines_tx, a_send_rx);
    let peer_b = spawn_fake_peer(3, b_lines_tx, b_send_rx);

    let (codes_tx, _codes_rx) = mpsc::channel::<i32>();
    let server_port = spawn_fake_server(vec![peer_a, peer_b], codes_tx);
    let config = Config {
        area_code: 225,
        port: 0,
        max_connections: 4,
        is_port_open: true,
        servers: vec![format!("127.0.0.1:{server_port}")],
        maintain_interval_secs: 0,
    };
    let mut core = CoreHandle::start(config);
    wait_joined(&core, 2);

    // 無効署名の地震情報551。表示対象にはならないが中継は続く。
    // フィールドは本家形式 (署名:期限:公開鍵:鍵署名 等) のダミー。
    let expire = timeutil::format_epsp_time(timeutil::now_jst_naive() + 3600);
    let line = format!(
        "551 1 AAAA:{expire}:2026/12/27 12-00-00,40,0,1,千葉県東方沖,60,5.0,0,35.5,140.8,気象庁:-千葉県,+40,*千葉市中央区"
    );
    a_send_tx.send(line.clone()).unwrap();

    // Bへ中継され、バイト列が保存される (hopだけ+1)
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut relayed = None;
    while Instant::now() < deadline && relayed.is_none() {
        if let Ok(bytes) = b_lines_rx.recv_timeout(Duration::from_millis(200)) {
            let text = String::from_utf8_lossy(&bytes).trim().to_string();
            if text.starts_with("551 ") {
                relayed = Some(text);
            }
        }
    }
    let relayed = relayed.expect("relay to peer B");
    let expected = line.replacen("551 1 ", "551 2 ", 1);
    assert_eq!(relayed, expected, "中継バイト列はhop以外不変");

    // 同じパケットを再送しても重複排除で中継されない
    a_send_tx.send(line).unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline {
        if let Ok(bytes) = b_lines_rx.recv_timeout(Duration::from_millis(200)) {
            let text = String::from_utf8_lossy(&bytes);
            assert!(!text.starts_with("551 "), "重複は中継されない: {text}");
        }
    }

    // 無効署名イベントはUI用チャネルへ渡されない
    assert!(
        core.events.try_recv().is_err(),
        "無効署名イベントは表示対象外"
    );
    core.stop();
}
