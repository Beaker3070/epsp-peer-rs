//! EPSP (P2P地震情報) LinuxネイティブGUI (egui/eframe)。
//! 本家 WpfClient (ModernWPF ライト/ダーク両テーマ、800x480) の画面に忠実に再現する:
//! テーマは本家同様 OS のアプリテーマ追従が既定 (--theme light|dark|auto、
//! 環境変数 EPSP_THEME、設定 theme= でも切替可。設定画面に項目は無い)。
//! 上部ナビバー (情報/設定/接続状態 + ポート/ピア数/「揺れた！」)、
//! 情報画面 (左180pxリスト + 全面地図の詳細)、設定画面 (左180pxナビ)、状態画面。
//! アイコンは本家 epsp-peer-cs (MIT, Copyright (c) 2018 P2PQuake development
//! team) の Resources/Icons・Scales を流用 (assets/LICENSES.md 参照)。
//! 地震感知情報の送信は鍵が無い場合ボタン無効 (送信自体も未実装)。
use std::collections::HashMap;
use std::time::{Duration, Instant};

use eframe::egui;
use epsp_peer_rs::core::{CoreHandle, StatusSnapshot};
use epsp_peer_rs::events::{
    normalize_scale, parse_coordinate, scale_label, scale_value, EpspEvent,
    ObservationPoint,
};
use epsp_peer_rs::settings::{
    earthquake_sound_index, Settings, EARTHQUAKE_SOUND_CATEGORIES,
};
use epsp_peer_rs::state::Config;

#[path = "epsp-peer-gui/sounds.rs"]
mod sounds;

// 地図画像: 公式Map同梱 japan-gsi (地理院タイル CC BY 4.0互換 /
// GSHHG+GMT LGPL v3)。範囲 左上47N,121E 右下23N,150E メルカトル。
// 本家と同じく画面ごとに解像度を使い分ける (地震・EEW=4096、
// 感知=2048、状態=1024。津波は本家1024だがユーザー指示で4096)。2048を拡大表示すると県境・地名が
// 消えてのっぺりするため、地震・EEWは4096が必須。
const MAP_PNG_1024: &[u8] = include_bytes!("../../assets/japan-gsi_1024.png");
const MAP_PNG_2048: &[u8] = include_bytes!("../../assets/japan-gsi_2048.png");
const MAP_PNG_4096: &[u8] = include_bytes!("../../assets/japan-gsi_4096.png");
const USERQUAKE_CSV: &str = include_str!("../../assets/UserquakeAreas.csv");
const STATIONS_CSV: &str = include_str!("../../assets/Stations.csv");
const AREAS_CSV: &str = include_str!("../../assets/Areas.csv");
// 県・区域ポリゴン: 本家 Map/Resources/Points/earthquake.json + userquake.json
// (気象庁公開情報 CC BY 4.0) を描画用テキストに変換したもの。
const AREA_POLYGONS: &str = include_str!("../../assets/area_polygons.txt");
const EEW_PREFS_CSV: &str =
    include_str!("../../assets/EEWPrefs2EarthquakeAreaCodes.csv");
const TSUNAMI_LINES: &str = include_str!("../../assets/tsunami_lines.txt");
const UQ_AREAS_CSV: &str =
    include_str!("../../assets/UserquakeAreas2EarthquakeAreaCodes.csv");

/// EEW震源名 (本家 Map.Model.EEWConverter.code2Hypocenter)
fn eew_hypocenter_name(code: i32) -> Option<&'static str> {
    Some(match code {
        721 => "北海道道央",
        722 => "北海道道南",
        723 => "北海道道北",
        724 => "北海道道東",
        725 => "北海道南西沖",
        726 => "北海道西方沖",
        727 => "石狩湾",
        728 => "北海道北西沖",
        729 => "宗谷海峡",
        730 => "国後島付近",
        731 => "択捉島付近",
        732 => "北海道東方沖",
        733 => "根室半島沖",
        734 => "釧路沖",
        735 => "十勝沖",
        736 => "浦河沖",
        737 => "苫小牧沖",
        738 => "内浦湾",
        739 => "宗谷東方沖",
        740 => "網走沖",
        741 => "択捉島南東沖",
        742 => "青森県",
        743 => "岩手県",
        744 => "宮城県",
        745 => "秋田県",
        746 => "山形県",
        747 => "福島県",
        748 => "津軽海峡",
        749 => "山形沖",
        750 => "秋田沖",
        751 => "青森西方沖",
        752 => "陸奥湾",
        753 => "青森東方沖",
        754 => "岩手沖",
        755 => "宮城沖",
        756 => "三陸沖",
        757 => "福島沖",
        758 => "茨城県",
        759 => "千葉南東沖",
        760 => "栃木県",
        761 => "群馬県",
        762 => "埼玉県",
        763 => "千葉県",
        764 => "千葉南方沖",
        765 => "東京",
        766 => "神奈川県",
        767 => "新潟県",
        768 => "新潟沖",
        769 => "富山県",
        770 => "石川県",
        771 => "福井県",
        772 => "山梨県",
        773 => "長野県",
        774 => "岐阜県",
        775 => "静岡県",
        776 => "愛知県",
        777 => "三重県",
        778 => "三重南東沖",
        779 => "茨城沖",
        780 => "関東東方沖",
        781 => "千葉東方沖",
        782 => "関東南方沖",
        783 => "伊豆諸島近海",
        784 => "東京湾",
        785 => "相模湾",
        786 => "伊豆東方沖",
        787 => "静岡沖",
        788 => "三河湾",
        789 => "伊勢湾",
        790 => "若狭湾",
        791 => "福井沖",
        792 => "石川西方沖",
        793 => "能登半島沖",
        794 => "富山湾",
        795 => "佐渡付近",
        796 => "東海道沖",
        797 => "滋賀県",
        798 => "京都府",
        799 => "大阪府",
        800 => "兵庫県",
        801 => "奈良県",
        802 => "和歌山県",
        803 => "鳥取県",
        804 => "島根県",
        805 => "岡山県",
        806 => "広島県",
        807 => "徳島県",
        808 => "香川県",
        809 => "愛媛県",
        810 => "高知県",
        811 => "土佐湾",
        812 => "紀伊水道",
        813 => "大阪湾",
        814 => "播磨灘",
        815 => "瀬戸内海",
        816 => "安芸灘",
        817 => "周防灘",
        818 => "伊予灘",
        819 => "豊後水道",
        820 => "山口北西沖",
        821 => "島根沖",
        822 => "鳥取沖",
        823 => "隠岐島近海",
        824 => "兵庫北方沖",
        825 => "京都沖",
        826 => "淡路島付近",
        827 => "和歌山沖",
        828 => "山口県",
        829 => "福岡県",
        830 => "佐賀県",
        831 => "長崎県",
        832 => "熊本県",
        833 => "大分県",
        834 => "宮崎県",
        835 => "鹿児島県",
        836 => "五島列島近海",
        837 => "天草灘",
        838 => "有明海",
        839 => "橘湾",
        840 => "鹿児島湾",
        841 => "種子島近海",
        842 => "日向灘",
        843 => "奄美大島近海",
        844 => "対馬近海",
        845 => "福岡北西沖",
        846 => "鹿児島西方沖",
        847 => "薩南諸島近海",
        848 => "鹿児島東方沖",
        849 => "九州南東沖",
        850 => "沖縄本島近海",
        851 => "南大東島近海",
        852 => "沖縄南方沖",
        853 => "宮古島近海",
        854 => "石垣島近海",
        855 => "石垣島南方沖",
        856 => "西表島付近",
        857 => "与那国島近海",
        858 => "宮古島北西沖",
        859 => "石垣島北西沖",
        860 => "台湾付近",
        861 => "東シナ海",
        862 => "四国沖",
        863 => "鳥島近海",
        864 => "鳥島東方沖",
        865 => "オホーツク海",
        866 => "サハリン付近",
        867 => "日本海北部",
        868 => "日本海中部",
        869 => "日本海西部",
        870 => "父島近海",
        871 => "南海道南方沖",
        872 => "サハリン南部",
        873 => "朝鮮半島南部",
        874 => "千島列島",
        875 => "千島海溝付近",
        876 => "北海道南東沖",
        877 => "硫黄島近海",
        878 => "本州南方沖",
        879 => "北西太平洋",
        880 => "マリアナ諸島",
        881 => "黄海",
        882 => "朝鮮半島北部",
        883 => "中国東北部",
        884 => "シベリア南部",
        885 => "フィリピン北",
        886 => "中国東部",
        _ => return None,
    })
}
/// EEW対象府県名 (本家 EEWConverter.code2AreaName)
fn eew_area_name(code: i32) -> Option<&'static str> {
    Some(match code {
        160 => "北海道道央",
        161 => "北海道道南",
        162 => "北海道道北",
        163 => "北海道道東",
        164 => "青森",
        165 => "岩手",
        166 => "宮城",
        167 => "秋田",
        168 => "山形",
        169 => "福島",
        170 => "茨城",
        171 => "栃木",
        172 => "群馬",
        173 => "埼玉",
        174 => "千葉",
        175 => "東京",
        176 => "伊豆諸島",
        177 => "小笠原",
        178 => "神奈川",
        179 => "新潟",
        180 => "富山",
        181 => "石川",
        182 => "福井",
        183 => "山梨",
        184 => "長野",
        185 => "岐阜",
        186 => "静岡",
        187 => "愛知",
        188 => "三重",
        189 => "滋賀",
        190 => "京都",
        191 => "大阪",
        192 => "兵庫",
        193 => "奈良",
        194 => "和歌山",
        195 => "鳥取",
        196 => "島根",
        197 => "岡山",
        198 => "広島",
        199 => "徳島",
        360 => "香川",
        361 => "愛媛",
        362 => "高知",
        363 => "山口",
        364 => "福岡",
        365 => "佐賀",
        366 => "長崎",
        367 => "熊本",
        368 => "大分",
        369 => "宮崎",
        370 => "鹿児島",
        371 => "奄美群島",
        372 => "沖縄本島",
        373 => "大東島",
        374 => "宮古島",
        375 => "八重山",
        _ => return None,
    })
}
/// 区域コード -> ポリゴン (緯度,経度 の列) の一覧
fn parse_polygons() -> HashMap<String, Vec<Vec<(f64, f64)>>> {
    let mut map: HashMap<String, Vec<Vec<(f64, f64)>>> = HashMap::new();
    for line in AREA_POLYGONS.lines() {
        let Some((code, pts)) = line.split_once('\t') else { continue };
        let ring: Vec<(f64, f64)> = pts.split(';').filter_map(|pt| {
            let (lon, lat) = pt.split_once(',')?;
            Some((lat.parse().ok()?, lon.parse().ok()?))
        }).collect();
        if ring.len() >= 3 { map.entry(code.to_string()).or_default().push(ring); }
    }
    map
}
fn parse_tsunami_lines() -> HashMap<String, Vec<Vec<(f64, f64)>>> {
    let mut map: HashMap<String, Vec<Vec<(f64, f64)>>> = HashMap::new();
    for line in TSUNAMI_LINES.lines() {
        let Some((name, pts)) = line.split_once('\t') else { continue };
        let ring: Vec<(f64, f64)> = pts.split(';').filter_map(|pt| {
            let (lon, lat) = pt.split_once(',')?;
            Some((lat.parse().ok()?, lon.parse().ok()?))
        }).collect();
        if ring.len() >= 2 { map.entry(name.to_string()).or_default().push(ring); }
    }
    map
}
/// 対応表CSV (先頭コード -> 区域コード列)
fn parse_code_map(csv: &str) -> HashMap<String, Vec<String>> {
    csv.lines().skip(1).filter_map(|l| {
        let f: Vec<&str> = l.trim_start_matches('\u{feff}').trim().split(',')
            .filter(|x| !x.is_empty()).collect();
        if f.len() < 2 { return None; }
        Some((f[0].to_string(), f[1..].iter().map(|x| x.to_string()).collect()))
    }).collect()
}

// 本家アイコン (MIT)。震度アイコンは scale_10〜scale_70。
macro_rules! icon_bytes {
    ($name:literal) => { include_bytes!(concat!("../../assets/icons/", $name)) };
}
fn icon_png(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "userquake" => icon_bytes!("userquake_white.png"),
        "userquake_black" => icon_bytes!("userquake_black.png"),
        "tsunami" => icon_bytes!("tsunami_white.png"),
        "tsunami_gray" => icon_bytes!("tsunami_gray.png"),
        "tsunami_red" => icon_bytes!("tsunami_red.png"),
        "tsunami_yellow" => icon_bytes!("tsunami_yellow.png"),
        "eruption" => icon_bytes!("eruption_white.png"),
        "eruption_black" => icon_bytes!("eruption_black.png"),
        "quake_note" => icon_bytes!("quake_note.png"),
        "userquake_note" => icon_bytes!("userquake_note.png"),
        "tsunami_note_advisory" => icon_bytes!("tsunami_note_advisory.png"),
        "tsunami_note_warning" => icon_bytes!("tsunami_note_warning.png"),
        "tsunami_note_majorwarning" => icon_bytes!("tsunami_note_majorwarning.png"),
        "scale_10" => icon_bytes!("scale_10.png"),
        "scale_20" => icon_bytes!("scale_20.png"),
        "scale_30" => icon_bytes!("scale_30.png"),
        "scale_40" => icon_bytes!("scale_40.png"),
        "scale_45" => icon_bytes!("scale_45.png"),
        "scale_46" => icon_bytes!("scale_46.png"),
        "scale_50" => icon_bytes!("scale_50.png"),
        "scale_55" => icon_bytes!("scale_55.png"),
        "scale_60" => icon_bytes!("scale_60.png"),
        "scale_70" => icon_bytes!("scale_70.png"),
        // 本家 Map/Resources/Images/confidence_A〜F.png (64x64)。
        // A〜E/F はフォント描画ではなく本家画像そのものを使う。
        "confidence_A" => icon_bytes!("confidence_A.png"),
        "confidence_B" => icon_bytes!("confidence_B.png"),
        "confidence_C" => icon_bytes!("confidence_C.png"),
        "confidence_D" => icon_bytes!("confidence_D.png"),
        "confidence_E" => icon_bytes!("confidence_E.png"),
        "confidence_F" => icon_bytes!("confidence_F.png"),
        _ => return None,
    })
}

// ---- ModernWPF テーマ (本家は Windows アプリテーマ追従、設定項目なし) ----
// 実機撮影 (honke-win-*.png / honke-win-dark-*.png) から採取した色。
// 地図画像は両テーマとも明るいまま (陸白・海 #94AFE5)。
static LIGHT_THEME: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
fn is_light() -> bool { LIGHT_THEME.load(std::sync::atomic::Ordering::Relaxed) }
fn set_light(v: bool) { LIGHT_THEME.store(v, std::sync::atomic::Ordering::Relaxed); }

#[derive(Clone, Copy)]
struct Pal {
    bg: egui::Color32, nav: egui::Color32, panel: egui::Color32,
    select: egui::Color32, hover: egui::Color32,
    text: egui::Color32, dim: egui::Color32,
    accent: egui::Color32, underline: egui::Color32, link: egui::Color32,
    error: egui::Color32, // SystemControlErrorTextForegroundBrush
    band: egui::Color32, panel_alpha: egui::Color32,
    badge_bg: egui::Color32, badge_text: egui::Color32,
    settings_nav: egui::Color32, settings_select: egui::Color32,
    widget_bg: egui::Color32, widget_hover: egui::Color32,
}
fn pal() -> Pal {
    use egui::Color32 as C;
    if is_light() {
        Pal { bg: C::WHITE, nav: C::from_rgb(242, 242, 242), panel: C::WHITE,
            select: C::from_rgb(153, 201, 239), hover: C::from_rgb(242, 242, 242),
            text: C::BLACK, dim: C::from_rgb(102, 102, 102),
            accent: C::from_rgb(0, 120, 215), underline: C::from_rgb(0, 120, 215),
            link: C::from_rgb(0, 102, 204), error: C::from_rgb(197, 5, 0),
            band: C::from_rgba_unmultiplied(255, 255, 255, 170),
            panel_alpha: C::from_rgba_unmultiplied(255, 255, 255, 225),
            badge_bg: C::from_rgb(204, 204, 204), badge_text: C::from_rgb(102, 102, 102),
            settings_nav: C::from_rgb(230, 230, 230),
            settings_select: C::from_rgb(207, 207, 207),
            widget_bg: C::from_rgb(230, 230, 230), widget_hover: C::from_rgb(214, 214, 214) }
    } else {
        Pal { bg: C::BLACK, nav: C::from_rgb(43, 43, 43), panel: C::from_rgb(31, 31, 31),
            select: C::from_rgb(0, 72, 129), hover: C::from_rgb(31, 31, 31),
            text: C::WHITE, dim: C::from_rgb(200, 200, 200),
            accent: C::from_rgb(0, 120, 212), underline: C::from_rgb(76, 194, 255),
            link: C::from_rgb(76, 194, 255), error: C::from_rgb(255, 235, 0),
            band: C::from_rgba_unmultiplied(0, 0, 0, 165),
            panel_alpha: C::from_rgba_unmultiplied(0, 0, 0, 215),
            badge_bg: C::from_rgb(51, 51, 51), badge_text: C::from_rgb(204, 204, 204),
            settings_nav: C::from_rgb(31, 31, 31),
            settings_select: C::from_rgb(51, 51, 51),
            widget_bg: C::from_rgb(45, 45, 45), widget_hover: C::from_rgb(62, 62, 62) }
    }
}
const SHAKE_BLUE: egui::Color32 = egui::Color32::from_rgb(0, 120, 215);
const WHITE: egui::Color32 = egui::Color32::WHITE;

fn font(size: f32) -> egui::FontId { egui::FontId::proportional(size) }
fn rich(s: impl Into<String>, size: f32) -> egui::RichText {
    egui::RichText::new(s).size(size).color(pal().text)
}

#[derive(Clone)]
struct AreaPos { code: String, name: String, lat: f64, lon: f64 }

