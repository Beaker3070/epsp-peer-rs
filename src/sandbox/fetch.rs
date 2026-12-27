//! 起動時履歴とサンドボックスの取得。共通の取得・変換経路を使う。
use super::convert::convert_history_as;
use crate::events::{EpspEvent, EventOrigin};
use crate::http::default_http_client;
use std::time::Duration;

fn fetch_events(
    url: &str,
    timeout: Duration,
    origin: EventOrigin,
) -> Result<Vec<EpspEvent>, String> {
    let text = default_http_client().get_text(url, timeout)?;
    Ok(convert_history_as(&text, origin))
}

pub fn fetch_startup_history() -> Result<Vec<EpspEvent>, String> {
    let mut handles = Vec::new();
    for offset in (0..5).map(|i| i * 100) {
        handles.push(std::thread::spawn(move || {
            let url = format!(
                "https://api.p2pquake.net/v2/history?limit=100&offset={}\
                 &codes=551&codes=552&codes=556&codes=9611",
                offset
            );
            fetch_events(&url, Duration::from_secs(30), EventOrigin::StartupHistory)
        }));
    }
    let mut events = Vec::new();
    for h in handles {
        events.extend(h.join().map_err(|_| "履歴取得スレッド異常".to_string())??);
    }
    Ok(events)
}

/// サンドボックス /history を取得して変換する (テスト経路専用)。
pub fn fetch_sandbox(codes: &str, limit: usize) -> Result<Vec<EpspEvent>, String> {
    let url = format!(
        "https://api-v2-sandbox.p2pquake.net/v2/history?codes={}&limit={}",
        codes, limit
    );
    let events = fetch_events(&url, Duration::from_secs(20), EventOrigin::Sandbox)?;
    if events.is_empty() {
        return Err("サンドボックスからイベントを取得できませんでした".into());
    }
    Ok(events)
}
