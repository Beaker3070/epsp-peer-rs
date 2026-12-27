use super::*;

pub(crate) fn play_sound(path: &str) {
    // Rust版追加項目のカスタム音声ファイル (空欄なら本家同梱音を使う)
    if path.is_empty() {
        return;
    }
    let path = path.to_string();
    std::thread::spawn(move || {
        sounds::play_file_blocking(std::path::Path::new(&path));
    });
}
/// OS のデスクトップ通知 (freedesktop Notifications) で出す。
/// Discord 等と同じく通知デーモン (dunst / GNOME Shell 等) が表示する。
/// 緊急通知トグルがオフなら本家通り全て通常通知にする。
pub(crate) fn effective_urgent(settings: &Settings, urgent: bool) -> bool {
    urgent && settings.urgent_notifications
}
pub(crate) fn notify(title: &str, body: &str, urgent: bool) {
    let mut n = notify_rust::Notification::new();
    n.summary(title)
        .body(body)
        .appname("P2P地震情報")
        .icon(if urgent {
            "dialog-warning"
        } else {
            "dialog-information"
        })
        .timeout(if urgent {
            notify_rust::Timeout::Never
        } else {
            notify_rust::Timeout::Milliseconds(10000)
        });
    if urgent {
        n.urgency(notify_rust::Urgency::Critical);
    }
    match n.show() {
        Ok(_) => eprintln!(
            "[gui] OS通知を表示: {} (urgency={})",
            title,
            if urgent { "critical" } else { "normal" }
        ),
        Err(e) => eprintln!("[gui] notify failed: {}", e),
    }
}
/// 種別 col (0地震/1感知/2津波/3EEW) の OS 通知を出してよいか。
/// 「有効無効」がオフ、または「通知を表示」がオフなら出さない。
pub(crate) fn notice_allowed(s: &Settings, col: usize) -> bool {
    let enabled = [
        s.notify_earthquake,
        s.notify_userquake,
        s.notify_tsunami,
        s.notify_eew,
    ][col];
    enabled && s.notif_notice[col]
}
/// EEWのOS通知を出してよいか。訓練は専用トグルがオンのときだけ出す。
/// 画面表示・効果音・読み上げはこの判定では止めない。
pub(crate) fn eew_notice_allowed(s: &Settings, is_test: bool) -> bool {
    notice_allowed(s, 3) && (!is_test || s.notify_eew_test)
}