fn parse_userquake_areas() -> Vec<AreaPos> {
    USERQUAKE_CSV.lines().skip(1).filter_map(|l| {
        let f: Vec<&str> = l.trim_start_matches('\u{feff}').split(',').collect();
        if f.len() < 6 { return None; }
        Some(AreaPos { code: f[0].to_string(), name: f[3].to_string(),
            lat: f[4].parse().ok()?, lon: f[5].parse().ok()? })
    }).collect()
}
fn parse_stations() -> HashMap<String, (f64, f64)> {
    let mut map = HashMap::new();
    for l in STATIONS_CSV.lines() {
        let f: Vec<&str> = l.trim_start_matches('\u{feff}').split(',').collect();
        if f.len() >= 4 {
            if let (Ok(lat), Ok(lon)) = (f[f.len()-3].parse::<f64>(), f[f.len()-2].parse::<f64>()) {
                map.insert(f[1].to_string(), (lat, lon));
                map.insert(format!("{}{}", f[0], f[1]), (lat, lon));
            }
        }
    }
    map
}
fn parse_areas() -> HashMap<String, (f64, f64)> {
    let mut map = HashMap::new();
    for l in AREAS_CSV.lines().skip(1) {
        let f: Vec<&str> = l.trim_start_matches('\u{feff}').split(',').collect();
        if f.len() >= 4 {
            if let (Ok(lat), Ok(lon)) = (f[2].parse::<f64>(), f[3].parse::<f64>()) {
                map.insert(f[1].to_string(), (lat, lon));
            }
        }
    }
    map
}

// ---- 地図投影 (メルカトル、公式Transformation.cs準拠) ----
fn merc(lat: f64) -> f64 { ((90.0 + lat) * std::f64::consts::PI / 180.0 / 2.0).tan().ln() }
fn merc_inv(y: f64) -> f64 { 2.0 * y.exp().atan() * 180.0 / std::f64::consts::PI - 90.0 }

#[derive(Clone, Copy)]
struct MapView { lon_min: f64, lon_max: f64, lat_min: f64, lat_max: f64 }
impl MapView {
    fn pos(&self, rect: egui::Rect, lat: f64, lon: f64) -> egui::Pos2 {
        let x = (lon - self.lon_min) / (self.lon_max - self.lon_min);
        let y = 1.0 - (merc(lat) - merc(self.lat_min)) / (merc(self.lat_max) - merc(self.lat_min));
        egui::pos2(rect.left() + x as f32 * rect.width(),
                   rect.top() + y as f32 * rect.height())
    }
    /// 地図画像 (121E-150E, 23N-47N) に対するUV矩形
    fn uv(&self) -> egui::Rect {
        let u = |lon: f64| ((lon - 121.0) / 29.0) as f32;
        let v = |lat: f64| (1.0 - (merc(lat) - merc(23.0)) / (merc(47.0) - merc(23.0))) as f32;
        egui::Rect::from_min_max(egui::pos2(u(self.lon_min), v(self.lat_max)),
                                 egui::pos2(u(self.lon_max), v(self.lat_min)))
    }
}
/// 中心と経度スパンから、矩形アスペクトに合う表示範囲を作る
fn view_for(rect: egui::Rect, center_lat: f64, center_lon: f64, span_lon: f64) -> MapView {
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
fn trim_focus(rect: egui::Rect, la0: f64, la1: f64, lo0: f64, lo1: f64,
              min_span: f64) -> (f64, f64, f64) {
    let ratio = (rect.height() / rect.width().max(1.0)) as f64;
    let merc_deg = (merc(la1 + 1.0) - merc(la0 - 1.0)) * 180.0 / std::f64::consts::PI;
    let span = ((lo1 - lo0) + 3.0).max(merc_deg / ratio.max(0.1))
        .clamp(min_span, 29.0);
    ((la0 + la1) / 2.0, (lo0 + lo1) / 2.0, span)
}
fn scale_color(scale: &str) -> egui::Color32 {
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
fn confidence_letter(c: f64) -> &'static str {
    if c > 0.8 { "A" } else if c > 0.6 { "B" } else if c > 0.4 { "C" }
    else if c > 0.2 { "D" } else if c > 0.0 { "E" } else { "F" }
}
/// 本家 ConvConfidenceColor (正規化済み信頼度に対する橙の濃淡)
fn confidence_orange(c: f64) -> egui::Color32 {
    if c < 0.0 {
        return egui::Color32::from_rgba_unmultiplied(192, 192, 192, 128);
    }
    if c >= 0.5 {
        let m = (c - 0.5) * 2.0;
        egui::Color32::from_rgb(
            (244.0 + m * -4.0) as u8, (160.0 + m * -32.0) as u8,
            (64.0 + m * -64.0) as u8)
    } else {
        let m = c * 2.0;
        egui::Color32::from_rgba_unmultiplied(
            (255.0 + m * -11.0) as u8, (248.0 + m * -88.0) as u8,
            (240.0 + m * -176.0) as u8, 192)
    }
}
/// 本家 GenerateUserquakePoints の正規化係数 (最大8、最大信頼度を1に寄せる)
fn confidence_norm_factor(area_counts: &[(String, usize, f64)]) -> f64 {
    let max = area_counts.iter().map(|(_, _, c)| *c)
        .fold(0.1f64, f64::max);
    (1.0 / max).min(8.0)
}

fn play_sound(path: &str) {
    // Rust版追加項目のカスタム音声ファイル (空欄なら本家同梱音を使う)
    if path.is_empty() { return; }
    let path = path.to_string();
    std::thread::spawn(move || {
        sounds::play_file_blocking(std::path::Path::new(&path));
    });
}
/// OS のデスクトップ通知 (freedesktop Notifications) で出す。
/// Discord 等と同じく通知デーモン (dunst / GNOME Shell 等) が表示する。
/// 緊急通知トグルがオフなら本家通り全て通常通知にする。
fn effective_urgent(settings: &Settings, urgent: bool) -> bool {
    urgent && settings.urgent_notifications
}
fn notify(title: &str, body: &str, urgent: bool) {
    let mut n = notify_rust::Notification::new();
    n.summary(title).body(body).appname("P2P地震情報")
        .icon(if urgent { "dialog-warning" } else { "dialog-information" })
        .timeout(if urgent { notify_rust::Timeout::Never }
                 else { notify_rust::Timeout::Milliseconds(10000) });
    if urgent { n.urgency(notify_rust::Urgency::Critical); }
    match n.show() {
        Ok(_) => eprintln!("[gui] OS通知を表示: {} (urgency={})", title, if urgent { "critical" } else { "normal" }),
        Err(e) => eprintln!("[gui] notify failed: {}", e),
    }
}
/// 種別 col (0地震/1感知/2津波/3EEW) の OS 通知を出してよいか。
/// 「有効無効」がオフ、または「通知を表示」がオフなら出さない。
fn notice_allowed(s: &Settings, col: usize) -> bool {
    let enabled = [s.notify_earthquake, s.notify_userquake,
                   s.notify_tsunami, s.notify_eew][col];
    enabled && s.notif_notice[col]
}
/// EEWのOS通知を出してよいか。訓練は専用トグルがオンのときだけ出す。
/// 画面表示・効果音・読み上げはこの判定では止めない。
fn eew_notice_allowed(s: &Settings, is_test: bool) -> bool {
    notice_allowed(s, 3) && (!is_test || s.notify_eew_test)
}

// ---- 時刻 (JST) ----
fn jst_parts(unix: i64) -> (i64, i64, i64, i64, i64, i64) {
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
    (if m <= 2 { y + 1 } else { y }, m, d, secs / 3600, (secs % 3600) / 60, secs % 60)
}
/// 本家リスト形式「11日18時55分」
fn fmt_list_time(unix: i64) -> String {
    let (_, _, d, h, mi, _) = jst_parts(unix);
    format!("{}日{}時{:02}分", d, h, mi)
}
/// 本家詳細帯形式「6月11日18時55分08秒」
fn fmt_detail_time(unix: i64) -> String {
    let (_, mo, d, h, mi, s) = jst_parts(unix);
    format!("{}月{}日{}時{:02}分{:02}秒", mo, d, h, mi, s)
}
fn now_unix() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64).unwrap_or(0)
}

