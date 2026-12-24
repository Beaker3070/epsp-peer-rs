//! GUI/CLI共通設定。~/.config/epsp-peer-rs/config.txt (key=value形式)。
//! 項目はオリジナル WpfClient Configuration.cs の構成に寄せている:
//! 起動 / 接続 / 「揺れた！」/ 表示・通知 (種別ごとに有効・表示・通知・音)。
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    // 接続
    pub area_code: i32,
    pub port: u16,
    pub max_connections: usize,
    pub port_open: bool,      // ポートを開放する (待ち受け)
    pub use_upnp: bool,       // UPnP機能を使用する (現状は設定のみ、未実装)
    // 起動・表示
    pub minimize_at_boot: bool,
    pub show_window_on_event: bool, // イベント受信時にウィンドウを前面化
    pub flash_on_event: bool,       // イベント受信時に注意喚起 (タイトル点滅)
    pub show_area_peers: bool,      // 地図に地域ピア分布を表示
    pub history_max: usize,         // 履歴保存件数
    // 通知: 地震情報
    pub notify_earthquake: bool,
    pub notify_min_scale: i32, // 通知する最大震度の下限 (10=震度1 ... 70=震度7)
    pub notify_foreign: bool,  // 海外地震も通知
    pub sound_file: String,    // 地震情報の通知音 (空なら無音)
    // 通知: EEW
    pub notify_eew: bool,
    pub notify_eew_test: bool, // 訓練EEWもOS通知を表示 (表示・音・読み上げとは別)
    pub sound_eew_file: String,
    // 通知: 津波
    pub notify_tsunami: bool,
    pub sound_tsunami_file: String,
    // 通知: 地震感知情報
    pub notify_userquake: bool,
    pub sound_userquake_file: String,
    // 本家 Configuration.cs の既定値・項目 (2026-12-24 実機照合)
    pub theme: String, // "auto" (OS追従、本家既定) | "light" | "dark"
    pub boot_at_startup: bool,
    pub auto_update: bool,
    pub disconnection_complement: bool,
    pub send_middle_double_click: bool,
    pub send_right_double_click: bool,
    // 通知表 [地震, 感知, 津波, EEW]。notify_* が「有効無効」に対応する。
    pub notif_show: [bool; 4],   // ウィンドウを表示
    pub notif_notice: [bool; 4], // 通知を表示 (本家既定は全てオフ)
    pub notif_sound: [bool; 4],  // 音を鳴らす
    pub voice_guidance: bool,    // EEW音声読み上げ (本家既定オン、同梱音声を連結再生)
    pub urgent_notifications: bool, // Rust版追加: EEW・津波を緊急通知 (critical) にする。本家に区別なし
}
impl Default for Settings {
    fn default() -> Self {
        // 既定値は本家 Configuration.cs / 実機撮影に合わせる
        // (AreaCode 900=地域未設定、UPnPオン、震度1以上、通知は表示・音オン/通知オフ)
        Self { area_code: 900, port: 6911, max_connections: 4,
            port_open: true, use_upnp: true,
            minimize_at_boot: false, show_window_on_event: true,
            flash_on_event: true, show_area_peers: true, history_max: 500,
            notify_earthquake: true, notify_min_scale: 10, notify_foreign: false,
            sound_file: String::new(),
            notify_eew: true, notify_eew_test: false, sound_eew_file: String::new(),
            notify_tsunami: true, sound_tsunami_file: String::new(),
            notify_userquake: true, sound_userquake_file: String::new(),
            theme: "auto".into(), boot_at_startup: false, auto_update: true,
            disconnection_complement: true, send_middle_double_click: false,
            send_right_double_click: false,
            notif_show: [true; 4], notif_notice: [false; 4],
            notif_sound: [true; 4], voice_guidance: true, urgent_notifications: true }
    }
}
fn parse_bools(v: &str, mut cur: [bool; 4]) -> [bool; 4] {
    for (i, part) in v.split(',').take(4).enumerate() { cur[i] = part.trim() == "true"; }
    cur
}
fn fmt_bools(v: &[bool; 4]) -> String {
    v.iter().map(|b| b.to_string()).collect::<Vec<_>>().join(",")
}
impl Settings {
    pub fn path() -> PathBuf {
        let base = std::env::var("XDG_CONFIG_HOME").map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".config"));
        base.join("epsp-peer-rs").join("config.txt")
    }
    pub fn history_path() -> PathBuf {
        let base = std::env::var("XDG_DATA_HOME").map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from(std::env::var("HOME").unwrap_or_default())
                .join(".local").join("share"));
        base.join("epsp-peer-rs").join("history.txt")
    }
    pub fn load() -> Self {
        let mut s = Self::default();
        if let Ok(text) = std::fs::read_to_string(Self::path()) { s.apply(&text); }
        s
    }
    pub fn apply(&mut self, text: &str) {
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') { continue; }
            if let Some((k, v)) = line.split_once('=') {
                let (k, v) = (k.trim(), v.trim());
                let b = v == "true";
                match k {
                    "area_code" => self.area_code = v.parse().unwrap_or(self.area_code),
                    "port" => self.port = v.parse().unwrap_or(self.port),
                    "max_connections" => self.max_connections = v.parse().unwrap_or(self.max_connections),
                    "port_open" => self.port_open = b,
                    "use_upnp" => self.use_upnp = b,
                    "minimize_at_boot" => self.minimize_at_boot = b,
                    "show_window_on_event" => self.show_window_on_event = b,
                    "flash_on_event" => self.flash_on_event = b,
                    "show_area_peers" => self.show_area_peers = b,
                    "history_max" => self.history_max = v.parse().unwrap_or(self.history_max),
                    "notify_earthquake" => self.notify_earthquake = b,
                    "notify_min_scale" => self.notify_min_scale = v.parse().unwrap_or(self.notify_min_scale),
                    "notify_foreign" => self.notify_foreign = b,
                    "sound_file" => self.sound_file = v.to_string(),
                    "notify_eew" => self.notify_eew = b,
                    "notify_eew_test" => self.notify_eew_test = b,
                    "sound_eew_file" => self.sound_eew_file = v.to_string(),
                    "notify_tsunami" => self.notify_tsunami = b,
                    "sound_tsunami_file" => self.sound_tsunami_file = v.to_string(),
                    "notify_userquake" => self.notify_userquake = b,
                    "sound_userquake_file" => self.sound_userquake_file = v.to_string(),
                    "theme" => self.theme = v.to_string(),
                    "boot_at_startup" => self.boot_at_startup = b,
                    "auto_update" => self.auto_update = b,
                    "disconnection_complement" => self.disconnection_complement = b,
                    "send_middle_double_click" => self.send_middle_double_click = b,
                    "send_right_double_click" => self.send_right_double_click = b,
                    "voice_guidance" => self.voice_guidance = b,
                    "urgent_notifications" => self.urgent_notifications = b,
                    "notif_show" => self.notif_show = parse_bools(v, self.notif_show),
                    "notif_notice" => self.notif_notice = parse_bools(v, self.notif_notice),
                    "notif_sound" => self.notif_sound = parse_bools(v, self.notif_sound),
                    _ => {}
                }
            }
        }
    }
    pub fn to_text(&self) -> String {
        format!(concat!(
            "# epsp-peer-rs 設定\n",
            "# 接続\narea_code={}\nport={}\nmax_connections={}\nport_open={}\nuse_upnp={}\n",
            "# 起動・表示\nminimize_at_boot={}\nshow_window_on_event={}\nflash_on_event={}\n",
            "show_area_peers={}\nhistory_max={}\n",
            "# 通知: 地震情報\nnotify_earthquake={}\nnotify_min_scale={}\nnotify_foreign={}\nsound_file={}\n",
            "# 通知: 緊急地震速報\nnotify_eew={}\nnotify_eew_test={}\nsound_eew_file={}\n",
            "# 通知: 津波情報\nnotify_tsunami={}\nsound_tsunami_file={}\n",
            "# 通知: 地震感知情報\nnotify_userquake={}\nsound_userquake_file={}\n",
            "# テーマ・起動・通知表\ntheme={}\nboot_at_startup={}\nauto_update={}\n",
            "disconnection_complement={}\nsend_middle_double_click={}\n",
            "send_right_double_click={}\nvoice_guidance={}\nurgent_notifications={}\n",
            "notif_show={}\nnotif_notice={}\nnotif_sound={}\n"),
            self.area_code, self.port, self.max_connections, self.port_open, self.use_upnp,
            self.minimize_at_boot, self.show_window_on_event, self.flash_on_event,
            self.show_area_peers, self.history_max,
            self.notify_earthquake, self.notify_min_scale, self.notify_foreign, self.sound_file,
            self.notify_eew, self.notify_eew_test, self.sound_eew_file,
            self.notify_tsunami, self.sound_tsunami_file,
            self.notify_userquake, self.sound_userquake_file,
            self.theme, self.boot_at_startup, self.auto_update,
            self.disconnection_complement, self.send_middle_double_click,
            self.send_right_double_click, self.voice_guidance, self.urgent_notifications,
            fmt_bools(&self.notif_show), fmt_bools(&self.notif_notice),
            fmt_bools(&self.notif_sound))
    }
    pub fn save(&self) -> std::io::Result<()> {
        let path = Self::path();
        if let Some(dir) = path.parent() { std::fs::create_dir_all(dir)?; }
        std::fs::write(path, self.to_text())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip() {
        let mut s = Settings::default();
        s.area_code = 360; s.notify_min_scale = 40; s.sound_file = "/tmp/a.wav".into();
        s.theme = "light".into(); s.notif_notice = [true, false, true, false];
        s.sound_tsunami_file = "/tmp/t.wav".into(); s.flash_on_event = false;
        s.history_max = 100; s.urgent_notifications = false;
        let mut t = Settings::default();
        t.apply(&s.to_text());
        assert_eq!(t.area_code, 360); assert_eq!(t.notify_min_scale, 40);
        assert_eq!(t.sound_file, "/tmp/a.wav");
        assert_eq!(t.sound_tsunami_file, "/tmp/t.wav");
        assert!(!t.flash_on_event); assert_eq!(t.history_max, 100);
        assert_eq!(t.theme, "light");
        assert_eq!(t.notif_notice, [true, false, true, false]);
        assert!(t.notify_eew); assert!(!t.urgent_notifications);
    }
    #[test]
    #[test]
    fn honke_defaults() {
        // 本家 Configuration.cs / 2026-12-24 実機撮影の既定値
        let s = Settings::default();
        assert_eq!(s.area_code, 900); // 地域未設定
        assert!(s.port_open && s.use_upnp && s.auto_update);
        assert!(s.disconnection_complement);
        assert_eq!(s.notify_min_scale, 10);
        assert!(s.notify_earthquake && s.notify_userquake
            && s.notify_tsunami && s.notify_eew);
        assert!(!s.notify_eew_test); // 訓練EEWのOS通知は既定オフ
        assert_eq!(s.notif_show, [true; 4]);
        assert_eq!(s.notif_notice, [false; 4]);
        assert_eq!(s.notif_sound, [true; 4]);
        assert!(s.voice_guidance); assert!(s.urgent_notifications);
        assert_eq!(s.theme, "auto");
    }
    #[test]
    fn old_format_compatible() {
        let mut t = Settings::default();
        t.apply("area_code=350\nnotify_eew=true\nsound_eew_file=/x.wav\n");
        assert_eq!(t.area_code, 350); assert_eq!(t.sound_eew_file, "/x.wav");
    }
}