pub(crate) fn notification_text_with(
    e: &EpspEvent,
    area_name: &dyn Fn(&str) -> String,
    test_agg: Option<&Aggregation>,
) -> (String, String) {
    match e {
        EpspEvent::Earthquake {
            info_type,
            occurred_time,
            max_scale,
            tsunami_type,
            destination,
            depth,
            magnitude,
            points,
            ..
        } => {
            let kind = match info_type {
                1 => "震度速報",
                2 => "震源情報",
                3 => "震源・震度情報",
                4 => "地震情報",
                5 => "遠地（海外）地震情報",
                _ => "地震情報",
            };
            let title = if *info_type == 5 || *info_type == 2 {
                format!("{} ({})", kind, occurred_time)
            } else {
                format!(
                    "{} ({} 震度{})",
                    kind,
                    occurred_time,
                    scale_label(max_scale)
                )
            };
            let body = if *info_type == 1 {
                // 震度速報: 最大震度の観測点名を列挙 (本家 Notifier)
                let max = points
                    .iter()
                    .filter_map(|pt| scale_value(&pt.scale))
                    .max()
                    .unwrap_or(0);
                let names: Vec<&str> = points
                    .iter()
                    .filter(|pt| scale_value(&pt.scale).unwrap_or(0) == max)
                    .map(|pt| pt.name.as_str())
                    .collect();
                format!(
                    "震度{}: {}",
                    scale_label(&max.to_string()),
                    names.join("、")
                )
            } else {
                // 本家 DomesticTsunamiType: 0=None 1=Effective 2=Checking
                let tsunami = match tsunami_type {
                    0 => "津波の心配なし",
                    1 => "津波予報 発表中",
                    2 => "津波の有無調査中",
                    _ => "津波の有無不明",
                };
                format!(
                    "{} (深さ{}, M{}) {}",
                    destination, depth, magnitude, tsunami
                )
            };
            (title, body)
        }
        EpspEvent::Tsunami {
            cancelled: true, ..
        } => (
            "津波予報 解除".into(),
            "津波予報はすべて解除されました。".into(),
        ),
        EpspEvent::Tsunami { regions, .. } => {
            // 最大カテゴリの予報区名を列挙、他カテゴリがあれば「ほか」
            let rank = |c: &str| {
                if c.contains("大津波") {
                    3
                } else if c.contains("警報") {
                    2
                } else if c.contains("注意報") {
                    1
                } else {
                    0
                }
            };
            let max = regions.iter().map(|(c, _, _)| rank(c)).max().unwrap_or(0);
            let top: Vec<&(String, String, bool)> =
                regions.iter().filter(|(c, _, _)| rank(c) == max).collect();
            let cat = top.first().map(|(c, _, _)| c.clone()).unwrap_or_default();
            let names: Vec<String> = top
                .iter()
                .map(|(_, n, imm)| format!("{}{}", if *imm { "＊" } else { "" }, n))
                .collect();
            let mut body = format!("{}: {}", cat, names.join("、"));
            if regions.len() != top.len() {
                body.push_str(" ほか");
            }
            ("津波予報".into(), body)
        }
        EpspEvent::Eew {
            cancelled: true, ..
        } => (
            "緊急地震速報（警報） 取消".into(),
            "緊急地震速報（警報）は取り消されました".into(),
        ),
        EpspEvent::Eew {
            is_test,
            follow_up,
            hypocenter_code,
            area_codes,
            ..
        } => {
            let mut title = "緊急地震速報（警報）".to_string();
            if *follow_up {
                title.push_str(" 続報");
            }
            if *is_test {
                title.push_str("（訓練）");
            }
            let hypo = hypocenter_code
                .and_then(eew_hypocenter_name)
                .unwrap_or("（不明）");
            let areas: Vec<&str> = area_codes
                .iter()
                .map(|c| eew_area_name(*c).unwrap_or("（不明）"))
                .collect();
            (
                title,
                format!("震源: {}\n強い揺れに警戒: {}", hypo, areas.join(" ")),
            )
        }
        EpspEvent::EewDetection { is_test, .. } => (
            if *is_test {
                "緊急地震速報（警報） 訓練"
            } else {
                "緊急地震速報（警報）"
            }
            .into(),
            "緊急地震速報が発表されました".into(),
        ),
        EpspEvent::Userquake {
            area_code,
            aggregation,
            ..
        } => {
            // 本家: 集計の主な地域 (信頼度上位3地域、信頼度0以上のみ)
            let agg = if area_code == "-1" {
                test_agg.cloned()
            } else {
                aggregation.clone()
            };
            let names: Vec<String> = match agg {
                Some(a) => a
                    .area_counts
                    .iter()
                    .filter(|(_, _, conf)| *conf >= 0.0)
                    .take(3)
                    .map(|(c, _, _)| area_name(c))
                    .collect(),
                None => vec![area_name(area_code)],
            };
            let names: Vec<String> = names.into_iter().filter(|n| !n.is_empty()).collect();
            (
                "「揺れた！」報告（地震感知情報）".into(),
                format!(
                    "主な地域: {}",
                    if names.is_empty() {
                        "（不明）".into()
                    } else {
                        names.join("、")
                    }
                ),
            )
        }
        _ => (e.kind_label().into(), e.title()),
    }
}

