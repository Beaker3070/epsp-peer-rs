use super::*;

pub(crate) fn jst_parts(unix: i64) -> (i64, i64, i64, i64, i64, i64) {
    // (年, 月, 日, 時, 分, 秒)。civil-from-days アルゴリズム。
    let t = unix + 9 * 3600;
    let days = t.div_euclid(86400);
    let secs = t.rem_euclid(86400);
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (
        if m <= 2 { y + 1 } else { y },
        m,
        d,
        secs / 3600,
        (secs % 3600) / 60,
        secs % 60,
    )
}
/// 本家リスト形式「11日18時55分」
pub(crate) fn fmt_list_time(unix: i64) -> String {
    let (_, _, d, h, mi, _) = jst_parts(unix);
    format!("{}日{}時{:02}分", d, h, mi)
}
/// 本家詳細帯形式「6月11日18時55分08秒」
pub(crate) fn fmt_detail_time(unix: i64) -> String {
    let (_, mo, d, h, mi, s) = jst_parts(unix);
    format!("{}月{}日{}時{:02}分{:02}秒", mo, d, h, mi, s)
}
pub(crate) fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}
pub(crate) fn now_unix_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

// ---------- 履歴の保存・復元 (1行 = 受信時刻 \t 種別 \t raw) ----------
pub(crate) fn escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('\t', "\\t")
        .replace('\n', "\\n")
}
pub(crate) fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('t') => out.push('\t'),
                Some('n') => out.push('\n'),
                Some(other) => out.push(other),
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}
pub(crate) fn event_raw(e: &EpspEvent) -> Option<(&'static str, String)> {
    match e {
        EpspEvent::Earthquake { raw, .. } => Some(("earthquake", raw.clone())),
        EpspEvent::Tsunami { raw, .. } => Some(("tsunami", raw.clone())),
        EpspEvent::Eew { raw, .. } => Some(("eew", raw.clone())),
        EpspEvent::EewDetection { raw, .. } => Some(("eew_detection", raw.clone())),
        EpspEvent::Userquake {
            aggregation: Some(agg),
            ..
        } => {
            // 旧履歴形式への符号化 (読み込み時の後方互換と往復確認用)
            let areas = agg
                .area_counts
                .iter()
                .map(|(code, count, conf)| format!("{},{},{}", code, count, conf))
                .collect::<Vec<_>>()
                .join(";");
            Some((
                "userquake",
                format!(
                    "live-uq:{};{};{};{};{}",
                    agg.first_at, agg.last_at, agg.count, agg.confidence, areas
                ),
            ))
        }
        EpspEvent::Userquake { raw, .. } => Some(("userquake", raw.clone())),
        _ => None,
    }
}
pub(crate) fn event_from_raw(kind: &str, received_at: i64, raw: &str) -> Option<EpspEvent> {
    match kind {
        "earthquake" => {
            let (abstract_s, detail_s) = raw.split_once(" / ")?;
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
                received_at,
                origin: EventOrigin::Live,
                valid_signature: false,
                expired: true,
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
                raw: raw.to_string(),
            })
        }
        "tsunami" => {
            if raw.split(',').next() == Some("解除") {
                return Some(EpspEvent::Tsunami {
                    received_at,
                    origin: EventOrigin::Live,
                    valid_signature: false,
                    expired: true,
                    cancelled: true,
                    regions: Vec::new(),
                    raw: raw.to_string(),
                });
            }
            let (mut category, mut regions) = (String::new(), Vec::new());
            for d in raw.split(',') {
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
                received_at,
                origin: EventOrigin::Live,
                valid_signature: false,
                expired: true,
                cancelled: false,
                regions,
                raw: raw.to_string(),
            })
        }
        "eew" => {
            let items: Vec<&str> = raw.split(';').collect();
            let has = |s: &str| items.contains(&s);
            let cancelled = has("954,0");
            let zero: Vec<i32> = items
                .iter()
                .filter_map(|i| i.split_once(','))
                .filter(|(_, n)| *n == "0")
                .filter_map(|(c, _)| c.parse().ok())
                .collect();
            Some(EpspEvent::Eew {
                received_at,
                origin: EventOrigin::Live,
                received_ms: 0,
                valid_signature: false,
                expired: true,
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
                raw: raw.to_string(),
            })
        }
        "userquake" => {
            // 旧履歴形式の集計符号化 ("live-uq:..." 等) を型へ変換する。
            let aggregation = parse_legacy_uq_evaluation(raw);
            let origin = if raw.starts_with("history-uq:") {
                EventOrigin::StartupHistory
            } else if raw.starts_with("sandbox-uq:") {
                EventOrigin::Sandbox
            } else {
                EventOrigin::Live
            };
            let area = aggregation
                .as_ref()
                .and_then(|a| a.area_counts.first())
                .map(|(code, _, _)| code.clone())
                .unwrap_or_else(|| raw.split(',').nth(1).unwrap_or("").to_string());
            Some(EpspEvent::Userquake {
                received_at,
                origin,
                valid_signature: false,
                expired: true,
                area_code: area,
                duplicate: false,
                aggregation,
                raw: if parse_legacy_uq_evaluation(raw).is_some() {
                    String::new()
                } else {
                    raw.to_string()
                },
            })
        }
        _ => None,
    }
}
/// 起動時取得分と実受信分の重複除去キー。
pub(crate) fn event_key(e: &EpspEvent) -> String {
    match e {
        EpspEvent::Earthquake {
            received_at,
            origin: EventOrigin::Live,
            destination,
            occurred_time,
            info_type,
            ..
        } => format!(
            "eq:{}:{}:{}:{}",
            received_at, destination, occurred_time, info_type
        ),
        EpspEvent::Tsunami {
            received_at,
            origin: EventOrigin::Live,
            cancelled,
            regions,
            ..
        } => format!("ts:{}:{}:{:?}", received_at, cancelled, regions),
        EpspEvent::Eew {
            received_at,
            origin: EventOrigin::Live,
            cancelled,
            follow_up,
            hypocenter_code,
            area_codes,
            ..
        } => format!(
            "eew:{}:{}:{}:{:?}:{:?}",
            received_at, cancelled, follow_up, hypocenter_code, area_codes
        ),
        EpspEvent::EewDetection { received_at, .. } => format!("eewd:{}", received_at),
        EpspEvent::Userquake {
            received_at,
            aggregation: Some(_),
            ..
        } =>
        // 集計は開始日時で同一視 (本家 AddUserquakeHistory)
        {
            format!("uq-eval:{}", received_at)
        }
        EpspEvent::Userquake {
            received_at,
            origin: EventOrigin::Live,
            area_code,
            ..
        } => format!("uq:{}:{}", received_at, area_code),
        other => format!("other:{}:{}", other.received_at(), other.title()),
    }
}
pub(crate) fn load_history(max: usize) -> Vec<EpspEvent> {
    let mut events = Vec::new();
    if let Ok(text) = std::fs::read_to_string(Settings::history_path()) {
        for line in text.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() == 3 {
                if let Ok(t) = f[0].parse::<i64>() {
                    // 個別の感知報告は本家では一覧に出ない。旧版が保存した
                    // 個別報告も復元しない (集計済みだけが表示対象)。
                    if !(f[1] == "userquake"
                        && parse_legacy_uq_evaluation(&unescape(f[2])).is_none())
                    {
                        if let Some(e) = event_from_raw(f[1], t, &unescape(f[2])) {
                            events.push(e);
                        }
                    }
                }
            }
        }
    }
    events.sort_by_key(|e| std::cmp::Reverse(e.received_at()));
    events.truncate(max);
    events
}
pub(crate) fn save_history(events: &[EpspEvent]) {
    let path = Settings::history_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let mut text = String::new();
    for e in events.iter().rev() {
        // テスト表示・デモ・起動時取得分と感知集計は履歴ファイルに残さない
        if e.origin() != EventOrigin::Live
            || matches!(
                e,
                EpspEvent::Userquake {
                    aggregation: Some(_),
                    ..
                }
            )
        {
            continue;
        }
        if let Some((kind, raw)) = event_raw(e) {
            text.push_str(&format!(
                "{}\t{}\t{}\n",
                e.received_at(),
                kind,
                escape(&raw)
            ));
        }
    }
    let _ = std::fs::write(path, text);
}

