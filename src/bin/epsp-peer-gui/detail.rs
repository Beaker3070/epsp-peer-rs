use super::*;

pub(crate) fn draw_nav_icon(
    p: &egui::Painter,
    center: egui::Pos2,
    kind: usize,
    color: egui::Color32,
) {
    let stroke = egui::Stroke::new(1.6_f32, color);
    match kind {
        0 => {
            // ⓘ
            p.circle_stroke(center, 8.0, stroke);
            p.circle_filled(center + egui::vec2(0.0, -4.0), 1.3, color);
            p.line_segment(
                [
                    center + egui::vec2(0.0, -0.8),
                    center + egui::vec2(0.0, 4.4),
                ],
                stroke,
            );
        }
        1 => {
            // 歯車 (本家 Segoe MDL2 Setting 相当の歯形アウトライン)
            let mut pts = Vec::new();
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::PI / 4.0;
                for (da, r) in [(-0.32, 5.6), (-0.16, 8.2), (0.16, 8.2), (0.32, 5.6)] {
                    let t = a + da;
                    pts.push(center + egui::vec2(r * t.cos(), r * t.sin()));
                }
            }
            pts.push(pts[0]);
            p.add(egui::Shape::line(pts, stroke));
            p.circle_stroke(center, 2.6, stroke);
        }
        3 => {
            // モニタ (起動)
            p.rect_stroke(
                egui::Rect::from_center_size(center, egui::vec2(18.0, 13.0)),
                1.0,
                stroke,
            );
            p.line_segment(
                [
                    center + egui::vec2(0.0, 6.5),
                    center + egui::vec2(0.0, 10.0),
                ],
                stroke,
            );
            p.line_segment(
                [
                    center + egui::vec2(-5.0, 10.0),
                    center + egui::vec2(5.0, 10.0),
                ],
                stroke,
            );
        }
        4 => {
            // 人 (「揺れた！」)
            p.circle_stroke(center + egui::vec2(0.0, -4.0), 4.0, stroke);
            p.add(egui::Shape::line(
                (0..=8)
                    .map(|i| {
                        let a = std::f32::consts::PI * i as f32 / 8.0;
                        center + egui::vec2(8.0 * a.cos(), 9.0 - 6.0 * a.sin())
                    })
                    .collect(),
                stroke,
            ));
        }
        5 => {
            // 吹き出し (表示・通知)
            p.rect_stroke(
                egui::Rect::from_center_size(
                    center + egui::vec2(0.0, -1.5),
                    egui::vec2(18.0, 13.0),
                ),
                2.0,
                stroke,
            );
            p.line_segment(
                [
                    center + egui::vec2(-4.0, 5.0),
                    center + egui::vec2(-4.0, 10.0),
                ],
                stroke,
            );
            p.line_segment(
                [
                    center + egui::vec2(-4.0, 10.0),
                    center + egui::vec2(2.0, 5.0),
                ],
                stroke,
            );
        }
        _ => {
            // 地球
            p.circle_stroke(center, 8.0, stroke);
            p.line_segment(
                [
                    center + egui::vec2(-8.0, 0.0),
                    center + egui::vec2(8.0, 0.0),
                ],
                stroke,
            );
            p.add(egui::Shape::ellipse_stroke(
                center,
                egui::vec2(4.0, 8.0),
                stroke,
            ));
        }
    }
}
/// EEWスピーカーアイコン (本家リストの黄色い音量アイコン相当を線画で)
pub(crate) fn draw_speaker(p: &egui::Painter, center: egui::Pos2, color: egui::Color32) {
    let pts = vec![
        center + egui::vec2(-9.0, -3.0),
        center + egui::vec2(-4.0, -3.0),
        center + egui::vec2(2.0, -8.0),
        center + egui::vec2(2.0, 8.0),
        center + egui::vec2(-4.0, 3.0),
        center + egui::vec2(-9.0, 3.0),
    ];
    p.add(egui::Shape::convex_polygon(pts, color, egui::Stroke::NONE));
    let stroke = egui::Stroke::new(1.8_f32, color);
    for r in [5.0f32, 9.0] {
        let arc: Vec<egui::Pos2> = (0..=8)
            .map(|i| {
                let a = -0.9 + 1.8 * i as f32 / 8.0;
                center + egui::vec2(2.0 + r * a.cos(), r * a.sin())
            })
            .collect();
        p.add(egui::Shape::line(arc, stroke));
    }
}

// 単純ポリゴンの耳切り法による三角形分割