impl App {
    pub(crate) fn notification_text(&self, e: &EpspEvent) -> (String, String) {
        notification_text_with(e, &|c| self.area_name(c), self.demo.test_userquake.as_ref())
    }
}
impl App {
    pub(crate) fn maybe_notify(&mut self, e: &EpspEvent) -> bool {
        match e {
            EpspEvent::Earthquake {
                info_type,
                occurred_time,
                ..
            } => {
                // 本家 Notifier / SoundPlayer / Activator 共通の条件:
                // 震源情報は震度3とみなす。海外は震度不明でも海外通知オンなら対象。
                // 種別不明 (6) は対象外。
                let scale = if *info_type == 2 {
                    30
                } else {
                    e.max_scale_value().unwrap_or(-1)
                };
                let foreign = *info_type == 5 && self.settings.notify_foreign;
                if self.settings.notify_earthquake
                    && *info_type != 6
                    && (scale >= self.settings.notify_min_scale || foreign)
                {
                    if notice_allowed(&self.settings, 0) {
                        let (t, b) = self.notification_text(e);
                        notify(&t, &b, false);
                    }
                    if self.settings.notif_sound[0] {
                        // Rust版追加: 震度別 + 海外のカテゴリごとに
                        // チェックボックスと通知音ファイルを指定できる。
                        // 震源情報は本家通り鳴らさない (カテゴリなし)。
                        if let Some(cat) = earthquake_sound_index(*info_type, scale) {
                            if self.settings.earthquake_sound_enabled[cat] {
                                let file = self.settings.earthquake_sound_files[cat].clone();
                                let snd = sounds::earthquake_sound(*info_type, scale);
                                // 同一発生時刻・同一カテゴリ・同一音は重複再生しない。
                                // カテゴリが変われば本家同梱音が同じ区分でも鳴らす
                                // (震度別ファイル指定を効かせるため)。
                                let key = format!(
                                    "{}:{}",
                                    cat,
                                    if file.is_empty() { snd } else { &file }
                                );
                                if *occurred_time != self.notify.last_eq_time
                                    || key != self.notify.last_eq_sound
                                {
                                    if file.is_empty() {
                                        sounds::play_embedded(snd);
                                    } else {
                                        play_sound(&file);
                                    }
                                    self.notify.last_eq_time = occurred_time.clone();
                                    self.notify.last_eq_sound = key;
                                }
                            }
                        }
                    }
                    return self.settings.notif_show[0];
                }
            }
            EpspEvent::Eew {
                cancelled,
                is_test,
                follow_up,
                area_codes,
                ..
            } => {
                if self.settings.notify_eew {
                    if eew_notice_allowed(&self.settings, *is_test) {
                        let (t, b) = self.notification_text(e);
                        notify(&t, &b, effective_urgent(&self.settings, true));
                    }
                    if self.settings.notif_sound[3] && !cancelled {
                        if self.settings.sound_eew_file.is_empty() {
                            sounds::play_embedded("EEW_Beta");
                        } else {
                            play_sound(&self.settings.sound_eew_file.clone());
                        }
                    }
                    if self.settings.voice_guidance {
                        sounds::play_eew_voice(*cancelled, *follow_up, area_codes);
                    }
                    return self.settings.notif_show[3];
                }
            }
            EpspEvent::EewDetection { is_test, .. } => {
                if self.settings.notify_eew {
                    if eew_notice_allowed(&self.settings, *is_test) {
                        let (t, b) = self.notification_text(e);
                        notify(&t, &b, effective_urgent(&self.settings, true));
                    }
                    if self.settings.notif_sound[3] {
                        sounds::play_embedded("EEW_Beta");
                    }
                    if self.settings.voice_guidance {
                        sounds::play_eew_voice(false, false, &[]);
                    }
                    return self.settings.notif_show[3];
                }
            }
            EpspEvent::Tsunami { cancelled, .. } if self.settings.notify_tsunami => {
                if notice_allowed(&self.settings, 2) {
                    let (t, b) = self.notification_text(e);
                    notify(&t, &b, effective_urgent(&self.settings, true));
                }
                if self.settings.notif_sound[2] && !cancelled {
                    if self.settings.sound_tsunami_file.is_empty() {
                        sounds::play_embedded("P2PQ_Sndt");
                    } else {
                        play_sound(&self.settings.sound_tsunami_file.clone());
                    }
                }
                return self.settings.notif_show[2];
            }
            // 本家は集計が信頼度レベル3以上になった新規検出時だけ通知・音。
            // 個別報告では鳴らさない (テスト表示は area_code "-1")。
            EpspEvent::Userquake {
                duplicate: false,
                area_code,
                aggregation,
                ..
            } if self.settings.notify_userquake && (area_code == "-1" || aggregation.is_some()) => {
                if notice_allowed(&self.settings, 1) {
                    let (t, b) = self.notification_text(e);
                    notify(&t, &b, false);
                }
                if self.settings.notif_sound[1] {
                    if self.settings.sound_userquake_file.is_empty() {
                        sounds::play_embedded("P2PQ_Snd9");
                    } else {
                        play_sound(&self.settings.sound_userquake_file.clone());
                    }
                }
                return self.settings.notif_show[1];
            }
            _ => {}
        }
        false
    }
}