// ---------- 履歴の保存・復元 (1行 = 受信時刻 \t 種別 \t raw) ----------
fn escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n")
}
fn unescape(s: &str) -> String {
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
        } else { out.push(c); }
    }
    out
}
fn event_raw(e: &EpspEvent) -> Option<(&'static str, &str)> {
    match e {
        EpspEvent::Earthquake { raw, .. } => Some(("earthquake", raw)),
        EpspEvent::Tsunami { raw, .. } => Some(("tsunami", raw)),
        EpspEvent::Eew { raw, .. } => Some(("eew", raw)),
        EpspEvent::EewDetection { raw, .. } => Some(("eew_detection", raw)),
        EpspEvent::Userquake { raw, .. } => Some(("userquake", raw)),
        _ => None,
    }
}
fn event_from_raw(kind: &str, received_at: i64, raw: &str) -> Option<EpspEvent> {
    match kind {
        "earthquake" => {
            let (abstract_s, detail_s) = raw.split_once(" / ")?;
            let a: Vec<&str> = abstract_s.split(',').collect();
            if a.len() != 11 { return None; }
            let (mut points, mut comments) = (Vec::new(), Vec::new());
            let (mut pref, mut scale) = (String::new(), String::new());
            for d in detail_s.split(',') {
                if d.is_empty() { continue; }
                match d.chars().next().unwrap() {
                    '-' => pref = d[1..].to_string(),
                    '+' => scale = normalize_scale(&d[1..]),
                    '=' => comments.push(d[1..].replace("&newline;", "\n")),
                    '*' => points.push(ObservationPoint { prefecture: pref.clone(),
                        scale: scale.clone(), name: d[1..].to_string() }),
                    _ => {}
                }
            }
            Some(EpspEvent::Earthquake {
                received_at, valid_signature: false, expired: true,
                occurred_time: a[0].into(), max_scale: normalize_scale(a[1]),
                tsunami_type: a[2].parse().unwrap_or(-1),
                info_type: a[3].parse().unwrap_or(-1),
                destination: a[4].into(), depth: a[5].into(), magnitude: a[6].into(),
                is_correction: a[7] == "1", latitude: parse_coordinate(a[8]),
                longitude: parse_coordinate(a[9]), issue_from: a[10].into(),
                points, comments, raw: raw.to_string(),
            })
        }
        "tsunami" => {
            if raw.split(',').next() == Some("解除") {
                return Some(EpspEvent::Tsunami { received_at, valid_signature: false,
                    expired: true, cancelled: true, regions: Vec::new(),
                    raw: raw.to_string() });
            }
            let (mut category, mut regions) = (String::new(), Vec::new());
            for d in raw.split(',') {
                if d.is_empty() { continue; }
                match d.chars().next().unwrap() {
                    '-' => category = d[1..].to_string(),
                    '*' => regions.push((category.clone(), d[1..].to_string(), true)),
                    '+' => regions.push((category.clone(), d[1..].to_string(), false)),
                    _ => {}
                }
            }
            Some(EpspEvent::Tsunami { received_at, valid_signature: false,
                expired: true, cancelled: false, regions, raw: raw.to_string() })
        }
        "eew" => {
            let items: Vec<&str> = raw.split(';').collect();
            let has = |s: &str| items.iter().any(|i| *i == s);
            let cancelled = has("954,0");
            let zero: Vec<i32> = items.iter().filter_map(|i| i.split_once(','))
                .filter(|(_, n)| *n == "0").filter_map(|(c, _)| c.parse().ok()).collect();
            Some(EpspEvent::Eew { received_at, received_ms: 0, valid_signature: false, expired: true,
                is_test: has("953,0"), cancelled, follow_up: has("955,0"),
                hypocenter_code: if cancelled { None }
                    else { zero.iter().copied().find(|c| (721..=899).contains(c)) },
                area_codes: if cancelled { Vec::new() } else {
                    zero.iter().copied()
                        .filter(|c| (160..=199).contains(c) || (360..=399).contains(c)).collect()
                }, raw: raw.to_string() })
        }
        "userquake" => {
            let area = raw.split(',').nth(1).unwrap_or("").to_string();
            Some(EpspEvent::Userquake { received_at, valid_signature: false,
                expired: true, area_code: area, duplicate: false,
                raw: raw.to_string() })
        }
        _ => None,
    }
}
/// 履歴ファイルに残さない raw (テスト・デモ・サンドボックス・起動時取得)。
/// 起動時取得分は本家同様、起動のたびに API から取り直す。
fn is_transient_raw(raw: &str) -> bool {
    matches!(raw, "test" | "demo" | "sandbox" | "history")
        || raw.starts_with("history-uq:") || raw.starts_with("sandbox-uq:")
}
/// 起動時取得分と実受信分の重複除去キー。
fn event_key(e: &EpspEvent) -> String {
    match e {
        EpspEvent::Earthquake { received_at, destination, occurred_time,
                                info_type, .. } =>
            format!("eq:{}:{}:{}:{}", received_at, destination,
                    occurred_time, info_type),
        EpspEvent::Tsunami { received_at, cancelled, regions, .. } =>
            format!("ts:{}:{}:{:?}", received_at, cancelled, regions),
        EpspEvent::Eew { received_at, cancelled, follow_up,
                         hypocenter_code, area_codes, .. } =>
            format!("eew:{}:{}:{}:{:?}:{:?}", received_at, cancelled,
                    follow_up, hypocenter_code, area_codes),
        EpspEvent::EewDetection { received_at, .. } =>
            format!("eewd:{}", received_at),
        EpspEvent::Userquake { received_at, raw, .. }
            if raw.contains("-uq:") =>
            // 集計は開始日時で同一視 (本家 AddUserquakeHistory)
            format!("uq-eval:{}", received_at),
        EpspEvent::Userquake { received_at, area_code, .. } =>
            format!("uq:{}:{}", received_at, area_code),
        other => format!("other:{}:{}", other.received_at(), other.title()),
    }
}
fn load_history(max: usize) -> Vec<EpspEvent> {
    let mut events = Vec::new();
    if let Ok(text) = std::fs::read_to_string(Settings::history_path()) {
        for line in text.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() == 3 {
                if let Ok(t) = f[0].parse::<i64>() {
                    if !is_transient_raw(f[2]) {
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
fn save_history(events: &[EpspEvent]) {
    let path = Settings::history_path();
    if let Some(dir) = path.parent() { let _ = std::fs::create_dir_all(dir); }
    let mut text = String::new();
    for e in events.iter().rev() {
        // テスト表示・デモ・起動時取得分は履歴ファイルに残さない
        if matches!(event_raw(e), Some((_, r)) if is_transient_raw(r)) { continue; }
        if let Some((kind, raw)) = event_raw(e) {
            text.push_str(&format!("{}\t{}\t{}\n", e.received_at(), kind, escape(raw)));
        }
    }
    let _ = std::fs::write(path, text);
}

// ---------- 地震感知情報の集計 (オリジナル Aggregator 相当の表示側) ----------
#[derive(Clone)]
struct Aggregation {
    count: usize,
    rate: f64,                 // 勢い (件/sec)
    first_at: i64,
    last_at: i64,
    #[allow(dead_code)]
    confidence: f64,
    area_counts: Vec<(String, usize, f64)>, // 地域コード, 件数, 地域信頼度
    detecting: bool,           // 直近40秒以内に受信あり (オリジナル IsDetecting)
}
fn aggregate(userquakes: &[(i64, String)], area_peers: &HashMap<String, i32>,
             now: i64) -> Aggregation {
    let recent: Vec<&(i64, String)> = userquakes.iter()
        .filter(|(t, _)| now - t <= 600).collect();
    let count = recent.len();
    let detecting = recent.last().map(|(t, _)| now - t <= 40).unwrap_or(false);
    let first_at = recent.first().map(|(t, _)| *t).unwrap_or(0);
    let last_at = recent.last().map(|(t, _)| *t).unwrap_or(0);
    let span = (last_at - first_at).max(1) as f64;
    let rate = if count > 1 { count as f64 / span } else { 0.0 };
    let mut by_area: HashMap<String, usize> = HashMap::new();
    for (_, code) in &recent { *by_area.entry(code.clone()).or_default() += 1; }
    let total_peers: i32 = area_peers.values().sum();
    let mut area_counts: Vec<(String, usize, f64)> = by_area.iter().map(|(code, n)| {
        let peers = area_peers.get(code).copied().unwrap_or(0);
        let conf = if peers > 0 { *n as f64 / peers as f64 } else { -1.0 };
        (code.clone(), *n, conf)
    }).collect();
    // 本家右パネルは信頼度の高い順
    area_counts.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal)
        .then(b.1.cmp(&a.1)));
    let confidence = if count < 3 || total_peers <= 0 {
        0.0
    } else {
        let speed = count as f64 / span;
        let rate_all = count as f64 / total_peers as f64;
        let area_rate = area_counts.first().map(|(_, _, c)| c.max(0.0)).unwrap_or(0.0);
        let mut level = 0;
        if speed >= 0.25 && area_rate >= 0.05 { level = 4; }
        else if speed >= 0.15 && area_rate >= 0.3 { level = 4; }
        else if rate_all >= 0.01 && area_rate >= 0.035 { level = 3; }
        else if rate_all >= 0.006 && area_rate >= 0.04 { level = 3; }
        else if speed >= 0.18 && area_rate >= 0.04 { level = 3; }
        else if count >= 3 { level = 1; }
        [0.0, 0.97015, 0.96774, 0.97024, 0.98052][level.min(4)] * (level as f64 / 4.0)
    };
    Aggregation { count, rate, first_at, last_at, confidence, area_counts, detecting }
}

/// 9611集計の符号化 raw ("history-uq:started;updated;count;conf;code,n,conf;...")
/// を Aggregation に復元する。
fn parse_uq_evaluation(raw: &str) -> Option<Aggregation> {
    let body = raw.split_once("-uq:")?.1;
    let mut it = body.split(';');
    let started: i64 = it.next()?.parse().ok()?;
    let updated: i64 = it.next()?.parse().ok()?;
    let count: usize = it.next()?.parse().ok()?;
    let confidence: f64 = it.next()?.parse().ok()?;
    let mut area_counts: Vec<(String, usize, f64)> = it.filter_map(|a| {
        let f: Vec<&str> = a.split(',').collect();
        if f.len() != 3 { return None; }
        Some((f[0].to_string(), f[1].parse().ok()?, f[2].parse().ok()?))
    }).collect();
    area_counts.sort_by(|a, b| b.2.partial_cmp(&a.2)
        .unwrap_or(std::cmp::Ordering::Equal).then(b.1.cmp(&a.1)));
    let diff = (updated - started) as f64;
    Some(Aggregation {
        count,
        rate: if diff > 0.0 { count as f64 / diff } else { 0.0 },
        first_at: started, last_at: updated, confidence, area_counts,
        detecting: now_unix() - updated < 40,
    })
}

#[derive(Clone, Copy, PartialEq)]
enum Tab { Information, Settings, Status }
#[derive(Clone, Copy, PartialEq)]
enum SettingSection { Boot, Connection, Shake, Notification }

struct App {
    core: Option<CoreHandle>,
    settings: Settings,
    events: Vec<EpspEvent>,
    selected: Option<usize>,
    tab: Tab,
    setting_section: SettingSection,
    textures: HashMap<String, egui::TextureHandle>,
    userquake_areas: Vec<AreaPos>,
    stations: HashMap<String, (f64, f64)>,
    areas: HashMap<String, (f64, f64)>,
    polygons: HashMap<String, Vec<Vec<(f64, f64)>>>,
    eew_prefs: HashMap<String, Vec<String>>,
    uq_polygon_codes: HashMap<String, Vec<String>>,
    tsunami_lines: HashMap<String, Vec<Vec<(f64, f64)>> >,
    demo: bool,
    demo_userquakes: Vec<(i64, String)>,
    demo_peers: HashMap<String, i32>,
    log: Vec<String>,
    // 地図操作 (選択が変わるとリセット)
    map_key: Option<usize>,
    map_center: (f64, f64),
    map_span: f64,
    // 選択変更時の初期表示 (中心緯度, 中心経度, 経度スパン)。リセット用
    map_home: (f64, f64, f64),
    // 今フレームの地図矩形と右余白 (リセットボタンのオーバーレイ表示用)
    map_overlay: Option<(egui::Rect, f32)>,
    // 撮影確認用: 初期表示後に一度だけ適用するズーム倍率 (--demo-map-zoom)
    demo_map_zoom: Option<f64>,
    detail_open: bool,
    // 通知挙動
    flash_until: Option<Instant>,
    flash_title_on: bool,
    started_at: Instant,
    // 通知表の「有効無効」: [地震, 感知, 津波, EEW]
    // (表示/通知/音は settings.notif_* に保存する)
    notif_enabled: [bool; 4],
    last_eq_time: String,
    last_eq_sound: String,
    // テスト表示の感知情報集計 (本家 TestUserquake の固定値)
    test_userquake: Option<Aggregation>,
    pending_test: Option<(Instant, usize)>,
    // 起動時過去記録取得 (本家 ReadHistories) と30分途切れ再取得
    history_rx: Option<std::sync::mpsc::Receiver<Result<Vec<EpspEvent>, String>>>,
    history_loading: bool,
    was_connected: bool,
    latest_connected: Option<Instant>,
    // 履歴ファイル復元分のキー (取得成功時に本家同様 API 取得分へ置き換える)
    restored_keys: std::collections::HashSet<String>,
    screenshot: Option<(String, Instant)>,
    screenshot_requested: bool,
}

impl App {
    fn new(settings: Settings, demo: bool) -> Self {
        let history = if demo { Vec::new() } else { load_history(settings.history_max) };
        let notif_enabled = [settings.notify_earthquake, settings.notify_userquake,
                            settings.notify_tsunami, settings.notify_eew];
        let restored_keys = history.iter().map(event_key).collect();
        let mut app = Self {
            core: None, settings, events: history,
            selected: None, tab: Tab::Information,
            setting_section: SettingSection::Boot,
            textures: HashMap::new(),
            userquake_areas: parse_userquake_areas(),
            stations: parse_stations(), areas: parse_areas(),
            polygons: parse_polygons(),
            eew_prefs: parse_code_map(EEW_PREFS_CSV),
            uq_polygon_codes: parse_code_map(UQ_AREAS_CSV),
            tsunami_lines: parse_tsunami_lines(),
            demo, demo_userquakes: Vec::new(), demo_peers: HashMap::new(),
            log: Vec::new(),
            map_key: None, map_center: (37.5, 138.5), map_span: 14.0,
            map_home: (37.5, 138.5, 14.0), map_overlay: None, demo_map_zoom: None,
            detail_open: false,
            flash_until: None, flash_title_on: false,
            started_at: Instant::now(),
            notif_enabled, last_eq_time: String::new(), last_eq_sound: String::new(),
            test_userquake: None,
            pending_test: None, screenshot: None, screenshot_requested: false,
            history_rx: None, history_loading: false,
            was_connected: false, latest_connected: None, restored_keys,
        };
        if !app.events.is_empty() {
            app.selected = Some(0);
            app.log.push(format!("履歴を{}件復元しました", app.events.len()));
        }
        if demo { app.inject_demo(); }
        app.start_core();
        app
    }
    fn start_core(&mut self) {
        let mut config = Config::default();
        config.area_code = self.settings.area_code;
        config.port = self.settings.port;
        config.max_connections = self.settings.max_connections;
        self.core = Some(CoreHandle::start(config));
        self.log.push("ピア参加を開始しました".into());
    }
    fn area_name(&self, code: &str) -> String {
        // 本家 epsp-area.csv の特殊コード
        match code { "900" => return "地域未設定".into(),
                     "901" => return "地域不明".into(),
                     "905" => return "日本以外".into(), _ => {} }
        self.userquake_areas.iter().find(|a| a.code == code)
            .map(|a| a.name.clone()).unwrap_or_default()
    }
    fn area_pos(&self, code: &str) -> Option<&AreaPos> {
        self.userquake_areas.iter().find(|a| a.code == code)
    }
    fn texture(&mut self, ctx: &egui::Context, name: &str) -> Option<egui::TextureHandle> {
        if let Some(t) = self.textures.get(name) { return Some(t.clone()); }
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
        self.textures.insert(name.to_string(), tex.clone());
        Some(tex)
    }
    /// 本家スクリーンショット (windows_userquake_dark_full) と同じ構図のデモ。
    /// 実イベントではない。感知集計は demo_userquakes / demo_peers で再現する。
    fn inject_demo(&mut self) {
        let now = now_unix();
        let pts = |v: Vec<(&str, &str, &str)>| v.into_iter().map(|(p, s, n)|
            ObservationPoint { prefecture: p.into(), scale: s.into(), name: n.into() })
            .collect::<Vec<_>>();
        let eq = |t: i64, scale: &str, dest: &str, depth: &str, mag: &str,
                  lat: f64, lon: f64, points: Vec<ObservationPoint>| EpspEvent::Earthquake {
            received_at: t, valid_signature: false, expired: false,
            occurred_time: fmt_detail_time(t), max_scale: scale.into(), tsunami_type: 0,
            info_type: 1, destination: dest.into(), depth: depth.into(),
            magnitude: mag.into(), is_correction: false,
            latitude: Some(lat), longitude: Some(lon), issue_from: "気象庁".into(),
            points, comments: vec!["津波の心配はありません。(デモ)".into()],
            raw: "demo".into(),
        };
        self.events = vec![
            eq(now - 420, "不明", "浦河沖", "不明", "不明", 42.1, 142.8, vec![]),
            eq(now - 430, "45", "青森県三八上北", "60", "6.1", 40.6, 141.4, pts(vec![
                ("青森県", "45", "八戸市"), ("青森県", "40", "青森市"),
                ("岩手県", "45", "盛岡市"), ("岩手県", "40", "宮古市"),
                ("宮城県", "40", "仙台市青葉区"), ("秋田県", "30", "秋田市"),
                ("福島県", "30", "福島市"), ("北海道", "30", "函館市"),
            ])),
            eq(now - 440, "45", "岩手県沿岸北部", "50", "5.9", 39.9, 142.0, pts(vec![
                ("岩手県", "45", "宮古市"), ("青森県", "40", "八戸市"),
            ])),
            EpspEvent::Userquake { received_at: now, valid_signature: false,
                expired: false, area_code: "100".into(), duplicate: false,
                raw: "demo,100".into() },
            EpspEvent::Eew { received_at: now - 450, received_ms: 520, valid_signature: false,
                expired: false, is_test: false, cancelled: false, follow_up: false,
                hypocenter_code: Some(763), area_codes: vec![174, 170, 173],
                raw: "952,0;763,0;174,0;170,0;173,0".into() },
            EpspEvent::Tsunami { received_at: now - 460, valid_signature: false,
                expired: false, cancelled: false,
                regions: vec![
                    ("津波警報".into(), "宮城県".into(), true),
                    ("津波警報".into(), "福島県".into(), false),
                    ("津波注意報".into(), "岩手県".into(), false),
                    ("津波注意報".into(), "茨城県".into(), false),
                    ("津波注意報".into(), "千葉県九十九里・外房".into(), false),
                ], raw: "demo".into() },
            eq(now - 7 * 3600, "10", "宗谷地方北部", "10", "3.2", 45.2, 141.9, vec![]),
            eq(now - 10 * 3600, "10", "福島県中通り", "80", "3.8", 37.5, 140.5, vec![]),
            eq(now - 13 * 3600, "20", "和歌山県北部", "10", "3.5", 34.2, 135.2, vec![]),
        ];
        // 感知集計: 本家スクショの件数 (合計262件、勢い約0.57/sec)
        let counts: &[(&str, usize, f64)] = &[
            // (地域コード, 件数, 信頼度目安)
            ("125", 12, 0.98), ("100", 10, 0.93), ("115", 10, 0.90),
            ("105", 6, 0.88), ("110", 4, 0.86), ("111", 3, 0.84),
            ("106", 2, 0.82), ("120", 7, 0.78), ("241", 19, 0.62),
            ("270", 28, 0.58), ("200", 6, 0.35), ("250", 46, 0.33),
            ("151", 3, 0.30), ("135", 3, 0.28), ("205", 6, 0.25),
            ("231", 13, 0.22), ("320", 2, 0.18), ("340", 1, 0.15),
            ("240", 22, 0.30), ("230", 18, 0.26), ("130", 9, 0.55),
            ("140", 8, 0.50), ("150", 7, 0.45), ("210", 5, 0.20),
            ("220", 4, 0.18), ("260", 3, 0.12), ("300", 2, 0.10),
            ("310", 2, 0.10), ("330", 1, 0.08),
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
            let peers = if *conf > 0.0 { (*n as f64 / conf).round() as i32 } else { 0 };
            self.demo_peers.insert(code.to_string(), peers.max(*n as i32));
        }
        // 状態画面デモ用: 全地域にピア分布 (本家撮影の規模感。実値ではない)
        for (i, area) in self.userquake_areas.clone().iter().enumerate() {
            let n = match area.code.as_str() {
                "250" => 276, "270" => 144, "231" => 76, "241" => 69,
                "900" => 0,
                _ => 1 + ((i * 37 + 11) % 17) as i32,
            };
            if n > 0 { self.demo_peers.entry(area.code.clone()).or_insert(n); }
        }
        list.sort();
        // 最新が now になるよう調整 (受信中表示)
        if let Some(last) = list.last_mut() { last.0 = now; }
        self.demo_userquakes = list;
        self.selected = Some(3); // 地震感知情報を選択 (本家スクショ)
    }
    fn userquake_aggregation(&self) -> Aggregation {
        // テスト表示の感知情報は本家固定集計を表示する
        let selected_is_test = self.selected.and_then(|i| self.events.get(i))
            .map(|e| matches!(e, EpspEvent::Userquake { area_code, .. } if area_code == "-1"))
            .unwrap_or(false);
        if selected_is_test {
            if let Some(agg) = &self.test_userquake { return agg.clone(); }
        }
        // 起動時取得の感知集計 (9611) は符号化 raw から集計を復元する
        if let Some(agg) = self.selected.and_then(|i| self.events.get(i))
            .and_then(|e| match e {
                EpspEvent::Userquake { raw, .. } => parse_uq_evaluation(raw),
                _ => None,
            }) {
            return agg;
        }
        let now = now_unix();
        if self.demo {
            return aggregate(&self.demo_userquakes, &self.demo_peers, now);
        }
        let peers = self.core.as_ref()
            .map(|c| c.state.area_peers.lock().unwrap().clone()).unwrap_or_default();
        let mut v: Vec<(i64, String)> = self.events.iter().filter_map(|e| match e {
            EpspEvent::Userquake { received_at, area_code, duplicate: false,
                                   raw, .. } if !raw.contains("-uq:") =>
                Some((*received_at, area_code.clone())),
            _ => None,
        }).collect();
        v.sort();
        aggregate(&v, &peers, now)
    }
    /// 本家 Program.ReadHistories: 起動時 (と30分以上途切れた再接続時) に
    /// JSON API から過去記録を一括取得する。取得分は通知・音声を鳴らさない。
    fn start_history_fetch(&mut self) {
        if self.demo || self.history_rx.is_some() { return; }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(epsp_peer_rs::sandbox::fetch_startup_history());
        });
        self.history_rx = Some(rx);
        self.history_loading = true;
    }
    fn poll_history_fetch(&mut self) {
        let Some(rx) = &self.history_rx else { return };
        match rx.try_recv() {
            Ok(Ok(fetched)) => {
                self.history_rx = None;
                self.history_loading = false;
                // 本家 HistoryLimit=100。感知集計は開始日時で上書き更新される
                // ため、重複除去してから100件に切り詰める。履歴ファイル
                // 復元分は取得分へ置き換え (本家にローカル履歴は無い)、
                // 取得中に実受信した分とテスト表示だけ残す。
                let mut merged: Vec<EpspEvent> = Vec::new();
                let mut seen = std::collections::HashSet::new();
                for e in fetched {
                    if merged.len() >= 100 { break; }
                    if seen.insert(event_key(&e)) { merged.push(e); }
                }
                for e in self.events.iter().cloned() {
                    let key = event_key(&e);
                    if self.restored_keys.contains(&key) { continue; }
                    if seen.insert(key) { merged.push(e); }
                }
                merged.sort_by_key(|e| std::cmp::Reverse(e.received_at()));
                merged.truncate(self.settings.history_max.max(100));
                let n = merged.len();
                self.events = merged;
                self.selected = if n > 0 { Some(0) } else { None };
                self.map_key = None;
                self.log.push(format!("過去の情報を{}件取得しました", n));
                eprintln!("[gui] startup history: {} events", n);
            }
            Ok(Err(msg)) => {
                self.history_rx = None;
                self.history_loading = false;
                // 取得失敗時は履歴ファイル復元分のまま (本家は空のまま)
                self.log.push(format!("過去の情報の取得に失敗: {}", msg));
                eprintln!("[gui] startup history error: {}", msg);
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.history_rx = None;
                self.history_loading = false;
            }
        }
    }
    fn drain_events(&mut self, ctx: &egui::Context) {
        self.poll_history_fetch();
        // テスト表示 (5秒後)
        if let Some((when, kind)) = self.pending_test {
            if Instant::now() >= when {
                self.pending_test = None;
                self.inject_test_event(kind);
            }
        }
        let mut new_events = Vec::new();
        if let Some(core) = &self.core {
            while let Ok(e) = core.events.try_recv() { new_events.push(e); }
        }
        for e in new_events {
            if matches!(e, EpspEvent::AreaPeers { .. }) { continue; }
            if self.demo { continue; } // デモ中は構図を崩さない
            if self.maybe_notify(&e) {
                if self.settings.show_window_on_event {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                }
                if self.settings.flash_on_event {
                    self.flash_until = Some(Instant::now() + Duration::from_secs(10));
                }
                self.tab = Tab::Information;
            }
            self.events.insert(0, e);
            self.events.truncate(self.settings.history_max.max(50));
            self.selected = Some(0);
            self.map_key = None;
            save_history(&self.events);
        }
    }
    /// 本家 MediatorContext.TestEarthquake/TestUserquake/TestTsunami/TestEEW と
    /// 同じ内容 (2026-12-24 実機撮影で確認)。バッジ判定も本家 EPSP*View 通り:
    /// 地震=観測点「テスト震度観測点」、感知=地域 "-1"、津波=「テスト予報区」、
    /// EEW=対象区域 -1 (表示は「（不明）」)。
    fn inject_test_event(&mut self, kind: usize) {
        let now = now_unix();
        // 地震テストの震度は通知設定の震度下限 (本家 Setting.xaml.cs)
        let scale = self.settings.notify_min_scale.to_string();
        let e = match kind {
            0 => EpspEvent::Earthquake { received_at: now, valid_signature: false,
                expired: false, occurred_time: fmt_list_time(now),
                max_scale: scale.clone(), tsunami_type: 0, info_type: 1,
                destination: "東京都２３区".into(), depth: "ごく浅い".into(),
                magnitude: "0.0".into(), is_correction: false,
                latitude: Some(35.69), longitude: Some(139.69),
                issue_from: "P2P地震情報".into(),
                points: vec![
                    ObservationPoint { prefecture: "東京都".into(),
                        scale: scale.clone(), name: "東京千代田区".into() },
                    ObservationPoint { prefecture: "東京都".into(),
                        scale, name: "テスト震度観測点".into() },
                ], comments: vec![], raw: "test".into() },
            1 => {
                // 本家固定集計: 3件、東京2件(信頼度0.85=A)、千葉北西部1件(0.5=C)、
                // "-1" 1件(信頼度0、バッジ用で一覧には出ない)
                self.test_userquake = Some(Aggregation {
                    count: 3, rate: 0.60, first_at: now - 5, last_at: now,
                    confidence: 0.98052, detecting: true,
                    area_counts: vec![("250".into(), 2, 0.85),
                                      ("241".into(), 1, 0.5)],
                });
                EpspEvent::Userquake { received_at: now, valid_signature: false,
                    expired: false, area_code: "-1".into(),
                    duplicate: false, raw: "test".into() }
            }
            2 => EpspEvent::Tsunami { received_at: now, valid_signature: false,
                expired: false, cancelled: false,
                regions: vec![
                    ("津波注意報".into(), "東京湾内湾".into(), false),
                    ("津波注意報".into(), "テスト予報区".into(), false),
                ], raw: "test".into() },
            // 本家 TestEEW: 震源763 千葉県、対象 174千葉・175東京・-1（不明）
            _ => EpspEvent::Eew { received_at: now, received_ms: (std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.subsec_millis() as i64).unwrap_or(0)),
                valid_signature: false, expired: false, is_test: false,
                cancelled: false, follow_up: false,
                hypocenter_code: Some(763), area_codes: vec![174, 175, -1],
                raw: "test".into() },
        };
        // テスト表示も通知設定に従う (無条件通知はしない)
        self.maybe_notify(&e);
        self.events.insert(0, e);
        self.selected = Some(0);
        self.map_key = None;
        self.tab = Tab::Information;
    }
    /// OS通知のタイトル・本文。本家 WpfClient/Notifications/Notifier.cs 通り。
    /// 対象地域は件数ではなく地域名で表示する。
    fn notification_text(&self, e: &EpspEvent) -> (String, String) {
        notification_text_with(e, &|c| self.area_name(c), self.test_userquake.as_ref())
    }
}
/// 本家 Notifier.cs の通知文 (対象地域は地域名で表示)
fn notification_text_with(e: &EpspEvent, area_name: &dyn Fn(&str) -> String,
                          test_agg: Option<&Aggregation>) -> (String, String) {
        match e {
            EpspEvent::Earthquake { info_type, occurred_time, max_scale,
                tsunami_type, destination, depth, magnitude, points, .. } => {
                let kind = match info_type {
                    1 => "震度速報", 2 => "震源情報", 3 => "震源・震度情報",
                    4 => "地震情報", 5 => "遠地（海外）地震情報", _ => "地震情報",
                };
                let title = if *info_type == 5 || *info_type == 2 {
                    format!("{} ({})", kind, occurred_time)
                } else {
                    format!("{} ({} 震度{})", kind, occurred_time, scale_label(max_scale))
                };
                let body = if *info_type == 1 {
                    // 震度速報: 最大震度の観測点名を列挙 (本家 Notifier)
                    let max = points.iter().filter_map(|pt| scale_value(&pt.scale))
                        .max().unwrap_or(0);
                    let names: Vec<&str> = points.iter()
                        .filter(|pt| scale_value(&pt.scale).unwrap_or(0) == max)
                        .map(|pt| pt.name.as_str()).collect();
                    format!("震度{}: {}", scale_label(&max.to_string()), names.join("、"))
                } else {
                    // 本家 DomesticTsunamiType: 0=None 1=Effective 2=Checking
                    let tsunami = match tsunami_type {
                        0 => "津波の心配なし", 1 => "津波予報 発表中",
                        2 => "津波の有無調査中", _ => "津波の有無不明",
                    };
                    format!("{} (深さ{}, M{}) {}", destination, depth, magnitude, tsunami)
                };
                (title, body)
            }
            EpspEvent::Tsunami { cancelled: true, .. } =>
                ("津波予報 解除".into(), "津波予報はすべて解除されました。".into()),
            EpspEvent::Tsunami { regions, .. } => {
                // 最大カテゴリの予報区名を列挙、他カテゴリがあれば「ほか」
                let rank = |c: &str| if c.contains("大津波") { 3 }
                    else if c.contains("警報") { 2 }
                    else if c.contains("注意報") { 1 } else { 0 };
                let max = regions.iter().map(|(c, _, _)| rank(c)).max().unwrap_or(0);
                let top: Vec<&(String, String, bool)> = regions.iter()
                    .filter(|(c, _, _)| rank(c) == max).collect();
                let cat = top.first().map(|(c, _, _)| c.clone()).unwrap_or_default();
                let names: Vec<String> = top.iter()
                    .map(|(_, n, imm)| format!("{}{}", if *imm { "＊" } else { "" }, n))
                    .collect();
                let mut body = format!("{}: {}", cat, names.join("、"));
                if regions.len() != top.len() { body.push_str(" ほか"); }
                ("津波予報".into(), body)
            }
            EpspEvent::Eew { cancelled: true, .. } =>
                ("緊急地震速報（警報） 取消".into(),
                 "緊急地震速報（警報）は取り消されました".into()),
            EpspEvent::Eew { is_test, follow_up, hypocenter_code, area_codes, .. } => {
                let mut title = "緊急地震速報（警報）".to_string();
                if *follow_up { title.push_str(" 続報"); }
                if *is_test { title.push_str("（訓練）"); }
                let hypo = hypocenter_code.and_then(eew_hypocenter_name)
                    .unwrap_or("（不明）");
                let areas: Vec<&str> = area_codes.iter()
                    .map(|c| eew_area_name(*c).unwrap_or("（不明）")).collect();
                (title, format!("震源: {}\n強い揺れに警戒: {}", hypo, areas.join(" ")))
            }
            EpspEvent::EewDetection { is_test, .. } =>
                (if *is_test { "緊急地震速報（警報） 訓練" } else { "緊急地震速報（警報）" }.into(),
                 "緊急地震速報が発表されました".into()),
            EpspEvent::Userquake { area_code, .. } => {
                // 本家: 集計の主な地域 (信頼度上位3地域)
                let agg = if area_code == "-1" {
                    test_agg.cloned()
                } else { None };
                let names: Vec<String> = match agg {
                    Some(a) => a.area_counts.iter().take(3)
                        .map(|(c, _, _)| area_name(c)).collect(),
                    None => vec![area_name(area_code)],
                };
                let names: Vec<String> = names.into_iter()
                    .filter(|n| !n.is_empty()).collect();
                ("「揺れた！」報告（地震感知情報）".into(),
                 format!("主な地域: {}", if names.is_empty() { "（不明）".into() }
                         else { names.join("、") }))
            }
            _ => (e.kind_label().into(), e.title()),
        }
    }
