use super::*;

pub(crate) fn merc(lat: f64) -> f64 {
    ((90.0 + lat) * std::f64::consts::PI / 180.0 / 2.0)
        .tan()
        .ln()
}
pub(crate) fn merc_inv(y: f64) -> f64 {
    2.0 * y.exp().atan() * 180.0 / std::f64::consts::PI - 90.0
}

#[derive(Clone, Copy)]
pub(crate) struct MapView {
    pub(crate) lon_min: f64,
    pub(crate) lon_max: f64,
    pub(crate) lat_min: f64,
    pub(crate) lat_max: f64,
}
impl MapView {
    pub(crate) fn pos(&self, rect: egui::Rect, lat: f64, lon: f64) -> egui::Pos2 {
        let x = (lon - self.lon_min) / (self.lon_max - self.lon_min);
        let y = 1.0 - (merc(lat) - merc(self.lat_min)) / (merc(self.lat_max) - merc(self.lat_min));
        egui::pos2(
            rect.left() + x as f32 * rect.width(),
            rect.top() + y as f32 * rect.height(),
        )
    }
    /// 地図画像 (121E-150E, 23N-47N) に対するUV矩形
    pub(crate) fn uv(&self) -> egui::Rect {
        let u = |lon: f64| ((lon - 121.0) / 29.0) as f32;
        let v = |lat: f64| (1.0 - (merc(lat) - merc(23.0)) / (merc(47.0) - merc(23.0))) as f32;
        egui::Rect::from_min_max(
            egui::pos2(u(self.lon_min), v(self.lat_max)),
            egui::pos2(u(self.lon_max), v(self.lat_min)),
        )
    }
}
/// 中心と経度スパンから、矩形アスペクトに合う表示範囲を作る
pub(crate) fn view_for(
    rect: egui::Rect,
    center_lat: f64,
    center_lon: f64,
    span_lon: f64,
) -> MapView {
    let span_lon = span_lon.clamp(1.5, 29.0);
    let ratio = (rect.height() / rect.width().max(1.0)) as f64; // mercY / lonRad
    let merc_span = span_lon * std::f64::consts::PI / 180.0 * ratio;
    let cy = merc(center_lat);
    MapView {
        lon_min: (center_lon - span_lon / 2.0).clamp(121.0, 150.0 - span_lon),
        lon_max: (center_lon - span_lon / 2.0).clamp(121.0, 150.0 - span_lon) + span_lon,
        lat_min: merc_inv(cy - merc_span / 2.0).clamp(23.0, 47.0),
        lat_max: merc_inv(cy + merc_span / 2.0).clamp(23.0, 47.0),
    }
}

