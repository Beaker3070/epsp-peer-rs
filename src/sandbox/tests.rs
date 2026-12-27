use super::convert::{convert_history, convert_history_as};
use super::json::jst_to_unix;
use crate::events::{EpspEvent, EventOrigin};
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
        EpspEvent::Earthquake {
            destination,
            max_scale,
            points,
            origin,
            ..
        } => {
            assert_eq!(destination, "父島近海");
            assert_eq!(max_scale, "10");
            assert_eq!(points.len(), 1);
            assert_eq!(*origin, EventOrigin::Sandbox);
        }
        e => panic!("{:?}", e),
    }
    match &ev[1] {
        EpspEvent::Tsunami {
            regions, cancelled, ..
        } => {
            assert!(!cancelled);
            assert_eq!(regions[0].0, "津波注意報");
            assert!(regions[0].2);
        }
        e => panic!("{:?}", e),
    }
    assert!(matches!(ev[2], EpspEvent::EewDetection { .. }));
    match &ev[3] {
        EpspEvent::Eew {
            hypocenter_code,
            area_codes,
            ..
        } => {
            assert_eq!(*hypocenter_code, Some(737));
            assert_eq!(*area_codes, vec![161, 160]);
        }
        e => panic!("{:?}", e),
    }
    // JST変換: 2026/12/24 16:30:58 JST = 07:30:58 UTC
    assert_eq!(jst_to_unix("2026/12/24 16:30:58.929"), Some(1798097458));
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
    let ev = convert_history_as(text, EventOrigin::StartupHistory);
    // confidence 0 の9611・Unknown地震・訓練554 は除外
    assert_eq!(ev.len(), 3);
    match &ev[0] {
        EpspEvent::Userquake {
            area_code,
            origin,
            aggregation,
            ..
        } => {
            assert_eq!(area_code, "250");
            assert_eq!(*origin, EventOrigin::StartupHistory);
            let agg = aggregation.as_ref().unwrap();
            assert_eq!(agg.area_counts[0], ("250".to_string(), 10, 0.85));
            assert!(agg.area_counts.iter().all(|(c, _, _)| c != "099"));
        }
        e => panic!("{:?}", e),
    }
    match &ev[1] {
        EpspEvent::Earthquake {
            info_type,
            tsunami_type,
            depth,
            magnitude,
            occurred_time,
            origin,
            ..
        } => {
            assert_eq!(*info_type, 1); // ScalePrompt
            assert_eq!(*tsunami_type, 1); // Watch = Effective
            assert_eq!(depth, "");
            assert_eq!(magnitude, "");
            assert_eq!(occurred_time, "24日14時00分");
            assert_eq!(*origin, EventOrigin::StartupHistory);
        }
        e => panic!("{:?}", e),
    }
    match &ev[2] {
        EpspEvent::Earthquake {
            info_type,
            tsunami_type,
            max_scale,
            depth,
            ..
        } => {
            assert_eq!(*info_type, 2); // Destination
            assert_eq!(*tsunami_type, 0); // NonEffective -> None
            assert_eq!(max_scale, "3以上");
            assert_eq!(depth, "不明");
        }
        e => panic!("{:?}", e),
    }
}