impl App {
    fn maybe_notify(&mut self, e: &EpspEvent) -> bool {
        match e {
            EpspEvent::Earthquake { info_type, occurred_time, .. } => {
                // 本家 Notifier / SoundPlayer / Activator 共通の条件:
                // 震源情報は震度3とみなす。海外は震度不明でも海外通知オンなら対象。
                // 種別不明 (6) は対象外。
                let scale = if *info_type == 2 { 30 }
                    else { e.max_scale_value().unwrap_or(-1) };
                let foreign = *info_type == 5 && self.settings.notify_foreign;
                if self.settings.notify_earthquake && *info_type != 6
                    && (scale >= self.settings.notify_min_scale || foreign) {
                    if notice_allowed(&self.settings, 0) { let (t, b) = self.notification_text(e); notify(&t, &b, false); }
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
                                let key = format!("{}:{}", cat,
                                    if file.is_empty() { snd } else { &file });
                                if *occurred_time != self.last_eq_time
                                    || key != self.last_eq_sound {
                                    if file.is_empty() {
                                        sounds::play_embedded(snd);
                                    } else { play_sound(&file); }
                                    self.last_eq_time = occurred_time.clone();
                                    self.last_eq_sound = key;
                                }
                            }
                        }
                    }
                    return self.settings.notif_show[0];
                }
            }
            EpspEvent::Eew { cancelled, is_test, follow_up, area_codes, .. } => {
                if self.settings.notify_eew {
                    if eew_notice_allowed(&self.settings, *is_test) {
                        let (t, b) = self.notification_text(e); notify(&t, &b, effective_urgent(&self.settings, true));
                    }
                    if self.settings.notif_sound[3] && !cancelled {
                        if self.settings.sound_eew_file.is_empty() {
                            sounds::play_embedded("EEW_Beta");
                        } else { play_sound(&self.settings.sound_eew_file.clone()); }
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
                        let (t, b) = self.notification_text(e); notify(&t, &b, effective_urgent(&self.settings, true));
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
                if notice_allowed(&self.settings, 2) { let (t, b) = self.notification_text(e); notify(&t, &b, effective_urgent(&self.settings, true)); }
                if self.settings.notif_sound[2] && !cancelled {
                    if self.settings.sound_tsunami_file.is_empty() {
                        sounds::play_embedded("P2PQ_Sndt");
                    } else { play_sound(&self.settings.sound_tsunami_file.clone()); }
                }
                return self.settings.notif_show[2];
            }
            EpspEvent::Userquake { duplicate: false, .. }
                if self.settings.notify_userquake => {
                if notice_allowed(&self.settings, 1) { let (t, b) = self.notification_text(e); notify(&t, &b, false); }
                if self.settings.notif_sound[1] {
                    if self.settings.sound_userquake_file.is_empty() {
                        sounds::play_embedded("P2PQ_Snd9");
                    } else { play_sound(&self.settings.sound_userquake_file.clone()); }
                }
                return self.settings.notif_show[1];
            }
            _ => {}
        }
        false
    }
}

// ---- 小物ウィジェット (ModernWPF風) ----
/// トグルスイッチ (本家 ToggleSwitch: オン=青地に白丸、オフ=枠のみで丸は左)
fn toggle(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let (rect, mut resp) = ui.allocate_exact_size(egui::vec2(40.0, 20.0), egui::Sense::click());
    if resp.clicked() { *on = !*on; resp.mark_changed(); }
    let p = ui.painter_at(rect);
    if *on {
        p.rect_filled(rect, 10.0, pal().accent);
        p.circle_filled(egui::pos2(rect.right() - 10.0, rect.center().y), 7.0, WHITE);
    } else {
        p.rect_stroke(rect.shrink(1.0), 9.0, egui::Stroke::new(1.5_f32, pal().dim));
        p.circle_filled(egui::pos2(rect.left() + 10.0, rect.center().y), 6.0, pal().text);
    }
    resp
}
/// トグル + 「オン/オフ」表示 (本家 ToggleSwitch の右側ラベル)
fn toggle_onoff(ui: &mut egui::Ui, on: &mut bool) {
    ui.horizontal(|ui| {
        toggle(ui, on);
        ui.label(rich(if *on { "オン" } else { "オフ" }, 14.0));
    });
}
/// 設定項目: ラベルが上、トグル+オン/オフが下 (本家 Setting.xaml の並び)
fn toggle_row(ui: &mut egui::Ui, label: &str, on: &mut bool) {
    ui.label(rich(label, 14.0));
    toggle_onoff(ui, on);
    ui.add_space(4.0);
}
/// ナビアイコンを線画で描く (情報=ⓘ, 設定=歯車, 接続=地球)
fn draw_nav_icon(p: &egui::Painter, center: egui::Pos2, kind: usize, color: egui::Color32) {
    let stroke = egui::Stroke::new(1.6_f32, color);
    match kind {
        0 => { // ⓘ
            p.circle_stroke(center, 8.0, stroke);
            p.circle_filled(center + egui::vec2(0.0, -4.0), 1.3, color);
            p.line_segment([center + egui::vec2(0.0, -0.8), center + egui::vec2(0.0, 4.4)], stroke);
        }
        1 => { // 歯車 (本家 Segoe MDL2 Setting 相当の歯形アウトライン)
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
        3 => { // モニタ (起動)
            p.rect_stroke(egui::Rect::from_center_size(center, egui::vec2(18.0, 13.0)),
                          1.0, stroke);
            p.line_segment([center + egui::vec2(0.0, 6.5),
                            center + egui::vec2(0.0, 10.0)], stroke);
            p.line_segment([center + egui::vec2(-5.0, 10.0),
                            center + egui::vec2(5.0, 10.0)], stroke);
        }
        4 => { // 人 (「揺れた！」)
            p.circle_stroke(center + egui::vec2(0.0, -4.0), 4.0, stroke);
            p.add(egui::Shape::line((0..=8).map(|i| {
                let a = std::f32::consts::PI * i as f32 / 8.0;
                center + egui::vec2(8.0 * a.cos(), 9.0 - 6.0 * a.sin())
            }).collect(), stroke));
        }
        5 => { // 吹き出し (表示・通知)
            p.rect_stroke(egui::Rect::from_center_size(
                center + egui::vec2(0.0, -1.5), egui::vec2(18.0, 13.0)), 2.0, stroke);
            p.line_segment([center + egui::vec2(-4.0, 5.0),
                            center + egui::vec2(-4.0, 10.0)], stroke);
            p.line_segment([center + egui::vec2(-4.0, 10.0),
                            center + egui::vec2(2.0, 5.0)], stroke);
        }
        _ => { // 地球
            p.circle_stroke(center, 8.0, stroke);
            p.line_segment([center + egui::vec2(-8.0, 0.0), center + egui::vec2(8.0, 0.0)], stroke);
            p.add(egui::Shape::ellipse_stroke(center, egui::vec2(4.0, 8.0), stroke));
        }
    }
}
/// EEWスピーカーアイコン (本家リストの黄色い音量アイコン相当を線画で)
fn draw_speaker(p: &egui::Painter, center: egui::Pos2, color: egui::Color32) {
    let pts = vec![
        center + egui::vec2(-9.0, -3.0), center + egui::vec2(-4.0, -3.0),
        center + egui::vec2(2.0, -8.0), center + egui::vec2(2.0, 8.0),
        center + egui::vec2(-4.0, 3.0), center + egui::vec2(-9.0, 3.0),
    ];
    p.add(egui::Shape::convex_polygon(pts, color, egui::Stroke::NONE));
    let stroke = egui::Stroke::new(1.8_f32, color);
    for r in [5.0f32, 9.0] {
        let arc: Vec<egui::Pos2> = (0..=8).map(|i| {
            let a = -0.9 + 1.8 * i as f32 / 8.0;
            center + egui::vec2(2.0 + r * a.cos(), r * a.sin())
        }).collect();
        p.add(egui::Shape::line(arc, stroke));
    }
}

/// 単純ポリゴンの耳切り法による三角形分割
fn triangulate(pts: &[egui::Pos2]) -> Vec<[egui::Pos2; 3]> {
    let mut uniq: Vec<egui::Pos2> = Vec::new();
    for &pt in pts {
        if uniq.last().map(|q: &egui::Pos2| q.distance_sq(pt) > 0.01).unwrap_or(true) {
            uniq.push(pt);
        }
    }
    if uniq.len() > 1 && uniq.first().unwrap().distance_sq(*uniq.last().unwrap()) <= 0.01 {
        uniq.pop();
    }
    let pts = &uniq[..];
    let n = pts.len();
    if n < 3 { return Vec::new(); }
    let area2: f32 = (0..n).map(|i| {
        let a = pts[i]; let b = pts[(i + 1) % n];
        a.x * b.y - b.x * a.y
    }).sum();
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
            if (ccw && cr < -0.001) || (!ccw && cr > 0.001) { continue; }
            if idx.iter().any(|&j| j != ia && j != ib && j != ic
                && inside(pts[j], a, b, c)) { continue; }
            tris.push([a, b, c]);
            idx.remove(i);
            clipped = true;
            break;
        }
        if !clipped { break; }
    }
    if idx.len() == 3 {
        tris.push([pts[idx[0]], pts[idx[1]], pts[idx[2]]]);
    }
    tris
}

impl App {
    fn nav_bar(&mut self, ui: &mut egui::Ui, status: &StatusSnapshot) {
        let rect = ui.max_rect();
        ui.painter().rect_filled(rect, 0.0, pal().nav);
        ui.horizontal_centered(|ui| {
            // 間隔は明示した add_space のみで決める (egui既定8pxの二重加算防止)
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(8.0);
            let status_label = if status.joined { "接続済み" }
                else if status.peer_id != 0 || status.connections > 0 { "接続中…" }
                else { "未接続" };
            for (i, (tab, label)) in [(Tab::Information, "情報"),
                                      (Tab::Settings, "設定"),
                                      (Tab::Status, status_label)].into_iter().enumerate() {
                let w = 34.0 + label.chars().count() as f32 * 15.0;
                let (r, resp) = ui.allocate_exact_size(egui::vec2(w, 40.0), egui::Sense::click());
                let p = ui.painter_at(r);
                if self.tab == tab {
                    // 本家 NavigationView: 選択項目は背景が一段濃い
                    p.rect_filled(r, 0.0, if is_light() {
                        egui::Color32::from_rgb(230, 230, 230)
                    } else { egui::Color32::from_rgb(64, 64, 64) });
                    p.rect_filled(egui::Rect::from_min_size(
                        egui::pos2(r.left() + 6.0, r.bottom() - 3.0),
                        egui::vec2(r.width() - 12.0, 3.0)), 1.5, pal().underline);
                }
                draw_nav_icon(&p, egui::pos2(r.left() + 14.0, r.center().y), i, pal().text);
                p.text(egui::pos2(r.left() + 30.0, r.center().y), egui::Align2::LEFT_CENTER,
                       label, font(15.0), pal().text);
                if resp.clicked() { self.tab = tab; }
                ui.add_space(18.0);
            }
            // 右端: ポート / ピア数 / 揺れた！
            // 本家 MainWindow.xaml: PaneFooter の SimpleStackPanel
            // (Margin=4, Spacing=8)。実機実測: ナビ高40、ボタン69x32、
            // 右端・上下余白4。未接続時は「ポート: -」「- ピア」
            // (RootViewModel 初期値 / Program.cs)。
            let port_text = if status.joined {
                format!("ポート: {}", if status.port_opened { "開放" } else { "未開放" })
            } else { "ポート: -".into() };
            let peers_text = if status.joined || status.area_peer_total > 0 {
                format!("{} ピア", status.area_peer_total)
            } else { "- ピア".into() };
            let text_w = |s: &str| ui.fonts(|f|
                f.layout_no_wrap(s.to_owned(), font(14.0), pal().text).size().x);
            let (port_w, peers_w) = (text_w(&port_text), text_w(&peers_text));
            let btn_w = 69.0;
            let right_w = port_w + 8.0 + peers_w + 8.0 + btn_w + 4.0;
            let avail = ui.available_width();
            if avail > right_w { ui.add_space(avail - right_w); }
            ui.label(rich(port_text, 14.0));
            ui.add_space(8.0);
            ui.label(rich(peers_text, 14.0));
            ui.add_space(8.0);
            let can_send = status.has_key;
            let (r, resp) = ui.allocate_exact_size(egui::vec2(btn_w, 32.0), egui::Sense::click());
            let p = ui.painter_at(r);
            let bg = if can_send { SHAKE_BLUE } else if is_light() {
                egui::Color32::from_rgb(230, 230, 230)
            } else { egui::Color32::from_rgb(70, 70, 70) };
            p.rect_filled(r, 2.0, bg);
            p.text(r.center(), egui::Align2::CENTER_CENTER, "揺れた！", font(14.0),
                   if can_send { WHITE } else { pal().dim });
            if can_send && resp.clicked() {
                self.log.push("感知情報送信は未実装です".into());
            }
            if !can_send {
                resp.on_hover_text("鍵が割り当てられていないため送信できません");
            }
        });
    }