/// 本家 MapDrawer.Trim 相当: 対象範囲に緯度±1度・経度±1.5度の余白を付け、
/// 最小スパンとアスペクトを満たす中心・経度スパンを返す。
pub(crate) fn trim_focus(
    rect: egui::Rect,
    la0: f64,
    la1: f64,
    lo0: f64,
    lo1: f64,
    min_span: f64,
) -> (f64, f64, f64) {
    let ratio = (rect.height() / rect.width().max(1.0)) as f64;
    let merc_deg = (merc(la1 + 1.0) - merc(la0 - 1.0)) * 180.0 / std::f64::consts::PI;
    let span = ((lo1 - lo0) + 3.0)
        .max(merc_deg / ratio.max(0.1))
        .clamp(min_span, 29.0);
    ((la0 + la1) / 2.0, (lo0 + lo1) / 2.0, span)
}
pub(crate) fn scale_color(scale: &str) -> egui::Color32 {
    // 本家 scale_*.png の地色 (アイコンが無い場合の代替描画用)。
    // 45=5弱 / 46=5弱以上（推定） / 50=5強 / 55=6弱 / 60=6強 / 70=7。
    match scale {
        "10" => egui::Color32::from_rgb(160, 224, 255),
        "20" => egui::Color32::from_rgb(160, 208, 255),
        "30" => egui::Color32::from_rgb(176, 192, 255),
        "40" => egui::Color32::from_rgb(112, 224, 128),
        "45" | "46" => egui::Color32::from_rgb(128, 192, 0),
        "50" => egui::Color32::from_rgb(240, 128, 0),
        "55" => egui::Color32::from_rgb(208, 112, 0),
        "60" => egui::Color32::from_rgb(224, 32, 32),
        "70" => egui::Color32::from_rgb(160, 0, 32),
        _ => egui::Color32::GRAY,
    }
}
/// 信頼度 -> 本家感知情報の A-F ラベル (EPSPUserquakeView.ConfidenceLabel)
pub(crate) fn confidence_letter(c: f64) -> &'static str {
    if c > 0.8 {
        "A"
    } else if c > 0.6 {
        "B"
    } else if c > 0.4 {
        "C"
    } else if c > 0.2 {
        "D"
    } else if c > 0.0 {
        "E"
    } else {
        "F"
    }
}
/// 本家 ConvConfidenceColor (正規化済み信頼度に対する橙の濃淡)
pub(crate) fn confidence_orange(c: f64) -> egui::Color32 {
    if c < 0.0 {
        return egui::Color32::from_rgba_unmultiplied(192, 192, 192, 128);
    }
    if c >= 0.5 {
        let m = (c - 0.5) * 2.0;
        egui::Color32::from_rgb(
            (244.0 + m * -4.0) as u8,
            (160.0 + m * -32.0) as u8,
            (64.0 + m * -64.0) as u8,
        )
    } else {
        let m = c * 2.0;
        egui::Color32::from_rgba_unmultiplied(
            (255.0 + m * -11.0) as u8,
            (248.0 + m * -88.0) as u8,
            (240.0 + m * -176.0) as u8,
            192,
        )
    }
}
/// 本家 GenerateUserquakePoints の正規化係数 (最大8、最大信頼度を1に寄せる)
pub(crate) fn confidence_norm_factor(area_counts: &[(String, usize, f64)]) -> f64 {
    let max = area_counts
        .iter()
        .map(|(_, _, c)| *c)
        .fold(0.1f64, f64::max);
    (1.0 / max).min(8.0)
}

