use super::*;

impl App {
    /// 本家スクリーンショットと同じ構図のデモ。実イベントではない。
    pub(crate) fn inject_demo(&mut self) {
        let now = now_unix();
        let pts = |v: Vec<(&str, &str, &str)>| {
            v.into_iter()
                .map(|(p, s, n)| ObservationPoint {
                    prefecture: p.into(),
                    scale: s.into(),
                    name: n.into(),
                })
                .collect::<Vec<_>>()
        };
        let eq = |t: i64,
                  scale: &str,
                  dest: &str,
                  depth: &str,
                  mag: &str,
                  lat: f64,
                  lon: f64,
                  points: Vec<ObservationPoint>| EpspEvent::Earthquake {
            received_at: t,
            origin: EventOrigin::Demo,
            valid_signature: false,
            expired: false,
            occurred_time: fmt_detail_time(t),
            max_scale: scale.into(),
            tsunami_type: 0,
            info_type: 1,
            destination: dest.into(),
            depth: depth.into(),
            magnitude: mag.into(),
            is_correction: false,
            latitude: Some(lat),
            longitude: Some(lon),
            issue_from: "気象庁".into(),
            points,
            comments: vec!["津波の心配はありません。(デモ)".into()],
            raw: "demo".into(),
        };
        self.events = vec![
            eq(
                now - 420,
                "不明",
                "浦河沖",
                "不明",
                "不明",
                42.1,
                142.8,
                vec![],
            ),
            eq(
                now - 430,
                "45",
                "青森県三八上北",
                "60",
                "6.1",
                40.6,
                141.4,
                pts(vec![
                    ("青森県", "45", "八戸市"),
                    ("青森県", "40", "青森市"),
                    ("岩手県", "45", "盛岡市"),
                    ("岩手県", "40", "宮古市"),
                    ("宮城県", "40", "仙台市青葉区"),
                    ("秋田県", "30", "秋田市"),
                    ("福島県", "30", "福島市"),
                    ("北海道", "30", "函館市"),
                ]),
            ),
            eq(
                now - 440,
                "45",
                "岩手県沿岸北部",
                "50",
                "5.9",
                39.9,
                142.0,
                pts(vec![("岩手県", "45", "宮古市"), ("青森県", "40", "八戸市")]),
            ),
            EpspEvent::Userquake {
                received_at: now,
                origin: EventOrigin::Demo,
                valid_signature: false,
                expired: false,
                area_code: "100".into(),
                duplicate: false,
                aggregation: None,
                raw: "demo,100".into(),
            },
            EpspEvent::Eew {
                received_at: now - 450,
                origin: EventOrigin::Demo,
                received_ms: 520,
                valid_signature: false,
                expired: false,
                is_test: false,
                cancelled: false,
                follow_up: false,
                hypocenter_code: Some(763),
                area_codes: vec![174, 170, 173],
                raw: "952,0;763,0;174,0;170,0;173,0".into(),
            },
            EpspEvent::Tsunami {
                received_at: now - 460,
                origin: EventOrigin::Demo,
                valid_signature: false,
                expired: false,
                cancelled: false,
                regions: vec![
                    ("津波警報".into(), "宮城県".into(), true),
                    ("津波警報".into(), "福島県".into(), false),
                    ("津波注意報".into(), "岩手県".into(), false),
                    ("津波注意報".into(), "茨城県".into(), false),
                    ("津波注意報".into(), "千葉県九十九里・外房".into(), false),
                ],
                raw: "demo".into(),
            },
            eq(
                now - 7 * 3600,
                "10",
                "宗谷地方北部",
                "10",
                "3.2",
                45.2,
                141.9,
                vec![],
            ),
            eq(
                now - 10 * 3600,
                "10",
                "福島県中通り",
                "80",
                "3.8",
                37.5,
                140.5,
                vec![],
            ),
            eq(
                now - 13 * 3600,
                "20",
                "和歌山県北部",
                "10",
                "3.5",
                34.2,
                135.2,
                vec![],
            ),
        ];
        // 感知集計: 本家スクショの件数 (合計262件、勢い約0.57/sec)
        let counts: &[(&str, usize, f64)] = &[
            // (地域コード, 件数, 信頼度目安)
            ("125", 12, 0.98),
            ("100", 10, 0.93),
            ("115", 10, 0.90),
            ("105", 6, 0.88),
            ("110", 4, 0.86),
            ("111", 3, 0.84),
            ("106", 2, 0.82),
            ("120", 7, 0.78),
            ("241", 19, 0.62),
            ("270", 28, 0.58),
            ("200", 6, 0.35),
            ("250", 46, 0.33),
            ("151", 3, 0.30),
            ("135", 3, 0.28),
            ("205", 6, 0.25),
            ("231", 13, 0.22),
            ("320", 2, 0.18),
            ("340", 1, 0.15),
            ("240", 22, 0.30),
            ("230", 18, 0.26),
            ("130", 9, 0.55),
            ("140", 8, 0.50),
            ("150", 7, 0.45),
            ("210", 5, 0.20),
            ("220", 4, 0.18),
            ("260", 3, 0.12),
            ("300", 2, 0.10),
            ("310", 2, 0.10),
            ("330", 1, 0.08),
        ];
        let total: usize = counts.iter().map(|c| c.1).sum();
        let span = (total as f64 / 0.57) as i64; // 勢い 0.57/sec
        let mut list = Vec::new();
        let mut idx = 0i64;
        for (code, n, conf) in counts {
            for _ in 0..*n {
                let t = now - span + span * idx / total.max(1) as i64;
                list.push((t, code.to_string()));
                idx += 1;
            }
            let peers = if *conf > 0.0 {
                (*n as f64 / conf).round() as i32
            } else {
                0
            };
            self.demo
                .peers
                .insert(code.to_string(), peers.max(*n as i32));
        }
        // 状態画面デモ用: 全地域にピア分布 (本家撮影の規模感。実値ではない)
        for (i, area) in self.assets.userquake_areas.clone().iter().enumerate() {
            let n = match area.code.as_str() {
                "250" => 276,
                "270" => 144,
                "231" => 76,
                "241" => 69,
                "900" => 0,
                _ => 1 + ((i * 37 + 11) % 17) as i32,
            };
            if n > 0 {
                self.demo.peers.entry(area.code.clone()).or_insert(n);
            }
        }
        list.sort();
        // 最新が now になるよう調整 (受信中表示)
        if let Some(last) = list.last_mut() {
            last.0 = now;
        }
        self.demo.userquakes = list;
        self.selected = Some(3); // 地震感知情報を選択 (本家スクショ)
    }