    fn info_list(&mut self, ui: &mut egui::Ui) {
        ui.painter().rect_filled(ui.max_rect(), 0.0, pal().bg);
        ui.add_space(10.0);
        ui.horizontal(|ui| { ui.add_space(12.0); ui.label(rich("情報", 20.0)); });
        ui.add_space(6.0);
        let events = self.events.clone();
        egui::ScrollArea::vertical().id_salt("info_list")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
            .show(ui, |ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            for (i, e) in events.iter().enumerate() {
                if self.info_item(ui, e, self.selected == Some(i)) {
                    self.selected = Some(i);
                    self.map_key = None;
                    self.detail_open = false;
                }
            }
            if events.is_empty() {
                // 本家 IsLoading 中は履歴リストを隠す
                let msg = if self.history_loading { "読み込み中..." }
                    else { "情報はありません" };
                ui.horizontal(|ui| { ui.add_space(12.0);
                    ui.label(egui::RichText::new(msg).size(14.0).color(pal().dim)); });
            }
        });
    }
    /// 左リスト1項目 (Padding8、種別欄32px)。クリックで true。
    fn info_item(&mut self, ui: &mut egui::Ui, e: &EpspEvent, selected: bool) -> bool {
        // 本家 TestLabelVisibility: テスト表示バッジ付き項目は1行分高い
        let is_test = matches!(event_raw(e), Some((_, "sandbox"))) || match e {
            EpspEvent::Earthquake { points, .. } =>
                points.iter().any(|pt| pt.name == "テスト震度観測点"),
            EpspEvent::Userquake { area_code, .. } => area_code == "-1",
            EpspEvent::Tsunami { regions, .. } =>
                regions.iter().any(|(_, n, _)| n == "テスト予報区"),
            EpspEvent::Eew { area_codes, .. } => area_codes.contains(&-1),
            _ => false,
        };
        let width = ui.available_width();
        let height = if is_test { 82.0 } else { 62.0 };
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
        let p = ui.painter_at(rect);
        if selected { p.rect_filled(rect, 0.0, pal().select); }
        else if resp.hovered() { p.rect_filled(rect, 0.0, pal().hover); }
        let x0 = rect.left() + 8.0;
        // 本家: 地震リスト時刻は発生時刻 (OccuredTime)、他は受信/開始時刻
        let time = match e {
            EpspEvent::Earthquake { occurred_time, .. }
                if !occurred_time.is_empty() => occurred_time.clone(),
            _ => fmt_list_time(e.received_at()),
        };
        let (title, title_color) = match e {
            EpspEvent::Earthquake { destination, .. } => (destination.clone(), pal().text),
            EpspEvent::Userquake { .. } => ("地震感知情報".into(), pal().text),
            EpspEvent::Eew { is_test: true, .. } => ("緊急地震速報（訓練）".into(), pal().text),
            EpspEvent::Eew { cancelled: true, .. } => ("緊急地震速報（取消）".into(), pal().text),
            EpspEvent::Eew { follow_up: true, .. } => ("緊急地震速報（警報） 続報".into(), pal().text),
            EpspEvent::Eew { .. } => ("緊急地震速報（警報）".into(), pal().text),
            EpspEvent::EewDetection { .. } => ("緊急地震速報 発表検出".into(), pal().text),
            EpspEvent::Tsunami { cancelled: true, .. } => ("津波予報 解除".into(), pal().text),
            EpspEvent::Tsunami { regions, .. } => (
                regions.first().map(|(c, _, _)| c.clone()).unwrap_or_else(|| "津波予報".into()),
                pal().text),
            EpspEvent::Other { summary, .. } => (summary.clone(), pal().dim),
            EpspEvent::AreaPeers { .. } => ("地域ピア数".into(), pal().dim),
        };
        // 種別欄 (幅32)
        match e {
            EpspEvent::Earthquake { max_scale, .. } => {
                p.text(egui::pos2(x0 + 16.0, rect.top() + 16.0), egui::Align2::CENTER_CENTER,
                       "震度", font(12.0), pal().text);
                let v = scale_value(max_scale).unwrap_or(0);
                let color = if v >= 45 { pal().error } else { pal().text }; // 本家 ScaleForeground
                p.text(egui::pos2(x0 + 16.0, rect.top() + 38.0), egui::Align2::CENTER_CENTER,
                       scale_label(max_scale), font(15.0), color);
            }
            EpspEvent::Userquake { .. } => {
                // 本家: ライト=userquake_black、ダーク=userquake_white
                let name = if is_light() { "userquake_black" } else { "userquake" };
                if let Some(tex) = self.texture(ui.ctx(), name) {
                    let r = egui::Rect::from_center_size(
                        egui::pos2(x0 + 16.0, rect.center().y), egui::vec2(28.0, 28.0));
                    p.image(tex.id(), r, egui::Rect::from_min_max(
                        egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), WHITE);
                }
            }
            EpspEvent::Eew { .. } | EpspEvent::EewDetection { .. } => {
                draw_speaker(&p, egui::pos2(x0 + 14.0, rect.center().y), pal().error);
            }
            EpspEvent::Tsunami { regions, cancelled, .. } => {
                // 本家 EPSPTsunamiView.Source: 解除=gray、ライト=red、ダーク=yellow
                let _ = regions;
                let name = if *cancelled { "tsunami_gray" }
                    else if is_light() { "tsunami_red" } else { "tsunami_yellow" };
                if let Some(tex) = self.texture(ui.ctx(), name) {
                    let r = egui::Rect::from_center_size(
                        egui::pos2(x0 + 16.0, rect.center().y), egui::vec2(28.0, 28.0));
                    p.image(tex.id(), r, egui::Rect::from_min_max(
                        egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), WHITE);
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
                egui::vec2(rect.right() - tx - 8.0, 20.0));
            p.rect_filled(badge, 0.0, pal().badge_bg);
            p.text(egui::pos2(tx + 4.0, badge.center().y),
                   egui::Align2::LEFT_CENTER, "テスト表示", font(13.0), pal().badge_text);
            ty += 20.0;
        }
        p.text(egui::pos2(tx, ty), egui::Align2::LEFT_CENTER,
               time, font(14.0), pal().text);
        // 2行目 (長い場合は折り返し)
        let galley = p.layout(title, font(13.0), title_color, rect.right() - tx - 6.0);
        p.galley(egui::pos2(tx, ty + 14.0), galley, title_color);
        resp.clicked()
    }

    /// 地図を描き、表示範囲を返す。focus=(中心緯度,中心経度,経度スパン) は
    /// 選択変更時の初期値。ドラッグでパン、ホイールで拡縮。
    fn draw_map_base(&mut self, ui: &mut egui::Ui, rect: egui::Rect,
                     focus: (f64, f64, f64)) -> MapView {
        self.draw_map_base_res(ui, rect, focus, 2048, 248.0)
    }
    /// res は本家 MapType 相当の地図解像度 (1024/2048/4096)。
    fn draw_map_base_res(&mut self, ui: &mut egui::Ui, rect: egui::Rect,
                     focus: (f64, f64, f64), res: u32, right_inset: f32) -> MapView {
        if self.map_key != self.selected {
            self.map_key = self.selected;
            self.map_center = (focus.0, focus.1);
            self.map_span = focus.2;
            self.map_home = focus;
            if let Some(z) = self.demo_map_zoom.take() {
                self.map_span = (self.map_span * z).clamp(1.5, 29.0);
            }
        }
        let resp = ui.interact(rect, ui.id().with("map"), egui::Sense::drag());
        if resp.dragged() {
            let d = resp.drag_delta();
            let view0 = view_for(rect, self.map_center.0, self.map_center.1, self.map_span);
            self.map_center.1 -= d.x as f64 / rect.width() as f64
                * (view0.lon_max - view0.lon_min);
            let dy_merc = d.y as f64 / rect.height() as f64
                * (merc(view0.lat_max) - merc(view0.lat_min));
            self.map_center.0 = merc_inv(merc(self.map_center.0) + dy_merc);
        }
        if resp.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll.abs() > 0.1 {
                self.map_span = (self.map_span * (1.0 - scroll as f64 * 0.001)).clamp(1.5, 29.0);
            }
        }
        let view = view_for(rect, self.map_center.0, self.map_center.1, self.map_span);
        // 初期表示から動いていたら、右上のリセットボタンを出す (update末尾で描画)
        let moved = (self.map_center.0 - self.map_home.0).abs() > 1e-9
            || (self.map_center.1 - self.map_home.1).abs() > 1e-9
            || (self.map_span - self.map_home.2).abs() > 1e-9;
        self.map_overlay = if moved { Some((rect, right_inset)) } else { None };
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 0.0, egui::Color32::from_rgb(141, 184, 232)); // 海
        if let Some(tex) = self.texture(ui.ctx(), &format!("map{}", res)) {
            p.image(tex.id(), rect, view.uv(), WHITE);
        }
        view
    }
    /// 詳細上部の半透明帯 (高さ40)。items=(見出し, 値)。
    fn detail_band(&self, ui: &mut egui::Ui, rect: egui::Rect,
                   items: &[(&str, String)], right_red: Option<&str>) {
        let band = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 40.0));
        let p = ui.painter_at(band);
        p.rect_filled(band, 0.0, pal().band); // AltMedium (ライト=白半透明/ダーク=黒半透明)
        let mut x = band.left() + 12.0;
        for (caption, value) in items {
            p.text(egui::pos2(x, band.top() + 10.0), egui::Align2::LEFT_CENTER,
                   *caption, font(12.0), pal().dim);
            let galley = p.layout_no_wrap(value.clone(), font(14.0), pal().text);
            let w = galley.size().x;
            p.galley(egui::pos2(x, band.top() + 20.0), galley, pal().text);
            x += w + 16.0;
        }
        if let Some(s) = right_red {
            p.text(egui::pos2(band.right() - 12.0, band.center().y),
                   egui::Align2::RIGHT_CENTER, s,
                   egui::FontId::proportional(15.0), pal().error); // 受信中=ErrorText
        }
    }
    fn map_credit(&self, ui: &mut egui::Ui, rect: egui::Rect) {
        let p = ui.painter_at(rect);
        p.text(egui::pos2(rect.left() + 1.0, rect.bottom() - 1.0),
               egui::Align2::LEFT_BOTTOM,
               "地図：地理院タイル（日本部分）",
               font(9.0), egui::Color32::from_rgb(40, 40, 40));
    }
    /// 右側「詳細」エクスパンダ。本家同様、閉時は右端の細い帯 (＜/詳細)、
    /// 開時は幅240pxのパネル。
    fn detail_panel(&mut self, ui: &mut egui::Ui, rect: egui::Rect,
                    body: impl FnOnce(&mut Self, &mut egui::Ui)) {
        if !self.detail_open {
            // 本家 Expander (ExpandDirection=Left, Margin 0,40,0,0):
            // 右端の細い帯が全高に伸び、上端に ＜ と「詳細」
            let header = egui::Rect::from_min_max(
                egui::pos2(rect.right() - 28.0, rect.top() + 40.0), rect.max);
            let p = ui.painter_at(header);
            p.rect_filled(header, 0.0, pal().panel_alpha);
            p.text(egui::pos2(header.center().x, header.top() + 12.0),
                   egui::Align2::CENTER_CENTER, "＜", font(12.0), pal().text);
            p.text(egui::pos2(header.center().x, header.top() + 30.0),
                   egui::Align2::CENTER_CENTER, "詳細", font(12.0), pal().text);
            if ui.interact(header, ui.id().with("detail_header"),
                           egui::Sense::click()).clicked() {
                self.detail_open = true;
            }
            return;
        }
        let header = egui::Rect::from_min_size(
            egui::pos2(rect.right() - 240.0, rect.top() + 40.0), egui::vec2(240.0, 30.0));
        let p = ui.painter_at(header);
        p.rect_filled(header, 0.0, pal().panel_alpha);
        p.text(egui::pos2(header.left() + 12.0, header.center().y),
               egui::Align2::LEFT_CENTER, "∨ 詳細", font(14.0), pal().text);
        if ui.interact(header, ui.id().with("detail_header"), egui::Sense::click()).clicked() {
            self.detail_open = false;
        }
        let panel = egui::Rect::from_min_max(
            egui::pos2(rect.right() - 240.0, header.bottom()), rect.max);
        ui.painter_at(panel).rect_filled(panel, 0.0, pal().panel_alpha);
        let mut child = ui.new_child(egui::UiBuilder::new()
            .max_rect(panel.shrink2(egui::vec2(12.0, 8.0)))
            .layout(egui::Layout::top_down(egui::Align::LEFT)));
        body(self, &mut child);
    }
}