pub(crate) fn triangulate(pts: &[egui::Pos2]) -> Vec<[egui::Pos2; 3]> {
    let mut uniq: Vec<egui::Pos2> = Vec::new();
    for &pt in pts {
        if uniq
            .last()
            .map(|q: &egui::Pos2| q.distance_sq(pt) > 0.01)
            .unwrap_or(true)
        {
            uniq.push(pt);
        }
    }
    if uniq.len() > 1 && uniq.first().unwrap().distance_sq(*uniq.last().unwrap()) <= 0.01 {
        uniq.pop();
    }
    let pts = &uniq[..];
    let n = pts.len();
    if n < 3 {
        return Vec::new();
    }
    let area2: f32 = (0..n)
        .map(|i| {
            let a = pts[i];
            let b = pts[(i + 1) % n];
            a.x * b.y - b.x * a.y
        })
        .sum();
    let ccw = area2 > 0.0;
    let cross = |a: egui::Pos2, b: egui::Pos2, c: egui::Pos2| {
        (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
    };
    let inside = |p: egui::Pos2, a: egui::Pos2, b: egui::Pos2, c: egui::Pos2| {
        let (d1, d2, d3) = (cross(a, b, p), cross(b, c, p), cross(c, a, p));
        // 厳密に内部にある場合のみ (辺上・頂点は耳を妨げない)
        let eps = 0.001;
        (d1 > eps && d2 > eps && d3 > eps) || (d1 < -eps && d2 < -eps && d3 < -eps)
    };
    let mut idx: Vec<usize> = (0..n).collect();
    let mut tris = Vec::new();
    let mut guard = 0;
    while idx.len() > 3 && guard < n * n * 4 {
        guard += 1;
        let m = idx.len();
        let mut clipped = false;
        for i in 0..m {
            let (ia, ib, ic) = (idx[(i + m - 1) % m], idx[i], idx[(i + 1) % m]);
            let (a, b, c) = (pts[ia], pts[ib], pts[ic]);
            let cr = cross(a, b, c);
            if (ccw && cr < -0.001) || (!ccw && cr > 0.001) {
                continue;
            }
            if idx
                .iter()
                .any(|&j| j != ia && j != ib && j != ic && inside(pts[j], a, b, c))
            {
                continue;
            }
            tris.push([a, b, c]);
            idx.remove(i);
            clipped = true;
            break;
        }
        if !clipped {
            break;
        }
    }
    if idx.len() == 3 {
        tris.push([pts[idx[0]], pts[idx[1]], pts[idx[2]]]);
    }
    tris
}

impl App {
    pub(crate) fn draw_map_base(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        focus: (f64, f64, f64),
    ) -> MapView {
        self.draw_map_base_res(ui, rect, focus, 2048, 248.0)
    }
    /// res は本家 MapType 相当の地図解像度 (1024/2048/4096)。
    pub(crate) fn draw_map_base_res(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        focus: (f64, f64, f64),
        res: u32,
        right_inset: f32,
    ) -> MapView {
        if self.map.key != self.selected {
            self.map.key = self.selected;
            self.map.center = (focus.0, focus.1);
            self.map.span = focus.2;
            self.map.home = focus;
            if let Some(z) = self.demo.map_zoom.take() {
                self.map.span = (self.map.span * z).clamp(1.5, 29.0);
            }
        }
        let resp = ui.interact(rect, ui.id().with("map"), egui::Sense::drag());
        if resp.dragged() {
            let d = resp.drag_delta();
            let view0 = view_for(rect, self.map.center.0, self.map.center.1, self.map.span);
            self.map.center.1 -= d.x as f64 / rect.width() as f64 * (view0.lon_max - view0.lon_min);
            let dy_merc =
                d.y as f64 / rect.height() as f64 * (merc(view0.lat_max) - merc(view0.lat_min));
            self.map.center.0 = merc_inv(merc(self.map.center.0) + dy_merc);
        }
        if resp.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll.abs() > 0.1 {
                self.map.span = (self.map.span * (1.0 - scroll as f64 * 0.001)).clamp(1.5, 29.0);
            }
        }
        let view = view_for(rect, self.map.center.0, self.map.center.1, self.map.span);
        // 初期表示から動いていたら、右上のリセットボタンを出す (update末尾で描画)
        let moved = (self.map.center.0 - self.map.home.0).abs() > 1e-9
            || (self.map.center.1 - self.map.home.1).abs() > 1e-9
            || (self.map.span - self.map.home.2).abs() > 1e-9;
        self.map.overlay = if moved {
            Some((rect, right_inset))
        } else {
            None
        };
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 0.0, egui::Color32::from_rgb(141, 184, 232)); // 海
        if let Some(tex) = self.texture(ui.ctx(), &format!("map{}", res)) {
            p.image(tex.id(), rect, view.uv(), WHITE);
        }
        view
    }
    /// 詳細上部の半透明帯 (高さ40)。items=(見出し, 値)。
    pub(crate) fn detail_band(
        &self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        items: &[(&str, String)],
        right_red: Option<&str>,
    ) {
        let band = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 40.0));
        let p = ui.painter_at(band);
        p.rect_filled(band, 0.0, pal().band); // AltMedium (ライト=白半透明/ダーク=黒半透明)
        let mut x = band.left() + 12.0;
        for (caption, value) in items {
            p.text(
                egui::pos2(x, band.top() + 10.0),
                egui::Align2::LEFT_CENTER,
                *caption,
                font(12.0),
                pal().dim,
            );
            let galley = p.layout_no_wrap(value.clone(), font(14.0), pal().text);
            let w = galley.size().x;
            p.galley(egui::pos2(x, band.top() + 20.0), galley, pal().text);
            x += w + 16.0;
        }
        if let Some(s) = right_red {
            p.text(
                egui::pos2(band.right() - 12.0, band.center().y),
                egui::Align2::RIGHT_CENTER,
                s,
                egui::FontId::proportional(15.0),
                pal().error,
            ); // 受信中=ErrorText
        }
    }
    pub(crate) fn map_credit(&self, ui: &mut egui::Ui, rect: egui::Rect) {
        let p = ui.painter_at(rect);
        p.text(
            egui::pos2(rect.left() + 1.0, rect.bottom() - 1.0),
            egui::Align2::LEFT_BOTTOM,
            "地図：地理院タイル（日本部分）",
            font(9.0),
            egui::Color32::from_rgb(40, 40, 40),
        );
    }
    /// 右側「詳細」エクスパンダ。本家同様、閉時は右端の細い帯 (＜/詳細)、
    /// 開時は幅240pxのパネル。
    pub(crate) fn detail_panel(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        body: impl FnOnce(&mut Self, &mut egui::Ui),
    ) {
        if !self.detail_open {
            // 本家 Expander (ExpandDirection=Left, Margin 0,40,0,0):
            // 右端の細い帯が全高に伸び、上端に ＜ と「詳細」
            let header = egui::Rect::from_min_max(
                egui::pos2(rect.right() - 28.0, rect.top() + 40.0),
                rect.max,
            );
            let p = ui.painter_at(header);
            p.rect_filled(header, 0.0, pal().panel_alpha);
            p.text(
                egui::pos2(header.center().x, header.top() + 12.0),
                egui::Align2::CENTER_CENTER,
                "＜",
                font(12.0),
                pal().text,
            );
            p.text(
                egui::pos2(header.center().x, header.top() + 30.0),
                egui::Align2::CENTER_CENTER,
                "詳細",
                font(12.0),
                pal().text,
            );
            if ui
                .interact(header, ui.id().with("detail_header"), egui::Sense::click())
                .clicked()
            {
                self.detail_open = true;
            }
            return;
        }
        let header = egui::Rect::from_min_size(
            egui::pos2(rect.right() - 240.0, rect.top() + 40.0),
            egui::vec2(240.0, 30.0),
        );
        let p = ui.painter_at(header);
        p.rect_filled(header, 0.0, pal().panel_alpha);
        p.text(
            egui::pos2(header.left() + 12.0, header.center().y),
            egui::Align2::LEFT_CENTER,
            "∨ 詳細",
            font(14.0),
            pal().text,
        );
        if ui
            .interact(header, ui.id().with("detail_header"), egui::Sense::click())
            .clicked()
        {
            self.detail_open = false;
        }
        let panel =
            egui::Rect::from_min_max(egui::pos2(rect.right() - 240.0, header.bottom()), rect.max);
        ui.painter_at(panel)
            .rect_filled(panel, 0.0, pal().panel_alpha);
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(panel.shrink2(egui::vec2(12.0, 8.0)))
                .layout(egui::Layout::top_down(egui::Align::LEFT)),
        );
        body(self, &mut child);
    }
}

