//! GUI/CLI共通設定。~/.config/epsp-peer-rs/config.txt (key=value形式)。
//! 項目はオリジナル WpfClient Configuration.cs の構成に寄せている:
//! 起動 / 接続 / 「揺れた！」/ 表示・通知 (種別ごとに有効・表示・通知・音)。
use std::path::PathBuf;

/// Rust版追加項目: 地震情報の通知音カテゴリ (震度別 + 海外)。
/// 先頭は設定ファイルのキーに使う識別子、次は設定画面の表示名。
pub const EARTHQUAKE_SOUND_CATEGORIES: [(&str, &str); 10] = [
    ("10", "震度1"),
    ("20", "震度2"),
    ("30", "震度3"),
    ("40", "震度4"),
    ("45", "震度5弱"),
    ("50", "震度5強"),
    ("55", "震度6弱"),
    ("60", "震度6強"),
    ("70", "震度7"),
    ("foreign", "海外"),
];

/// 地震情報の種別・最大震度コードから通知音カテゴリ番号を返す。
/// 震源情報 (info_type=2) は本家通り鳴らさないため None。
/// 46「5弱以上（推定）」は震度5弱カテゴリに含める。
pub fn earthquake_sound_index(info_type: i32, scale: i32) -> Option<usize> {
    if info_type == 5 {
        return Some(9);
    } // 遠地（海外）
    if info_type == 2 {
        return None;
    } // 震源情報
    match scale {
        10..=19 => Some(0),
        20..=29 => Some(1),
        30..=39 => Some(2),
        40..=44 => Some(3),
        45..=49 => Some(4),
        50..=54 => Some(5),
        55..=59 => Some(6),
        60..=69 => Some(7),
        70.. => Some(8),
        _ => None,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    // 接続
    pub area_code: i32,
    pub port: u16,
    pub max_connections: usize,
    pub port_open: bool, // ポートを開放する (待ち受け)
    pub use_upnp: bool,  // UPnP機能を使用する (現状は設定のみ、未実装)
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
    // Rust版追加: 地震情報の通知音を震度別 + 海外で指定する。
    // チェックがオフのカテゴリは鳴らさない。ファイル空欄は本家同梱音。
    pub earthquake_sound_enabled: [bool; 10],
    pub earthquake_sound_files: [String; 10],
    // 震度ラベルずれ修正前に保存された notify_min_scale の移行済み印
    pub scale_label_fix_applied: bool,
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
    pub notif_show: [bool; 4],      // ウィンドウを表示
    pub notif_notice: [bool; 4],    // 通知を表示 (本家既定は全てオフ)
    pub notif_sound: [bool; 4],     // 音を鳴らす
    pub voice_guidance: bool,       // EEW音声読み上げ (本家既定オン、同梱音声を連結再生)
    pub urgent_notifications: bool, // Rust版追加: EEW・津波を緊急通知 (critical) にする。本家に区別なし
}
impl Default for Settings {
    fn default() -> Self {
        // 既定値は本家 Configuration.cs / 実機撮影に合わせる
        // (AreaCode 900=地域未設定、UPnPオン、震度1以上、通知は表示・音オン/通知オフ)
        Self {
            area_code: 900,
            port: 6911,
            max_connections: 4,
            port_open: true,
            use_upnp: true,
            minimize_at_boot: false,
            show_window_on_event: true,
            flash_on_event: true,
            show_area_peers: true,
            history_max: 500,
            notify_earthquake: true,
            notify_min_scale: 10,
            notify_foreign: false,
            earthquake_sound_enabled: [true; 10],
            earthquake_sound_files: std::array::from_fn(|_| String::new()),
            scale_label_fix_applied: true,
            notify_eew: true,
            notify_eew_test: false,
            sound_eew_file: String::new(),
            notify_tsunami: true,
            sound_tsunami_file: String::new(),
            notify_userquake: true,
            sound_userquake_file: String::new(),
            theme: "auto".into(),
            boot_at_startup: false,
            auto_update: true,
            disconnection_complement: true,
            send_middle_double_click: false,
            send_right_double_click: false,
            notif_show: [true; 4],
            notif_notice: [false; 4],
            notif_sound: [true; 4],
            voice_guidance: true,
            urgent_notifications: true,
        }
    }
}
fn parse_bools(v: &str, mut cur: [bool; 4]) -> [bool; 4] {
    for (i, part) in v.split(',').take(4).enumerate() {
        cur[i] = part.trim() == "true";
    }
    cur
}
fn fmt_bools(v: &[bool; 4]) -> String {
    v.iter()
        .map(|b| b.to_string())
        .collect::<Vec<_>>()
        .join(",")
}
impl Settings {
    pub fn path() -> PathBuf {
        let base = std::env::var("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".config")
            });
        base.join("epsp-peer-rs").join("config.txt")
    }
    pub fn history_path() -> PathBuf {
        let base = std::env::var("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                PathBuf::from(std::env::var("HOME").unwrap_or_default())
                    .join(".local")
                    .join("share")
            });
        base.join("epsp-peer-rs").join("history.txt")
    }
    pub fn load() -> Self {
        let mut s = Self::default();
        if let Ok(text) = std::fs::read_to_string(Self::path()) {
            s.apply(&text);
            if !text
                .lines()
                .any(|l| l.trim() == "scale_label_fix_applied=true")
            {
                // 旧版は 46=5強 / 50=6弱 / 55=6強 / 60=7 と表示していたため、
                // その表示で選んだ震度下限の意図を保つよう正しいコードへ移す。
                s.notify_min_scale = match s.notify_min_scale {
                    46 => 50,
                    50 => 55,
                    55 => 60,
                    60 => 70,
                    v => v,
                };
                s.scale_label_fix_applied = true;
            }
        }
        s
    }
    pub fn apply(&mut self, text: &str) {
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                let (k, v) = (k.trim(), v.trim());
                let b = v == "true";
                match k {
                    "area_code" => self.area_code = v.parse().unwrap_or(self.area_code),
                    "port" => self.port = v.parse().unwrap_or(self.port),
                    "max_connections" => {
                        self.max_connections = v.parse().unwrap_or(self.max_connections)
                    }
                    "port_open" => self.port_open = b,
                    "use_upnp" => self.use_upnp = b,
                    "minimize_at_boot" => self.minimize_at_boot = b,
                    "show_window_on_event" => self.show_window_on_event = b,
                    "flash_on_event" => self.flash_on_event = b,
                    "show_area_peers" => self.show_area_peers = b,
                    "history_max" => self.history_max = v.parse().unwrap_or(self.history_max),
                    "notify_earthquake" => self.notify_earthquake = b,
                    "notify_min_scale" => {
                        self.notify_min_scale = v.parse().unwrap_or(self.notify_min_scale)
                    }
                    "notify_foreign" => self.notify_foreign = b,
                    // 旧形式: 地震情報全体で1ファイルだった指定は全カテゴリへ移行する。
                    // 新形式のキーが後ろにあればそちらで上書きされる。
                    "sound_file" => {
                        for f in &mut self.earthquake_sound_files {
                            *f = v.to_string();
                        }
                    }
                    "scale_label_fix_applied" => self.scale_label_fix_applied = b,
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
                    _ => {
                        if let Some(rest) = k.strip_prefix("earthquake_sound_") {
                            if let Some(cat) = rest.strip_suffix("_enabled") {
                                if let Some(i) = EARTHQUAKE_SOUND_CATEGORIES
                                    .iter()
                                    .position(|(key, _)| *key == cat)
                                {
                                    self.earthquake_sound_enabled[i] = b;
                                }
                            } else if let Some(cat) = rest.strip_suffix("_file") {
                                if let Some(i) = EARTHQUAKE_SOUND_CATEGORIES
                                    .iter()
                                    .position(|(key, _)| *key == cat)
                                {
                                    self.earthquake_sound_files[i] = v.to_string();
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    pub fn to_text(&self) -> String {
        let mut text = format!(
            concat!(
                "# epsp-peer-rs 設定\n",
                "# 接続\narea_code={}\nport={}\nmax_connections={}\nport_open={}\nuse_upnp={}\n",
                "# 起動・表示\nminimize_at_boot={}\nshow_window_on_event={}\nflash_on_event={}\n",
                "show_area_peers={}\nhistory_max={}\n",
                "# 通知: 地震情報\nnotify_earthquake={}\nnotify_min_scale={}\nnotify_foreign={}\n",
                "scale_label_fix_applied={}\n"
            ),
            self.area_code,
            self.port,
            self.max_connections,
            self.port_open,
            self.use_upnp,
            self.minimize_at_boot,
            self.show_window_on_event,
            self.flash_on_event,
            self.show_area_peers,
            self.history_max,
            self.notify_earthquake,
            self.notify_min_scale,
            self.notify_foreign,
            self.scale_label_fix_applied
        );
        // Rust版追加: 地震情報の通知音 (震度別 + 海外、カテゴリごとに有効/無効)
        for (i, (key, _)) in EARTHQUAKE_SOUND_CATEGORIES.iter().enumerate() {
            text.push_str(&format!(
                "earthquake_sound_{}_enabled={}\nearthquake_sound_{}_file={}\n",
                key, self.earthquake_sound_enabled[i], key, self.earthquake_sound_files[i]
            ));
        }
        text.push_str(&format!(
            concat!(
                "# 通知: 緊急地震速報\nnotify_eew={}\nnotify_eew_test={}\nsound_eew_file={}\n",
                "# 通知: 津波情報\nnotify_tsunami={}\nsound_tsunami_file={}\n",
                "# 通知: 地震感知情報\nnotify_userquake={}\nsound_userquake_file={}\n",
                "# テーマ・起動・通知表\ntheme={}\nboot_at_startup={}\nauto_update={}\n",
                "disconnection_complement={}\nsend_middle_double_click={}\n",
                "send_right_double_click={}\nvoice_guidance={}\nurgent_notifications={}\n",
                "notif_show={}\nnotif_notice={}\nnotif_sound={}\n"
            ),
            self.notify_eew,
            self.notify_eew_test,
            self.sound_eew_file,
            self.notify_tsunami,
            self.sound_tsunami_file,
            self.notify_userquake,
            self.sound_userquake_file,
            self.theme,
            self.boot_at_startup,
            self.auto_update,
            self.disconnection_complement,
            self.send_middle_double_click,
            self.send_right_double_click,
            self.voice_guidance,
            self.urgent_notifications,
            fmt_bools(&self.notif_show),
            fmt_bools(&self.notif_notice),
            fmt_bools(&self.notif_sound)
        ));
        text
    }
    pub fn save(&self) -> std::io::Result<()> {
        let path = Self::path();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, self.to_text())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[allow(clippy::field_reassign_with_default)]
    fn roundtrip() {
        let mut s = Settings::default();
        s.area_code = 360;
        s.notify_min_scale = 40;
        s.earthquake_sound_files[6] = "/tmp/shindo6weak.wav".into(); // 震度6弱
        s.earthquake_sound_enabled[5] = false; // 震度5強は鳴らさない
        s.earthquake_sound_files[9] = "/tmp/foreign.wav".into(); // 海外
        s.theme = "light".into();
        s.notif_notice = [true, false, true, false];
        s.sound_tsunami_file = "/tmp/t.wav".into();
        s.flash_on_event = false;
        s.history_max = 100;
        s.urgent_notifications = false;
        let mut t = Settings::default();
        t.apply(&s.to_text());
        assert_eq!(t.area_code, 360);
        assert_eq!(t.notify_min_scale, 40);
        assert_eq!(t.earthquake_sound_files[6], "/tmp/shindo6weak.wav");
        assert!(!t.earthquake_sound_enabled[5]);
        assert_eq!(t.earthquake_sound_files[9], "/tmp/foreign.wav");
        assert!(t.scale_label_fix_applied);
        assert_eq!(t.sound_tsunami_file, "/tmp/t.wav");
        assert!(!t.flash_on_event);
        assert_eq!(t.history_max, 100);
        assert_eq!(t.theme, "light");
        assert_eq!(t.notif_notice, [true, false, true, false]);
        assert!(t.notify_eew);
        assert!(!t.urgent_notifications);
    }
    #[test]
    fn honke_defaults() {
        // 本家 Configuration.cs / 2026-12-24 実機撮影の既定値
        let s = Settings::default();
        assert_eq!(s.area_code, 900); // 地域未設定
        assert!(s.port_open && s.use_upnp && s.auto_update);
        assert!(s.disconnection_complement);
        assert_eq!(s.notify_min_scale, 10);
        assert!(s.notify_earthquake && s.notify_userquake && s.notify_tsunami && s.notify_eew);
        assert!(!s.notify_eew_test); // 訓練EEWのOS通知は既定オフ
        assert_eq!(s.notif_show, [true; 4]);
        assert_eq!(s.notif_notice, [false; 4]);
        assert_eq!(s.notif_sound, [true; 4]);
        assert!(s.voice_guidance);
        assert!(s.urgent_notifications);
        assert_eq!(s.earthquake_sound_enabled, [true; 10]);
        assert!(s.earthquake_sound_files.iter().all(|f| f.is_empty()));
        assert_eq!(s.theme, "auto");
    }
    #[test]
    fn old_format_compatible() {
        let mut t = Settings::default();
        t.apply("area_code=350\nnotify_eew=true\nsound_eew_file=/x.wav\n");
        assert_eq!(t.area_code, 350);
        assert_eq!(t.sound_eew_file, "/x.wav");
        // 旧形式の地震情報の通知音1ファイルは震度別+海外の全カテゴリへ移行する
        t.apply("sound_file=/tmp/all.wav\n");
        assert!(t.earthquake_sound_files.iter().all(|f| f == "/tmp/all.wav"));
        // 新形式のキーが後ろにあればカテゴリ単位で上書きできる
        t.apply("earthquake_sound_55_enabled=false\nearthquake_sound_55_file=/tmp/6weak.wav\n");
        assert!(!t.earthquake_sound_enabled[6]);
        assert_eq!(t.earthquake_sound_files[6], "/tmp/6weak.wav");
        assert_eq!(t.earthquake_sound_files[5], "/tmp/all.wav");
    }
    #[test]
    fn earthquake_sound_categories() {
        // 本家 ScaleConverter: 45=5弱 / 46=5弱以上（推定） / 50=5強 /
        // 55=6弱 / 60=6強 / 70=7。6弱が5弱〜5強カテゴリに入らないこと。
        assert_eq!(earthquake_sound_index(3, 45), Some(4));
        assert_eq!(earthquake_sound_index(3, 46), Some(4));
        assert_eq!(earthquake_sound_index(3, 50), Some(5));
        assert_eq!(earthquake_sound_index(3, 55), Some(6));
        assert_eq!(earthquake_sound_index(3, 60), Some(7));
        assert_eq!(earthquake_sound_index(3, 70), Some(8));
        assert_eq!(earthquake_sound_index(5, -1), Some(9)); // 海外
        assert_eq!(earthquake_sound_index(2, 55), None); // 震源情報は鳴らさない
    }
}