impl App {
    fn information_page(&mut self, ui: &mut egui::Ui) {
        let rect = ui.max_rect();
        ui.painter().rect_filled(rect, 0.0, pal().bg);
        let Some(event) = self.selected.and_then(|i| self.events.get(i)).cloned() else {
            ui.centered_and_justified(|ui| {
                ui.label(egui::RichText::new("読み込み中...").size(16.0).color(pal().dim));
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
                self.detail_band(ui, rect,
                    &[("受信日時", fmt_detail_time(event.received_at()))], None);
                let mut child = ui.new_child(egui::UiBuilder::new()
                    .max_rect(rect.shrink2(egui::vec2(16.0, 56.0)))
                    .layout(egui::Layout::top_down(egui::Align::LEFT)));
                child.label(rich(event.title(), 16.0));
            }
        }
    }

    fn earthquake_detail(&mut self, ui: &mut egui::Ui, rect: egui::Rect, e: &EpspEvent) {
        let EpspEvent::Earthquake { occurred_time, max_scale, tsunami_type, destination,
            depth, magnitude, latitude, longitude, points, comments, .. } = e else { return };
        let (destination, depth, magnitude, occurred_time) =
            (destination.clone(), depth.clone(), magnitude.clone(), occurred_time.clone());
        let (lat, lon) = (latitude.unwrap_or(37.5), longitude.unwrap_or(138.5));
        let points = points.clone();
        let comments = comments.clone();
        // 本家 EPSPQuakeView.TsunamiText
        let tsunami = match tsunami_type {
            0 => "心配はありません", 1 => "津波予報 発表中",
            2 => "有無を調査中", _ => "不明",
        }.to_string();
        // トリム: 震源+観測点の範囲 (本家 MapDrawer.Trim)
        let (mut la0, mut la1, mut lo0, mut lo1) = (lat, lat, lon, lon);
        for pt in &points {
            if let Some((plat, plon)) = self.stations.get(&pt.name)
                .or_else(|| self.areas.get(&pt.name)).copied() {
                la0 = la0.min(plat); la1 = la1.max(plat);
                lo0 = lo0.min(plon); lo1 = lo1.max(plon);
            }
        }
        let (clat, clon, span) = trim_focus(rect, la0, la1, lo0, lo1, 3.4);
        let view = self.draw_map_base_res(ui, rect, (clat, clon + span * 0.08, span), 4096,
            if self.detail_open { 248.0 } else { 36.0 });
        let p = ui.painter_at(rect);
        // 観測点: 本家震度アイコン (scale_*.png そのまま)。
        // 本家 ObservationPointsDrawer: 4096画像上で観測点16px・
        // 区域24px、黒い下地を+2px、震度の小さい順に描画。
        // 表示サイズは地図の表示倍率で換算する。
        let px = rect.width() as f64 / (span / 29.0 * 4096.0);
        let mut sorted: Vec<&ObservationPoint> = points.iter().collect();
        sorted.sort_by_key(|pt| scale_value(&pt.scale).unwrap_or(0));
        for pt in sorted {
            let is_area = self.areas.contains_key(&pt.name);
            let coord = self.stations.get(&pt.name)
                .or_else(|| self.stations.get(&format!("{}{}", pt.prefecture, pt.name)))
                .or_else(|| self.areas.get(&pt.name)).copied()
                .or_else(|| self.stations.iter()
                    .filter(|(k, _)| k.starts_with(&pt.name))
                    .min_by_key(|(k, _)| k.len()).map(|(_, v)| *v));
            if let Some((plat, plon)) = coord {
                let pos = view.pos(rect, plat, plon);
                if let Some(tex) = self.texture(ui.ctx(), &format!("scale_{}", pt.scale)) {
                    let size = ((if is_area { 24.0 } else { 16.0 }) * px) as f32;
                    let border = (2.0 * px) as f32;
                    p.rect_filled(egui::Rect::from_center_size(
                        pos, egui::vec2(size + border, size + border)),
                        0.0, egui::Color32::BLACK);
                    let r = egui::Rect::from_center_size(pos, egui::vec2(size, size));
                    p.image(tex.id(), r, egui::Rect::from_min_max(
                        egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), WHITE);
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
            let stroke = egui::Stroke::new((2.0 * px) as f32,
                egui::Color32::from_rgb(255, 0, 0));
            p.line_segment([pos + egui::vec2(-s, -s), pos + egui::vec2(s, s)], stroke);
            p.line_segment([pos + egui::vec2(-s, s), pos + egui::vec2(s, -s)], stroke);
        }
        self.detail_band(ui, rect, &[
            ("日時", occurred_time),
            ("震源", destination),
            ("深さ", if depth.chars().all(|c| c.is_ascii_digit()) {
                format!("{}km", depth) } else { depth }),
            ("M", magnitude),
            ("津波", tsunami),
        ], None);
        // 左下凡例: 本家 quake_note.png (幅40、左8・下16)
        if let Some(tex) = self.texture(ui.ctx(), "quake_note") {
            let legend = egui::Rect::from_min_size(
                egui::pos2(rect.left() + 8.0, rect.bottom() - 16.0 - 97.0),
                egui::vec2(40.0, 97.0));
            ui.painter_at(legend).image(tex.id(), legend,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                WHITE);
        }
        let _ = max_scale;
        self.map_credit(ui, rect);
        // 右「詳細」: 各地の震度
        self.detail_panel(ui, rect, |app, ui| {
            ui.label(rich("各地の震度", 16.0));
            ui.add_space(4.0);
            egui::ScrollArea::vertical().id_salt("points").show(ui, |ui| {
                // 県ごとにまとめ、最大震度の降順
                let mut prefs: Vec<(String, i32, Vec<&ObservationPoint>)> = Vec::new();
                for pt in &points {
                    let v = scale_value(&pt.scale).unwrap_or(0);
                    if let Some(g) = prefs.iter_mut().find(|g| g.0 == pt.prefecture) {
                        g.1 = g.1.max(v); g.2.push(pt);
                    } else { prefs.push((pt.prefecture.clone(), v, vec![pt])); }
                }
                prefs.sort_by(|a, b| b.1.cmp(&a.1));
                for (pref, _, pts) in &prefs {
                    ui.label(egui::RichText::new(pref).size(16.0).strong().color(pal().text));
                    let mut sorted: Vec<&&ObservationPoint> = pts.iter().collect();
                    sorted.sort_by_key(|pt| std::cmp::Reverse(
                        scale_value(&pt.scale).unwrap_or(0)));
                    for pt in sorted {
                        ui.horizontal(|ui| {
                            if let Some(tex) = app.texture(ui.ctx(), &format!("scale_{}", pt.scale)) {
                                ui.image(egui::load::SizedTexture::new(tex.id(), egui::vec2(18.0, 18.0)));
                            }
                            ui.label(rich(pt.name.clone(), 14.0));
                        });
                    }
                    ui.add_space(6.0);
                }
                if points.is_empty() { ui.label(rich("観測点情報はありません", 14.0)); }
                for c in &comments {
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new(c).size(12.0).color(pal().dim));
                }
            });
        });
    }

    fn userquake_detail(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        let agg = self.userquake_aggregation();
        // フォーカスは報告地域の重心
        let (mut clat, mut clon, mut n) = (0.0, 0.0, 0.0);
        for (code, count, _) in &agg.area_counts {
            if let Some(a) = self.area_pos(code) {
                clat += a.lat * *count as f64; clon += a.lon * *count as f64;
                n += *count as f64;
            }
        }
        let _ = (clat, clon, n);
        // トリム: 報告地域の代表点範囲 (本家 UserquakeDrawer.CalcDrawLTRB+Trim)
        let (mut la0, mut la1, mut lo0, mut lo1) =
            (90.0f64, -90.0f64, 180.0f64, -180.0f64);
        for (code, _, _) in &agg.area_counts {
            if let Some(a) = self.area_pos(code) {
                la0 = la0.min(a.lat); la1 = la1.max(a.lat);
                lo0 = lo0.min(a.lon); lo1 = lo1.max(a.lon);
            }
        }
        let focus = if la1 > la0 {
            let (a, b, span) = trim_focus(rect, la0, la1, lo0, lo1, 6.8);
            (a, b + span * 0.10, span) // 右パネル分だけ東へ寄せる
        } else { (37.5, 138.5, 14.0) };
        let view = self.draw_map_base(ui, rect, focus);
        let p = ui.painter_at(rect);
        let norm = confidence_norm_factor(&agg.area_counts);
        // 地域ポリゴンを信頼度で橙色に塗る (本家 UserquakeDrawer)
        let mut by_conf: Vec<_> = agg.area_counts.iter().collect();
        by_conf.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));
        for (code, _count, conf) in &by_conf {
            if let Some(codes) = self.uq_polygon_codes.get(code.as_str()).cloned() {
                // 本家 UserquakeDrawer: ConvConfidenceColor(正規化値).WithAlpha(0.95)、
                // 輪郭は Gray alpha0.5
                let c = confidence_orange(conf * norm);
                self.fill_polygons(&p, rect, &view, &codes,
                    egui::Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 242),
                    egui::Color32::from_rgba_unmultiplied(128, 128, 128, 128));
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
                let size = (24.0 * rect.width() as f64 / (span / 29.0 * 2048.0))
                    .clamp(14.0, 28.0) as f32;
                if let Some(tex) = self.texture(ui.ctx(),
                        &format!("confidence_{letter}")) {
                    let icon = egui::Rect::from_center_size(pos,
                        egui::vec2(size, size));
                    p.image(tex.id(), icon,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0),
                            egui::pos2(1.0, 1.0)), WHITE);
                }
            }
        }
        let when = if agg.count > 0 {
            format!("{}～{}", fmt_detail_time(agg.first_at),
                    fmt_detail_time(agg.last_at).split('日').nth(1).unwrap_or(""))
        } else { "-".into() };
        self.detail_band(ui, rect, &[
            ("日時", when),
            ("件数", format!("{} 件", agg.count)),
            ("勢い", format!("{:.2}/sec", agg.rate)),
        ], if agg.detecting { Some("受信中") } else { None });
        // 左下凡例: 本家 userquake_note.png (幅40、左8・下16)
        if let Some(tex) = self.texture(ui.ctx(), "userquake_note") {
            let legend = egui::Rect::from_min_size(
                egui::pos2(rect.left() + 8.0, rect.bottom() - 16.0 - 97.0),
                egui::vec2(40.0, 97.0));
            ui.painter_at(legend).image(tex.id(), legend,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                WHITE);
        }
        self.map_credit(ui, rect);
        // 右パネル (幅240、本家は常時表示)
        let panel = egui::Rect::from_min_max(
            egui::pos2(rect.right() - 240.0, rect.top() + 40.0), rect.max);
        ui.painter_at(panel).rect_filled(panel, 0.0, pal().panel_alpha);
        let mut child = ui.new_child(egui::UiBuilder::new()
            .max_rect(panel.shrink2(egui::vec2(12.0, 8.0)))
            .layout(egui::Layout::top_down(egui::Align::LEFT)));
        child.label(rich("各地域の相対的な信頼度", 17.0));
        child.add_space(6.0);
        let desc_h = 64.0;
        let list_h = (child.available_height() - desc_h).max(60.0);
        egui::ScrollArea::vertical().id_salt("uq_areas").max_height(list_h)
            .show(&mut child, |ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                for (code, count, conf) in &agg.area_counts {
                    ui.horizontal(|ui| {
                        // 本家 UserquakeDetail: 幅 = 正規化信頼度 * 80
                        let w = (conf * norm).max(0.0) as f32 * 80.0;
                        let (r, _) = ui.allocate_exact_size(
                            egui::vec2(w, 12.0), egui::Sense::hover());
                        let bar = r;
                        ui.painter_at(r).rect_filled(bar, 0.0,
                            confidence_orange(conf * norm));
                        ui.label(rich(format!("{} ({} 件)",
                            self.area_name(code), count), 13.0));
                    });
                }
                if agg.area_counts.is_empty() {
                    ui.label(rich("直近10分の感知情報はありません", 13.0));
                }
            });
        child.add_space(6.0);
        child.label(egui::RichText::new(
            "右上の「揺れた！」ボタンやスマホ版アプリで発信できる、利用者からの情報です。")
            .size(12.0).color(pal().dim));
    }

    /// 本家 Tsunami.xaml: 全面地図 + 沿岸線をカテゴリ色で描画、
    /// 上部に受信日時、右「詳細」エクスパンダ (初期は閉)、左下に凡例。
    fn tsunami_detail(&mut self, ui: &mut egui::Ui, rect: egui::Rect, e: &EpspEvent) {
        let EpspEvent::Tsunami { received_at, cancelled, regions, .. } = e else { return };
        let (received_at, cancelled, regions) = (*received_at, *cancelled, regions.clone());
        // トリム範囲: 対象沿岸の座標範囲 + 余白 (本家 MapDrawer.Trim)
        let mut bounds: Option<(f64, f64, f64, f64)> = None;
        for (_, name, _) in &regions {
            if let Some(lines) = self.tsunami_lines.get(name) {
                for line in lines { for (lat, lon) in line {
                    let b = bounds.get_or_insert((*lat, *lat, *lon, *lon));
                    b.0 = b.0.min(*lat); b.1 = b.1.max(*lat);
                    b.2 = b.2.min(*lon); b.3 = b.3.max(*lon);
                } }
            }
        }
        // テスト予報区など沿岸線の無い地域を含む場合は本家実機同様に広域表示
        let has_unknown = regions.iter()
            .any(|(_, name, _)| !self.tsunami_lines.contains_key(name));
        let focus = match bounds {
            Some((la0, la1, lo0, lo1)) if !cancelled && !has_unknown =>
                trim_focus(rect, la0, la1, lo0, lo1, 6.8),
            _ => (37.0, 138.5, 17.0),
        };
        let view = self.draw_map_base_res(ui, rect, focus, 4096,
            if self.detail_open { 248.0 } else { 36.0 }); // ユーザー指示: 津波も高解像度 (本家は1024)
        let p = ui.painter_at(rect);
        // 点滅: 本家 Tsunami.xaml.cs の DispatcherTimer (0.5秒刻み、
        // count%6==0 の0.5秒だけ FrontImage を隠す = 3秒周期で0.5秒非表示)
        let t = ui.ctx().input(|i| i.time);
        let blink_visible = ((t * 2.0) as i64).rem_euclid(6) != 0;
        ui.ctx().request_repaint_after(Duration::from_millis(500));
        // 沿岸線描画 (本家 TsunamiAreasDrawer の色・太さ)
        let mut sorted = regions.clone();
        sorted.sort_by_key(|(c, _, _)| if c.contains("大津波") { 0 }
            else if c.contains("警報") { 1 } else { 2 });
        for (cat, name, _) in if blink_visible { &sorted[..] } else { &[][..] } {
            // 本家 TsunamiAreasDrawer: pen は大津波12・他6 (1024px画像上)。
            // 表示倍率で換算し、広域表示で塊にならないようにする
            let span = view.lon_max - view.lon_min;
            let scale = (rect.width() as f64 / (span / 29.0 * 1024.0)) as f32;
            let (color, width) = if cat.contains("大津波") {
                (egui::Color32::from_rgb(200, 0, 255), (12.0 * scale).clamp(2.0, 6.0))
            } else if cat.contains("警報") {
                (egui::Color32::from_rgb(255, 40, 0), (6.0 * scale).clamp(1.0, 2.8))
            } else {
                (egui::Color32::from_rgb(250, 245, 0), (6.0 * scale).clamp(1.0, 2.8))
            };
            if let Some(lines) = self.tsunami_lines.get(name).cloned() {
                for line in lines {
                    let pts: Vec<egui::Pos2> = line.iter()
                        .map(|(lat, lon)| view.pos(rect, *lat, *lon)).collect();
                    if pts.len() >= 2 {
                        p.add(egui::Shape::line(pts,
                            egui::Stroke::new(width, color)));
                    }
                }
            }
        }
        // 受信日時 (本家 DetailTime = dd日HH時mm分ss秒、左上のみ背景付き)
        let (_, _, d, h, mi, sec) = jst_parts(received_at);
        let band = egui::Rect::from_min_size(rect.min, egui::vec2(170.0, 40.0));
        let bp = ui.painter_at(band);
        bp.rect_filled(band, 0.0, pal().band);
        bp.text(egui::pos2(band.left() + 8.0, band.top() + 10.0),
                egui::Align2::LEFT_CENTER, "受信日時", font(12.0), pal().dim);
        bp.text(egui::pos2(band.left() + 8.0, band.top() + 28.0),
                egui::Align2::LEFT_CENTER,
                format!("{}日{}時{:02}分{:02}秒", d, h, mi, sec),
                egui::FontId::proportional(14.0), pal().text);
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
                    egui::vec2(96.0, h));
                ui.painter_at(legend).image(tex.id(), legend,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0),
                                             egui::pos2(1.0, 1.0)), WHITE);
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

    /// ポリゴン群を塗る。codes は区域コード列。
    fn fill_polygons(&self, p: &egui::Painter, rect: egui::Rect, view: &MapView,
                     codes: &[String], fill: egui::Color32, stroke: egui::Color32) {
        for code in codes {
            if let Some(rings) = self.polygons.get(code) {
                for ring in rings {
                    let pts: Vec<egui::Pos2> = ring.iter()
                        .map(|(lat, lon)| view.pos(rect, *lat, *lon)).collect();
                    if pts.len() >= 3 {
                        // 本家 EEWDrawer: DarkOrange輪郭 + Orange塗り (alpha .95)
                        // 凹ポリゴン対応のため耳切り法で三角形分割する
                        let mut mesh = egui::Mesh::default();
                        for tri in triangulate(&pts) {
                            let base = mesh.vertices.len() as u32;
                            for v in tri {
                                mesh.vertices.push(egui::epaint::Vertex {
                                    pos: v, uv: egui::Pos2::ZERO, color: fill });
                            }
                            mesh.indices.extend([base, base + 1, base + 2]);
                        }
                        p.add(egui::Shape::mesh(mesh));
                        let mut closed = pts.clone();
                        if let Some(first) = pts.first() { closed.push(*first); }
                        p.add(egui::Shape::line(closed,
                            egui::Stroke::new(2.0_f32, stroke)));
                    }
                }
            }
        }
    }
    fn polygon_bounds(&self, codes: &[String]) -> Option<(f64, f64, f64, f64)> {
        let (mut la0, mut la1, mut lo0, mut lo1) = (90.0f64, -90.0f64, 180.0f64, -180.0f64);
        let mut any = false;
        for code in codes {
            if let Some(rings) = self.polygons.get(code) {
                for ring in rings { for (lat, lon) in ring {
                    any = true;
                    la0 = la0.min(*lat); la1 = la1.max(*lat);
                    lo0 = lo0.min(*lon); lo1 = lo1.max(*lon);
                } }
            }
        }
        if any { Some((la0, la1, lo0, lo1)) } else { None }
    }

    /// 本家 EEW.xaml / EEWCancelled.xaml。
    /// ダークテーマ: 地図は白陸地・青海のまま、右パネルは黒背景・白文字。
    /// ライトテーマでは右パネルも白背景 (SystemControlPageBackgroundAlt*)。
    fn eew_detail(&mut self, ui: &mut egui::Ui, rect: egui::Rect, e: &EpspEvent) {
        let EpspEvent::Eew { received_at, received_ms, is_test, cancelled,
                             follow_up, hypocenter_code, area_codes, .. } = e
            else { return };
        let (received_at, received_ms, is_test, cancelled, follow_up) =
            (*received_at, *received_ms, *is_test, *cancelled, *follow_up);
        let (hypocenter_code, area_codes) = (*hypocenter_code, area_codes.clone());
        // 上部40px帯: 受信日時 (本家 DetailTime = dd日HH時mm分ss秒fff)
        let (_, _, d, h, mi, sec) = jst_parts(received_at);
        let band = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 40.0));
        let bp = ui.painter_at(band);
        bp.rect_filled(band, 0.0, pal().band);
        bp.text(egui::pos2(band.left() + 8.0, band.top() + 10.0),
                egui::Align2::LEFT_CENTER, "受信日時", font(12.0), pal().dim);
        bp.text(egui::pos2(band.left() + 8.0, band.top() + 28.0),
                egui::Align2::LEFT_CENTER,
                format!("{}日{}時{:02}分{:02}秒{:03}", d, h, mi, sec, received_ms),
                egui::FontId::proportional(14.0), pal().text);
        let body = egui::Rect::from_min_max(
            egui::pos2(rect.left(), band.bottom()), rect.max);
        // 左半分: 地図 + 対象県の橙塗り分け (本家 EEWDrawer + Trim)
        let map_rect = egui::Rect::from_min_size(body.min,
            egui::vec2(body.width() / 2.0, body.height()));
        let codes: Vec<String> = area_codes.iter()
            .filter_map(|c| self.eew_prefs.get(&c.to_string()).cloned())
            .flatten().collect();
        let focus = match self.polygon_bounds(&codes) {
            Some((la0, la1, lo0, lo1)) =>
                trim_focus(map_rect, la0, la1, lo0, lo1, 3.4),
            None => (37.5, 138.5, 14.0),
        };
        let view = self.draw_map_base_res(ui, map_rect, focus, 4096, 8.0);
        let p = ui.painter_at(map_rect);
        if !cancelled {
            self.fill_polygons(&p, map_rect, &view, &codes,
                egui::Color32::from_rgba_unmultiplied(255, 165, 0, 242),
                egui::Color32::from_rgba_unmultiplied(255, 140, 0, 204));
        } else {
            // 取消: 地図全体に黒50% (EEWCancelled.xaml)
            p.rect_filled(map_rect, 0.0,
                egui::Color32::from_rgba_unmultiplied(0, 0, 0, 128));
        }
        self.map_credit(ui, map_rect);
        // 右半分: テキストパネル
        let panel = egui::Rect::from_min_max(
            egui::pos2(body.center().x, body.top()), body.max);
        ui.painter_at(panel).rect_filled(panel, 0.0, pal().panel_alpha);
        let mut child = ui.new_child(egui::UiBuilder::new()
            .max_rect(panel.shrink2(egui::vec2(16.0, 12.0)))
            .layout(egui::Layout::top_down(egui::Align::LEFT)));
        if cancelled {
            child.vertical_centered(|ui| {
                ui.label(egui::RichText::new("緊急地震速報（警報）は\n取り消されました")
                    .size(20.0).strong().color(pal().text));
            });
            child.add_space(12.0);
            child.label(egui::RichText::new(
                "落雷など地震以外の現象で発表されたものは、取り消されることがあります。")
                .size(12.0).color(pal().dim));
            return;
        }
        child.vertical_centered(|ui| {
            ui.label(egui::RichText::new("緊急地震速報（警報）")
                .size(22.0).strong().color(egui::Color32::from_rgb(255, 0, 0)));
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
        child.label(egui::RichText::new("強い揺れに警戒：")
            .size(17.0).strong().color(pal().text));
        let names: Vec<&str> = area_codes.iter()
            .map(|c| eew_area_name(*c).unwrap_or("（不明）")).collect();
        child.label(rich(if names.is_empty() { "（不明）".into() }
                         else { names.join("　") }, 17.0));
        child.add_space(8.0);
        child.separator();
        child.add_space(12.0);
        child.label(egui::RichText::new(
            "対象地域では、あわてずに、身の安全を確保してください。")
            .size(12.0).color(pal().text));
        child.add_space(4.0);
        child.label(egui::RichText::new(
            "この情報は、緊急地震速報（警報）の内容の一部です。震源名と強い揺れが予想される地域をお伝えします。")
            .size(12.0).color(pal().text));
    }

    /// 本家 EEWTest.xaml (発表検出 950/951)。震源・地域情報は無い。
    fn eew_detection_detail(&mut self, ui: &mut egui::Ui, rect: egui::Rect, e: &EpspEvent) {
        let EpspEvent::EewDetection { received_at, .. } = e else { return };
        let received_at = *received_at;
        let _view = self.draw_map_base_res(ui, rect, (37.5, 138.5, 14.0), 4096, 8.0);
        // 地図を薄く (Opacity 0.3 相当) + 半透明パネル
        ui.painter_at(rect).rect_filled(rect, 0.0,
            egui::Color32::from_rgba_unmultiplied(0, 0, 0, 178));
        let mut child = ui.new_child(egui::UiBuilder::new()
            .max_rect(rect.shrink2(egui::vec2(16.0, 12.0)))
            .layout(egui::Layout::top_down(egui::Align::LEFT)));
        let (_, _, d, h, mi, sec) = jst_parts(received_at);
        child.label(rich(format!("緊急地震速報 発表検出（{}日{}時{:02}分{:02}秒）",
                                 d, h, mi, sec), 20.0));
        child.add_space(16.0);
        if now_unix() - received_at <= 30 {
            // 本家は「揺れに備えよ」を赤/灰で点滅 (0.2秒間隔、30秒)
            let flash = (std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis()).unwrap_or(0) / 200) % 5 == 1;
            child.label(egui::RichText::new("揺れに備えよ").size(48.0).strong()
                .color(if flash { egui::Color32::from_rgb(255, 0, 0) }
                       else { egui::Color32::GRAY }));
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

impl App {
    fn settings_page(&mut self, ui: &mut egui::Ui) {
        let rect = ui.max_rect();
        ui.painter().rect_filled(rect, 0.0, pal().bg);
        // 左180pxナビ
        let nav = egui::Rect::from_min_size(rect.min, egui::vec2(180.0, rect.height()));
        // 本家 NavigationView 左ペイン: ライト #E6E6E6 / ダーク #1F1F1F
        ui.painter_at(nav).rect_filled(nav, 0.0, pal().settings_nav);
        let mut nav_ui = ui.new_child(egui::UiBuilder::new().max_rect(nav)
            .layout(egui::Layout::top_down(egui::Align::LEFT)));
        nav_ui.add_space(12.0);
        nav_ui.horizontal(|ui| { ui.add_space(12.0); ui.label(rich("設定", 20.0)); });
        nav_ui.add_space(8.0);
        for (section, label) in [(SettingSection::Boot, "起動"),
                                 (SettingSection::Connection, "接続"),
                                 (SettingSection::Shake, "「揺れた！」"),
                                 (SettingSection::Notification, "表示・通知")] {
            let (r, resp) = nav_ui.allocate_exact_size(
                egui::vec2(180.0, 40.0), egui::Sense::click());
            let p = nav_ui.painter_at(r);
            if self.setting_section == section {
                p.rect_filled(r, 0.0, pal().settings_select);
                p.rect_filled(egui::Rect::from_min_size(
                    egui::pos2(r.left(), r.top() + 8.0), egui::vec2(3.0, 24.0)),
                              0.0, pal().accent);
            }
            // 本家アイコン (SetLockScreen/地球/人/吹き出し) の線画代替
            let icon_kind = match section {
                SettingSection::Boot => 3, SettingSection::Connection => 2,
                SettingSection::Shake => 4, SettingSection::Notification => 5,
            };
            draw_nav_icon(&p, egui::pos2(r.left() + 24.0, r.center().y),
                          icon_kind, pal().text);
            p.text(egui::pos2(r.left() + 44.0, r.center().y),
                   egui::Align2::LEFT_CENTER, label, font(14.0), pal().text);
            if resp.clicked() { self.setting_section = section; }
        }
        // 右セクション
        let body = egui::Rect::from_min_max(
            egui::pos2(rect.left() + 180.0, rect.top()), rect.max);
        let mut child = ui.new_child(egui::UiBuilder::new()
            .max_rect(body.shrink2(egui::vec2(16.0, 16.0)))
            .layout(egui::Layout::top_down(egui::Align::LEFT)));
        egui::ScrollArea::vertical().id_salt("settings").show(&mut child, |ui| {
            match self.setting_section {
                SettingSection::Boot => self.settings_boot(ui),
                SettingSection::Connection => self.settings_connection(ui),
                SettingSection::Shake => self.settings_shake(ui),
                SettingSection::Notification => self.settings_notification(ui),
            }
            ui.add_space(16.0);
            if ui.button(rich("保存 (地域・ポートは再起動後に反映。以下はRust版追加項目)", 13.0)).clicked() {
                self.settings.notify_earthquake = self.notif_enabled[0];
                self.settings.notify_userquake = self.notif_enabled[1];
                self.settings.notify_tsunami = self.notif_enabled[2];
                self.settings.notify_eew = self.notif_enabled[3];
                match self.settings.save() {
                    Ok(()) => self.log.push(format!("設定を保存: {}",
                        Settings::path().display())),
                    Err(e) => self.log.push(format!("設定保存失敗: {}", e)),
                }
            }
            ui.label(egui::RichText::new(format!("設定ファイル: {}",
                Settings::path().display())).size(12.0).color(pal().dim));
        });
    }
    fn settings_boot(&mut self, ui: &mut egui::Ui) {
        ui.label(rich("起動", 20.0));
        ui.add_space(12.0);
        // 本家「Windows 起動時に P2P地震情報を開始する」のLinux読み替え
        toggle_row(ui, "ログイン時に P2P地震情報を開始する", &mut self.settings.boot_at_startup);
        ui.label(egui::RichText::new(
            "（本家「Windows 起動時に P2P地震情報を開始する」の読み替え。autostart 登録は未実装）")
            .size(12.0).color(pal().dim));
        toggle_row(ui, "起動時に最小化する", &mut self.settings.minimize_at_boot);
        toggle_row(ui, "自動更新する", &mut self.settings.auto_update);
        ui.label(egui::RichText::new("（自動更新は未実装）").size(12.0).color(pal().dim));
    }
    fn settings_connection(&mut self, ui: &mut egui::Ui) {
        ui.label(rich("接続", 20.0));
        ui.add_space(12.0);
        ui.label(rich("P2Pネットワークの構築には、ポートを開放したピアが必要です。", 14.0));
        ui.add_space(8.0);
        toggle_row(ui, "ポートを開放する", &mut self.settings.port_open);
        ui.add_enabled_ui(self.settings.port_open, |ui| {
            ui.checkbox(&mut self.settings.use_upnp,
                rich("UPnP 機能を使用する", 14.0));
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(rich("ポート番号", 14.0));
            ui.add(egui::DragValue::new(&mut self.settings.port).range(1..=65535));
        });
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(8.0);
        toggle_row(ui, "接続が30分以上途切れたときに、情報を再取得する",
                   &mut self.settings.disconnection_complement);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(rich("最大接続数", 14.0));
            ui.add(egui::DragValue::new(&mut self.settings.max_connections).range(1..=16));
        });
    }
    fn settings_shake(&mut self, ui: &mut egui::Ui) {
        ui.label(rich("「揺れた！」", 20.0));
        ui.add_space(12.0);
        ui.label(rich("あなたの発信地域", 14.0));
        // 本家既定は 900「地域未設定」
        let current = self.area_name(&format!("{:03}", self.settings.area_code));
        let areas = self.userquake_areas.clone();
        egui::ComboBox::from_id_salt("area").selected_text(rich(current, 14.0))
            .width(260.0).height(320.0).show_ui(ui, |ui| {
                // 本家 epsp-area.csv の先頭3件 (未設定/不明/日本以外)
                ui.selectable_value(&mut self.settings.area_code, 900, "地域未設定");
                ui.selectable_value(&mut self.settings.area_code, 901, "地域不明");
                ui.selectable_value(&mut self.settings.area_code, 905, "日本以外");
                for a in &areas {
                    let code: i32 = a.code.parse().unwrap_or(0);
                    ui.selectable_value(&mut self.settings.area_code, code,
                        a.name.clone());
                }
            });
        ui.add_space(12.0);
        ui.label(rich("発信方法", 14.0));
        ui.add_space(4.0);
        let mut always = true;
        ui.add_enabled_ui(false, |ui| {
            ui.checkbox(&mut always, rich("ウィンドウ右上「揺れた！」ボタン", 14.0));
        });
        ui.checkbox(&mut self.settings.send_middle_double_click,
            rich("トレイアイコン 中ダブルクリック", 14.0));
        ui.checkbox(&mut self.settings.send_right_double_click,
            rich("トレイアイコン 右ダブルクリック", 14.0));
        ui.add_space(8.0);
        ui.label(egui::RichText::new(
            "鍵が割り当てられていない場合、「揺れた！」は送信できません。")
            .size(12.0).color(pal().dim));
    }
    fn settings_notification(&mut self, ui: &mut egui::Ui) {
        let snapshot = self.settings.clone();
        // 本家 Setting.xaml: SimpleStackPanel Spacing=16 Margin=16 MaxWidth=640。
        // 余白16は呼び出し側で確保済み。ここでは最大幅と間隔を合わせる。
        ui.set_max_width(640.0);
        ui.label(rich("通知設定", 20.0));
        ui.add_space(16.0);
        ui.label(rich(
            "ウィンドウを表示しているときに通知条件を満たした場合、表示が通知対象の情報に切り替わります。",
            14.0));
        ui.add_space(16.0);
        // 本家Gridは列定義 1.2* + 1*×4 だが、SimpleStackPanel内では
        // ToggleSwitchの希望幅で決まり、実機ではラベル列約128px・各列約123px
        // (合計約620px) でほぼ均等になる。egui Gridの内容依存幅だと
        // 列ごとにばらつくため、実機寸法の固定レイアウトで描く。
        let table_w = ui.available_width().min(620.0);
        let scale = table_w / 620.0;
        let col_w = [128.0 * scale, 123.0 * scale, 123.0 * scale,
                     123.0 * scale, 123.0 * scale];
        // 行高は実機実測: 見出し44 / 有効無効96 (震度コンボ+海外地震含む) /
        // トグル行32 / 読み上げ36 / テスト36
        let row_h = [44.0, 96.0, 32.0, 32.0, 32.0, 36.0, 36.0];
        let total_h: f32 = row_h.iter().sum();
        let (table, _) = ui.allocate_exact_size(
            egui::vec2(table_w, total_h), egui::Sense::hover());
        let cell = |col: usize, row: usize| {
            let x = table.left() + col_w[..col].iter().sum::<f32>();
            let y = table.top() + row_h[..row].iter().sum::<f32>();
            egui::Rect::from_min_size(egui::pos2(x, y),
                                      egui::vec2(col_w[col], row_h[row]))
        };
        // セル内子UI (本家TextBlock Margin=4 相当の左上余白付き)
        macro_rules! cell_ui {
            ($col:expr, $row:expr) => {
                ui.new_child(egui::UiBuilder::new()
                    .max_rect(cell($col, $row)
                        .shrink2(egui::vec2(4.0, 4.0)))
                    .layout(egui::Layout::top_down(egui::Align::LEFT)))
            };
        }
        macro_rules! cell_ui_flush {
            ($col:expr, $row:expr) => {
                ui.new_child(egui::UiBuilder::new()
                    .max_rect(cell($col, $row))
                    .layout(egui::Layout::top_down(egui::Align::LEFT)))
            };
        }
        let cols = ["地震情報", "地震感知情報", "津波予報", "緊急地震速報\n（警報）"];
        for (i, c) in cols.iter().enumerate() {
            cell_ui!(i + 1, 0).add(egui::Label::new(rich(*c, 14.0))
                .wrap_mode(egui::TextWrapMode::Extend));
        }
        // 有効無効
        cell_ui!(0, 1).add(egui::Label::new(rich("有効無効", 14.0))
        .wrap_mode(egui::TextWrapMode::Extend));
        {
            // 地震情報: 有効 + 震度下限 + 海外地震
            let mut c = cell_ui_flush!(1, 1);
            c.spacing_mut().item_spacing.y = 6.0;
            toggle_onoff(&mut c, &mut self.notif_enabled[0]);
            let combo_w = (115.0 * scale).min(col_w[1]);
            let eq_enabled = self.notif_enabled[0];
            c.add_enabled_ui(eq_enabled, |ui| {
                egui::ComboBox::from_id_salt("min_scale")
                    .width(combo_w)
                    .selected_text(rich(format!("震度 {} 以上",
                        scale_label(&self.settings.notify_min_scale.to_string())), 14.0))
                    .show_ui(ui, |ui| {
                        for v in [10, 20, 30, 40, 45, 50, 55, 60, 70] {
                            ui.selectable_value(&mut self.settings.notify_min_scale, v,
                                format!("震度 {} 以上", scale_label(&v.to_string())));
                        }
                    });
            });
            // 海外地震も本家通り有効無効に連動
            c.add_enabled_ui(eq_enabled, |ui| {
                ui.checkbox(&mut self.settings.notify_foreign, rich("海外地震", 14.0));
            });
        }
        for col in 1..4 {
            toggle_onoff(&mut cell_ui_flush!(col + 1, 1),
                         &mut self.notif_enabled[col]);
        }
        for (r, (row_label, row)) in [("ウィンドウを表示", 0usize),
                                      ("通知を表示", 1), ("音を鳴らす", 2)]
            .iter().enumerate() {
            cell_ui!(0, r + 2).add(egui::Label::new(rich(*row_label, 14.0))
                .wrap_mode(egui::TextWrapMode::Extend));
            for col in 0..4 {
                let enabled = self.notif_enabled[col];
                let v = match row {
                    0 => &mut self.settings.notif_show[col],
                    1 => &mut self.settings.notif_notice[col],
                    _ => &mut self.settings.notif_sound[col],
                };
                cell_ui_flush!(col + 1, r + 2)
                    .add_enabled_ui(enabled, |ui| { toggle_onoff(ui, v); });
            }
        }
        {
            let mut c = cell_ui!(0, 5);
            c.spacing_mut().item_spacing.y = 0.0;
            c.add(egui::Label::new(rich("音声読み上げ", 14.0))
                .wrap_mode(egui::TextWrapMode::Extend));
            c.add(egui::Label::new(rich("(VOICEVOX 四国めたん)", 12.0))
                .wrap_mode(egui::TextWrapMode::Extend));
        }
        for col in 0..3 { cell_ui!(col + 1, 5).label(rich("-", 14.0)); }
        // 本家既定オン (EEW読み上げ音声を連結再生)
        let enabled = self.notif_enabled[3];
        cell_ui_flush!(4, 5).add_enabled_ui(enabled, |ui| {
            toggle_onoff(ui, &mut self.settings.voice_guidance);
        });
        cell_ui!(0, 6).add(egui::Label::new(rich("テスト表示\n（5秒後）", 14.0))
        .wrap_mode(egui::TextWrapMode::Extend));
        for col in 0..4 {
            if cell_ui_flush!(col + 1, 6)
                .add_sized([48.0, 32.0], egui::Button::new(rich("テスト", 14.0))
                    .wrap_mode(egui::TextWrapMode::Extend))
                .clicked() {
                self.pending_test = Some((Instant::now() + Duration::from_secs(5), col));
                self.log.push("5秒後にテスト表示します".into());
            }
        }
        ui.add_space(16.0);
        ui.separator();
        ui.label(egui::RichText::new("以下はRust版追加項目 (本家に無いもの)")
            .size(12.0).color(pal().dim));
        ui.checkbox(&mut self.settings.notify_eew_test, rich("訓練EEWも通知を表示", 13.0));
        toggle_row(ui, "EEW・津波を緊急通知にする (オフで本家通り全て通常通知)",
                   &mut self.settings.urgent_notifications);
        ui.label(rich("通知音ファイル (空欄は本家同梱の効果音。指定時はそのファイルを再生)", 14.0));
        ui.label(egui::RichText::new(
            "地震情報は震度別 + 海外で指定できます。チェックを外した震度・海外では音を鳴らしません (通知表の「音を鳴らす」もオンの場合)。震度5弱には「5弱以上（推定）」を含みます。")
            .size(12.0).color(pal().dim));
        let field_w = (ui.available_width() - 140.0).clamp(180.0, 460.0);
        ui.label(rich("地震情報", 13.0));
        for (cat, (_, label)) in EARTHQUAKE_SOUND_CATEGORIES.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.add_sized([128.0, 24.0], egui::Checkbox::new(
                    &mut self.settings.earthquake_sound_enabled[cat],
                    rich(*label, 13.0)));
                let enabled = self.settings.earthquake_sound_enabled[cat];
                ui.add_enabled_ui(enabled, |ui| {
                    ui.add_sized([field_w, 24.0], egui::TextEdit::singleline(
                        &mut self.settings.earthquake_sound_files[cat]));
                });
            });
        }
        for (label, field) in [("地震感知情報", &mut self.settings.sound_userquake_file),
                               ("津波予報", &mut self.settings.sound_tsunami_file),
                               ("緊急地震速報", &mut self.settings.sound_eew_file)] {
            ui.horizontal(|ui| {
                ui.add_sized([128.0, 24.0], egui::Label::new(rich(label, 13.0)));
                ui.add_sized([field_w, 24.0], egui::TextEdit::singleline(field));
            });
        }
        ui.add_space(12.0);
        toggle_row(ui, "イベント受信時にタイトルを点滅させる",
                   &mut self.settings.flash_on_event);
        toggle_row(ui, "地図に地域ピア分布を表示", &mut self.settings.show_area_peers);
        ui.horizontal(|ui| {
            ui.label(rich("履歴保存件数", 14.0));
            ui.add(egui::DragValue::new(&mut self.settings.history_max).range(50..=5000));
        });
        // 「有効無効」トグルは保存ボタンを待たず即時反映する。
        // 通知設定の変更はその場で保存する (保存し忘れで効かない事故防止)。
        self.settings.notify_earthquake = self.notif_enabled[0];
        self.settings.notify_userquake = self.notif_enabled[1];
        self.settings.notify_tsunami = self.notif_enabled[2];
        self.settings.notify_eew = self.notif_enabled[3];
        if self.settings != snapshot {
            if let Err(e) = self.settings.save() {
                self.log.push(format!("設定保存失敗: {}", e));
            }
        }
    }

    fn status_page(&mut self, ui: &mut egui::Ui, status: &StatusSnapshot) {
        let rect = ui.max_rect();
        ui.painter().rect_filled(rect, 0.0, pal().bg);
        // 左パネル幅は本家実機 (1600px幅で約660px) の比率に合わせる
        let left_w = (rect.width() * 0.41).clamp(300.0, 660.0);
        // 右: 全日本地図 + ピア分布データ (幅180、本家 Status.xaml)
        let map_rect = egui::Rect::from_min_max(
            egui::pos2(rect.left() + left_w, rect.top()), rect.max);
        // ピア分布 (デモ時はデモ値、実時は受信値)
        let peers: HashMap<String, i32> = if self.demo {
            self.demo_peers.clone()
        } else {
            self.core.as_ref()
                .map(|c| c.state.area_peers.lock().unwrap().clone())
                .unwrap_or_default()
        };
        if map_rect.width() > 80.0 {
            let saved = self.selected;
            if self.map_key != Some(usize::MAX) { self.map_key = None; }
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
                for area in self.userquake_areas.clone() {
                    if let Some(&n) = peers.get(&area.code) {
                        if n > 0 {
                            if let Some(codes) =
                                self.uq_polygon_codes.get(&area.code).cloned() {
                                self.fill_polygons(&p, map_rect, &view, &codes,
                                    egui::Color32::from_rgb(160, 224, 255),
                                    egui::Color32::from_rgba_unmultiplied(0, 0, 0, 64));
                            }
                        }
                    }
                }
                for area in &self.userquake_areas {
                    if let Some(&n) = peers.get(&area.code) {
                        if n > 0 {
                            let pos = view.pos(map_rect, area.lat, area.lon);
                            for d in [egui::vec2(-1.0, 0.0), egui::vec2(1.0, 0.0),
                                      egui::vec2(0.0, -1.0), egui::vec2(0.0, 1.0)] {
                                p.text(pos + d, egui::Align2::CENTER_CENTER,
                                       n.to_string(), font(11.0),
                                       egui::Color32::BLACK);
                            }
                            p.text(pos, egui::Align2::CENTER_CENTER,
                                   n.to_string(), font(11.0), WHITE);
                        }
                    }
                }
            }
            self.map_credit(ui, map_rect);
            let panel = egui::Rect::from_min_max(
                egui::pos2(rect.right() - 180.0, rect.top()), rect.max);
            ui.painter_at(panel).rect_filled(panel, 0.0, pal().panel_alpha);
            let mut child = ui.new_child(egui::UiBuilder::new()
                .max_rect(panel.shrink2(egui::vec2(16.0, 16.0)))
                .layout(egui::Layout::top_down(egui::Align::LEFT)));
            child.label(rich("ピア分布データ", 20.0));
            child.add_space(8.0);
            // 本家 AreapeerText: 地域コード順「地域名: Nピア」
            let mut v: Vec<(&String, &i32)> =
                peers.iter().filter(|(_, n)| **n > 0).collect();
            v.sort_by(|a, b| a.0.cmp(b.0));
            egui::ScrollArea::vertical().id_salt("peers").show(&mut child, |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                for (code, n) in &v {
                    ui.label(rich(format!("{}: {}ピア",
                        self.area_name(code), n), 12.0));
                }
                if v.is_empty() { ui.label(rich("取得中…", 13.0)); }
            });
        }
        // 左: 状態 (Status.xaml の項目・並び)
        let left = egui::Rect::from_min_size(rect.min,
            egui::vec2(left_w.min(rect.width()), rect.height()));
        let mut child = ui.new_child(egui::UiBuilder::new()
            .max_rect(left.shrink2(egui::vec2(16.0, 16.0)))
            .layout(egui::Layout::top_down(egui::Align::LEFT)));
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