impl App {
    pub(crate) fn fill_polygons(
        &self,
        p: &egui::Painter,
        rect: egui::Rect,
        view: &MapView,
        codes: &[String],
        fill: egui::Color32,
        stroke: egui::Color32,
    ) {
        for code in codes {
            if let Some(rings) = self.assets.polygons.get(code) {
                for ring in rings {
                    let pts: Vec<egui::Pos2> = ring
                        .iter()
                        .map(|(lat, lon)| view.pos(rect, *lat, *lon))
                        .collect();
                    if pts.len() >= 3 {
                        // 本家 EEWDrawer: DarkOrange輪郭 + Orange塗り (alpha .95)
                        // 凹ポリゴン対応のため耳切り法で三角形分割する
                        let mut mesh = egui::Mesh::default();
                        for tri in triangulate(&pts) {
                            let base = mesh.vertices.len() as u32;
                            for v in tri {
                                mesh.vertices.push(egui::epaint::Vertex {
                                    pos: v,
                                    uv: egui::Pos2::ZERO,
                                    color: fill,
                                });
                            }
                            mesh.indices.extend([base, base + 1, base + 2]);
                        }
                        p.add(egui::Shape::mesh(mesh));
                        let mut closed = pts.clone();
                        if let Some(first) = pts.first() {
                            closed.push(*first);
                        }
                        p.add(egui::Shape::line(
                            closed,
                            egui::Stroke::new(2.0_f32, stroke),
                        ));
                    }
                }
            }
        }
    }
    pub(crate) fn polygon_bounds(&self, codes: &[String]) -> Option<(f64, f64, f64, f64)> {
        let (mut la0, mut la1, mut lo0, mut lo1) = (90.0f64, -90.0f64, 180.0f64, -180.0f64);
        let mut any = false;
        for code in codes {
            if let Some(rings) = self.assets.polygons.get(code) {
                for ring in rings {
                    for (lat, lon) in ring {
                        any = true;
                        la0 = la0.min(*lat);
                        la1 = la1.max(*lat);
                        lo0 = lo0.min(*lon);
                        lo1 = lo1.max(*lon);
                    }
                }
            }
        }
        if any {
            Some((la0, la1, lo0, lo1))
        } else {
            None
        }
    }
}
