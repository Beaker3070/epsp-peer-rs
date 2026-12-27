//! 受信イベントの構造化解析。C# PeerManager の Raise*Event に対応。
use crate::crypto;
use crate::packet::{decode_sjis, Packet};
use crate::state::SharedState;
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq)]
pub struct ObservationPoint {
    pub prefecture: String,
    pub scale: String,
    pub name: String,
}

/// イベントの由来。履歴保存可否やテスト表示判定に使う。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventOrigin {
    Live,
    StartupHistory,
    Sandbox,
    Test,
    Demo,
}

/// 地震感知情報の集計結果 (本家 Aggregator の評価)。
#[derive(Clone, Debug, PartialEq)]
pub struct UserquakeAggregation {
    pub count: usize,
    pub rate: f64,
    pub first_at: i64,
    pub last_at: i64,
    pub confidence: f64,
    pub area_counts: Vec<(String, usize, f64)>,
    pub detecting: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum EpspEvent {
    Earthquake {
        received_at: i64,
        origin: EventOrigin,
        valid_signature: bool,
        expired: bool,
        occurred_time: String,
        max_scale: String,
        tsunami_type: i32,
        info_type: i32,
        destination: String,
        depth: String,
        magnitude: String,
        is_correction: bool,
        latitude: Option<f64>,
        longitude: Option<f64>,
        issue_from: String,
        points: Vec<ObservationPoint>,
        comments: Vec<String>,
        raw: String,
    },
    Tsunami {
        received_at: i64,
        origin: EventOrigin,
        valid_signature: bool,
        expired: bool,
        cancelled: bool,
        regions: Vec<(String, String, bool)>,
        raw: String,
    },
    /// 緊急地震速報（警報）952 / 訓練953 / 取消954 / 続報955。
    /// 震源名コード (721-899) と対象府県コード (160-199, 360-399) を含む。
    Eew {
        received_at: i64,
        origin: EventOrigin,
        received_ms: i64,
        valid_signature: bool,
        expired: bool,
        is_test: bool,
        cancelled: bool,
        follow_up: bool,
        hypocenter_code: Option<i32>,
        area_codes: Vec<i32>,
        raw: String,
    },
    /// 緊急地震速報 発表検出 950 / 訓練951 (本家 EPSPEEWTestEventArgs)。
    /// 震源・地域情報は含まない。
    EewDetection {
        received_at: i64,
        origin: EventOrigin,
        received_ms: i64,
        valid_signature: bool,
        expired: bool,
        is_test: bool,
        raw: String,
    },
    Userquake {
        received_at: i64,
        origin: EventOrigin,
        valid_signature: bool,
        expired: bool,
        area_code: String,
        duplicate: bool,
        aggregation: Option<UserquakeAggregation>,
        raw: String,
    },
    AreaPeers {
        received_at: i64,
        origin: EventOrigin,
        valid_signature: bool,
        expired: bool,
        peers: HashMap<String, i32>,
    },
    Other {
        received_at: i64,
        origin: EventOrigin,
        code: i32,
        summary: String,
    },
}

impl EpspEvent {
    pub fn kind_label(&self) -> &'static str {
        match self {
            EpspEvent::Earthquake { .. } => "地震情報",
            EpspEvent::Tsunami { .. } => "津波情報",
            EpspEvent::Eew { is_test: true, .. } => "EEW(訓練)",
            EpspEvent::EewDetection { .. } => "緊急地震速報 発表検出",
            EpspEvent::Eew { .. } => "緊急地震速報",
            EpspEvent::Userquake { .. } => "地震感知情報",
            EpspEvent::AreaPeers { .. } => "地域ピア数",
            EpspEvent::Other { .. } => "その他",
        }
    }
    pub fn origin(&self) -> EventOrigin {
        match self {
            EpspEvent::Earthquake { origin, .. }
            | EpspEvent::Tsunami { origin, .. }
            | EpspEvent::Eew { origin, .. }
            | EpspEvent::EewDetection { origin, .. }
            | EpspEvent::Userquake { origin, .. }
            | EpspEvent::AreaPeers { origin, .. }
            | EpspEvent::Other { origin, .. } => *origin,
        }
    }
    pub fn received_at(&self) -> i64 {
        match self {
            EpspEvent::Earthquake { received_at, .. }
            | EpspEvent::Tsunami { received_at, .. }
            | EpspEvent::Eew { received_at, .. }
            | EpspEvent::EewDetection { received_at, .. }
            | EpspEvent::Userquake { received_at, .. }
            | EpspEvent::AreaPeers { received_at, .. }
            | EpspEvent::Other { received_at, .. } => *received_at,
        }
    }
    pub fn title(&self) -> String {
        match self {
            EpspEvent::Earthquake {
                destination,
                max_scale,
                magnitude,
                ..
            } => format!(
                "{} 最大震度{} M{}",
                destination,
                scale_label(max_scale),
                magnitude
            ),
            EpspEvent::Tsunami {
                cancelled: true, ..
            } => "解除".into(),
            EpspEvent::Tsunami { regions, .. } => format!("{}地域", regions.len()),
            EpspEvent::Eew {
                cancelled: true, ..
            } => "取消".into(),
            EpspEvent::Eew { area_codes, .. } => format!("対象{}区域", area_codes.len()),
            EpspEvent::EewDetection { is_test, .. } => {
                if *is_test {
                    "訓練".into()
                } else {
                    "発表検出".into()
                }
            }
            EpspEvent::Userquake { area_code, .. } => format!("地域{}", area_code),
            EpspEvent::AreaPeers { peers, .. } => format!("合計{}", peers.values().sum::<i32>()),
            EpspEvent::Other { summary, .. } => summary.clone(),
        }
    }
    pub fn max_scale_value(&self) -> Option<i32> {
        match self {
            EpspEvent::Earthquake { max_scale, .. } => scale_value(max_scale),
            _ => None,
        }
    }
    /// 本家 EPSPEventArgs.IsValid 相当。署名が正しく、期限切れでないものだけ有効。
    /// 文字化けした中継パケットは署名対象バイト列が変わるため、ここで落ちる。
    pub fn is_valid(&self) -> bool {
        match self {
            EpspEvent::Earthquake {
                valid_signature,
                expired,
                ..
            }
            | EpspEvent::Tsunami {
                valid_signature,
                expired,
                ..
            }
            | EpspEvent::Eew {
                valid_signature,
                expired,
                ..
            }
            | EpspEvent::EewDetection {
                valid_signature,
                expired,
                ..
            }
            | EpspEvent::Userquake {
                valid_signature,
                expired,
                ..
            }
            | EpspEvent::AreaPeers {
                valid_signature,
                expired,
                ..
            } => *valid_signature && !*expired,
            EpspEvent::Other { .. } => false,
        }
    }
}

