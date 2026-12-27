//! EPSP (P2P地震情報) LinuxネイティブGUI (egui/eframe)。
//! 本家 WpfClient (ModernWPF ライト/ダーク両テーマ、800x480) の画面に忠実に再現する:
//! テーマは本家同様 OS のアプリテーマ追従が既定 (--theme light|dark|auto、
//! 環境変数 EPSP_THEME、設定 theme= でも切替可。設定画面に項目は無い)。
//! 上部ナビバー (情報/設定/接続状態 + ポート/ピア数/「揺れた！」)、
//! 情報画面 (左180pxリスト + 全面地図の詳細)、設定画面 (左180pxナビ)、状態画面。
//! アイコンは本家 epsp-peer-cs (MIT, Copyright (c) 2018 P2PQuake development
//! team) の Resources/Icons・Scales を流用 (assets/LICENSES.md 参照)。
//! 地震感知情報の送信は鍵が無い場合ボタン無効。
use std::collections::HashMap;
use std::time::{Duration, Instant};

use eframe::egui;
use epsp_peer_rs::core::{CoreHandle, StatusSnapshot};
use epsp_peer_rs::events::{
    normalize_scale, parse_coordinate, scale_label, scale_value, EpspEvent, EventOrigin,
    ObservationPoint, UserquakeAggregation,
};
use epsp_peer_rs::settings::{earthquake_sound_index, Settings, EARTHQUAKE_SOUND_CATEGORIES};
use epsp_peer_rs::state::Config;

#[path = "epsp-peer-gui/assets.rs"]
mod assets;
#[path = "epsp-peer-gui/demo.rs"]
mod demo;
#[path = "epsp-peer-gui/detail.rs"]
mod detail;
#[path = "epsp-peer-gui/history.rs"]
mod history;
#[path = "epsp-peer-gui/map.rs"]
mod map;
#[path = "epsp-peer-gui/notify.rs"]
mod notify;
#[path = "epsp-peer-gui/settings_ui.rs"]
mod settings_ui;
#[path = "epsp-peer-gui/sounds.rs"]
mod sounds;
#[path = "epsp-peer-gui/status_ui.rs"]
mod status_ui;
#[path = "epsp-peer-gui/theme.rs"]
mod theme;
#[path = "epsp-peer-gui/userquake.rs"]
mod userquake;

use assets::*;
use detail::*;
use history::*;
use map::*;
use theme::*;
use userquake::*;

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Information,
    Settings,
    Status,
}
#[derive(Clone, Copy, PartialEq)]
enum SettingSection {
    Boot,
    Connection,
    Shake,
    Notification,
}

struct Assets {
    textures: HashMap<String, egui::TextureHandle>,
    userquake_areas: Vec<AreaPos>,
    userquake_positions: HashMap<String, (i32, i32)>,
    stations: HashMap<String, (f64, f64)>,
    areas: HashMap<String, (f64, f64)>,
    polygons: HashMap<String, Vec<Vec<(f64, f64)>>>,
    eew_prefs: HashMap<String, Vec<String>>,
    uq_polygon_codes: HashMap<String, Vec<String>>,
    tsunami_lines: HashMap<String, Vec<Vec<(f64, f64)>>>,
}
struct MapState {
    key: Option<usize>,
    center: (f64, f64),
    span: f64,
    home: (f64, f64, f64),
    overlay: Option<(egui::Rect, f32)>,
}
struct NotifyState {
    flash_until: Option<Instant>,
    flash_title_on: bool,
    enabled: [bool; 4],
    last_eq_time: String,
    last_eq_sound: String,
}
struct HistoryState {
    rx: Option<std::sync::mpsc::Receiver<Result<Vec<EpspEvent>, String>>>,
    loading: bool,
    was_connected: bool,
    latest_connected: Option<Instant>,
    restored_keys: std::collections::HashSet<String>,
}
struct DemoState {
    enabled: bool,
    userquakes: Vec<(i64, String)>,
    peers: HashMap<String, i32>,
    map_zoom: Option<f64>,
    test_userquake: Option<Aggregation>,
    pending_test: Option<(Instant, usize)>,
    screenshot: Option<(String, Instant)>,
    screenshot_requested: bool,
}
struct App {
    core: Option<CoreHandle>,
    settings: Settings,
    events: Vec<EpspEvent>,
    selected: Option<usize>,
    tab: Tab,
    setting_section: SettingSection,
    userquake_aggregator: UserquakeAggregator,
    log: Vec<String>,
    detail_open: bool,
    started_at: Instant,
    assets: Assets,
    map: MapState,
    notify: NotifyState,
    history: HistoryState,
    demo: DemoState,
}

