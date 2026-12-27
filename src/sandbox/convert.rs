//! JSON API履歴からEpspEventへの変換。
use super::codes::{eew_area_code, hypocenter_code};
use super::json::{jst_to_unix, parse_json, Json};
use crate::events::{EpspEvent, EventOrigin, ObservationPoint, UserquakeAggregation};

pub fn convert_history(text: &str) -> Vec<EpspEvent> {
    convert_history_as(text, EventOrigin::Sandbox)
}
pub fn convert_history_as(text: &str, origin: EventOrigin) -> Vec<EpspEvent> {
    let Some(Json::Arr(items)) = parse_json(text) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|x| convert_one(x, origin))
        .collect()
}

fn ms_part(s: &str) -> i64 {
    s.split('.')
        .nth(1)
        .map(|f| format!("{:0<3}", &f[..f.len().min(3)]))
        .and_then(|f| f.parse().ok())
        .unwrap_or(0)
}

fn convert_one(x: &Json, origin: EventOrigin) -> Option<EpspEvent> {
    let code = x.get("code")?.n()? as i32;
    let time_s = x.get("time").and_then(|t| t.s()).unwrap_or("");
    let received_at = jst_to_unix(time_s).unwrap_or(0);
    let raw = String::new();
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
                Some("ScalePrompt") => 1,
                Some("Destination") => 2,
                Some("ScaleAndDestination") => 3,
                Some("DetailScale") => 4,
                Some("Foreign") => 5,
                _ => return None,
            };
            let depth = match g("depth").and_then(|v| v.n()) {
                Some(0.0) => "ごく浅い".into(),
                Some(d) if d > 0.0 => format!("{}", d as i64),
                _ => "不明".into(),
            };
            let points = x
                .get("points")
                .map(|p| p.arr())
                .unwrap_or(&[])
                .iter()
                .filter_map(|pt| {
                    Some(ObservationPoint {
                        prefecture: pt.get("pref")?.s()?.into(),
                        scale: format!("{}", pt.get("scale")?.n()? as i64),
                        name: pt.get("addr")?.s()?.into(),
                    })
                })
                .collect();
            let mut comments = Vec::new();
            if let Some(c) = x
                .get("comments")
                .and_then(|c| c.get("freeFormComment"))
                .and_then(|v| v.s())
            {
                if !c.is_empty() {
                    comments.push(c.to_string());
                }
            }
            // 本家: OccuredTime は "d日HH時mm分"、ScalePrompt は深さ・M空欄、
            // Destination は震度 "3以上"
            let occurred = eq
                .get("time")
                .and_then(|v| v.s())
                .and_then(|t| {
                    let n: Vec<i64> = t
                        .split(|c: char| !c.is_ascii_digit())
                        .filter(|s| !s.is_empty())
                        .map(|s| s.parse().unwrap_or(0))
                        .collect();
                    if n.len() >= 5 {
                        Some(format!("{}日{}時{:02}分", n[2], n[3], n[4]))
                    } else {
                        None
                    }
                })
                .unwrap_or_default();
            let max_scale = if info == 2 {
                "3以上".into()
            } else {
                eq.get("maxScale")
                    .and_then(|v| v.n())
                    .map(|v| {
                        if v <= 0.0 {
                            "不明".into()
                        } else {
                            format!("{}", v as i64)
                        }
                    })
                    .unwrap_or_else(|| "不明".into())
            };
            Some(EpspEvent::Earthquake {
                received_at,
                origin,
                valid_signature: false,
                expired: false,
                occurred_time: occurred,
                max_scale,
                tsunami_type: tsunami,
                info_type: info,
                destination: g("name")
                    .and_then(|v| v.s())
                    .filter(|n| !n.is_empty())
                    .unwrap_or("不明")
                    .into(),
                depth: if info == 1 { String::new() } else { depth },
                magnitude: if info == 1 {
                    String::new()
                } else {
                    g("magnitude")
                        .and_then(|v| v.n())
                        .map(|m| {
                            if m < 0.0 {
                                "不明".into()
                            } else {
                                format!("{:.1}", m)
                            }
                        })
                        .unwrap_or_else(|| "不明".into())
                },
                is_correction: issue
                    .and_then(|i| i.get("correct"))
                    .and_then(|v| v.s())
                    .map(|c| c != "None")
                    .unwrap_or(false),
                latitude: g("latitude").and_then(|v| v.n()).filter(|v| *v > -200.0),
                longitude: g("longitude").and_then(|v| v.n()).filter(|v| *v > -200.0),
                issue_from: issue
                    .and_then(|i| i.get("source"))
                    .and_then(|v| v.s())
                    .unwrap_or("気象庁")
                    .into(),
                points,
                comments,
                raw,
            })
        }
        552 => {
            let cancelled = x.get("cancelled").map(|v| v.b()).unwrap_or(false);
            let regions = x
                .get("areas")
                .map(|a| a.arr())
                .unwrap_or(&[])
                .iter()
                .filter_map(|a| {
                    let cat = match a.get("grade").and_then(|v| v.s()) {
                        Some("MajorWarning") => "大津波警報",
                        Some("Warning") => "津波警報",
                        Some("Watch") => "津波注意報",
                        _ => "津波予報",
                    };
                    Some((
                        cat.to_string(),
                        a.get("name")?.s()?.to_string(),
                        a.get("immediate").map(|v| v.b()).unwrap_or(false),
                    ))
                })
                .collect();
            Some(EpspEvent::Tsunami {
                received_at,
                origin,
                valid_signature: false,
                expired: false,
                cancelled,
                regions,
                raw,
            })
        }
        554 => {
            // 本家: Type が "Full" 以外は訓練として履歴から除外する
            if x.get("type").and_then(|v| v.s()) != Some("Full") {
                return None;
            }
            Some(EpspEvent::EewDetection {
                received_at,
                origin,
                received_ms: ms_part(time_s),
                valid_signature: false,
                expired: false,
                is_test: false,
                raw,
            })
        }
        556 => {
            let cancelled = x.get("cancelled").map(|v| v.b()).unwrap_or(false);
            let serial: i64 = x
                .get("issue")
                .and_then(|i| i.get("serial"))
                .and_then(|v| v.s())
                .and_then(|s| s.parse().ok())
                .unwrap_or(1);
            let hypo_name = x
                .get("earthquake")
                .and_then(|e| e.get("hypocenter"))
                .and_then(|h| h.get("reduceName"))
                .and_then(|v| v.s())
                .unwrap_or("");
            let mut area_codes: Vec<i32> = Vec::new();
            for a in x.get("areas").map(|a| a.arr()).unwrap_or(&[]) {
                if let Some(pref) = a.get("pref").and_then(|v| v.s()) {
                    // 本家: 奄美の表記揺れを吸収して「奄美群島」に寄せる
                    let pref = pref
                        .replace("奄美(群島)", "奄美")
                        .replace("奄美群島", "奄美")
                        .replace("奄美", "奄美群島");
                    if let Some(c) = eew_area_code(&pref) {
                        if !area_codes.contains(&c) {
                            area_codes.push(c);
                        }
                    }
                }
            }
            Some(EpspEvent::Eew {
                received_at,
                origin,
                received_ms: ms_part(time_s),
                valid_signature: false,
                expired: false,
                is_test: false,
                cancelled,
                follow_up: serial > 1,
                hypocenter_code: if cancelled {
                    None
                } else {
                    hypocenter_code(hypo_name)
                },
                area_codes: if cancelled { Vec::new() } else { area_codes },
                raw,
            })
        }
        9611 => {
            // 地震感知情報集計。本家: Confidence <= 0 は除外、地域信頼度
            // >= 0 のみ、地域コードは3桁ゼロ埋め。
            // 集計内容は UserquakeAggregation として型で保持する。
            let confidence = x.get("confidence").and_then(|v| v.n()).unwrap_or(0.0);
            if confidence <= 0.0 {
                return None;
            }
            let started = x
                .get("started_at")
                .and_then(|v| v.s())
                .and_then(jst_to_unix)
                .unwrap_or(received_at);
            let updated = x
                .get("updated_at")
                .and_then(|v| v.s())
                .and_then(jst_to_unix)
                .unwrap_or(received_at);
            let count = x.get("count").and_then(|v| v.n()).unwrap_or(0.0) as i64;
            let mut areas: Vec<(String, i64, f64)> = Vec::new();
            if let Some(Json::Obj(m)) = x.get("area_confidences") {
                for (code, v) in m {
                    let conf = v.get("confidence").and_then(|c| c.n()).unwrap_or(-1.0);
                    if conf < 0.0 {
                        continue;
                    }
                    let n = v.get("count").and_then(|c| c.n()).unwrap_or(0.0) as i64;
                    areas.push((format!("{:0>3}", code), n, conf));
                }
            }
            areas.sort_by(|a, b| {
                b.2.partial_cmp(&a.2)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then(b.1.cmp(&a.1))
            });
            let aggregation = UserquakeAggregation {
                count: count.max(0) as usize,
                rate: if updated > started {
                    count.max(0) as f64 / (updated - started) as f64
                } else {
                    0.0
                },
                first_at: started,
                last_at: updated,
                confidence,
                area_counts: areas
                    .iter()
                    .map(|(code, n, conf)| (code.clone(), (*n).max(0) as usize, *conf))
                    .collect(),
                detecting: false,
            };
            Some(EpspEvent::Userquake {
                // 本家リスト時刻は StartedAt
                received_at: started,
                origin,
                valid_signature: false,
                expired: false,
                area_code: areas.first().map(|a| a.0.clone()).unwrap_or_default(),
                duplicate: false,
                aggregation: Some(aggregation),
                raw: String::new(),
            })
        }
        _ => None,
    }
}
