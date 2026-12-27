use super::*;

// 地図画像: 公式Map同梱 japan-gsi (地理院タイル CC BY 4.0互換 /
// GSHHG+GMT LGPL v3)。範囲 左上47N,121E 右下23N,150E メルカトル。
// 本家と同じく画面ごとに解像度を使い分ける (地震・EEW=4096、
// 感知=2048、状態=1024。津波は本家1024だがユーザー指示で4096)。2048を拡大表示すると県境・地名が
// 消えてのっぺりするため、地震・EEWは4096が必須。
pub(crate) const MAP_PNG_1024: &[u8] = include_bytes!("../../../assets/japan-gsi_1024.png");
pub(crate) const MAP_PNG_2048: &[u8] = include_bytes!("../../../assets/japan-gsi_2048.png");
pub(crate) const MAP_PNG_4096: &[u8] = include_bytes!("../../../assets/japan-gsi_4096.png");
pub(crate) const USERQUAKE_CSV: &str = include_str!("../../../assets/UserquakeAreas.csv");
pub(crate) const USERQUAKE_POSITIONS_CSV: &str =
    include_str!("../../../assets/UserquakeAreaPositions.csv");
pub(crate) const STATIONS_CSV: &str = include_str!("../../../assets/Stations.csv");
pub(crate) const AREAS_CSV: &str = include_str!("../../../assets/Areas.csv");
// 県・区域ポリゴン: 本家 Map/Resources/Points/earthquake.json + userquake.json
// (気象庁公開情報 CC BY 4.0) を描画用テキストに変換したもの。
pub(crate) const AREA_POLYGONS: &str = include_str!("../../../assets/area_polygons.txt");
pub(crate) const EEW_PREFS_CSV: &str =
    include_str!("../../../assets/EEWPrefs2EarthquakeAreaCodes.csv");
pub(crate) const TSUNAMI_LINES: &str = include_str!("../../../assets/tsunami_lines.txt");
pub(crate) const UQ_AREAS_CSV: &str =
    include_str!("../../../assets/UserquakeAreas2EarthquakeAreaCodes.csv");

/// EEW震源名 (本家 Map.Model.EEWConverter.code2Hypocenter)
pub(crate) fn eew_hypocenter_name(code: i32) -> Option<&'static str> {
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
pub(crate) fn eew_area_name(code: i32) -> Option<&'static str> {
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
pub(crate) fn parse_polygons() -> HashMap<String, Vec<Vec<(f64, f64)>>> {
    let mut map: HashMap<String, Vec<Vec<(f64, f64)>>> = HashMap::new();
    for line in AREA_POLYGONS.lines() {
        let Some((code, pts)) = line.split_once('\t') else {
            continue;
        };
        let ring: Vec<(f64, f64)> = pts
            .split(';')
            .filter_map(|pt| {
                let (lon, lat) = pt.split_once(',')?;
                Some((lat.parse().ok()?, lon.parse().ok()?))
            })
            .collect();
        if ring.len() >= 3 {
            map.entry(code.to_string()).or_default().push(ring);
        }
    }
    map
}
pub(crate) fn parse_tsunami_lines() -> HashMap<String, Vec<Vec<(f64, f64)>>> {
    let mut map: HashMap<String, Vec<Vec<(f64, f64)>>> = HashMap::new();
    for line in TSUNAMI_LINES.lines() {
        let Some((name, pts)) = line.split_once('\t') else {
            continue;
        };
        let ring: Vec<(f64, f64)> = pts
            .split(';')
            .filter_map(|pt| {
                let (lon, lat) = pt.split_once(',')?;
                Some((lat.parse().ok()?, lon.parse().ok()?))
            })
            .collect();
        if ring.len() >= 2 {
            map.entry(name.to_string()).or_default().push(ring);
        }
    }
    map
}
/// 対応表CSV (先頭コード -> 区域コード列)
pub(crate) fn parse_code_map(csv: &str) -> HashMap<String, Vec<String>> {
    csv.lines()
        .skip(1)
        .filter_map(|l| {
            let f: Vec<&str> = l
                .trim_start_matches('\u{feff}')
                .trim()
                .split(',')
                .filter(|x| !x.is_empty())
                .collect();
            if f.len() < 2 {
                return None;
            }
            Some((
                f[0].to_string(),
                f[1..].iter().map(|x| x.to_string()).collect(),
            ))
        })
        .collect()
}

// 本家アイコン (MIT)。震度アイコンは scale_10〜scale_70。
macro_rules! icon_bytes {
    ($name:literal) => {
        include_bytes!(concat!("../../../assets/icons/", $name))
    };
}
pub(crate) fn icon_png(name: &str) -> Option<&'static [u8]> {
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
#[derive(Clone)]
pub(crate) struct AreaPos {
    pub(crate) code: String,
    pub(crate) name: String,
    pub(crate) lat: f64,
    pub(crate) lon: f64,
}

pub(crate) fn parse_userquake_areas() -> Vec<AreaPos> {
    USERQUAKE_CSV
        .lines()
        .skip(1)
        .filter_map(|l| {
            let f: Vec<&str> = l.trim_start_matches('\u{feff}').split(',').collect();
            if f.len() < 6 {
                return None;
            }
            Some(AreaPos {
                code: f[0].to_string(),
                name: f[3].to_string(),
                lat: f[4].parse().ok()?,
                lon: f[5].parse().ok()?,
            })
        })
        .collect()
}
pub(crate) fn parse_userquake_positions() -> HashMap<String, (i32, i32)> {
    USERQUAKE_POSITIONS_CSV
        .lines()
        .skip(1)
        .filter_map(|l| {
            let f: Vec<&str> = l.split(',').collect();
            if f.len() != 3 {
                return None;
            }
            Some((f[0].to_string(), (f[1].parse().ok()?, f[2].parse().ok()?)))
        })
        .collect()
}
pub(crate) fn parse_stations() -> HashMap<String, (f64, f64)> {
    let mut map = HashMap::new();
    for l in STATIONS_CSV.lines() {
        let f: Vec<&str> = l.trim_start_matches('\u{feff}').split(',').collect();
        if f.len() >= 4 {
            if let (Ok(lat), Ok(lon)) =
                (f[f.len() - 3].parse::<f64>(), f[f.len() - 2].parse::<f64>())
            {
                map.insert(f[1].to_string(), (lat, lon));
                map.insert(format!("{}{}", f[0], f[1]), (lat, lon));
            }
        }
    }
    map
}
pub(crate) fn parse_areas() -> HashMap<String, (f64, f64)> {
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