// ---------- 地震感知情報の集計 (オリジナル Aggregator 相当の表示側) ----------
impl App {
    pub(crate) fn start_history_fetch(&mut self) {
        if self.demo.enabled || self.history.rx.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(epsp_peer_rs::sandbox::fetch_startup_history());
        });
        self.history.rx = Some(rx);
        self.history.loading = true;
    }
    pub(crate) fn poll_history_fetch(&mut self) {
        let Some(rx) = &self.history.rx else { return };
        match rx.try_recv() {
            Ok(Ok(fetched)) => {
                self.history.rx = None;
                self.history.loading = false;
                // 本家 HistoryLimit=100。感知集計は開始日時で上書き更新される
                // ため、重複除去してから100件に切り詰める。履歴ファイル
                // 復元分は取得分へ置き換え (本家にローカル履歴は無い)、
                // 取得中に実受信した分とテスト表示だけ残す。
                let mut merged: Vec<EpspEvent> = Vec::new();
                let mut seen = std::collections::HashSet::new();
                for e in fetched {
                    if merged.len() >= 100 {
                        break;
                    }
                    if seen.insert(event_key(&e)) {
                        merged.push(e);
                    }
                }
                for e in self.events.iter().cloned() {
                    let key = event_key(&e);
                    if self.history.restored_keys.contains(&key) {
                        continue;
                    }
                    if seen.insert(key) {
                        merged.push(e);
                    }
                }
                merged.sort_by_key(|e| std::cmp::Reverse(e.received_at()));
                merged.truncate(self.settings.history_max.max(100));
                let n = merged.len();
                self.events = merged;
                self.selected = if n > 0 { Some(0) } else { None };
                self.map.key = None;
                self.log.push(format!("過去の情報を{}件取得しました", n));
                eprintln!("[gui] startup history: {} events", n);
            }
            Ok(Err(msg)) => {
                self.history.rx = None;
                self.history.loading = false;
                // 取得失敗時は履歴ファイル復元分のまま (本家は空のまま)
                self.log.push(format!("過去の情報の取得に失敗: {}", msg));
                eprintln!("[gui] startup history error: {}", msg);
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.history.rx = None;
                self.history.loading = false;
            }
        }
    }
    pub(crate) fn drain_events(&mut self, ctx: &egui::Context) {
        self.poll_history_fetch();
        // テスト表示 (5秒後)
        if let Some((when, kind)) = self.demo.pending_test {
            if Instant::now() >= when {
                self.demo.pending_test = None;
                self.inject_test_event(kind);
            }
        }
        let mut new_events = Vec::new();
        if let Some(core) = &self.core {
            while let Ok(e) = core.events.try_recv() {
                new_events.push(e);
            }
        }
        for e in new_events {
            if matches!(e, EpspEvent::AreaPeers { .. }) {
                continue;
            }
            if self.demo.enabled {
                continue;
            } // デモ中は構図を崩さない
              // 地震感知情報の個別報告は本家では一覧・通知・音に出さず、
              // Aggregator で集計し、信頼度レベル3以上になった時だけ
              // 新規検出として表示する。以後の更新は同じ開始日時の項目を
              // 上書きするだけで、通知・音は鳴らさない。
            if let EpspEvent::Userquake {
                area_code,
                duplicate,
                aggregation,
                ..
            } = &e
            {
                if *duplicate || aggregation.is_some() {
                    continue;
                }
                let peers = self
                    .core
                    .as_ref()
                    .map(|c| c.state.area_peers.lock().unwrap().clone())
                    .unwrap_or_default();
                if peers.is_empty() {
                    continue;
                }
                let emit = self.userquake_aggregator.add(
                    now_unix_ms(),
                    area_code,
                    &peers,
                    &self.assets.userquake_positions,
                );
                match emit {
                    None => continue,
                    Some(UserquakeEmit::New(agg)) => {
                        let event = userquake_evaluation_event(&agg);
                        if self.maybe_notify(&event) {
                            if self.settings.show_window_on_event {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                            }
                            if self.settings.flash_on_event {
                                self.notify.flash_until =
                                    Some(Instant::now() + Duration::from_secs(10));
                            }
                            self.tab = Tab::Information;
                        }
                        self.events.insert(0, event);
                        self.events.truncate(self.settings.history_max.max(50));
                        self.selected = Some(0);
                        self.map.key = None;
                        save_history(&self.events);
                    }
                    Some(UserquakeEmit::Update(agg)) => {
                        let event = userquake_evaluation_event(&agg);
                        let key = event_key(&event);
                        if let Some(existing) =
                            self.events.iter_mut().find(|item| event_key(item) == key)
                        {
                            *existing = event;
                        } else {
                            self.events.insert(0, event);
                            self.events.truncate(self.settings.history_max.max(50));
                        }
                        self.map.key = None;
                        save_history(&self.events);
                    }
                }
                continue;
            }
            if self.maybe_notify(&e) {
                if self.settings.show_window_on_event {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                }
                if self.settings.flash_on_event {
                    self.notify.flash_until = Some(Instant::now() + Duration::from_secs(10));
                }
                self.tab = Tab::Information;
            }
            self.events.insert(0, e);
            self.events.truncate(self.settings.history_max.max(50));
            self.selected = Some(0);
            self.map.key = None;
            save_history(&self.events);
        }
    }
}
