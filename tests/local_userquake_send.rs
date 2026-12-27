use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use epsp_peer_rs::core::CoreHandle;
use epsp_peer_rs::crypto::verify_userquake_data_signature;
use epsp_peer_rs::packet::{encode_sjis, Packet};
use epsp_peer_rs::state::Config;
use epsp_peer_rs::timeutil;

const TEST_PRIV: &str = "MIICeAIBADANBgkqhkiG9w0BAQEFAASCAmIwggJeAgEAAoGBAPDLYTw90r7zz2/JfXy6OZZpLMeHZ5CCj0vkeFEQqPLCSF4b7468WQFZtI25gqCCvKlNvV+S0ZN8n8WOfTVtjdTi2xQwGwjalthn9bS02YLCOLUfTNZOBoW/Aal6GG6vXMJrjjhV+P4QSiYvoKjPj1tT93yCChZLxwV7Ycyh8JjzAgMBAAECgYEAtWt2Qi4ON2J4eq/jhPLF6qYpX9eL1twXXMWxRNp5gBWS8py3m+IaaSMOHu2TFp4JyMFSmcyDbEysD+twOK3m+fUjhqHB8yQ0zqi+14n56QurOANFd+Y2gYnQ8BMznhc0+cxHaBIgIT9tf7GuQvq4I/4jMWEy2wZcjXH2pSNtGRECQQD53Q6vZDrsoTgszs38KtdPWyE+4cg1sJdx7DJ8mCNJr73w/E/jBwZoiiwG5jsLJ4P0gkh2fDBlF3InRF53tIspAkEA9rVNsRKxDO1nYQnVvNPhJdTVNzIN/4pybH1cDOKtDM5oAuyDI5/8j+w8y7t3q341i2V3Ib+TYxeu6xhhR+eiuwJBAPXkDOKgIbjjQ7Qc5OungXJP/Vyzt2LW4YM0bc7drcSDVcpFk5yZOj5A0+kKQ8rLXXmPiR5JQxsJQsbP6qOlIlkCQGtuul1g0V7axwj32m63KbVqwEqf7n6YUImz8XDfCRKpk5uqWNUbp0UZT8Q8Z7lzZWfFkKJOpaUiPBa+cCZ61V8CQQDcjnaCnzCerzlZ1GWXadWRSEgGdbQNlg6QY+mU9yYTCVXgUVJ/tfahQ0HHRE1L3n1GHteck3o2odC/sNSCNhd/";
const TEST_PUB: &str = "MIGfMA0GCSqGSIb3DQEBAQUAA4GNADCBiQKBgQDwy2E8PdK+889vyX18ujmWaSzHh2eQgo9L5HhREKjywkheG++OvFkBWbSNuYKggrypTb1fktGTfJ/Fjn01bY3U4tsUMBsI2pbYZ/W0tNmCwji1H0zWTgaFvwGpehhur1zCa444Vfj+EEomL6Coz49bU/d8ggoWS8cFe2HMofCY8wIDAQAB";

fn read_packet(reader: &mut BufReader<TcpStream>) -> Packet {
    let mut line = Vec::new();
    reader.read_until(b'\n', &mut line).expect("read packet");
    Packet::parse(&line).expect("parse packet")
}

fn write_line(stream: &mut TcpStream, line: &str) {
    stream.write_all(line.as_bytes()).unwrap();
    stream.write_all(b"\r\n").unwrap();
}

#[test]
fn local_fake_server_and_peer_receive_signed_userquake() {
    let peer_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let peer_port = peer_listener.local_addr().unwrap().port();
    let (packet_tx, packet_rx) = mpsc::channel::<Packet>();
    std::thread::spawn(move || {
        let (mut stream, _) = peer_listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        write_line(&mut stream, "614 1 0.38:local-test:1");
        assert_eq!(read_packet(&mut reader).code, 634);
        write_line(&mut stream, "612 1");
        assert_eq!(read_packet(&mut reader).code, 632);
        packet_tx.send(read_packet(&mut reader)).unwrap();
    });

    let server_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let server_port = server_listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for _ in 0..2 {
            let (mut stream, _) = server_listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(10)))
                .unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            write_line(&mut stream, "211 1");
            assert_eq!(read_packet(&mut reader).code, 131);
            write_line(&mut stream, "212 1 0.38:local-fake:1");
            loop {
                let packet = read_packet(&mut reader);
                match packet.code {
                    113 => write_line(&mut stream, "233 1 933"),
                    114 => write_line(&mut stream, "234 1 1"),
                    115 => write_line(&mut stream, &format!("235 1 127.0.0.1,{peer_port},2")),
                    155 => {}
                    116 => write_line(&mut stream, "236 1 2"),
                    117 => {
                        let expire = timeutil::format_epsp_time(timeutil::now_jst_naive() + 3600);
                        write_line(
                            &mut stream,
                            &format!("237 1 {TEST_PRIV}:{TEST_PUB}:{expire}:AAAA"),
                        );
                    }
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
        }
    });

    let config = Config {
        area_code: 225,
        port: 0,
        max_connections: 4,
        is_port_open: true,
        servers: vec![format!("127.0.0.1:{server_port}")],
        maintain_interval_secs: 0,
    };
    let mut core = CoreHandle::start(config);
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let status = core.status();
        if status.joined && status.has_key && status.connections == 1 {
            assert!(status.port_opened);
            break;
        }
        assert!(Instant::now() < deadline, "join timeout: {status:?}");
        std::thread::sleep(Duration::from_millis(50));
    }

    assert!(core.send_userquake());
    let packet = packet_rx.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(packet.code, 555);
    assert_eq!(packet.hop, 1);
    assert_eq!(packet.data.len(), 6);
    let data = packet.data_str(5).unwrap();
    assert!(data.ends_with(",225"), "data={data}");
    assert!(verify_userquake_data_signature(
        &encode_sjis(&data),
        &packet.data_str(1).unwrap(),
        &packet.data_str(0).unwrap(),
        &packet.data_str(2).unwrap(),
    ));
    core.stop();
}