/// 震度コード (本家 ScaleConverter / SettingViewModel の表)。
/// 45=5弱、46=5弱以上（推定）、50=5強、55=6弱、60=6強、70=7。
/// EPSPパケットでは震度が「6弱」のようなラベル文字列で届き、
/// JSON APIでは 55 のような数値コードで届くため、両方を受ける。
pub fn scale_value(scale: &str) -> Option<i32> {
    match scale.trim() {
        "1" | "10" => Some(10),
        "2" | "20" => Some(20),
        "3" | "30" => Some(30),
        "4" | "40" => Some(40),
        "5弱" | "45" => Some(45),
        "5弱以上（推定）" | "46" => Some(46),
        "5強" | "50" => Some(50),
        "6弱" | "55" => Some(55),
        "6強" | "60" => Some(60),
        "7" | "70" => Some(70),
        other => other.parse::<i32>().ok().filter(|v| *v > 0),
    }
}

/// 内部表現を震度コード文字列にそろえる (不明・3以上などはそのまま)。
pub fn normalize_scale(scale: &str) -> String {
    match scale_value(scale) {
        Some(v) => v.to_string(),
        None => scale.to_string(),
    }
}

pub fn scale_label(scale: &str) -> String {
    match scale.trim() {
        "10" => "1".into(),
        "20" => "2".into(),
        "30" => "3".into(),
        "40" => "4".into(),
        "45" => "5弱".into(),
        "46" => "5弱以上（推定）".into(),
        "50" => "5強".into(),
        "55" => "6弱".into(),
        "60" => "6強".into(),
        "70" => "7".into(),
        other => other.to_string(),
    }
}