impl App {
    pub(crate) fn nav_bar(&mut self, ui: &mut egui::Ui, status: &StatusSnapshot) {
        let rect = ui.max_rect();
        ui.painter().rect_filled(rect, 0.0, pal().nav);
        ui.horizontal_centered(|ui| {
            // 間隔は明示した add_space のみで決める (egui既定8pxの二重加算防止)
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(8.0);
            let status_label = if status.joined {
                "接続済み"
            } else if status.peer_id != 0 || status.connections > 0 {
                "接続中…"
            } else {
                "未接続"
            };
            for (i, (tab, label)) in [
                (Tab::Information, "情報"),
                (Tab::Settings, "設定"),
                (Tab::Status, status_label),
            ]
            .into_iter()
            .enumerate()
            {
                let w = 34.0 + label.chars().count() as f32 * 15.0;
                let (r, resp) = ui.allocate_exact_size(egui::vec2(w, 40.0), egui::Sense::click());
                let p = ui.painter_at(r);
                if self.tab == tab {
                    // 本家 NavigationView: 選択項目は背景が一段濃い
                    p.rect_filled(
                        r,
                        0.0,
                        if is_light() {
                            egui::Color32::from_rgb(230, 230, 230)
                        } else {
                            egui::Color32::from_rgb(64, 64, 64)
                        },
                    );
                    p.rect_filled(
                        egui::Rect::from_min_size(
                            egui::pos2(r.left() + 6.0, r.bottom() - 3.0),
                            egui::vec2(r.width() - 12.0, 3.0),
                        ),
                        1.5,
                        pal().underline,
                    );
                }
                draw_nav_icon(&p, egui::pos2(r.left() + 14.0, r.center().y), i, pal().text);
                p.text(
                    egui::pos2(r.left() + 30.0, r.center().y),
                    egui::Align2::LEFT_CENTER,
                    label,
                    font(15.0),
                    pal().text,
                );
                if resp.clicked() {
                    self.tab = tab;
                }
                ui.add_space(18.0);
            }
            // 右端: ポート / ピア数 / 揺れた！
            // 本家 MainWindow.xaml: PaneFooter の SimpleStackPanel
            // (Margin=4, Spacing=8)。実機実測: ナビ高40、ボタン69x32、
            // 右端・上下余白4。未接続時は「ポート: -」「- ピア」
            // (RootViewModel 初期値 / Program.cs)。
            let port_text = if status.joined {
                format!(
                    "ポート: {}",
                    if status.port_opened {
                        "開放"
                    } else {
                        "未開放"
                    }
                )
            } else {
                "ポート: -".into()
            };
            let peers_text = if status.joined || status.area_peer_total > 0 {
                format!("{} ピア", status.area_peer_total)
            } else {
                "- ピア".into()
            };
            let text_w = |s: &str| {
                ui.fonts(|f| {
                    f.layout_no_wrap(s.to_owned(), font(14.0), pal().text)
                        .size()
                        .x
                })
            };
            let (port_w, peers_w) = (text_w(&port_text), text_w(&peers_text));
            let btn_w = 69.0;
            let right_w = port_w + 8.0 + peers_w + 8.0 + btn_w + 4.0;
            let avail = ui.available_width();
            if avail > right_w {
                ui.add_space(avail - right_w);
            }
            ui.label(rich(port_text, 14.0));
            ui.add_space(8.0);
            ui.label(rich(peers_text, 14.0));
            ui.add_space(8.0);
            let can_send = status.has_key;
            let (r, resp) = ui.allocate_exact_size(egui::vec2(btn_w, 32.0), egui::Sense::click());
            let p = ui.painter_at(r);
            let bg = if can_send {
                SHAKE_BLUE
            } else if is_light() {
                egui::Color32::from_rgb(230, 230, 230)
            } else {
                egui::Color32::from_rgb(70, 70, 70)
            };
            p.rect_filled(r, 2.0, bg);
            p.text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                "揺れた！",
                font(14.0),
                if can_send { WHITE } else { pal().dim },
            );
            if can_send && resp.clicked() {
                let sent = self
                    .core
                    .as_ref()
                    .map(|c| c.send_userquake())
                    .unwrap_or(false);
                self.log.push(if sent {
                    "地震感知情報を送信しました".into()
                } else {
                    "地震感知情報を送信できませんでした".into()
                });
            }
            if !can_send {
                resp.on_hover_text("鍵が割り当てられていないため送信できません");
            }
        });
    }

    pub(crate) fn info_list(&mut self, ui: &mut egui::Ui) {
        ui.painter().rect_filled(ui.max_rect(), 0.0, pal().bg);
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            ui.label(rich("情報", 20.0));
        });
        ui.add_space(6.0);
        let events = self.events.clone();
        egui::ScrollArea::vertical()
            .id_salt("info_list")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                for (i, e) in events.iter().enumerate() {
                    if self.info_item(ui, e, self.selected == Some(i)) {
                        self.selected = Some(i);
                        self.map.key = None;
                        self.detail_open = false;
                    }
                }
                if events.is_empty() {
                    // 本家 IsLoading 中は履歴リストを隠す
                    let msg = if self.history.loading {
                        "読み込み中..."
                    } else {
                        "情報はありません"
                    };
                    ui.horizontal(|ui| {
                        ui.add_space(12.0);
                        ui.label(egui::RichText::new(msg).size(14.0).color(pal().dim));
                    });
                }
            });
    }
    /// 左リスト1項目 (Padding8、種別欄32px)。クリックで true。
    pub(crate) fn info_item(&mut self, ui: &mut egui::Ui, e: &EpspEvent, selected: bool) -> bool {
        // 本家 TestLabelVisibility: テスト表示バッジ付き項目は1行分高い
        let is_test = e.origin() == EventOrigin::Sandbox
            || match e {
                EpspEvent::Earthquake { points, .. } => {
                    points.iter().any(|pt| pt.name == "テスト震度観測点")
                }
                EpspEvent::Userquake { area_code, .. } => area_code == "-1",
                EpspEvent::Tsunami { regions, .. } => {
                    regions.iter().any(|(_, n, _)| n == "テスト予報区")
                }
                EpspEvent::Eew { area_codes, .. } => area_codes.contains(&-1),
                _ => false,
            };
        let width = ui.available_width();
        let height = if is_test { 82.0 } else { 62.0 };
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
        let p = ui.painter_at(rect);
        if selected {
            p.rect_filled(rect, 0.0, pal().select);
        } else if resp.hovered() {
            p.rect_filled(rect, 0.0, pal().hover);
        }
        let x0 = rect.left() + 8.0;
        // 本家: 地震リスト時刻は発生時刻 (OccuredTime)、他は受信/開始時刻
        let time = match e {
            EpspEvent::Earthquake { occurred_time, .. } if !occurred_time.is_empty() => {
                occurred_time.clone()
            }
            _ => fmt_list_time(e.received_at()),
        };
        let (title, title_color) = match e {
            EpspEvent::Earthquake { destination, .. } => (destination.clone(), pal().text),
            EpspEvent::Userquake { .. } => ("地震感知情報".into(), pal().text),
            EpspEvent::Eew { is_test: true, .. } => ("緊急地震速報（訓練）".into(), pal().text),
            EpspEvent::Eew {
                cancelled: true, ..
            } => ("緊急地震速報（取消）".into(), pal().text),
            EpspEvent::Eew {
                follow_up: true, ..
            } => ("緊急地震速報（警報） 続報".into(), pal().text),
            EpspEvent::Eew { .. } => ("緊急地震速報（警報）".into(), pal().text),
            EpspEvent::EewDetection { .. } => ("緊急地震速報 発表検出".into(), pal().text),
            EpspEvent::Tsunami {
                cancelled: true, ..
            } => ("津波予報 解除".into(), pal().text),
            EpspEvent::Tsunami { regions, .. } => (
                regions
                    .first()
                    .map(|(c, _, _)| c.clone())
                    .unwrap_or_else(|| "津波予報".into()),
                pal().text,
            ),
            EpspEvent::Other { summary, .. } => (summary.clone(), pal().dim),
            EpspEvent::AreaPeers { .. } => ("地域ピア数".into(), pal().dim),
        };
        // 種別欄 (幅32)
        match e {
            EpspEvent::Earthquake { max_scale, .. } => {
                p.text(
                    egui::pos2(x0 + 16.0, rect.top() + 16.0),
                    egui::Align2::CENTER_CENTER,
                    "震度",
                    font(12.0),
                    pal().text,
                );
                let v = scale_value(max_scale).unwrap_or(0);
                let color = if v >= 45 { pal().error } else { pal().text }; // 本家 ScaleForeground
                p.text(
                    egui::pos2(x0 + 16.0, rect.top() + 38.0),
                    egui::Align2::CENTER_CENTER,
                    scale_label(max_scale),
                    font(15.0),
                    color,
                );
            }
            EpspEvent::Userquake { .. } => {
                // 本家: ライト=userquake_black、ダーク=userquake_white
                let name = if is_light() {
                    "userquake_black"
                } else {
                    "userquake"
                };
                if let Some(tex) = self.texture(ui.ctx(), name) {
                    let r = egui::Rect::from_center_size(
                        egui::pos2(x0 + 16.0, rect.center().y),
                        egui::vec2(28.0, 28.0),
                    );
                    p.image(
                        tex.id(),
                        r,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        WHITE,
                    );
                }
            }
            EpspEvent::Eew { .. } | EpspEvent::EewDetection { .. } => {
                draw_speaker(&p, egui::pos2(x0 + 14.0, rect.center().y), pal().error);
            }
            EpspEvent::Tsunami {
                regions, cancelled, ..
            } => {
                // 本家 EPSPTsunamiView.Source: 解除=gray、ライト=red、ダーク=yellow
                let _ = regions;
                let name = if *cancelled {
                    "tsunami_gray"
                } else if is_light() {
                    "tsunami_red"
                } else {
                    "tsunami_yellow"
                };
                if let Some(tex) = self.texture(ui.ctx(), name) {
                    let r = egui::Rect::from_center_size(
                        egui::pos2(x0 + 16.0, rect.center().y),
                        egui::vec2(28.0, 28.0),
                    );
                    p.image(
                        tex.id(),
                        r,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        WHITE,
                    );
                }
            }
            _ => {}
        }
        let tx = x0 + 40.0;
        let mut ty = rect.top() + 16.0;
        if is_test {
            // 「テスト表示」バッジ (BaseLow背景・Medium文字、本家 Information.xaml)
            let badge = egui::Rect::from_min_size(
                egui::pos2(tx, rect.top() + 6.0),
                egui::vec2(rect.right() - tx - 8.0, 20.0),
            );
            p.rect_filled(badge, 0.0, pal().badge_bg);
            p.text(
                egui::pos2(tx + 4.0, badge.center().y),
                egui::Align2::LEFT_CENTER,
                "テスト表示",
                font(13.0),
                pal().badge_text,
            );
            ty += 20.0;
        }
        p.text(
            egui::pos2(tx, ty),
            egui::Align2::LEFT_CENTER,
            time,
            font(14.0),
            pal().text,
        );
        // 2行目 (長い場合は折り返し)
        let galley = p.layout(title, font(13.0), title_color, rect.right() - tx - 6.0);
        p.galley(egui::pos2(tx, ty + 14.0), galley, title_color);
        resp.clicked()
    }

    // 地図を描き、表示範囲を返す。focus=(中心緯度,中心経度,経度スパン) は
    // 選択変更時の初期値。ドラッグでパン、ホイールで拡縮。

    pub(crate) fn information_page(&mut self, ui: &mut egui::Ui) {
        let rect = ui.max_rect();
        ui.painter().rect_filled(rect, 0.0, pal().bg);
        let Some(event) = self.selected.and_then(|i| self.events.get(i)).cloned() else {
            ui.centered_and_justified(|ui| {
                ui.label(
                    egui::RichText::new("読み込み中...")
                        .size(16.0)
                        .color(pal().dim),
                );
            });
            return;
        };
        match &event {
            EpspEvent::Earthquake { .. } => self.earthquake_detail(ui, rect, &event),
            EpspEvent::Userquake { .. } => self.userquake_detail(ui, rect),
            EpspEvent::Tsunami { .. } => self.tsunami_detail(ui, rect, &event),
            EpspEvent::Eew { .. } => self.eew_detail(ui, rect, &event),
            EpspEvent::EewDetection { .. } => self.eew_detection_detail(ui, rect, &event),
            _ => {
                self.detail_band(
                    ui,
                    rect,
                    &[("受信日時", fmt_detail_time(event.received_at()))],
                    None,
                );
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(rect.shrink2(egui::vec2(16.0, 56.0)))
                        .layout(egui::Layout::top_down(egui::Align::LEFT)),
                );
                child.label(rich(event.title(), 16.0));
            }
        }
    }

    pub(crate) fn earthquake_detail(&mut self, ui: &mut egui::Ui, rect: egui::Rect, e: &EpspEvent) {
        let EpspEvent::Earthquake {
            occurred_time,
            max_scale,
            tsunami_type,
            destination,
            depth,
            magnitude,
            latitude,
            longitude,
            points,
            comments,
            ..
        } = e
        else {
            return;
        };
        let (destination, depth, magnitude, occurred_time) = (
            destination.clone(),
            depth.clone(),
            magnitude.clone(),
            occurred_time.clone(),
        );
        let (lat, lon) = (latitude.unwrap_or(37.5), longitude.unwrap_or(138.5));
        let points = points.clone();
        let comments = comments.clone();
        // 本家 EPSPQuakeView.TsunamiText
        let tsunami = match tsunami_type {
            0 => "心配はありません",
            1 => "津波予報 発表中",
            2 => "有無を調査中",
            _ => "不明",
        }
        .to_string();
        // トリム: 震源+観測点の範囲 (本家 MapDrawer.Trim)
        let (mut la0, mut la1, mut lo0, mut lo1) = (lat, lat, lon, lon);
        for pt in &points {
            if let Some((plat, plon)) = self
                .assets
                .stations
                .get(&pt.name)
                .or_else(|| self.assets.areas.get(&pt.name))
                .copied()
            {
                la0 = la0.min(plat);
                la1 = la1.max(plat);
                lo0 = lo0.min(plon);
                lo1 = lo1.max(plon);
            }
        }
        let (clat, clon, span) = trim_focus(rect, la0, la1, lo0, lo1, 3.4);
        let view = self.draw_map_base_res(
            ui,
            rect,
            (clat, clon + span * 0.08, span),
            4096,
            if self.detail_open { 248.0 } else { 36.0 },
        );
        let p = ui.painter_at(rect);
        // 観測点: 本家震度アイコン (scale_*.png そのまま)。
        // 本家 ObservationPointsDrawer: 4096画像上で観測点16px・
        // 区域24px、黒い下地を+2px、震度の小さい順に描画。
        // 表示サイズは地図の表示倍率で換算する。
        let px = rect.width() as f64 / (span / 29.0 * 4096.0);
        let mut sorted: Vec<&ObservationPoint> = points.iter().collect();
        sorted.sort_by_key(|pt| scale_value(&pt.scale).unwrap_or(0));
        for pt in sorted {
            let is_area = self.assets.areas.contains_key(&pt.name);
            let coord = self
                .assets
                .stations
                .get(&pt.name)
                .or_else(|| {
                    self.assets
                        .stations
                        .get(&format!("{}{}", pt.prefecture, pt.name))
                })
                .or_else(|| self.assets.areas.get(&pt.name))
                .copied()
                .or_else(|| {
                    self.assets
                        .stations
                        .iter()
                        .filter(|(k, _)| k.starts_with(&pt.name))
                        .min_by_key(|(k, _)| k.len())
                        .map(|(_, v)| *v)
                });
            if let Some((plat, plon)) = coord {
                let pos = view.pos(rect, plat, plon);
                if let Some(tex) = self.texture(ui.ctx(), &format!("scale_{}", pt.scale)) {
                    let size = ((if is_area { 24.0 } else { 16.0 }) * px) as f32;
                    let border = (2.0 * px) as f32;
                    p.rect_filled(
                        egui::Rect::from_center_size(pos, egui::vec2(size + border, size + border)),
                        0.0,
                        egui::Color32::BLACK,
                    );
                    let r = egui::Rect::from_center_size(pos, egui::vec2(size, size));
                    p.image(
                        tex.id(),
                        r,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        WHITE,
                    );
                } else {
                    p.circle_filled(pos, 6.0, scale_color(&pt.scale));
                }
            }
        }
        // 震源×
        if latitude.is_some() {
            let pos = view.pos(rect, lat, lon);
            // 本家 HypocenterDrawer: 4096画像上で size=6, thickness=2, 赤
            let s = (6.0 * px) as f32;
            let stroke = egui::Stroke::new((2.0 * px) as f32, egui::Color32::from_rgb(255, 0, 0));
            p.line_segment([pos + egui::vec2(-s, -s), pos + egui::vec2(s, s)], stroke);
            p.line_segment([pos + egui::vec2(-s, s), pos + egui::vec2(s, -s)], stroke);
        }
        self.detail_band(
            ui,
            rect,
            &[
                ("日時", occurred_time),
                ("震源", destination),
                (
                    "深さ",
                    if depth.chars().all(|c| c.is_ascii_digit()) {
                        format!("{}km", depth)
                    } else {
                        depth
                    },
                ),
                ("M", magnitude),
                ("津波", tsunami),
            ],
            None,
        );
        // 左下凡例: 本家 quake_note.png (幅40、左8・下16)
        if let Some(tex) = self.texture(ui.ctx(), "quake_note") {
            let legend = egui::Rect::from_min_size(
                egui::pos2(rect.left() + 8.0, rect.bottom() - 16.0 - 97.0),
                egui::vec2(40.0, 97.0),
            );
            ui.painter_at(legend).image(
                tex.id(),
                legend,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                WHITE,
            );
        }
        let _ = max_scale;
        self.map_credit(ui, rect);
        // 右「詳細」: 各地の震度
        self.detail_panel(ui, rect, |app, ui| {
            ui.label(rich("各地の震度", 16.0));
            ui.add_space(4.0);
            egui::ScrollArea::vertical()
                .id_salt("points")
                .show(ui, |ui| {
                    // 県ごとにまとめ、最大震度の降順
                    let mut prefs: Vec<(String, i32, Vec<&ObservationPoint>)> = Vec::new();
                    for pt in &points {
                        let v = scale_value(&pt.scale).unwrap_or(0);
                        if let Some(g) = prefs.iter_mut().find(|g| g.0 == pt.prefecture) {
                            g.1 = g.1.max(v);
                            g.2.push(pt);
                        } else {
                            prefs.push((pt.prefecture.clone(), v, vec![pt]));
                        }
                    }
                    prefs.sort_by_key(|b| std::cmp::Reverse(b.1));
                    for (pref, _, pts) in &prefs {
                        ui.label(
                            egui::RichText::new(pref)
                                .size(16.0)
                                .strong()
                                .color(pal().text),
                        );
                        let mut sorted: Vec<&&ObservationPoint> = pts.iter().collect();
                        sorted.sort_by_key(|pt| {
                            std::cmp::Reverse(scale_value(&pt.scale).unwrap_or(0))
                        });
                        for pt in sorted {
                            ui.horizontal(|ui| {
                                if let Some(tex) =
                                    app.texture(ui.ctx(), &format!("scale_{}", pt.scale))
                                {
                                    ui.image(egui::load::SizedTexture::new(
                                        tex.id(),
                                        egui::vec2(18.0, 18.0),
                                    ));
                                }
                                ui.label(rich(pt.name.clone(), 14.0));
                            });
                        }
                        ui.add_space(6.0);
                    }
                    if points.is_empty() {
                        ui.label(rich("観測点情報はありません", 14.0));
                    }
                    for c in &comments {
                        ui.add_space(4.0);
                        ui.label(egui::RichText::new(c).size(12.0).color(pal().dim));
                    }
                });
        });
    }

    pub(crate) fn userquake_detail(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        let agg = self.userquake_aggregation();
        // フォーカスは報告地域の重心
        let (mut clat, mut clon, mut n) = (0.0, 0.0, 0.0);
        for (code, count, _) in &agg.area_counts {
            if let Some(a) = self.area_pos(code) {
                clat += a.lat * *count as f64;
                clon += a.lon * *count as f64;
                n += *count as f64;
            }
        }
        let _ = (clat, clon, n);
        // トリム: 報告地域の代表点範囲 (本家 UserquakeDrawer.CalcDrawLTRB+Trim)
        let (mut la0, mut la1, mut lo0, mut lo1) = (90.0f64, -90.0f64, 180.0f64, -180.0f64);
        for (code, _, _) in &agg.area_counts {
            if let Some(a) = self.area_pos(code) {
                la0 = la0.min(a.lat);
                la1 = la1.max(a.lat);
                lo0 = lo0.min(a.lon);
                lo1 = lo1.max(a.lon);
            }
        }
        let focus = if la1 > la0 {
            let (a, b, span) = trim_focus(rect, la0, la1, lo0, lo1, 6.8);
            (a, b + span * 0.10, span) // 右パネル分だけ東へ寄せる
        } else {
            (37.5, 138.5, 14.0)
        };
        let view = self.draw_map_base(ui, rect, focus);
        let p = ui.painter_at(rect);
        let norm = confidence_norm_factor(&agg.area_counts);
        // 地域ポリゴンを信頼度で橙色に塗る (本家 UserquakeDrawer)
        let mut by_conf: Vec<_> = agg.area_counts.iter().collect();
        by_conf.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));
        for (code, _count, conf) in &by_conf {
            if let Some(codes) = self.assets.uq_polygon_codes.get(code.as_str()).cloned() {
                // 本家 UserquakeDrawer: ConvConfidenceColor(正規化値).WithAlpha(0.95)、
                // 輪郭は Gray alpha0.5
                let c = confidence_orange(conf * norm);
                self.fill_polygons(
                    &p,
                    rect,
                    &view,
                    &codes,
                    egui::Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 242),
                    egui::Color32::from_rgba_unmultiplied(128, 128, 128, 128),
                );
            }
        }
        // 文字描画: 本家 UserquakeDrawer は confidence_A〜F.png (64x64) を
        // 24px (2048画像上) に縮小して代表点中心に描く。フォント描画ではない。
        // 描画順も本家通り信頼度の小さい順。
        for (code, _count, conf) in &by_conf {
            if let Some(a) = self.area_pos(code).cloned() {
                let pos = view.pos(rect, a.lat, a.lon);
                let letter = confidence_letter(conf * norm);
                let span = view.lon_max - view.lon_min;
                let size =
                    (24.0 * rect.width() as f64 / (span / 29.0 * 2048.0)).clamp(14.0, 28.0) as f32;
                if let Some(tex) = self.texture(ui.ctx(), &format!("confidence_{letter}")) {
                    let icon = egui::Rect::from_center_size(pos, egui::vec2(size, size));
                    p.image(
                        tex.id(),
                        icon,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        WHITE,
                    );
                }
            }
        }
        let when = if agg.count > 0 {
            format!(
                "{}～{}",
                fmt_detail_time(agg.first_at),
                fmt_detail_time(agg.last_at)
                    .split('日')
                    .nth(1)
                    .unwrap_or("")
            )
        } else {
            "-".into()
        };
        self.detail_band(
            ui,
            rect,
            &[
                ("日時", when),
                ("件数", format!("{} 件", agg.count)),
                ("勢い", format!("{:.2}/sec", agg.rate)),
            ],
            if agg.detecting {
                Some("受信中")
            } else {
                None
            },
        );
        // 左下凡例: 本家 userquake_note.png (幅40、左8・下16)
        if let Some(tex) = self.texture(ui.ctx(), "userquake_note") {
            let legend = egui::Rect::from_min_size(
                egui::pos2(rect.left() + 8.0, rect.bottom() - 16.0 - 97.0),
                egui::vec2(40.0, 97.0),
            );
            ui.painter_at(legend).image(
                tex.id(),
                legend,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                WHITE,
            );
        }
        self.map_credit(ui, rect);
        // 右パネル (幅240、本家は常時表示)
        let panel = egui::Rect::from_min_max(
            egui::pos2(rect.right() - 240.0, rect.top() + 40.0),
            rect.max,
        );
        ui.painter_at(panel)
            .rect_filled(panel, 0.0, pal().panel_alpha);
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(panel.shrink2(egui::vec2(12.0, 8.0)))
                .layout(egui::Layout::top_down(egui::Align::LEFT)),
        );
        child.label(rich("各地域の相対的な信頼度", 17.0));
        child.add_space(6.0);
        let desc_h = 64.0;
        let list_h = (child.available_height() - desc_h).max(60.0);
        egui::ScrollArea::vertical()
            .id_salt("uq_areas")
            .max_height(list_h)
            .show(&mut child, |ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                for (code, count, conf) in &agg.area_counts {
                    ui.horizontal(|ui| {
                        // 本家 UserquakeDetail: 幅 = 正規化信頼度 * 80
                        let w = (conf * norm).max(0.0) as f32 * 80.0;
                        let (r, _) =
                            ui.allocate_exact_size(egui::vec2(w, 12.0), egui::Sense::hover());
                        let bar = r;
                        ui.painter_at(r)
                            .rect_filled(bar, 0.0, confidence_orange(conf * norm));
                        ui.label(rich(
                            format!("{} ({} 件)", self.area_name(code), count),
                            13.0,
                        ));
                    });
                }
                if agg.area_counts.is_empty() {
                    ui.label(rich("直近10分の感知情報はありません", 13.0));
                }
            });
        child.add_space(6.0);
        child.label(
            egui::RichText::new(
                "右上の「揺れた！」ボタンやスマホ版アプリで発信できる、利用者からの情報です。",
            )
            .size(12.0)
            .color(pal().dim),
        );
    }

    /// 本家 Tsunami.xaml: 全面地図 + 沿岸線をカテゴリ色で描画、
    /// 上部に受信日時、右「詳細」エクスパンダ (初期は閉)、左下に凡例。
    pub(crate) fn tsunami_detail(&mut self, ui: &mut egui::Ui, rect: egui::Rect, e: &EpspEvent) {
        let EpspEvent::Tsunami {
            received_at,
            cancelled,
            regions,
            ..
        } = e
        else {
            return;
        };
        let (received_at, cancelled, regions) = (*received_at, *cancelled, regions.clone());
        // トリム範囲: 対象沿岸の座標範囲 + 余白 (本家 MapDrawer.Trim)
        let mut bounds: Option<(f64, f64, f64, f64)> = None;
        for (_, name, _) in &regions {
            if let Some(lines) = self.assets.tsunami_lines.get(name) {
                for line in lines {
                    for (lat, lon) in line {
                        let b = bounds.get_or_insert((*lat, *lat, *lon, *lon));
                        b.0 = b.0.min(*lat);
                        b.1 = b.1.max(*lat);
                        b.2 = b.2.min(*lon);
                        b.3 = b.3.max(*lon);
                    }
                }
            }
        }
        // テスト予報区など沿岸線の無い地域を含む場合は本家実機同様に広域表示
        let has_unknown = regions
            .iter()
            .any(|(_, name, _)| !self.assets.tsunami_lines.contains_key(name));
        let focus = match bounds {
            Some((la0, la1, lo0, lo1)) if !cancelled && !has_unknown => {
                trim_focus(rect, la0, la1, lo0, lo1, 6.8)
            }
            _ => (37.0, 138.5, 17.0),
        };
        let view = self.draw_map_base_res(
            ui,
            rect,
            focus,
            4096,
            if self.detail_open { 248.0 } else { 36.0 },
        ); // ユーザー指示: 津波も高解像度 (本家は1024)
        let p = ui.painter_at(rect);
        // 点滅: 本家 Tsunami.xaml.cs の DispatcherTimer (0.5秒刻み、
        // count%6==0 の0.5秒だけ FrontImage を隠す = 3秒周期で0.5秒非表示)
        let t = ui.ctx().input(|i| i.time);
        let blink_visible = ((t * 2.0) as i64).rem_euclid(6) != 0;
        ui.ctx().request_repaint_after(Duration::from_millis(500));
        // 沿岸線描画 (本家 TsunamiAreasDrawer の色・太さ)
        let mut sorted = regions.clone();
        sorted.sort_by_key(|(c, _, _)| {
            if c.contains("大津波") {
                0
            } else if c.contains("警報") {
                1
            } else {
                2
            }
        });
        for (cat, name, _) in if blink_visible { &sorted[..] } else { &[][..] } {
            // 本家 TsunamiAreasDrawer: pen は大津波12・他6 (1024px画像上)。
            // 表示倍率で換算し、広域表示で塊にならないようにする
            let span = view.lon_max - view.lon_min;
            let scale = (rect.width() as f64 / (span / 29.0 * 1024.0)) as f32;
            let (color, width) = if cat.contains("大津波") {
                (
                    egui::Color32::from_rgb(200, 0, 255),
                    (12.0 * scale).clamp(2.0, 6.0),
                )
            } else if cat.contains("警報") {
                (
                    egui::Color32::from_rgb(255, 40, 0),
                    (6.0 * scale).clamp(1.0, 2.8),
                )
            } else {
                (
                    egui::Color32::from_rgb(250, 245, 0),
                    (6.0 * scale).clamp(1.0, 2.8),
                )
            };
            if let Some(lines) = self.assets.tsunami_lines.get(name).cloned() {
                for line in lines {
                    let pts: Vec<egui::Pos2> = line
                        .iter()
                        .map(|(lat, lon)| view.pos(rect, *lat, *lon))
                        .collect();
                    if pts.len() >= 2 {
                        p.add(egui::Shape::line(pts, egui::Stroke::new(width, color)));
                    }
                }
            }
        }
        // 受信日時 (本家 DetailTime = dd日HH時mm分ss秒、左上のみ背景付き)
        let (_, _, d, h, mi, sec) = jst_parts(received_at);
        let band = egui::Rect::from_min_size(rect.min, egui::vec2(170.0, 40.0));
        let bp = ui.painter_at(band);
        bp.rect_filled(band, 0.0, pal().band);
        bp.text(
            egui::pos2(band.left() + 8.0, band.top() + 10.0),
            egui::Align2::LEFT_CENTER,
            "受信日時",
            font(12.0),
            pal().dim,
        );
        bp.text(
            egui::pos2(band.left() + 8.0, band.top() + 28.0),
            egui::Align2::LEFT_CENTER,
            format!("{}日{}時{:02}分{:02}秒", d, h, mi, sec),
            egui::FontId::proportional(14.0),
            pal().text,
        );
        // 左下凡例: 本家 tsunami_note_*.png (幅96、左8・下16)。
        // 警報以下を含む場合は下段に注意報も入った画像になる。
        if !cancelled {
            let (name, h) = if regions.iter().any(|(c, _, _)| c.contains("大津波")) {
                ("tsunami_note_majorwarning", 68.0)
            } else if regions.iter().any(|(c, _, _)| c.contains("警報")) {
                ("tsunami_note_warning", 44.0)
            } else {
                ("tsunami_note_advisory", 20.0)
            };
            if let Some(tex) = self.texture(ui.ctx(), name) {
                let legend = egui::Rect::from_min_size(
                    egui::pos2(rect.left() + 8.0, rect.bottom() - 16.0 - h),
                    egui::vec2(96.0, h),
                );
                ui.painter_at(legend).image(
                    tex.id(),
                    legend,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    WHITE,
                );
            }
        }
        self.map_credit(ui, rect);
        // 右「詳細」: 本家 DetailItemViewList の構成
        self.detail_panel(ui, rect, |_app, ui| {
            egui::ScrollArea::vertical().id_salt("tsunami").show(ui, |ui| {
                if cancelled {
                    ui.label(rich("津波予報はすべて解除されました。", 14.0));
                    return;
                }
                if regions.iter().any(|(_, _, imm)| *imm) {
                    ui.label(rich("＊印の沿岸では、ただちに津波が来襲すると予想されます", 13.0));
                    ui.add_space(6.0);
                }
                for (cat, label, bg) in [
                    ("大津波警報", "大津波警報（ 3 メートル超）",
                     egui::Color32::from_rgb(0xC8, 0x00, 0xFF)),
                    ("津波警報", "津波警報（最大 3 メートル）",
                     egui::Color32::from_rgb(0xFF, 0x28, 0x00)),
                    ("津波注意報", "津波注意報（最大 1 メートル）",
                     egui::Color32::from_rgb(0xFA, 0xF5, 0x00)),
                ] {
                    let names: Vec<&(String, String, bool)> = regions.iter()
                        .filter(|(c, _, _)| c == cat).collect();
                    if names.is_empty() { continue; }
                    // 本家 TsunamiCategoryText: 色帯 + 白文字 (黒縁取り)
                    let (r, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 22.0), egui::Sense::hover());
                    let pp = ui.painter_at(r);
                    pp.rect_filled(r, 0.0, bg);
                    for d in [egui::vec2(-1.0, -1.0), egui::vec2(0.0, -1.0),
                              egui::vec2(1.0, -1.0), egui::vec2(1.0, 0.0),
                              egui::vec2(1.0, 1.0), egui::vec2(0.0, 1.0),
                              egui::vec2(-1.0, 1.0), egui::vec2(-1.0, 0.0)] {
                        pp.text(egui::pos2(r.left() + 4.0, r.center().y) + d,
                                egui::Align2::LEFT_CENTER, label, font(13.0),
                                egui::Color32::BLACK);
                    }
                    pp.text(egui::pos2(r.left() + 4.0, r.center().y),
                            egui::Align2::LEFT_CENTER, label, font(13.0), WHITE);
                    ui.add_space(4.0);
                    for (_, name, imm) in names {
                        ui.label(rich(format!("{}{}", if *imm { "＊" } else { "" }, name), 14.0));
                    }
                    ui.add_space(8.0);
                }
                ui.label(egui::RichText::new(
                    "とるべき行動（気象庁リーフレット「津波防災」より）")
                    .size(14.0).strong().color(pal().text));
                ui.add_space(4.0);
                if regions.iter().any(|(c, _, _)| c.contains("警報")) {
                    ui.label(rich("沿岸部や川沿いにいる人は、ただちに高台や避難ビルなど安全な場所へ避難してください。", 13.0));
                    ui.label(rich("津波は繰り返し襲ってくるので、警報が解除されるまで安全な場所から離れないでください。", 13.0));
                }
                if regions.iter().any(|(c, _, _)| c == "津波注意報") {
                    ui.label(rich("海の中にいる人は、ただちに海から上がって、海岸から離れてください。", 13.0));
                    ui.label(rich("津波注意報が解除されるまで海に入ったり海岸に近づいたりしないでください。", 13.0));
                }
            });
        });
    }

    // ポリゴン群を塗る。codes は区域コード列。

    pub(crate) fn eew_detail(&mut self, ui: &mut egui::Ui, rect: egui::Rect, e: &EpspEvent) {
        let EpspEvent::Eew {
            received_at,
            received_ms,
            is_test,
            cancelled,
            follow_up,
            hypocenter_code,
            area_codes,
            ..
        } = e
        else {
            return;
        };
        let (received_at, received_ms, is_test, cancelled, follow_up) =
            (*received_at, *received_ms, *is_test, *cancelled, *follow_up);
        let (hypocenter_code, area_codes) = (*hypocenter_code, area_codes.clone());
        // 上部40px帯: 受信日時 (本家 DetailTime = dd日HH時mm分ss秒fff)
        let (_, _, d, h, mi, sec) = jst_parts(received_at);
        let band = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 40.0));
        let bp = ui.painter_at(band);
        bp.rect_filled(band, 0.0, pal().band);
        bp.text(
            egui::pos2(band.left() + 8.0, band.top() + 10.0),
            egui::Align2::LEFT_CENTER,
            "受信日時",
            font(12.0),
            pal().dim,
        );
        bp.text(
            egui::pos2(band.left() + 8.0, band.top() + 28.0),
            egui::Align2::LEFT_CENTER,
            format!("{}日{}時{:02}分{:02}秒{:03}", d, h, mi, sec, received_ms),
            egui::FontId::proportional(14.0),
            pal().text,
        );
        let body = egui::Rect::from_min_max(egui::pos2(rect.left(), band.bottom()), rect.max);
        // 左半分: 地図 + 対象県の橙塗り分け (本家 EEWDrawer + Trim)
        let map_rect =
            egui::Rect::from_min_size(body.min, egui::vec2(body.width() / 2.0, body.height()));
        let codes: Vec<String> = area_codes
            .iter()
            .filter_map(|c| self.assets.eew_prefs.get(&c.to_string()).cloned())
            .flatten()
            .collect();
        let focus = match self.polygon_bounds(&codes) {
            Some((la0, la1, lo0, lo1)) => trim_focus(map_rect, la0, la1, lo0, lo1, 3.4),
            None => (37.5, 138.5, 14.0),
        };
        let view = self.draw_map_base_res(ui, map_rect, focus, 4096, 8.0);
        let p = ui.painter_at(map_rect);
        if !cancelled {
            self.fill_polygons(
                &p,
                map_rect,
                &view,
                &codes,
                egui::Color32::from_rgba_unmultiplied(255, 165, 0, 242),
                egui::Color32::from_rgba_unmultiplied(255, 140, 0, 204),
            );
        } else {
            // 取消: 地図全体に黒50% (EEWCancelled.xaml)
            p.rect_filled(
                map_rect,
                0.0,
                egui::Color32::from_rgba_unmultiplied(0, 0, 0, 128),
            );
        }
        self.map_credit(ui, map_rect);
        // 右半分: テキストパネル
        let panel = egui::Rect::from_min_max(egui::pos2(body.center().x, body.top()), body.max);
        ui.painter_at(panel)
            .rect_filled(panel, 0.0, pal().panel_alpha);
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(panel.shrink2(egui::vec2(16.0, 12.0)))
                .layout(egui::Layout::top_down(egui::Align::LEFT)),
        );
        if cancelled {
            child.vertical_centered(|ui| {
                ui.label(
                    egui::RichText::new("緊急地震速報（警報）は\n取り消されました")
                        .size(20.0)
                        .strong()
                        .color(pal().text),
                );
            });
            child.add_space(12.0);
            child.label(
                egui::RichText::new(
                    "落雷など地震以外の現象で発表されたものは、取り消されることがあります。",
                )
                .size(12.0)
                .color(pal().dim),
            );
            return;
        }
        child.vertical_centered(|ui| {
            ui.label(
                egui::RichText::new("緊急地震速報（警報）")
                    .size(22.0)
                    .strong()
                    .color(egui::Color32::from_rgb(255, 0, 0)),
            );
            if is_test {
                ui.label(egui::RichText::new("（訓練）").size(14.0).color(pal().dim));
            }
            if follow_up {
                ui.label(egui::RichText::new("（続報）").size(14.0).color(pal().dim));
            }
            if let Some(name) = hypocenter_code.and_then(eew_hypocenter_name) {
                ui.add_space(4.0);
                ui.label(rich(format!("{} で地震", name), 14.0));
            }
        });
        child.add_space(8.0);
        child.separator();
        child.add_space(8.0);
        child.label(
            egui::RichText::new("強い揺れに警戒：")
                .size(17.0)
                .strong()
                .color(pal().text),
        );
        let names: Vec<&str> = area_codes
            .iter()
            .map(|c| eew_area_name(*c).unwrap_or("（不明）"))
            .collect();
        child.label(rich(
            if names.is_empty() {
                "（不明）".into()
            } else {
                names.join("　")
            },
            17.0,
        ));
        child.add_space(8.0);
        child.separator();
        child.add_space(12.0);
        child.label(
            egui::RichText::new("対象地域では、あわてずに、身の安全を確保してください。")
                .size(12.0)
                .color(pal().text),
        );
        child.add_space(4.0);
        child.label(egui::RichText::new(
            "この情報は、緊急地震速報（警報）の内容の一部です。震源名と強い揺れが予想される地域をお伝えします。")
            .size(12.0).color(pal().text));
    }

    /// 本家 EEWTest.xaml (発表検出 950/951)。震源・地域情報は無い。
    pub(crate) fn eew_detection_detail(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        e: &EpspEvent,
    ) {
        let EpspEvent::EewDetection { received_at, .. } = e else {
            return;
        };
        let received_at = *received_at;
        let _view = self.draw_map_base_res(ui, rect, (37.5, 138.5, 14.0), 4096, 8.0);
        // 地図を薄く (Opacity 0.3 相当) + 半透明パネル
        ui.painter_at(rect).rect_filled(
            rect,
            0.0,
            egui::Color32::from_rgba_unmultiplied(0, 0, 0, 178),
        );
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect.shrink2(egui::vec2(16.0, 12.0)))
                .layout(egui::Layout::top_down(egui::Align::LEFT)),
        );
        let (_, _, d, h, mi, sec) = jst_parts(received_at);
        child.label(rich(
            format!(
                "緊急地震速報 発表検出（{}日{}時{:02}分{:02}秒）",
                d, h, mi, sec
            ),
            20.0,
        ));
        child.add_space(16.0);
        if now_unix() - received_at <= 30 {
            // 本家は「揺れに備えよ」を赤/灰で点滅 (0.2秒間隔、30秒)
            let flash = (std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0)
                / 200)
                % 5
                == 1;
            child.label(
                egui::RichText::new("揺れに備えよ")
                    .size(48.0)
                    .strong()
                    .color(if flash {
                        egui::Color32::from_rgb(255, 0, 0)
                    } else {
                        egui::Color32::GRAY
                    }),
            );
            child.add_space(8.0);
            child.label(rich("約 30 秒、揺れに備えてください。", 17.0));
            child.label(rich("一律配信です。揺れないこともあります。", 17.0));
        } else {
            child.label(rich("過去の情報です。", 17.0));
        }
        child.add_space(16.0);
        child.separator();
        child.add_space(8.0);
        child.label(rich("これは緊急地震速報ではありません", 14.0));
        child.add_space(4.0);
        for text in [
            "あくまで「一般向け緊急地震速報の『発表』」のみを伝えるものです。「震源」「地域」「猶予時間」などの情報は一切含みません。",
            "「地域」の情報を含みませんので、お住まいの地域が揺れるとは限りません。",
            "NHKラジオ第一の音声を自動認識しています。認識ミスによって誤報が配信されることがあります。",
        ] {
            child.label(egui::RichText::new(text).size(13.0).color(pal().dim));
            child.add_space(4.0);
        }
        self.map_credit(ui, rect);
    }
}