impl App {
    fn new(settings: Settings, demo: bool) -> Self {
        let history = if demo {
            Vec::new()
        } else {
            load_history(settings.history_max)
        };
        let notif_enabled = [
            settings.notify_earthquake,
            settings.notify_userquake,
            settings.notify_tsunami,
            settings.notify_eew,
        ];
        let restored_keys = history.iter().map(event_key).collect();
        let mut app = Self {
            core: None,
            settings,
            events: history,
            selected: None,
            tab: Tab::Information,
            setting_section: SettingSection::Boot,
            userquake_aggregator: UserquakeAggregator::default(),
            log: Vec::new(),
            detail_open: false,
            started_at: Instant::now(),
            assets: Assets {
                textures: HashMap::new(),
                userquake_areas: parse_userquake_areas(),
                userquake_positions: parse_userquake_positions(),
                stations: parse_stations(),
                areas: parse_areas(),
                polygons: parse_polygons(),
                eew_prefs: parse_code_map(EEW_PREFS_CSV),
                uq_polygon_codes: parse_code_map(UQ_AREAS_CSV),
                tsunami_lines: parse_tsunami_lines(),
            },
            map: MapState {
                key: None,
                center: (37.5, 138.5),
                span: 14.0,
                home: (37.5, 138.5, 14.0),
                overlay: None,
            },
            notify: NotifyState {
                flash_until: None,
                flash_title_on: false,
                enabled: notif_enabled,
                last_eq_time: String::new(),
                last_eq_sound: String::new(),
            },
            history: HistoryState {
                rx: None,
                loading: false,
                was_connected: false,
                latest_connected: None,
                restored_keys,
            },
            demo: DemoState {
                enabled: demo,
                userquakes: Vec::new(),
                peers: HashMap::new(),
                map_zoom: None,
                test_userquake: None,
                pending_test: None,
                screenshot: None,
                screenshot_requested: false,
            },
        };
        if !app.events.is_empty() {
            app.selected = Some(0);
            app.log
                .push(format!("履歴を{}件復元しました", app.events.len()));
        }
        if demo {
            app.inject_demo();
        }
        app.start_core();
        app
    }
    fn start_core(&mut self) {
        let config = Config {
            area_code: self.settings.area_code,
            port: self.settings.port,
            max_connections: self.settings.max_connections,
            ..Config::default()
        };
        self.core = Some(CoreHandle::start(config));
        self.log.push("ピア参加を開始しました".into());
    }
    fn area_name(&self, code: &str) -> String {
        // 本家 epsp-area.csv の特殊コード
        match code {
            "900" => return "地域未設定".into(),
            "901" => return "地域不明".into(),
            "905" => return "日本以外".into(),
            _ => {}
        }
        self.assets
            .userquake_areas
            .iter()
            .find(|a| a.code == code)
            .map(|a| a.name.clone())
            .unwrap_or_default()
    }
    fn area_pos(&self, code: &str) -> Option<&AreaPos> {
        self.assets.userquake_areas.iter().find(|a| a.code == code)
    }
    fn texture(&mut self, ctx: &egui::Context, name: &str) -> Option<egui::TextureHandle> {
        if let Some(t) = self.assets.textures.get(name) {
            return Some(t.clone());
        }
        let bytes: &[u8] = match name {
            "map1024" => MAP_PNG_1024,
            "map2048" => MAP_PNG_2048,
            "map4096" => MAP_PNG_4096,
            _ => icon_png(name)?,
        };
        let img = image::load_from_memory(bytes).ok()?;
        let rgba = img.to_rgba8();
        let (w, h) = (rgba.width() as usize, rgba.height() as usize);
        let color = egui::ColorImage::from_rgba_unmultiplied([w, h], rgba.as_raw());
        let tex = ctx.load_texture(name.to_string(), color, egui::TextureOptions::LINEAR);
        self.assets.textures.insert(name.to_string(), tex.clone());
        Some(tex)
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.map.overlay = None;
        self.drain_events(ctx);
        ctx.request_repaint_after(Duration::from_millis(500));
        // スクリーンショット撮影 (--screenshot <path> [--screenshot-delay <秒>])
        if let Some((path, when)) = self.demo.screenshot.clone() {
            if !self.demo.screenshot_requested && Instant::now() >= when {
                self.demo.screenshot_requested = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
            }
            for event in ctx.input(|i| i.events.clone()) {
                if let egui::Event::Screenshot { image, .. } = event {
                    let (w, h) = (image.width() as u32, image.height() as u32);
                    let mut buf = Vec::with_capacity((w * h * 4) as usize);
                    for px in &image.pixels {
                        buf.extend_from_slice(&px.to_array());
                    }
                    if let Some(img) = image::RgbaImage::from_raw(w, h, buf) {
                        match img.save(&path) {
                            Ok(()) => eprintln!("[gui] screenshot saved: {} ({}x{})", path, w, h),
                            Err(e) => eprintln!("[gui] screenshot save failed: {}", e),
                        }
                    }
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
        // 注意喚起: タイトル点滅 (オリジナルのタスクバー点滅相当)
        if let Some(until) = self.notify.flash_until {
            if Instant::now() < until {
                let on = ((until - Instant::now()).as_millis() / 500).is_multiple_of(2);
                if on != self.notify.flash_title_on {
                    self.notify.flash_title_on = on;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Title(if on {
                        "【受信】P2P地震情報".into()
                    } else {
                        "P2P地震情報".into()
                    }));
                }
            } else {
                self.notify.flash_until = None;
                ctx.send_viewport_cmd(egui::ViewportCommand::Title("P2P地震情報".into()));
            }
        }
        let mut status = self.core.as_ref().map(|c| c.status()).unwrap_or_default();
        // 本家 Client_StateChanged: 接続済み遷移時、30分以上途切れていれば
        // 情報を再取得する (DisconnectionComplement 設定時)
        let connected = status.joined && status.connections > 0;
        if connected && !self.history.was_connected && !self.demo.enabled {
            if self.settings.disconnection_complement {
                if let Some(prev) = self.history.latest_connected {
                    if prev.elapsed() >= Duration::from_secs(30 * 60) {
                        self.start_history_fetch();
                    }
                }
            }
            self.history.latest_connected = Some(Instant::now());
        }
        self.history.was_connected = connected;
        if self.demo.enabled {
            // デモ撮影用に接続済み表示 (鍵は無しのまま=「揺れた！」無効)
            status.joined = true;
            status.connections = 3;
            status.area_peer_total = self.demo.peers.values().sum::<i32>().max(1793);
            status.has_key = false;
            status.port_opened = false;
        }
        egui::TopBottomPanel::top("nav")
            .exact_height(40.0)
            .frame(egui::Frame::none().fill(pal().nav))
            .show(ctx, |ui| self.nav_bar(ui, &status));
        match self.tab {
            Tab::Information => {
                egui::SidePanel::left("info_list")
                    .exact_width(180.0)
                    .resizable(false)
                    .frame(egui::Frame::none().fill(pal().bg))
                    .show(ctx, |ui| self.info_list(ui));
                egui::CentralPanel::default()
                    .frame(egui::Frame::none().fill(pal().bg))
                    .show(ctx, |ui| self.information_page(ui));
            }
            Tab::Settings => {
                egui::CentralPanel::default()
                    .frame(egui::Frame::none().fill(pal().bg))
                    .show(ctx, |ui| self.settings_page(ui));
            }
            Tab::Status => {
                egui::CentralPanel::default()
                    .frame(egui::Frame::none().fill(pal().bg))
                    .show(ctx, |ui| self.status_page(ui, &status));
            }
        }
        // 地図を動かしたときだけ右上に元の倍率・位置へ戻すボタン
        // (本家に無い Rust版追加機能。帯・パネルの上に重ねて描く)
        if let Some((rect, right_inset)) = self.map.overlay {
            let top = if self.tab == Tab::Status {
                rect.top() + 8.0
            } else {
                rect.top() + 48.0
            }; // 詳細帯 (高さ40) の下
            let pos = egui::pos2(rect.right() - right_inset, top);
            egui::Area::new(egui::Id::new("map_reset"))
                .order(egui::Order::Foreground)
                .fixed_pos(pos)
                .pivot(egui::Align2::RIGHT_TOP)
                .show(ctx, |ui| {
                    let btn = egui::Button::new(
                        egui::RichText::new("元の倍率に戻す")
                            .size(12.0)
                            .color(pal().text),
                    )
                    .fill(pal().panel_alpha)
                    .stroke(egui::Stroke::new(1.0_f32, pal().dim));
                    if ui.add(btn).clicked() {
                        self.map.center = (self.map.home.0, self.map.home.1);
                        self.map.span = self.map.home.2;
                    }
                });
        }
    }
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if !self.demo.enabled {
            save_history(&self.events);
        }
        if let Some(mut core) = self.core.take() {
            core.stop();
        }
    }
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    let demo = args.iter().any(|a| a == "--demo");
    let arg_value = |name: &str| args.windows(2).find(|w| w[0] == name).map(|w| w[1].clone());
    // --tab information|settings|status (スクリーンショット確認用)
    let start_tab = arg_value("--tab");
    // --demo-select userquake|earthquake|eew
    let demo_select = arg_value("--demo-select");
    let screenshot_path = arg_value("--screenshot");
    // --demo-map-zoom 0.5 (撮影確認用: 初期表示後に一度だけズーム)
    let demo_map_zoom: Option<f64> = arg_value("--demo-map-zoom").and_then(|v| v.parse().ok());
    let screenshot_delay: f64 = arg_value("--screenshot-delay")
        .and_then(|v| v.parse().ok())
        .unwrap_or(3.0);
    let settings = Settings::load();
    // テーマ: --theme > EPSP_THEME > 設定 theme= > OS追従 (本家既定)
    let theme_arg = arg_value("--theme")
        .or_else(|| std::env::var("EPSP_THEME").ok())
        .unwrap_or_else(|| settings.theme.clone());
    set_light(match theme_arg.as_str() {
        "light" => true,
        "dark" => false,
        _ => detect_os_light(),
    });
    eprintln!(
        "[gui] theme: {} ({})",
        theme_arg,
        if is_light() { "light" } else { "dark" }
    );
    // --window-size 1600x900 (本家撮影との比較用。既定は本家初期値 800x480)
    let (win_w, win_h) = arg_value("--window-size")
        .and_then(|v| {
            let (w, h) = v.split_once('x')?;
            Some((w.parse::<f32>().ok()?, h.parse::<f32>().ok()?))
        })
        .unwrap_or((800.0, 480.0));
    // ウィンドウマネージャが最小サイズ指定を無視する環境でも、
    // 起動直後から小さくなりすぎないようにする。
    let win_w = win_w.max(640.0);
    let win_h = win_h.max(400.0);
    let setting_section = arg_value("--settings-section");
    // --test-event earthquake|userquake|tsunami|eew (起動2秒後にテスト表示。通知確認用)
    let test_event = arg_value("--test-event");
    // --sandbox [codes] : JSON API v2 サンドボックスのテストデータを流し込む
    // (例: --sandbox 551,552,556)。履歴には残さず、テスト表示バッジ付き。
    let sandbox_codes = if args.iter().any(|a| a == "--sandbox") {
        Some(
            arg_value("--sandbox")
                .filter(|v| !v.starts_with("--"))
                .unwrap_or_else(|| "551,552,554,556".into()),
        )
    } else {
        None
    };
    let sandbox_select: usize = arg_value("--sandbox-select")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let minimize = settings.minimize_at_boot && !demo;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([win_w, win_h])
            // 本家最小値は480x180だが、それでは上部バーや設定が見えにくい。
            // 設定本文は横スクロールで辿れる幅を残しつつ、640x400未満には
            // 縮められないようにする。
            .with_min_inner_size([640.0, 400.0])
            .with_title("P2P地震情報"),
        ..Default::default()
    };
    eframe::run_native(
        "epsp-peer-gui",
        options,
        Box::new(move |cc| {
            setup_japanese_font(&cc.egui_ctx);
            apply_theme(&cc.egui_ctx);
            if minimize {
                cc.egui_ctx
                    .send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }
            let mut app = App::new(settings, demo);
            app.demo.map_zoom = demo_map_zoom;
            app.tab = match start_tab.as_deref() {
                Some("settings") => Tab::Settings,
                Some("status") => Tab::Status,
                _ => Tab::Information,
            };
            app.setting_section = match setting_section.as_deref() {
                Some("connection") => SettingSection::Connection,
                Some("shake") => SettingSection::Shake,
                Some("notification") => SettingSection::Notification,
                _ => SettingSection::Boot,
            };
            if demo {
                app.selected = match demo_select.as_deref() {
                    Some("earthquake") => Some(1),
                    Some("eew") => Some(4),
                    Some("tsunami") => Some(5),
                    _ => Some(3),
                };
                // --demo-select test-earthquake|test-userquake|test-tsunami|test-eew
                // 本家テスト表示をデモ画面の先頭に入れて撮影できるようにする
                let test_kind = match demo_select.as_deref() {
                    Some("test-earthquake") => Some(0),
                    Some("test-userquake") => Some(1),
                    Some("test-tsunami") => Some(2),
                    Some("test-eew") => Some(3),
                    _ => None,
                };
                if let Some(kind) = test_kind {
                    app.inject_test_event(kind);
                }
            }
            if let Some(kind) = match test_event.as_deref() {
                Some("earthquake") => Some(0),
                Some("userquake") => Some(1),
                Some("tsunami") => Some(2),
                Some("eew") => Some(3),
                _ => None,
            } {
                app.demo.pending_test = Some((Instant::now() + Duration::from_secs(2), kind));
            }
            // 本家: 起動時に過去記録を一括取得 (デモ/サンドボックス時は除く)
            if !demo && sandbox_codes.is_none() {
                app.start_history_fetch();
            }
            if let Some(codes) = sandbox_codes {
                match epsp_peer_rs::sandbox::fetch_sandbox(&codes, 20) {
                    Ok(events) => {
                        eprintln!("[gui] sandbox: {} events ({})", events.len(), codes);
                        app.log
                            .push(format!("サンドボックスから{}件取得", events.len()));
                        // 通知・音声は最新1件のみ (過去分の一斉鳴動を防ぐ)
                        for (i, e) in events.iter().rev().enumerate() {
                            if i == events.len() - 1 {
                                app.maybe_notify(e);
                            }
                            app.events.insert(0, e.clone());
                        }
                        app.selected = Some(sandbox_select.min(app.events.len().saturating_sub(1)));
                        app.tab = Tab::Information;
                    }
                    Err(msg) => eprintln!("[gui] sandbox error: {}", msg),
                }
            }
            if let Some(path) = screenshot_path {
                app.demo.screenshot = Some((
                    path,
                    Instant::now() + Duration::from_secs_f64(screenshot_delay),
                ));
            }
            Ok(Box::new(app))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notify::*;
    #[test]
    fn history_roundtrip() {
        let e = EpspEvent::Earthquake {
            received_at: 123, origin: EventOrigin::Live, valid_signature: true, expired: false,
            occurred_time: "2026/12/24 13:00:00".into(), max_scale: "40".into(),
            tsunami_type: 0, info_type: 1, destination: "千葉県東方沖".into(),
            depth: "60".into(), magnitude: "5.0".into(), is_correction: false,
            latitude: Some(35.5), longitude: Some(140.8), issue_from: "気象庁".into(),
            points: vec![ObservationPoint { prefecture: "千葉県".into(),
                scale: "40".into(), name: "千葉市中央区".into() }],
            comments: vec![], raw: "2026/12/24 13:00:00,40,0,1,千葉県東方沖,60,5.0,0,35.5,140.8,気象庁 / -千葉県,+40,*千葉市中央区".into(),
        };
        let (kind, raw) = event_raw(&e).unwrap();
        match event_from_raw(kind, 123, &raw).unwrap() {
            EpspEvent::Earthquake {
                destination,
                points,
                ..
            } => {
                assert_eq!(destination, "千葉県東方沖");
                assert_eq!(points.len(), 1);
            }
            _ => panic!("unexpected"),
        }
        assert_eq!(unescape(&escape("a\tb\nc\\d")), "a\tb\nc\\d");
    }
    #[test]
    fn legacy_userquake_history_roundtrip() {
        // 旧履歴形式の集計符号化を型へ変換し、再符号化して戻せること
        let legacy = "history-uq:1000;1020;12;0.98052;250,10,0.85;241,2,0.5";
        let e = event_from_raw("userquake", 1000, legacy).unwrap();
        match &e {
            EpspEvent::Userquake {
                origin,
                area_code,
                aggregation,
                ..
            } => {
                assert_eq!(*origin, EventOrigin::StartupHistory);
                assert_eq!(area_code, "250");
                let agg = aggregation.as_ref().unwrap();
                assert_eq!(agg.count, 12);
                assert_eq!(agg.first_at, 1000);
                assert_eq!(agg.area_counts[0], ("250".to_string(), 10, 0.85));
            }
            other => panic!("{:?}", other),
        }
        let (kind, encoded) = event_raw(&e).unwrap();
        assert_eq!(kind, "userquake");
        let restored = event_from_raw(kind, 1000, &encoded).unwrap();
        match restored {
            EpspEvent::Userquake { aggregation, .. } => {
                assert_eq!(aggregation.unwrap().count, 12);
            }
            other => panic!("{:?}", other),
        }
    }
    #[test]
    fn notice_allowed_respects_toggles() {
        let mut s = Settings::default();
        // 本家既定: 有効オン・「通知を表示」オフ => OS通知は出ない
        for col in 0..4 {
            assert!(!notice_allowed(&s, col));
        }
        s.notif_notice = [true; 4];
        for col in 0..4 {
            assert!(notice_allowed(&s, col));
        }
        // 訓練EEWのOS通知だけ既定オフ。通常EEW通知と表示・音・読み上げは残る
        assert!(eew_notice_allowed(&s, false));
        assert!(!eew_notice_allowed(&s, true));
        assert!(s.notif_show[3] && s.notif_sound[3] && s.voice_guidance);
        s.notify_eew_test = true;
        assert!(eew_notice_allowed(&s, true));
        // 「有効無効」オフの種別は「通知を表示」オンでも出ない
        s.notify_earthquake = false;
        s.notify_eew = false;
        assert!(!notice_allowed(&s, 0));
        assert!(notice_allowed(&s, 1));
        assert!(notice_allowed(&s, 2));
        assert!(!notice_allowed(&s, 3));
    }
    #[test]
    fn aggregate_counts() {
        let now = 10000;
        let list: Vec<(i64, String)> = (0..6).map(|i| (now - i * 5, "350".to_string())).collect();
        let mut peers = HashMap::new();
        peers.insert("350".to_string(), 20);
        peers.insert("360".to_string(), 1000);
        let positions = parse_userquake_positions();
        let agg = aggregate(&list, &peers, &positions, now);
        assert_eq!(agg.count, 6);
        assert!(agg.detecting);
        assert_eq!(agg.area_counts[0].0, "350");
        assert!(agg.confidence > 0.0);
    }
    #[test]
    fn userquake_aggregator_suppresses_low_confidence() {
        // 本家 Aggregator: 個別報告や信頼度レベル3未満では表示・通知しない。
        let positions = parse_userquake_positions();
        let mut peers = HashMap::new();
        peers.insert("241".to_string(), 50);
        peers.insert("250".to_string(), 2070);
        let mut aggregator = UserquakeAggregator::default();
        assert!(aggregator.add(0, "241", &peers, &positions).is_none());
        assert!(aggregator.add(1_000, "241", &peers, &positions).is_none());
        // 3件目でレベル3以上になれば新規検出、4件目は更新のみ。
        assert!(matches!(
            aggregator.add(2_000, "241", &peers, &positions),
            Some(UserquakeEmit::New(_))
        ));
        assert!(matches!(
            aggregator.add(3_000, "241", &peers, &positions),
            Some(UserquakeEmit::Update(_))
        ));
        // 40秒を超えて途切れたらリセットされ、単発では再び表示されない。
        assert!(aggregator.add(44_000, "241", &peers, &positions).is_none());
    }
    #[test]
    fn honke_formats() {
        // 2026-06-11 18:55:08 JST = 2026-06-11 09:55:08 UTC
        let unix = 1781171708;
        assert_eq!(fmt_list_time(unix), "11日18時55分");
        assert_eq!(fmt_detail_time(unix), "6月11日18時55分08秒");
        assert_eq!(confidence_letter(1.0), "A");
        assert_eq!(confidence_letter(0.1), "E");
    }

    #[test]
    fn notification_text_shows_area_names() {
        // 本家 Notifier.cs: 対象地域は件数ではなく地域名
        let name = |c: &str| match c {
            "250" => "東京".to_string(),
            "900" => "地域未設定".to_string(),
            _ => String::new(),
        };
        let eew = EpspEvent::Eew {
            received_at: 0,
            origin: EventOrigin::Live,
            received_ms: 0,
            valid_signature: false,
            expired: false,
            is_test: false,
            cancelled: false,
            follow_up: false,
            hypocenter_code: Some(763),
            area_codes: vec![174, 175, -1],
            raw: "test".into(),
        };
        let (t, b) = notification_text_with(&eew, &name, None);
        assert_eq!(t, "緊急地震速報（警報）");
        assert_eq!(b, "震源: 千葉県\n強い揺れに警戒: 千葉 東京 （不明）");
        let tsunami = EpspEvent::Tsunami {
            received_at: 0,
            origin: EventOrigin::Live,
            valid_signature: false,
            expired: false,
            cancelled: false,
            raw: String::new(),
            regions: vec![
                ("津波注意報".into(), "東京湾内湾".into(), false),
                ("津波注意報".into(), "テスト予報区".into(), false),
            ],
        };
        let (t, b) = notification_text_with(&tsunami, &name, None);
        assert_eq!(t, "津波予報");
        assert_eq!(b, "津波注意報: 東京湾内湾、テスト予報区");
        let uq = EpspEvent::Userquake {
            received_at: 0,
            origin: EventOrigin::Live,
            valid_signature: false,
            expired: false,
            area_code: "250".into(),
            duplicate: false,
            aggregation: None,
            raw: String::new(),
        };
        let (t, b) = notification_text_with(&uq, &name, None);
        assert_eq!(t, "「揺れた！」報告（地震感知情報）");
        assert_eq!(b, "主な地域: 東京");
    }
}