/// EPSPの緯度・経度 ("N35.5" / "E140.8" / "S.. " / "W..") と
/// 数値文字列の両方を度に変換する (本家 EPSPQuakeView と同じ符号規則)。
pub fn parse_coordinate(text: &str) -> Option<f64> {
    let text = text.trim();
    let (sign, digits) = match text.chars().next()? {
        'N' | 'E' => (1.0, &text[1..]),
        'S' | 'W' => (-1.0, &text[1..]),
        _ => (1.0, text),
    };
    digits.parse::<f64>().ok().map(|v| sign * v)
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_millis() as i64)
        .unwrap_or(0)
}

pub fn parse_event(packet: &Packet, state: &SharedState) -> Option<EpspEvent> {
    let now = state.protocol_now();
    match packet.code {
        551 if packet.data.len() >= 4 => {
            let mut data = packet.data[2].clone();
            data.extend_from_slice(&packet.data[3]);
            let v =
                crypto::verify_server_data(&data, &packet.data_str(1)?, &packet.data_str(0)?, now);
            let abstract_s = decode_sjis(&packet.data[2]);
            let detail_s = decode_sjis(&packet.data[3]);
            let a: Vec<&str> = abstract_s.split(',').collect();
            if a.len() != 11 {
                return None;
            }
            let (mut points, mut comments) = (Vec::new(), Vec::new());
            let (mut pref, mut scale) = (String::new(), String::new());
            for d in detail_s.split(',') {
                if d.is_empty() {
                    continue;
                }
                match d.chars().next().unwrap() {
                    '-' => pref = d[1..].to_string(),
                    '+' => scale = normalize_scale(&d[1..]),
                    '=' => comments.push(d[1..].replace("&newline;", "\n")),
                    '*' => points.push(ObservationPoint {
                        prefecture: pref.clone(),
                        scale: scale.clone(),
                        name: d[1..].to_string(),
                    }),
                    _ => {}
                }
            }
            Some(EpspEvent::Earthquake {
                received_at: now,
                origin: EventOrigin::Live,
                valid_signature: v.is_valid_signature,
                expired: v.is_expired,
                occurred_time: a[0].into(),
                max_scale: normalize_scale(a[1]),
                tsunami_type: a[2].parse().unwrap_or(-1),
                info_type: a[3].parse().unwrap_or(-1),
                destination: a[4].into(),
                depth: a[5].into(),
                magnitude: a[6].into(),
                is_correction: a[7] == "1",
                latitude: parse_coordinate(a[8]),
                longitude: parse_coordinate(a[9]),
                issue_from: a[10].into(),
                points,
                comments,
                raw: format!("{} / {}", abstract_s, detail_s),
            })
        }
        552 if packet.data.len() >= 3 => {
            let v = crypto::verify_server_data(
                &packet.data[2],
                &packet.data_str(1)?,
                &packet.data_str(0)?,
                now,
            );
            let body = decode_sjis(&packet.data[2]);
            if body.split(',').next() == Some("解除") {
                return Some(EpspEvent::Tsunami {
                    received_at: now,
                    origin: EventOrigin::Live,
                    valid_signature: v.is_valid_signature,
                    expired: v.is_expired,
                    cancelled: true,
                    regions: Vec::new(),
                    raw: body,
                });
            }
            let (mut category, mut regions) = (String::new(), Vec::new());
            for d in body.split(',') {
                if d.is_empty() {
                    continue;
                }
                match d.chars().next().unwrap() {
                    '-' => category = d[1..].to_string(),
                    '*' => regions.push((category.clone(), d[1..].to_string(), true)),
                    '+' => regions.push((category.clone(), d[1..].to_string(), false)),
                    _ => {}
                }
            }
            Some(EpspEvent::Tsunami {
                received_at: now,
                origin: EventOrigin::Live,
                valid_signature: v.is_valid_signature,
                expired: v.is_expired,
                cancelled: false,
                regions,
                raw: body,
            })
        }
        555 if packet.data.len() >= 6 => {
            let v = crypto::verify_userquake(
                &packet.data[5],
                &packet.data_str(1)?,
                &packet.data_str(0)?,
                &packet.data_str(2)?,
                &packet.data_str(3)?,
                &packet.data_str(4)?,
                now,
            );
            let body = decode_sjis(&packet.data[5]);
            let area = body.split(',').nth(1).unwrap_or("").to_string();
            Some(EpspEvent::Userquake {
                received_at: now,
                origin: EventOrigin::Live,
                valid_signature: v.is_valid_signature,
                expired: v.is_expired,
                area_code: area,
                duplicate: false,
                aggregation: None,
                raw: body,
            })
        }
        561 if packet.data.len() >= 3 => {
            let v = crypto::verify_server_data(
                &packet.data[2],
                &packet.data_str(1)?,
                &packet.data_str(0)?,
                now,
            );
            let body = decode_sjis(&packet.data[2]);
            let items: Vec<&str> = body.split(';').collect();
            let has = |s: &str| items.contains(&s);
            if has("952,0") || has("953,0") || has("954,0") {
                let cancelled = has("954,0");
                let zero: Vec<i32> = items
                    .iter()
                    .filter_map(|i| i.split_once(','))
                    .filter(|(_, n)| *n == "0")
                    .filter_map(|(c, _)| c.parse().ok())
                    .collect();
                return Some(EpspEvent::Eew {
                    received_at: now,
                    origin: EventOrigin::Live,
                    received_ms: now_ms(),
                    valid_signature: v.is_valid_signature,
                    expired: v.is_expired,
                    is_test: has("953,0"),
                    cancelled,
                    follow_up: has("955,0"),
                    hypocenter_code: if cancelled {
                        None
                    } else {
                        zero.iter().copied().find(|c| (721..=899).contains(c))
                    },
                    area_codes: if cancelled {
                        Vec::new()
                    } else {
                        zero.iter()
                            .copied()
                            .filter(|c| (160..=199).contains(c) || (360..=399).contains(c))
                            .collect()
                    },
                    raw: body,
                });
            }
            if has("950,0") || has("951,0") {
                return Some(EpspEvent::EewDetection {
                    received_at: now,
                    origin: EventOrigin::Live,
                    received_ms: now_ms(),
                    valid_signature: v.is_valid_signature,
                    expired: v.is_expired,
                    is_test: has("951,0"),
                    raw: body,
                });
            }
            let mut peers = HashMap::new();
            for item in &items {
                if let Some((k, n)) = item.split_once(',') {
                    if let Ok(n) = n.parse::<i32>() {
                        peers.insert(k.to_string(), n);
                    }
                }
            }
            if peers.is_empty() {
                return None;
            }
            if v.is_valid_signature && !v.is_expired {
                *state.area_peers.lock().unwrap() = peers.clone();
            }
            Some(EpspEvent::AreaPeers {
                received_at: now,
                origin: EventOrigin::Live,
                valid_signature: v.is_valid_signature,
                expired: v.is_expired,
                peers,
            })
        }
        556 => Some(EpspEvent::Other {
            received_at: now,
            origin: EventOrigin::Live,
            code: 556,
            summary: format!(
                "掲示板 {}",
                packet
                    .data
                    .iter()
                    .map(|d| decode_sjis(d))
                    .collect::<Vec<_>>()
                    .join(":")
            ),
        }),
        _ => None,
    }
}

