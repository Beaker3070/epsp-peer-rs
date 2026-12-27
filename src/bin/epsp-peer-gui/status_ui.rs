use super::*;

impl App {
    pub(crate) fn status_page(&mut self, ui: &mut egui::Ui, status: &StatusSnapshot) {
        let rect = ui.max_rect();
        ui.painter().rect_filled(rect, 0.0, pal().bg);
        // 左パネル幅は本家実機 (1600px幅で約660px) の比率に合わせる
        let left_w = (rect.width() * 0.41).clamp(300.0, 660.0);
        // 右: 全日本地図 + ピア分布データ (幅180、本家 Status.xaml)
        let map_rect =
            egui::Rect::from_min_max(egui::pos2(rect.left() + left_w, rect.top()), rect.max);
        // ピア分布 (デモ時はデモ値、実時は受信値)
        let peers: HashMap<String, i32> = if self.demo.enabled {
            self.demo.peers.clone()
        } else {
            self.core
                .as_ref()
                .map(|c| c.state.area_peers.lock().unwrap().clone())
                .unwrap_or_default()
        };
        if map_rect.width() > 80.0 {
            let saved = self.selected;
            if self.map.key != Some(usize::MAX) {
                self.map.key = None;
            }
            let view = {
                self.selected = Some(usize::MAX);
                // 本家は JAPAN_1024 全図 (121-150E)。トリムなし
                // リセットボタンは右のピア分布パネル (幅180) を避けて
                // その左に置く (180+8)
                let v = self.draw_map_base_res(ui, map_rect, (35.0, 135.5, 29.0), 1024, 188.0);
                self.selected = saved;
                v
            };
            if self.settings.show_area_peers {
                let p = ui.painter_at(map_rect);
                // 本家 AreapeersDrawer: 地域ポリゴンを水色 (160,224,255) で塗り、
                // 代表点に件数を白文字・黒縁取りで表示
                for area in self.assets.userquake_areas.clone() {
                    if let Some(&n) = peers.get(&area.code) {
                        if n > 0 {
                            if let Some(codes) =
                                self.assets.uq_polygon_codes.get(&area.code).cloned()
                            {
                                self.fill_polygons(
                                    &p,
                                    map_rect,
                                    &view,
                                    &codes,
                                    egui::Color32::from_rgb(160, 224, 255),
                                    egui::Color32::from_rgba_unmultiplied(0, 0, 0, 64),
                                );
                            }
                        }
                    }
                }
                for area in &self.assets.userquake_areas {
                    if let Some(&n) = peers.get(&area.code) {
                        if n > 0 {
                            let pos = view.pos(map_rect, area.lat, area.lon);
                            for d in [
                                egui::vec2(-1.0, 0.0),
                                egui::vec2(1.0, 0.0),
                                egui::vec2(0.0, -1.0),
                                egui::vec2(0.0, 1.0),
                            ] {
                                p.text(
                                    pos + d,
                                    egui::Align2::CENTER_CENTER,
                                    n.to_string(),
                                    font(11.0),
                                    egui::Color32::BLACK,
                                );
                            }
                            p.text(
                                pos,
                                egui::Align2::CENTER_CENTER,
                                n.to_string(),
                                font(11.0),
                                WHITE,
                            );
                        }
                    }
                }
            }
            self.map_credit(ui, map_rect);
            let panel =
                egui::Rect::from_min_max(egui::pos2(rect.right() - 180.0, rect.top()), rect.max);
            ui.painter_at(panel)
                .rect_filled(panel, 0.0, pal().panel_alpha);
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(panel.shrink2(egui::vec2(16.0, 16.0)))
                    .layout(egui::Layout::top_down(egui::Align::LEFT)),
            );
            child.label(rich("ピア分布データ", 20.0));
            child.add_space(8.0);
            // 本家 AreapeerText: 地域コード順「地域名: Nピア」
            let mut v: Vec<(&String, &i32)> = peers.iter().filter(|(_, n)| **n > 0).collect();
            v.sort_by(|a, b| a.0.cmp(b.0));
            egui::ScrollArea::vertical()
                .id_salt("peers")
                .show(&mut child, |ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    for (code, n) in &v {
                        ui.label(rich(format!("{}: {}ピア", self.area_name(code), n), 12.0));
                    }
                    if v.is_empty() {
                        ui.label(rich("取得中…", 13.0));
                    }
                });
        }
        // 左: 状態 (Status.xaml の項目・並び)
        let left = egui::Rect::from_min_size(
            rect.min,
            egui::vec2(left_w.min(rect.width()), rect.height()),
        );
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(left.shrink2(egui::vec2(16.0, 16.0)))
                .layout(egui::Layout::top_down(egui::Align::LEFT)),
        );
        egui::ScrollArea::vertical().id_salt("status").show(&mut child, |ui| {
            ui.label(rich(if status.joined { "正常に接続されています。" }
                          else { "接続中…" }, 20.0));
            ui.add_space(6.0);
            ui.label(rich(if status.joined {
                "P2P地震情報のネットワークに接続しており、最新の情報をリアルタイムに受信できる状態です。"
            } else {
                "P2Pネットワークへの接続を試みています。"
            }, 14.0));
            ui.add_space(12.0);
            egui::Grid::new("status_grid").num_columns(2)
                .spacing(egui::vec2(12.0, 8.0)).show(ui, |ui| {
                ui.label(rich("接続総数:", 14.0));
                ui.label(rich(format!("{} ピア", status.area_peer_total), 14.0));
                ui.end_row();
                ui.label(rich("自ピアとの接続数:", 14.0));
                ui.label(rich(format!("{} / {} ピア",
                    status.connections, self.settings.max_connections), 14.0));
                ui.end_row();
                ui.label(rich("ポート:", 14.0));
                ui.label(rich(if status.port_opened { "開放" } else { "未開放" }, 14.0));
                ui.end_row();
                ui.label(rich("鍵の状態:", 14.0));
                ui.label(rich(if status.has_key { "有効" } else { "未割当" }, 14.0));
                ui.end_row();
                ui.label(rich("ピアID:", 14.0));
                ui.label(rich(status.peer_id.to_string(), 14.0));
                ui.end_row();
            });
            ui.add_space(16.0);
            ui.label(rich(format!("P2P地震情報 epsp-peer-rs {}", env!("CARGO_PKG_VERSION")), 20.0));
            ui.add_space(8.0);
            egui::Grid::new("links").num_columns(2)
                .spacing(egui::vec2(12.0, 6.0)).show(ui, |ui| {
                for (label, url) in [
                    ("Webサイト:", "https://www.p2pquake.net/"),
                    ("更新情報:", "https://github.com/p2pquake/epsp-peer-cs/releases"),
                    ("サービス提供状況:", "https://twitter.com/p2pquake__takuya"),
                    ("サーバー稼働状況:", "https://stats.uptimerobot.com/JR0Qt8QGy"),
                    ("プライバシーポリシー:", "https://www.p2pquake.net/privacy__policy/"),
                    ("元ソースコード:", "https://github.com/p2pquake/epsp-peer-cs"),
                    ("ソースコード:", "https://github.com/Beaker3070/epsp-peer-rs"),
                ] {
                    ui.label(rich(label, 14.0));
                    ui.hyperlink_to(egui::RichText::new(url.replace("__", "_")).size(12.0).color(pal().link), url);
                    ui.end_row();
                }
                ui.label(rich("ライセンス:", 14.0));
                ui.label(rich("MIT (本家 epsp-peer-cs 準拠)", 12.0));
                ui.end_row();
            });
            ui.add_space(12.0);
            if ui.button(rich("履歴を消去", 14.0)).clicked() {
                self.events.clear();
                self.selected = None;
                save_history(&self.events);
            }
            ui.add_space(8.0);
            for line in self.log.iter().rev().take(6) {
                ui.label(egui::RichText::new(line).size(12.0).color(pal().dim));
            }
            let _ = self.started_at;
        });
    }
}