/// OSのアプリテーマを推定する (本家は Windows アプリテーマ追従)。
/// gsettings (GNOME color-scheme/gtk-theme) と GTK_THEME を見る。
/// 判定できない場合はライト (本家実機の既定表示)。
fn detect_os_light() -> bool {
    for key in ["color-scheme", "gtk-theme"] {
        if let Ok(out) = std::process::Command::new("gsettings")
            .args(["get", "org.gnome.desktop.interface", key]).output() {
            let v = String::from_utf8_lossy(&out.stdout).to_lowercase();
            if v.contains("dark") { return false; }
            if v.contains("light") || v.contains("prefer-light") { return true; }
        }
    }
    if let Ok(v) = std::env::var("GTK_THEME") {
        if v.to_lowercase().contains("dark") { return false; }
    }
    true
}
/// ModernWPF 相当のカスタム Visuals (egui既定テーマは使わない)
fn apply_theme(ctx: &egui::Context) {
    let mut visuals = if is_light() { egui::Visuals::light() }
                      else { egui::Visuals::dark() };
    visuals.panel_fill = pal().bg;
    visuals.window_fill = pal().panel;
    visuals.extreme_bg_color = pal().bg;
    visuals.faint_bg_color = pal().panel;
    visuals.override_text_color = Some(pal().text);
    visuals.hyperlink_color = pal().link;
    visuals.selection.bg_fill = pal().select;
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, pal().text);
    for w in [&mut visuals.widgets.noninteractive, &mut visuals.widgets.inactive,
              &mut visuals.widgets.hovered, &mut visuals.widgets.active,
              &mut visuals.widgets.open] {
        w.fg_stroke = egui::Stroke::new(1.0_f32, pal().text);
        w.rounding = egui::Rounding::same(4.0);
    }
    visuals.widgets.inactive.bg_fill = pal().widget_bg;
    visuals.widgets.hovered.bg_fill = pal().widget_hover;
    visuals.widgets.active.bg_fill = pal().accent;
    visuals.widgets.noninteractive.bg_fill = pal().panel;
    ctx.set_visuals(visuals);
    let mut style = (*ctx.style()).clone();
    style.text_styles = [
        (egui::TextStyle::Small, font(12.0)),    // Caption
        (egui::TextStyle::Body, font(14.0)),     // Body
        (egui::TextStyle::Button, font(14.0)),
        (egui::TextStyle::Heading, font(20.0)),  // Subtitle
        (egui::TextStyle::Monospace, egui::FontId::monospace(13.0)),
    ].into_iter().collect();
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    // 本家 ListView の細いスクロールバー相当 (常時見える非フローティング)
    style.spacing.scroll.floating = false;
    style.spacing.scroll.bar_width = 5.0;
    style.spacing.scroll.dormant_handle_opacity = 0.30;
    style.spacing.scroll.dormant_background_opacity = 0.0;
    style.spacing.scroll.active_background_opacity = 0.0;
    style.spacing.scroll.active_handle_opacity = 0.8;
    ctx.set_style(style);
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.map_overlay = None;
        self.drain_events(ctx);
        ctx.request_repaint_after(Duration::from_millis(500));
        // スクリーンショット撮影 (--screenshot <path> [--screenshot-delay <秒>])
        if let Some((path, when)) = self.screenshot.clone() {
            if !self.screenshot_requested && Instant::now() >= when {
                self.screenshot_requested = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
            }
            for event in ctx.input(|i| i.events.clone()) {
                if let egui::Event::Screenshot { image, .. } = event {
                    let (w, h) = (image.width() as u32, image.height() as u32);
                    let mut buf = Vec::with_capacity((w * h * 4) as usize);
                    for px in &image.pixels { buf.extend_from_slice(&px.to_array()); }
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
        if let Some(until) = self.flash_until {
            if Instant::now() < until {
                let on = (until - Instant::now()).as_millis() / 500 % 2 == 0;
                if on != self.flash_title_on {
                    self.flash_title_on = on;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Title(
                        if on { "【受信】P2P地震情報".into() } else { "P2P地震情報".into() }));
                }
            } else {
                self.flash_until = None;
                ctx.send_viewport_cmd(egui::ViewportCommand::Title("P2P地震情報".into()));
            }
        }
        let mut status = self.core.as_ref().map(|c| c.status()).unwrap_or_default();
        // 本家 Client_StateChanged: 接続済み遷移時、30分以上途切れていれば
        // 情報を再取得する (DisconnectionComplement 設定時)
        let connected = status.joined && status.connections > 0;
        if connected && !self.was_connected && !self.demo {
            if self.settings.disconnection_complement {
                if let Some(prev) = self.latest_connected {
                    if prev.elapsed() >= Duration::from_secs(30 * 60) {
                        self.start_history_fetch();
                    }
                }
            }
            self.latest_connected = Some(Instant::now());
        }
        self.was_connected = connected;
        if self.demo {
            // デモ撮影用に接続済み表示 (鍵は無しのまま=「揺れた！」無効)
            status.joined = true;
            status.connections = 3;
            status.area_peer_total =
                self.demo_peers.values().sum::<i32>().max(1793);
            status.has_key = false;
            status.port_opened = false;
        }
        egui::TopBottomPanel::top("nav").exact_height(40.0)
            .frame(egui::Frame::none().fill(pal().nav))
            .show(ctx, |ui| self.nav_bar(ui, &status));
        match self.tab {
            Tab::Information => {
                egui::SidePanel::left("info_list").exact_width(180.0)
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
        if let Some((rect, right_inset)) = self.map_overlay {
            let top = if self.tab == Tab::Status { rect.top() + 8.0 }
                      else { rect.top() + 48.0 }; // 詳細帯 (高さ40) の下
            let pos = egui::pos2(rect.right() - right_inset, top);
            egui::Area::new(egui::Id::new("map_reset"))
                .order(egui::Order::Foreground)
                .fixed_pos(pos)
                .pivot(egui::Align2::RIGHT_TOP)
                .show(ctx, |ui| {
                    let btn = egui::Button::new(
                        egui::RichText::new("元の倍率に戻す").size(12.0)
                            .color(pal().text))
                        .fill(pal().panel_alpha)
                        .stroke(egui::Stroke::new(1.0, pal().dim));
                    if ui.add(btn).clicked() {
                        self.map_center = (self.map_home.0, self.map_home.1);
                        self.map_span = self.map_home.2;
                    }
                });
        }
    }
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if !self.demo { save_history(&self.events); }
        if let Some(mut core) = self.core.take() { core.stop(); }
    }
}

/// 日本語フォントをシステムから探して登録 (同梱しない)。
fn setup_japanese_font(ctx: &egui::Context) -> Option<String> {
    let candidates = [
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/opentype/noto/NotoSerifCJK-Regular.ttc",
        "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
        "/usr/share/fonts/opentype/unifont/unifont_jp.otf",
        "/usr/share/fonts/truetype/fonts-japanese-gothic.ttf",
        "/usr/share/fonts/truetype/ipafont-gothic/ipag.ttf",
        "/usr/share/fonts/truetype/takao-gothic/TakaoGothic.ttf",
    ];
    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            let mut fonts = egui::FontDefinitions::default();
            fonts.font_data.insert("jp".to_owned(),
                egui::FontData::from_owned(bytes).into());
            for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                fonts.families.entry(family).or_default().insert(0, "jp".to_owned());
            }
            ctx.set_fonts(fonts);
            eprintln!("[gui] Japanese font: {}", path);
            return Some(path.to_string());
        }
    }
    eprintln!("[gui] WARNING: no Japanese font found. Install fonts-noto-cjk.");
    None
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    let demo = args.iter().any(|a| a == "--demo");
    let arg_value = |name: &str| args.windows(2)
        .find(|w| w[0] == name).map(|w| w[1].clone());
    // --tab information|settings|status (スクリーンショット確認用)
    let start_tab = arg_value("--tab");
    // --demo-select userquake|earthquake|eew
    let demo_select = arg_value("--demo-select");
    let screenshot_path = arg_value("--screenshot");
    // --demo-map-zoom 0.5 (撮影確認用: 初期表示後に一度だけズーム)
    let demo_map_zoom: Option<f64> = arg_value("--demo-map-zoom")
        .and_then(|v| v.parse().ok());
    let screenshot_delay: f64 = arg_value("--screenshot-delay")
        .and_then(|v| v.parse().ok()).unwrap_or(3.0);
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
    eprintln!("[gui] theme: {} ({})", theme_arg,
              if is_light() { "light" } else { "dark" });
    // --window-size 1600x900 (本家撮影との比較用。既定は本家初期値 800x480)
    let (win_w, win_h) = arg_value("--window-size")
        .and_then(|v| {
            let (w, h) = v.split_once('x')?;
            Some((w.parse::<f32>().ok()?, h.parse::<f32>().ok()?))
        }).unwrap_or((800.0, 480.0));
    let setting_section = arg_value("--settings-section");
    // --test-event earthquake|userquake|tsunami|eew (起動2秒後にテスト表示。通知確認用)
    let test_event = arg_value("--test-event");
    // --sandbox [codes] : JSON API v2 サンドボックスのテストデータを流し込む
    // (例: --sandbox 551,552,556)。履歴には残さず、テスト表示バッジ付き。
    let sandbox_codes = if args.iter().any(|a| a == "--sandbox") {
        Some(arg_value("--sandbox").filter(|v| !v.starts_with("--"))
            .unwrap_or_else(|| "551,552,554,556".into()))
    } else { None };
    let sandbox_select: usize = arg_value("--sandbox-select")
        .and_then(|v| v.parse().ok()).unwrap_or(0);
    let minimize = settings.minimize_at_boot && !demo;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([win_w, win_h])
            .with_min_inner_size([480.0, 180.0])
            .with_title("P2P地震情報"),
        ..Default::default()
    };
    eframe::run_native("epsp-peer-gui", options, Box::new(move |cc| {
        setup_japanese_font(&cc.egui_ctx);
        apply_theme(&cc.egui_ctx);
        if minimize {
            cc.egui_ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
        let mut app = App::new(settings, demo);
        app.demo_map_zoom = demo_map_zoom;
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
            if let Some(kind) = test_kind { app.inject_test_event(kind); }
        }
        if let Some(kind) = match test_event.as_deref() {
            Some("earthquake") => Some(0), Some("userquake") => Some(1),
            Some("tsunami") => Some(2), Some("eew") => Some(3), _ => None,
        } {
            app.pending_test = Some((Instant::now() + Duration::from_secs(2), kind));
        }
        // 本家: 起動時に過去記録を一括取得 (デモ/サンドボックス時は除く)
        if !demo && sandbox_codes.is_none() { app.start_history_fetch(); }
        if let Some(codes) = sandbox_codes {
            match epsp_peer_rs::sandbox::fetch_sandbox(&codes, 20) {
                Ok(events) => {
                    eprintln!("[gui] sandbox: {} events ({})", events.len(), codes);
                    app.log.push(format!("サンドボックスから{}件取得", events.len()));
                    // 通知・音声は最新1件のみ (過去分の一斉鳴動を防ぐ)
                    for (i, e) in events.iter().rev().enumerate() {
                        if i == events.len() - 1 { app.maybe_notify(e); }
                        app.events.insert(0, e.clone());
                    }
                    app.selected = Some(sandbox_select.min(app.events.len().saturating_sub(1)));
                    app.tab = Tab::Information;
                }
                Err(msg) => eprintln!("[gui] sandbox error: {}", msg),
            }
        }
        if let Some(path) = screenshot_path {
            app.screenshot = Some((path,
                Instant::now() + Duration::from_secs_f64(screenshot_delay)));
        }
        Ok(Box::new(app))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn history_roundtrip() {
        let e = EpspEvent::Earthquake {
            received_at: 123, valid_signature: true, expired: false,
            occurred_time: "2026/12/24 13:00:00".into(), max_scale: "40".into(),
            tsunami_type: 0, info_type: 1, destination: "千葉県東方沖".into(),
            depth: "60".into(), magnitude: "5.0".into(), is_correction: false,
            latitude: Some(35.5), longitude: Some(140.8), issue_from: "気象庁".into(),
            points: vec![ObservationPoint { prefecture: "千葉県".into(),
                scale: "40".into(), name: "千葉市中央区".into() }],
            comments: vec![], raw: "2026/12/24 13:00:00,40,0,1,千葉県東方沖,60,5.0,0,35.5,140.8,気象庁 / -千葉県,+40,*千葉市中央区".into(),
        };
        let (kind, raw) = event_raw(&e).unwrap();
        match event_from_raw(kind, 123, raw).unwrap() {
            EpspEvent::Earthquake { destination, points, .. } => {
                assert_eq!(destination, "千葉県東方沖");
                assert_eq!(points.len(), 1);
            }
            _ => panic!("unexpected"),
        }
        assert_eq!(unescape(&escape("a\tb\nc\\d")), "a\tb\nc\\d");
    }
    #[test]
    fn notice_allowed_respects_toggles() {
        let mut s = Settings::default();
        // 本家既定: 有効オン・「通知を表示」オフ => OS通知は出ない
        for col in 0..4 { assert!(!notice_allowed(&s, col)); }
        s.notif_notice = [true; 4];
        for col in 0..4 { assert!(notice_allowed(&s, col)); }
        // 訓練EEWのOS通知だけ既定オフ。通常EEW通知と表示・音・読み上げは残る
        assert!(eew_notice_allowed(&s, false));
        assert!(!eew_notice_allowed(&s, true));
        assert!(s.notif_show[3] && s.notif_sound[3] && s.voice_guidance);
        s.notify_eew_test = true;
        assert!(eew_notice_allowed(&s, true));
        // 「有効無効」オフの種別は「通知を表示」オンでも出ない
        s.notify_earthquake = false; s.notify_eew = false;
        assert!(!notice_allowed(&s, 0));
        assert!(notice_allowed(&s, 1));
        assert!(notice_allowed(&s, 2));
        assert!(!notice_allowed(&s, 3));
    }
    #[test]
    fn aggregate_counts() {
        let now = 10000;
        let list: Vec<(i64, String)> = (0..6)
            .map(|i| (now - i * 5, "350".to_string())).collect();
        let mut peers = HashMap::new();
        peers.insert("350".to_string(), 20);
        peers.insert("360".to_string(), 1000);
        let agg = aggregate(&list, &peers, now);
        assert_eq!(agg.count, 6);
        assert!(agg.detecting);
        assert_eq!(agg.area_counts[0].0, "350");
        assert!(agg.confidence > 0.0);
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
        let name = |c: &str| match c { "250" => "東京".to_string(),
            "900" => "地域未設定".to_string(), _ => String::new() };
        let eew = EpspEvent::Eew { received_at: 0, received_ms: 0,
            valid_signature: false, expired: false, is_test: false,
            cancelled: false, follow_up: false, hypocenter_code: Some(763),
            area_codes: vec![174, 175, -1], raw: "test".into() };
        let (t, b) = notification_text_with(&eew, &name, None);
        assert_eq!(t, "緊急地震速報（警報）");
        assert_eq!(b, "震源: 千葉県\n強い揺れに警戒: 千葉 東京 （不明）");
        let tsunami = EpspEvent::Tsunami { received_at: 0, valid_signature: false,
            expired: false, cancelled: false, raw: String::new(),
            regions: vec![("津波注意報".into(), "東京湾内湾".into(), false),
                          ("津波注意報".into(), "テスト予報区".into(), false)] };
        let (t, b) = notification_text_with(&tsunami, &name, None);
        assert_eq!(t, "津波予報");
        assert_eq!(b, "津波注意報: 東京湾内湾、テスト予報区");
        let uq = EpspEvent::Userquake { received_at: 0, valid_signature: false,
            expired: false, area_code: "250".into(), duplicate: false,
            raw: String::new() };
        let (t, b) = notification_text_with(&uq, &name, None);
        assert_eq!(t, "「揺れた！」報告（地震感知情報）");
        assert_eq!(b, "主な地域: 東京");
    }
}