    pub(crate) fn inject_test_event(&mut self, kind: usize) {
        let now = now_unix();
        // 地震テストの震度は通知設定の震度下限 (本家 Setting.xaml.cs)
        let scale = self.settings.notify_min_scale.to_string();
        let e = match kind {
            0 => EpspEvent::Earthquake {
                received_at: now,
                origin: EventOrigin::Test,
                valid_signature: false,
                expired: false,
                occurred_time: fmt_list_time(now),
                max_scale: scale.clone(),
                tsunami_type: 0,
                info_type: 1,
                destination: "東京都２３区".into(),
                depth: "ごく浅い".into(),
                magnitude: "0.0".into(),
                is_correction: false,
                latitude: Some(35.69),
                longitude: Some(139.69),
                issue_from: "P2P地震情報".into(),
                points: vec![
                    ObservationPoint {
                        prefecture: "東京都".into(),
                        scale: scale.clone(),
                        name: "東京千代田区".into(),
                    },
                    ObservationPoint {
                        prefecture: "東京都".into(),
                        scale,
                        name: "テスト震度観測点".into(),
                    },
                ],
                comments: vec![],
                raw: "test".into(),
            },
            1 => {
                // 本家固定集計: 3件、東京2件(信頼度0.85=A)、千葉北西部1件(0.5=C)、
                // "-1" 1件(信頼度0、バッジ用で一覧には出ない)
                self.demo.test_userquake = Some(Aggregation {
                    count: 3,
                    rate: 0.60,
                    first_at: now - 5,
                    last_at: now,
                    confidence: 0.98052,
                    detecting: true,
                    area_counts: vec![("250".into(), 2, 0.85), ("241".into(), 1, 0.5)],
                });
                EpspEvent::Userquake {
                    received_at: now,
                    origin: EventOrigin::Test,
                    valid_signature: false,
                    expired: false,
                    area_code: "-1".into(),
                    duplicate: false,
                    aggregation: None,
                    raw: "test".into(),
                }
            }
            2 => EpspEvent::Tsunami {
                received_at: now,
                origin: EventOrigin::Test,
                valid_signature: false,
                expired: false,
                cancelled: false,
                regions: vec![
                    ("津波注意報".into(), "東京湾内湾".into(), false),
                    ("津波注意報".into(), "テスト予報区".into(), false),
                ],
                raw: "test".into(),
            },
            // 本家 TestEEW: 震源763 千葉県、対象 174千葉・175東京・-1（不明）
            _ => EpspEvent::Eew {
                received_at: now,
                origin: EventOrigin::Test,
                received_ms: (std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.subsec_millis() as i64)
                    .unwrap_or(0)),
                valid_signature: false,
                expired: false,
                is_test: false,
                cancelled: false,
                follow_up: false,
                hypocenter_code: Some(763),
                area_codes: vec![174, 175, -1],
                raw: "test".into(),
            },
        };
        // テスト表示も通知設定に従う (無条件通知はしない)
        self.maybe_notify(&e);
        self.events.insert(0, e);
        self.selected = Some(0);
        self.map.key = None;
        self.tab = Tab::Information;
    }
}