pub fn describe(packet: &Packet, state: &SharedState) -> Option<String> {
    parse_event(packet, state).map(|e| format!("{} {}", e.kind_label(), e.title()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Config;
    fn state() -> SharedState {
        SharedState::new(Config::default())
    }
    #[test]
    fn parse_earthquake() {
        let p = Packet::from_strs(
            551,
            1,
            &[
                "2026/12/24 13:00:00",
                "sig",
                "2026/12/24 12:59:00,4,0,1,千葉県東方沖,60,5.0,0,N35.5,E140.8,気象庁",
                "-千葉県,+4,*千葉市中央区,*船橋市,-東京都,+3,*千代田区,=津波の心配はありません",
            ],
        );
        let event = parse_event(&p, &state()).unwrap();
        assert!(!event.is_valid(), "署名が不正な地震情報はUIへ渡さない");
        match event {
            EpspEvent::Earthquake {
                destination,
                max_scale,
                points,
                comments,
                latitude,
                ..
            } => {
                assert_eq!(destination, "千葉県東方沖");
                assert_eq!(max_scale, "40");
                assert_eq!(points.len(), 3);
                assert_eq!(points[2].prefecture, "東京都");
                assert_eq!(points[0].scale, "40");
                assert_eq!(points[2].scale, "30");
                assert_eq!(comments.len(), 1);
                assert_eq!(latitude, Some(35.5));
            }
            e => panic!("unexpected {:?}", e),
        }
    }
    #[test]
    fn parse_eew_and_area_peers() {
        let p = Packet::from_strs(
            561,
            1,
            &[
                "2026/12/24 13:00:00",
                "sig",
                "952,0;750,0;170,0;370,0;350,12",
            ],
        );
        match parse_event(&p, &state()).unwrap() {
            EpspEvent::Eew {
                hypocenter_code,
                area_codes,
                ..
            } => {
                assert_eq!(hypocenter_code, Some(750));
                assert_eq!(area_codes, vec![170, 370]);
            }
            e => panic!("unexpected {:?}", e),
        }
        let st = state();
        let p = Packet::from_strs(561, 1, &["2026/12/24 13:00:00", "sig", "350,12;360,3"]);
        match parse_event(&p, &st).unwrap() {
            EpspEvent::AreaPeers { peers, .. } => assert_eq!(peers.values().sum::<i32>(), 15),
            e => panic!("unexpected {:?}", e),
        }
        assert_eq!(
            st.peer_count(),
            0,
            "署名が不正な地域ピア数は状態へ反映しない"
        );
        // 発表検出 950 は警報 952 と別イベント
        let p = Packet::from_strs(561, 1, &["2026/12/24 13:00:00", "sig", "950,0;350,12"]);
        assert!(matches!(
            parse_event(&p, &state()).unwrap(),
            EpspEvent::EewDetection { is_test: false, .. }
        ));
        let p = Packet::from_strs(
            561,
            1,
            &[
                "2026/12/24 13:00:00",
                "sig",
                "953,0;763,0;170,0;173,0;174,0",
            ],
        );
        match parse_event(&p, &state()).unwrap() {
            EpspEvent::Eew {
                is_test,
                hypocenter_code,
                area_codes,
                ..
            } => {
                assert!(is_test);
                assert_eq!(hypocenter_code, Some(763));
                assert_eq!(area_codes, vec![170, 173, 174]);
            }
            e => panic!("unexpected {:?}", e),
        }
    }
    #[test]
    fn parse_tsunami_cancel_and_userquake() {
        let p = Packet::from_strs(552, 1, &["t", "sig", "解除"]);
        assert!(matches!(
            parse_event(&p, &state()).unwrap(),
            EpspEvent::Tsunami {
                cancelled: true,
                ..
            }
        ));
        let p = Packet::from_strs(
            555,
            1,
            &["t", "sig", "pub", "exp", "sig2", "2026/12/24 13:00:00,350"],
        );
        match parse_event(&p, &state()).unwrap() {
            EpspEvent::Userquake { area_code, .. } => assert_eq!(area_code, "350"),
            e => panic!("unexpected {:?}", e),
        }
    }
    #[test]
    fn parse_earthquake_scale_labels() {
        // EPSPパケットの震度はラベル文字列。6弱はコード55に正規化され、
        // 5弱〜5強 (45/46/50) と混ざらないこと。
        let p = Packet::from_strs(
            551,
            1,
            &[
                "2026/12/24 13:00:00",
                "sig",
                "2026/12/24 12:59:00,6弱,0,3,千葉県,10,6.0,0,N35.5,E140.8,気象庁",
                "-千葉県,+6弱,*千葉市,-東京都,+5強,*千代田区",
            ],
        );
        let e = parse_event(&p, &state()).unwrap();
        assert_eq!(e.max_scale_value(), Some(55));
        match e {
            EpspEvent::Earthquake {
                max_scale, points, ..
            } => {
                assert_eq!(max_scale, "55");
                assert_eq!(points[0].scale, "55");
                assert_eq!(points[1].scale, "50");
            }
            e => panic!("unexpected {:?}", e),
        }
    }
    #[test]
    fn scale_labels() {
        // 本家 ScaleConverter / SettingViewModel の表と一致すること
        for (code, label) in [
            ("10", "1"),
            ("20", "2"),
            ("30", "3"),
            ("40", "4"),
            ("45", "5弱"),
            ("46", "5弱以上（推定）"),
            ("50", "5強"),
            ("55", "6弱"),
            ("60", "6強"),
            ("70", "7"),
        ] {
            assert_eq!(scale_label(code), label);
            assert_eq!(scale_value(label), code.parse::<i32>().ok());
            assert_eq!(normalize_scale(label), code);
        }
        assert_eq!(scale_value("不明"), None);
        assert_eq!(normalize_scale("3以上"), "3以上");
        assert_eq!(parse_coordinate("S33.9"), Some(-33.9));
        assert_eq!(parse_coordinate("W70.6"), Some(-70.6));
        assert_eq!(parse_coordinate("140.8"), Some(140.8));
    }
}
