//! JSON API v2 の /history 変換。本家 WpfClient Program.ReadHistories 相当の
//! 起動時過去記録取得 (api.p2pquake.net) と、サンドボックス
//! (api-v2-sandbox.p2pquake.net、GUI の --sandbox) の両方で使う。
//! サンドボックスは過去データを再生し、time は再生時刻になる (2026-12-24 実測)。
//! 対応コード: 551 地震 / 552 津波 / 554 EEW発表検出 / 556 EEW警報 /
//! 9611 地震感知情報集計 (本家 JsonApi.Code.UserquakeEvaluation)。
use crate::events::{EpspEvent, ObservationPoint};

// ---- 最小JSONパーサ (依存を増やさないため) ----
#[derive(Clone, Debug, PartialEq)]
enum Json { Null, Bool(bool), Num(f64), Str(String), Arr(Vec<Json>), Obj(Vec<(String, Json)>) }
impl Json {
    fn get(&self, k: &str) -> Option<&Json> {
        match self { Json::Obj(m) => m.iter().find(|(n, _)| n == k).map(|(_, v)| v), _ => None }
    }
    fn s(&self) -> Option<&str> { match self { Json::Str(v) => Some(v), _ => None } }
    fn n(&self) -> Option<f64> { match self { Json::Num(v) => Some(*v), _ => None } }
    fn b(&self) -> bool { matches!(self, Json::Bool(true)) }
    fn arr(&self) -> &[Json] { match self { Json::Arr(v) => v, _ => &[] } }
}
struct P<'a> { b: &'a [u8], i: usize }
impl<'a> P<'a> {
    fn ws(&mut self) { while self.i < self.b.len() && self.b[self.i].is_ascii_whitespace() { self.i += 1; } }
    fn peek(&mut self) -> Option<u8> { self.ws(); self.b.get(self.i).copied() }
    fn value(&mut self) -> Option<Json> {
        match self.peek()? {
            b'{' => { self.i += 1; let mut m = Vec::new();
                if self.peek() == Some(b'}') { self.i += 1; return Some(Json::Obj(m)); }
                loop {
                    let k = match self.value()? { Json::Str(s) => s, _ => return None };
                    if self.peek() != Some(b':') { return None; } self.i += 1;
                    let v = self.value()?; m.push((k, v));
                    match self.peek()? { b',' => self.i += 1, b'}' => { self.i += 1; break; } _ => return None }
                }
                Some(Json::Obj(m)) }
            b'[' => { self.i += 1; let mut a = Vec::new();
                if self.peek() == Some(b']') { self.i += 1; return Some(Json::Arr(a)); }
                loop {
                    a.push(self.value()?);
                    match self.peek()? { b',' => self.i += 1, b']' => { self.i += 1; break; } _ => return None }
                }
                Some(Json::Arr(a)) }
            b'"' => Some(Json::Str(self.string()?)),
            b't' => self.lit("true", Json::Bool(true)),
            b'f' => self.lit("false", Json::Bool(false)),
            b'n' => self.lit("null", Json::Null),
            _ => { let st = self.i;
                while self.i < self.b.len() && matches!(self.b[self.i], b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E') { self.i += 1; }
                std::str::from_utf8(&self.b[st..self.i]).ok()?.parse().ok().map(Json::Num) }
        }
    }
    fn lit(&mut self, s: &str, v: Json) -> Option<Json> {
        if self.b[self.i..].starts_with(s.as_bytes()) { self.i += s.len(); Some(v) } else { None }
    }
    fn string(&mut self) -> Option<String> {
        if self.b.get(self.i) != Some(&b'"') { return None; }
        self.i += 1;
        let mut out = String::new();
        loop {
            let c = *self.b.get(self.i)?; self.i += 1;
            match c {
                b'"' => return Some(out),
                b'\\' => { let e = *self.b.get(self.i)?; self.i += 1;
                    match e {
                        b'n' => out.push('\n'), b't' => out.push('\t'), b'r' => out.push('\r'),
                        b'u' => { let h = std::str::from_utf8(self.b.get(self.i..self.i + 4)?).ok()?;
                            self.i += 4;
                            let mut cp = u32::from_str_radix(h, 16).ok()?;
                            if (0xD800..0xDC00).contains(&cp) {
                                // サロゲートペア
                                if self.b.get(self.i..self.i + 2) == Some(b"\\u") {
                                    self.i += 2;
                                    let h2 = std::str::from_utf8(self.b.get(self.i..self.i + 4)?).ok()?;
                                    self.i += 4;
                                    let lo = u32::from_str_radix(h2, 16).ok()?;
                                    cp = 0x10000 + ((cp - 0xD800) << 10) + (lo - 0xDC00);
                                }
                            }
                            out.push(char::from_u32(cp).unwrap_or('\u{fffd}'));
                        }
                        other => out.push(other as char),
                    } }
                _ => { // UTF-8 の先頭バイトから文字全体を取り直す
                    let st = self.i - 1;
                    let len = if c < 0x80 { 1 } else if c >> 5 == 0b110 { 2 }
                        else if c >> 4 == 0b1110 { 3 } else { 4 };
                    out.push_str(std::str::from_utf8(self.b.get(st..st + len)?).ok()?);
                    self.i = st + len;
                }
            }
        }
    }
}
fn parse_json(text: &str) -> Option<Json> { P { b: text.as_bytes(), i: 0 }.value() }

/// "2026/12/24 16:31:29.05" (JST) -> unix 秒
fn jst_to_unix(s: &str) -> Option<i64> {
    let n: Vec<i64> = s.split(|c: char| !c.is_ascii_digit())
        .filter(|x| !x.is_empty()).map(|x| x.parse().unwrap_or(0)).collect();
    if n.len() < 6 { return None; }
    // days from civil (Howard Hinnant)
    let (y, m, d) = (n[0] - if n[1] <= 2 { 1 } else { 0 }, n[1], n[2]);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    Some(days * 86400 + n[3] * 3600 + n[4] * 60 + n[5] - 9 * 3600)
}

fn eew_area_code(name: &str) -> Option<i32> {
    Some(match name {
        "北海道道央" => 160, "北海道道南" => 161, "北海道道北" => 162, "北海道道東" => 163,
        "青森" => 164, "岩手" => 165, "宮城" => 166, "秋田" => 167, "山形" => 168,
        "福島" => 169, "茨城" => 170, "栃木" => 171, "群馬" => 172, "埼玉" => 173,
        "千葉" => 174, "東京" => 175, "伊豆諸島" => 176, "小笠原" => 177, "神奈川" => 178,
        "新潟" => 179, "富山" => 180, "石川" => 181, "福井" => 182, "山梨" => 183,
        "長野" => 184, "岐阜" => 185, "静岡" => 186, "愛知" => 187, "三重" => 188,
        "滋賀" => 189, "京都" => 190, "大阪" => 191, "兵庫" => 192, "奈良" => 193,
        "和歌山" => 194, "鳥取" => 195, "島根" => 196, "岡山" => 197, "広島" => 198,
        "徳島" => 199, "香川" => 360, "愛媛" => 361, "高知" => 362, "山口" => 363,
        "福岡" => 364, "佐賀" => 365, "長崎" => 366, "熊本" => 367, "大分" => 368,
        "宮崎" => 369, "鹿児島" => 370, "奄美群島" => 371, "沖縄本島" => 372,
        "大東島" => 373, "宮古島" => 374, "八重山" => 375,
        _ => return None,
    })
}

fn hypocenter_code(name: &str) -> Option<i32> {
    Some(match name {
        "北海道道央" => 721,
        "北海道道南" => 722,
        "北海道道北" => 723,
        "北海道道東" => 724,
        "北海道南西沖" => 725,
        "北海道西方沖" => 726,
        "石狩湾" => 727,
        "北海道北西沖" => 728,
        "宗谷海峡" => 729,
        "国後島付近" => 730,
        "択捉島付近" => 731,
        "北海道東方沖" => 732,
        "根室半島沖" => 733,
        "釧路沖" => 734,
        "十勝沖" => 735,
        "浦河沖" => 736,
        "苫小牧沖" => 737,
        "内浦湾" => 738,
        "宗谷東方沖" => 739,
        "網走沖" => 740,
        "択捉島南東沖" => 741,
        "青森県" => 742,
        "岩手県" => 743,
        "宮城県" => 744,
        "秋田県" => 745,
        "山形県" => 746,
        "福島県" => 747,
        "津軽海峡" => 748,
        "山形沖" => 749,
        "秋田沖" => 750,
        "青森西方沖" => 751,
        "陸奥湾" => 752,
        "青森東方沖" => 753,
        "岩手沖" => 754,
        "宮城沖" => 755,
        "三陸沖" => 756,
        "福島沖" => 757,
        "茨城県" => 758,
        "千葉南東沖" => 759,
        "栃木県" => 760,
        "群馬県" => 761,
        "埼玉県" => 762,
        "千葉県" => 763,
        "千葉南方沖" => 764,
        "東京" => 765,
        "神奈川県" => 766,
        "新潟県" => 767,
        "新潟沖" => 768,
        "富山県" => 769,
        "石川県" => 770,
        "福井県" => 771,
        "山梨県" => 772,
        "長野県" => 773,
        "岐阜県" => 774,
        "静岡県" => 775,
        "愛知県" => 776,
        "三重県" => 777,
        "三重南東沖" => 778,
        "茨城沖" => 779,
        "関東東方沖" => 780,
        "千葉東方沖" => 781,
        "関東南方沖" => 782,
        "伊豆諸島近海" => 783,
        "東京湾" => 784,
        "相模湾" => 785,
        "伊豆東方沖" => 786,
        "静岡沖" => 787,
        "三河湾" => 788,
        "伊勢湾" => 789,
        "若狭湾" => 790,
        "福井沖" => 791,
        "石川西方沖" => 792,
        "能登半島沖" => 793,
        "富山湾" => 794,
        "佐渡付近" => 795,
        "東海道沖" => 796,
        "滋賀県" => 797,
        "京都府" => 798,
        "大阪府" => 799,
        "兵庫県" => 800,
        "奈良県" => 801,
        "和歌山県" => 802,
        "鳥取県" => 803,
        "島根県" => 804,
        "岡山県" => 805,
        "広島県" => 806,
        "徳島県" => 807,
        "香川県" => 808,
        "愛媛県" => 809,
        "高知県" => 810,
        "土佐湾" => 811,
        "紀伊水道" => 812,
        "大阪湾" => 813,
        "播磨灘" => 814,
        "瀬戸内海" => 815,
        "安芸灘" => 816,
        "周防灘" => 817,
        "伊予灘" => 818,
        "豊後水道" => 819,
        "山口北西沖" => 820,
        "島根沖" => 821,
        "鳥取沖" => 822,
        "隠岐島近海" => 823,
        "兵庫北方沖" => 824,
        "京都沖" => 825,
        "淡路島付近" => 826,
        "和歌山沖" => 827,
        "山口県" => 828,
        "福岡県" => 829,
        "佐賀県" => 830,
        "長崎県" => 831,
        "熊本県" => 832,
        "大分県" => 833,
        "宮崎県" => 834,
        "鹿児島県" => 835,
        "五島列島近海" => 836,
        "天草灘" => 837,
        "有明海" => 838,
        "橘湾" => 839,
        "鹿児島湾" => 840,
        "種子島近海" => 841,
        "日向灘" => 842,
        "奄美大島近海" => 843,
        "対馬近海" => 844,
        "福岡北西沖" => 845,
        "鹿児島西方沖" => 846,
        "薩南諸島近海" => 847,
        "鹿児島東方沖" => 848,
        "九州南東沖" => 849,
        "沖縄本島近海" => 850,
        "南大東島近海" => 851,
        "沖縄南方沖" => 852,
        "宮古島近海" => 853,
        "石垣島近海" => 854,
        "石垣島南方沖" => 855,
        "西表島付近" => 856,
        "与那国島近海" => 857,
        "宮古島北西沖" => 858,
        "石垣島北西沖" => 859,
        "台湾付近" => 860,
        "東シナ海" => 861,
        "四国沖" => 862,
        "鳥島近海" => 863,
        "鳥島東方沖" => 864,
        "オホーツク海" => 865,
        "サハリン付近" => 866,
        "日本海北部" => 867,
        "日本海中部" => 868,
        "日本海西部" => 869,
        "父島近海" => 870,
        "南海道南方沖" => 871,
        "サハリン南部" => 872,
        "朝鮮半島南部" => 873,
        "千島列島" => 874,
        "千島海溝付近" => 875,
        "北海道南東沖" => 876,
        "硫黄島近海" => 877,
        "本州南方沖" => 878,
        "北西太平洋" => 879,
        "マリアナ諸島" => 880,
        "黄海" => 881,
        "朝鮮半島北部" => 882,
        "中国東北部" => 883,
        "シベリア南部" => 884,
        "フィリピン北" => 885,
        "中国東部" => 886,        _ => return None,
    })
}

/// /history の JSON 配列をイベント列に変換する (新しい順のまま)。
/// raw_marker は "sandbox" (テスト) か "history" (起動時取得) で、
/// 履歴ファイル保存・テストバッジ判定で実受信イベントと区別する。
/// 変換規則は本家 WpfClient Program.ReadAndAddHistories に合わせる。
pub fn convert_history(text: &str) -> Vec<EpspEvent> {
    convert_history_as(text, "sandbox")
}
pub fn convert_history_as(text: &str, raw_marker: &str) -> Vec<EpspEvent> {
    let Some(Json::Arr(items)) = parse_json(text) else { return Vec::new() };
    items.iter().filter_map(|x| convert_one(x, raw_marker)).collect()
}

fn ms_part(s: &str) -> i64 {
    s.split('.').nth(1)
        .map(|f| format!("{:0<3}", &f[..f.len().min(3)]))
        .and_then(|f| f.parse().ok()).unwrap_or(0)
}

fn convert_one(x: &Json, raw_marker: &str) -> Option<EpspEvent> {
    let code = x.get("code")?.n()? as i32;
    let time_s = x.get("time").and_then(|t| t.s()).unwrap_or("");
    let received_at = jst_to_unix(time_s).unwrap_or(0);
    let raw = raw_marker.to_string();
    match code {
        551 => {
            let eq = x.get("earthquake")?;
            let hypo = eq.get("hypocenter");
            let g = |k: &str| hypo.and_then(|h| h.get(k));
            let issue = x.get("issue");
            // 本家 DomesticTsunamiType: None=0 / Effective=1 / Checking=2 / Unknown=3。
            // NonEffective は本家 ReadHistories で None に寄せる。
            let tsunami = match eq.get("domesticTsunami").and_then(|v| v.s()) {
                Some("None") | Some("NonEffective") => 0,
                Some("Watch") | Some("Warning") => 1,
                Some("Checking") => 2,
                _ => 3,
            };
            // 本家 QuakeInformationType: ScalePrompt=1 / Destination=2 /
            // ScaleAndDestination=3 / Detail=4 / Foreign=5 / Unknown=6 (除外)
            let info = match issue.and_then(|i| i.get("type")).and_then(|v| v.s()) {
                Some("ScalePrompt") => 1, Some("Destination") => 2,
                Some("ScaleAndDestination") => 3, Some("DetailScale") => 4,
                Some("Foreign") => 5, _ => return None,
            };
            let depth = match g("depth").and_then(|v| v.n()) {
                Some(d) if d == 0.0 => "ごく浅い".into(),
                Some(d) if d > 0.0 => format!("{}", d as i64),
                _ => "不明".into(),
            };
            let points = x.get("points").map(|p| p.arr()).unwrap_or(&[]).iter()
                .filter_map(|pt| Some(ObservationPoint {
                    prefecture: pt.get("pref")?.s()?.into(),
                    scale: format!("{}", pt.get("scale")?.n()? as i64),
                    name: pt.get("addr")?.s()?.into(),
                })).collect();
            let mut comments = Vec::new();
            if let Some(c) = x.get("comments").and_then(|c| c.get("freeFormComment"))
                .and_then(|v| v.s()) {
                if !c.is_empty() { comments.push(c.to_string()); }
            }
            // 本家: OccuredTime は "d日HH時mm分"、ScalePrompt は深さ・M空欄、
            // Destination は震度 "3以上"
            let occurred = eq.get("time").and_then(|v| v.s())
                .and_then(|t| {
                    let n: Vec<i64> = t.split(|c: char| !c.is_ascii_digit())
                        .filter(|s| !s.is_empty())
                        .map(|s| s.parse().unwrap_or(0)).collect();
                    if n.len() >= 5 {
                        Some(format!("{}日{}時{:02}分", n[2], n[3], n[4]))
                    } else { None }
                }).unwrap_or_default();
            let max_scale = if info == 2 { "3以上".into() } else {
                eq.get("maxScale").and_then(|v| v.n())
                    .map(|v| if v <= 0.0 { "不明".into() }
                         else { format!("{}", v as i64) })
                    .unwrap_or_else(|| "不明".into())
            };
            Some(EpspEvent::Earthquake {
                received_at, valid_signature: false, expired: false,
                occurred_time: occurred,
                max_scale, tsunami_type: tsunami, info_type: info,
                destination: g("name").and_then(|v| v.s())
                    .filter(|n| !n.is_empty()).unwrap_or("不明").into(),
                depth: if info == 1 { String::new() } else { depth },
                magnitude: if info == 1 { String::new() } else {
                    g("magnitude").and_then(|v| v.n())
                        .map(|m| if m < 0.0 { "不明".into() }
                             else { format!("{:.1}", m) })
                        .unwrap_or_else(|| "不明".into())
                },
                is_correction: issue.and_then(|i| i.get("correct"))
                    .and_then(|v| v.s()).map(|c| c != "None").unwrap_or(false),
                latitude: g("latitude").and_then(|v| v.n()).filter(|v| *v > -200.0),
                longitude: g("longitude").and_then(|v| v.n()).filter(|v| *v > -200.0),
                issue_from: issue.and_then(|i| i.get("source"))
                    .and_then(|v| v.s()).unwrap_or("気象庁").into(),
                points, comments, raw,
            })
        }
        552 => {
            let cancelled = x.get("cancelled").map(|v| v.b()).unwrap_or(false);
            let regions = x.get("areas").map(|a| a.arr()).unwrap_or(&[]).iter()
                .filter_map(|a| {
                    let cat = match a.get("grade").and_then(|v| v.s()) {
                        Some("MajorWarning") => "大津波警報",
                        Some("Warning") => "津波警報",
                        Some("Watch") => "津波注意報",
                        _ => "津波予報",
                    };
                    Some((cat.to_string(), a.get("name")?.s()?.to_string(),
                          a.get("immediate").map(|v| v.b()).unwrap_or(false)))
                }).collect();
            Some(EpspEvent::Tsunami { received_at, valid_signature: false,
                expired: false, cancelled, regions, raw })
        }
        554 => {
            // 本家: Type が "Full" 以外は訓練として履歴から除外する
            if x.get("type").and_then(|v| v.s()) != Some("Full") { return None; }
            Some(EpspEvent::EewDetection { received_at,
                received_ms: ms_part(time_s),
                valid_signature: false, expired: false, is_test: false, raw })
        }
        556 => {
            let cancelled = x.get("cancelled").map(|v| v.b()).unwrap_or(false);
            let serial: i64 = x.get("issue").and_then(|i| i.get("serial"))
                .and_then(|v| v.s()).and_then(|s| s.parse().ok()).unwrap_or(1);
            let hypo_name = x.get("earthquake").and_then(|e| e.get("hypocenter"))
                .and_then(|h| h.get("reduceName")).and_then(|v| v.s()).unwrap_or("");
            let mut area_codes: Vec<i32> = Vec::new();
            for a in x.get("areas").map(|a| a.arr()).unwrap_or(&[]) {
                if let Some(pref) = a.get("pref").and_then(|v| v.s()) {
                    // 本家: 奄美の表記揺れを吸収して「奄美群島」に寄せる
                    let pref = pref.replace("奄美(群島)", "奄美")
                        .replace("奄美群島", "奄美").replace("奄美", "奄美群島");
                    if let Some(c) = eew_area_code(&pref) {
                        if !area_codes.contains(&c) { area_codes.push(c); }
                    }
                }
            }
            Some(EpspEvent::Eew { received_at, received_ms: ms_part(time_s),
                valid_signature: false, expired: false, is_test: false,
                cancelled, follow_up: serial > 1,
                hypocenter_code: if cancelled { None }
                    else { hypocenter_code(hypo_name) },
                area_codes: if cancelled { Vec::new() } else { area_codes },
                raw })
        }
        9611 => {
            // 地震感知情報集計。本家: Confidence <= 0 は除外、地域信頼度
            // >= 0 のみ、地域コードは3桁ゼロ埋め。
            // 集計内容は raw に符号化し GUI 側で復元する:
            // "history-uq:<started>;<updated>;<count>;<confidence>;<code>,<count>,<conf>;..."
            // (sandbox 時は "sandbox-uq:..."。先頭マーカーで保存除外を判定する)
            let confidence = x.get("confidence").and_then(|v| v.n()).unwrap_or(0.0);
            if confidence <= 0.0 { return None; }
            let started = x.get("started_at").and_then(|v| v.s())
                .and_then(jst_to_unix).unwrap_or(received_at);
            let updated = x.get("updated_at").and_then(|v| v.s())
                .and_then(jst_to_unix).unwrap_or(received_at);
            let count = x.get("count").and_then(|v| v.n()).unwrap_or(0.0) as i64;
            let mut areas: Vec<(String, i64, f64)> = Vec::new();
            if let Some(Json::Obj(m)) = x.get("area_confidences") {
                for (code, v) in m {
                    let conf = v.get("confidence").and_then(|c| c.n())
                        .unwrap_or(-1.0);
                    if conf < 0.0 { continue; }
                    let n = v.get("count").and_then(|c| c.n()).unwrap_or(0.0) as i64;
                    areas.push((format!("{:0>3}", code), n, conf));
                }
            }
            areas.sort_by(|a, b| b.2.partial_cmp(&a.2)
                .unwrap_or(std::cmp::Ordering::Equal).then(b.1.cmp(&a.1)));
            let mut encoded = format!("{}-uq:{};{};{};{}",
                raw_marker, started, updated, count, confidence);
            for (code, n, conf) in &areas {
                encoded.push_str(&format!(";{},{},{}", code, n, conf));
            }
            Some(EpspEvent::Userquake {
                // 本家リスト時刻は StartedAt
                received_at: started, valid_signature: false, expired: false,
                area_code: areas.first().map(|a| a.0.clone()).unwrap_or_default(),
                duplicate: false, raw: encoded })
        }
        _ => None,
    }
}

/// 本家 Program.ReadHistories: JSON API /v2/history を limit=100 で
/// offset 0..400 の5ページ並行取得し、codes は地震551・津波552・
/// EEW556・感知集計9611。結果は新しい順のまま返す (呼び出し側で
/// 古い順に積んで上限100件に切り詰める = 本家 AddHistory と同じ)。
/// 取得は curl 経由 (依存を増やさない。サンドボックス経路と同じ方式)。
pub fn fetch_startup_history() -> Result<Vec<EpspEvent>, String> {
    let mut handles = Vec::new();
    for offset in (0..5).map(|i| i * 100) {
        handles.push(std::thread::spawn(move || {
            let url = format!(
                "https://api.p2pquake.net/v2/history?limit=100&offset={}\
                 &codes=551&codes=552&codes=556&codes=9611", offset);
            let out = std::process::Command::new("curl")
                .args(["-s", "--max-time", "30", &url])
                .output().map_err(|e| format!("curl実行失敗: {}", e))?;
            if !out.status.success() {
                return Err(format!("curl失敗: {}", out.status));
            }
            Ok::<Vec<EpspEvent>, String>(
                convert_history_as(&String::from_utf8_lossy(&out.stdout),
                                   "history"))
        }));
    }
    let mut events = Vec::new();
    for h in handles {
        events.extend(h.join().map_err(|_| "履歴取得スレッド異常".to_string())??);
    }
    Ok(events)
}

/// サンドボックス /history を curl で取得して変換する (テスト経路専用)。
pub fn fetch_sandbox(codes: &str, limit: usize) -> Result<Vec<EpspEvent>, String> {
    let url = format!(
        "https://api-v2-sandbox.p2pquake.net/v2/history?codes={}&limit={}", codes, limit);
    let out = std::process::Command::new("curl")
        .args(["-s", "--max-time", "20", &url])
        .output().map_err(|e| format!("curl実行失敗: {}", e))?;
    if !out.status.success() {
        return Err(format!("curl失敗: {}", out.status));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let events = convert_history(&text);
    if events.is_empty() {
        return Err("サンドボックスからイベントを取得できませんでした".into());
    }
    Ok(events)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn convert_sandbox_samples() {
        // 2026-12-24 サンドボックス実データの形 (551/552/554/556)
        let text = r#"[
        {"code":551,"earthquake":{"domesticTsunami":"None","hypocenter":{"depth":60,"latitude":26.9,"longitude":142.3,"magnitude":4.2,"name":"父島近海"},"maxScale":10,"time":"2023/09/06 09:31:00"},"issue":{"correct":"None","source":"気象庁","type":"DetailScale"},"points":[{"addr":"小笠原村母島","pref":"東京都","scale":10}],"time":"2026/12/24 16:30:58.929"},
        {"code":552,"areas":[{"grade":"Watch","immediate":true,"name":"千葉県九十九里・外房"}],"cancelled":false,"time":"2026/12/24 06:14:18.127"},
        {"code":554,"time":"2026/12/24 12:55:28.008","type":"Full"},
        {"code":556,"areas":[{"name":"胆振地方中東部","pref":"北海道道南","scaleFrom":45,"scaleTo":45},{"name":"石狩地方中部","pref":"北海道道央","scaleFrom":45,"scaleTo":45}],"cancelled":false,"earthquake":{"hypocenter":{"name":"苫小牧沖","reduceName":"苫小牧沖"}},"issue":{"serial":"1"},"time":"2026/12/24 12:55:27.985"}
        ]"#;
        let ev = convert_history(text);
        assert_eq!(ev.len(), 4);
        match &ev[0] {
            EpspEvent::Earthquake { destination, max_scale, points, raw, .. } => {
                assert_eq!(destination, "父島近海"); assert_eq!(max_scale, "10");
                assert_eq!(points.len(), 1); assert_eq!(raw, "sandbox");
            } e => panic!("{:?}", e),
        }
        match &ev[1] {
            EpspEvent::Tsunami { regions, cancelled, .. } => {
                assert!(!cancelled);
                assert_eq!(regions[0].0, "津波注意報"); assert!(regions[0].2);
            } e => panic!("{:?}", e),
        }
        assert!(matches!(ev[2], EpspEvent::EewDetection { .. }));
        match &ev[3] {
            EpspEvent::Eew { hypocenter_code, area_codes, .. } => {
                assert_eq!(*hypocenter_code, Some(737));
                assert_eq!(*area_codes, vec![161, 160]);
            } e => panic!("{:?}", e),
        }
        // JST変換: 2026/12/24 16:30:58 JST = 07:30:58 UTC
        assert_eq!(jst_to_unix("2026/12/24 16:30:58.929"),
                   Some(1798097458));
    }
    #[test]
    fn convert_startup_history_filters() {
        // 本家 ReadAndAddHistories の除外・変換規則
        let text = r#"[
        {"code":9611,"confidence":0,"count":1,"started_at":"2026/12/24 16:07:37.536","updated_at":"2026/12/24 16:07:37.536","area_confidences":{},"time":"2026/12/24 16:07:37.633"},
        {"code":9611,"confidence":0.98052,"count":12,"started_at":"2026/12/24 15:00:00.000","updated_at":"2026/12/24 15:00:20.000","area_confidences":{"250":{"confidence":0.85,"count":10},"99":{"confidence":-1,"count":2},"241":{"confidence":0.5,"count":2}},"time":"2026/12/24 15:00:20.100"},
        {"code":551,"earthquake":{"domesticTsunami":"Watch","hypocenter":{"depth":0,"latitude":35.0,"longitude":140.0,"magnitude":5.0,"name":"千葉県"},"maxScale":40,"time":"2026/12/24 14:00:00"},"issue":{"correct":"None","source":"気象庁","type":"ScalePrompt"},"points":[],"time":"2026/12/24 14:01:00.000"},
        {"code":551,"earthquake":{"domesticTsunami":"NonEffective","hypocenter":{"depth":-1,"latitude":-200,"longitude":-200,"magnitude":-1,"name":"不明"},"maxScale":-1,"time":"2026/12/24 13:00:00"},"issue":{"correct":"None","source":"気象庁","type":"Destination"},"points":[],"time":"2026/12/24 13:01:00.000"},
        {"code":551,"earthquake":{"domesticTsunami":"None","hypocenter":{"depth":10,"latitude":35.0,"longitude":140.0,"magnitude":4.0,"name":"x"},"maxScale":10,"time":"2026/12/24 12:00:00"},"issue":{"correct":"None","source":"気象庁","type":"Unknown"},"points":[],"time":"2026/12/24 12:01:00.000"},
        {"code":554,"time":"2026/12/24 11:00:00.000","type":"Test"}
        ]"#;
        let ev = convert_history_as(text, "history");
        // confidence 0 の9611・Unknown地震・訓練554 は除外
        assert_eq!(ev.len(), 3);
        match &ev[0] {
            EpspEvent::Userquake { area_code, raw, .. } => {
                assert_eq!(area_code, "250");
                assert!(raw.starts_with("history-uq:"));
                assert!(raw.contains(";250,10,0.85"));
                assert!(!raw.contains("099")); // 信頼度-1 の地域は除外
            } e => panic!("{:?}", e),
        }
        match &ev[1] {
            EpspEvent::Earthquake { info_type, tsunami_type, depth,
                                    magnitude, occurred_time, raw, .. } => {
                assert_eq!(*info_type, 1); // ScalePrompt
                assert_eq!(*tsunami_type, 1); // Watch = Effective
                assert_eq!(depth, ""); assert_eq!(magnitude, "");
                assert_eq!(occurred_time, "24日14時00分");
                assert_eq!(raw, "history");
            } e => panic!("{:?}", e),
        }
        match &ev[2] {
            EpspEvent::Earthquake { info_type, tsunami_type, max_scale,
                                    depth, .. } => {
                assert_eq!(*info_type, 2); // Destination
                assert_eq!(*tsunami_type, 0); // NonEffective -> None
                assert_eq!(max_scale, "3以上");
                assert_eq!(depth, "不明");
            } e => panic!("{:?}", e),
        }
    }
}
