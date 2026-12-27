use super::*;

pub(crate) type Aggregation = UserquakeAggregation;
pub(crate) fn confidence_level(confidence: f64) -> i32 {
    // 本家 UserquakeEvaluateEventArgs.ConfidenceLevel。
    // レベル1の適合率がレベル2より高いため、この順序で判定する。
    if confidence >= 0.9805 {
        4
    } else if confidence >= 0.9702 {
        3
    } else if confidence >= 0.9701 {
        1
    } else if confidence >= 0.9677 {
        2
    } else {
        0
    }
}
pub(crate) fn calc_userquake_confidence(
    reports: &[(i64, String)],
    area_peers: &HashMap<String, i32>,
) -> i32 {
    // 本家 Aggregator.CalcConfidence。reports の時刻はミリ秒。
    if reports.len() < 3 {
        return 0;
    }
    let span_sec = (reports.last().unwrap().0 - reports.first().unwrap().0) as f64 / 1000.0;
    let speed = reports.len() as f64 / span_sec;
    let total_peers: i32 = area_peers.values().sum();
    let rate = reports.len() as f64 / total_peers as f64;
    let mut by_area: HashMap<&str, usize> = HashMap::new();
    for (_, code) in reports {
        *by_area.entry(code).or_default() += 1;
    }
    let area_rate = by_area
        .iter()
        .map(|(code, n)| {
            if code.starts_with('9') || !area_peers.contains_key(*code) {
                0.0
            } else {
                *n as f64 / area_peers[*code] as f64
            }
        })
        .fold(0.0, f64::max);
    let mut by_region: HashMap<char, usize> = HashMap::new();
    for (_, code) in reports {
        if let Some(c) = code.chars().next() {
            *by_region.entry(c).or_default() += 1;
        }
    }
    let region_rate = by_region
        .iter()
        .map(|(region, n)| {
            if *region == '9' {
                0.0
            } else {
                *n as f64 / reports.len() as f64
            }
        })
        .fold(0.0, f64::max);
    for (factor, level) in [(1.4, 4), (1.2, 3), (1.0, 2), (0.875, 1)] {
        if speed >= 0.25 * factor && area_rate >= 0.05 * factor {
            return level;
        }
        if speed >= 0.15 * factor && area_rate >= 0.3 * factor {
            return level;
        }
        if rate >= 0.01 * factor && area_rate >= 0.035 * factor {
            return level;
        }
        if rate >= 0.006 * factor && area_rate >= 0.04 * factor && region_rate >= factor.min(1.0) {
            return level;
        }
        if speed >= 0.18 * factor && area_rate >= 0.04 * factor && region_rate >= factor.min(1.0) {
            return level;
        }
    }
    0
}
pub(crate) fn calc_area_confidences(
    reports: &[(i64, String)],
    area_peers: &HashMap<String, i32>,
    positions: &HashMap<String, (i32, i32)>,
) -> Vec<(String, usize, f64)> {
    // 本家 Aggregator.CalcAreaConfidences。
    if reports.len() < 3 {
        return Vec::new();
    }
    let mut result: HashMap<String, (usize, f64)> = HashMap::new();
    for (_, code) in reports.iter().take(2) {
        result.insert(code.clone(), (0, 0.0));
    }
    let mut by_area: HashMap<String, usize> = HashMap::new();
    for (_, code) in reports {
        *by_area.entry(code.clone()).or_default() += 1;
    }
    for i in 3..=reports.len() {
        let xs: Vec<i32> = result
            .keys()
            .filter_map(|c| positions.get(c))
            .map(|p| p.0)
            .collect();
        let ys: Vec<i32> = result
            .keys()
            .filter_map(|c| positions.get(c))
            .map(|p| p.1)
            .collect();
        let last_code = &reports[i - 1].1;
        if let (Some(&(x, y)), Some(&x_min), Some(&x_max), Some(&y_min), Some(&y_max)) = (
            positions.get(last_code),
            xs.iter().min(),
            xs.iter().max(),
            ys.iter().min(),
            ys.iter().max(),
        ) {
            if x_min - 35 <= x && x <= x_max + 35 && y_min - 45 <= y && y <= y_max + 45 {
                result.insert(last_code.clone(), (0, 0.0));
            }
        }
        for (code, count) in &by_area {
            if !positions.contains_key(code) || result.contains_key(code) {
                continue;
            }
            let peers = area_peers.get(code).copied().unwrap_or(0) as f64;
            if (*count >= 3 && *count as f64 / peers >= 0.5)
                || (*count >= 5 && *count as f64 / peers >= 0.1)
            {
                result.insert(code.clone(), (0, 0.0));
            }
        }
    }
    let total_peers: i32 = area_peers.values().sum();
    let mut by_pref: HashMap<String, usize> = HashMap::new();
    let mut by_region: HashMap<char, usize> = HashMap::new();
    for (_, code) in reports {
        *by_pref.entry(code.chars().take(2).collect()).or_default() += 1;
        if let Some(c) = code.chars().next() {
            *by_region.entry(c).or_default() += 1;
        }
    }
    let mut peers_by_pref: HashMap<String, i32> = HashMap::new();
    let mut peers_by_region: HashMap<char, i32> = HashMap::new();
    for (code, peers) in area_peers {
        *peers_by_pref
            .entry(code.chars().take(2).collect())
            .or_default() += peers;
        if let Some(c) = code.chars().next() {
            *peers_by_region.entry(c).or_default() += peers;
        }
    }
    // 本家は同じ計算を件数分繰り返すが、結果は最後の1回と同じ。
    for (code, count) in &by_area {
        if !area_peers.contains_key(code) || !result.contains_key(code) {
            continue;
        }
        let mut c = *count as f64 / area_peers[code] as f64 * 100.0;
        if *count as f64 / (total_peers as f64) < 0.01 {
            c *= *count as f64 / (total_peers as f64) * 100.0;
        } else {
            c *= 1.2;
        }
        let pref: String = code.chars().take(2).collect();
        let region = code.chars().next().unwrap_or('9');
        c *= by_pref[&pref] as f64 / peers_by_pref[&pref] as f64 * 5.0 + 1.0;
        c *= by_region[&region] as f64 / peers_by_region[&region] as f64 * 5.0 + 1.0;
        c = c.clamp(0.0, 100.0);
        result.insert(code.clone(), (*count, c / 100.0));
    }
    for (code, count) in &by_area {
        result.entry(code.clone()).or_insert((*count, -1.0));
    }
    let mut area_counts: Vec<(String, usize, f64)> = result
        .into_iter()
        .map(|(code, (count, conf))| (code, count, conf))
        .collect();
    area_counts.sort_by(|a, b| {
        b.2.partial_cmp(&a.2)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(b.1.cmp(&a.1))
    });
    area_counts
}
pub(crate) fn evaluate_userquakes(
    reports: &[(i64, String)],
    area_peers: &HashMap<String, i32>,
    positions: &HashMap<String, (i32, i32)>,
) -> Aggregation {
    // 本家 Aggregator.Evaluate。先頭からの各部分列で最大レベルを取る。
    let level = (1..=reports.len())
        .map(|n| calc_userquake_confidence(&reports[..n], area_peers))
        .max()
        .unwrap_or(0);
    let confidence = [0.0, 0.97015, 0.96774, 0.97024, 0.98052][level as usize];
    let first_ms = reports.first().map(|r| r.0).unwrap_or(0);
    let last_ms = reports.last().map(|r| r.0).unwrap_or(0);
    Aggregation {
        count: reports.len(),
        rate: if last_ms > first_ms {
            reports.len() as f64 / ((last_ms - first_ms) as f64 / 1000.0)
        } else {
            0.0
        },
        first_at: first_ms.div_euclid(1000),
        last_at: last_ms.div_euclid(1000),
        confidence,
        area_counts: calc_area_confidences(reports, area_peers, positions),
        detecting: confidence_level(confidence) >= 3,
    }
}
pub(crate) enum UserquakeEmit {
    New(Aggregation),
    Update(Aggregation),
}
#[derive(Default)]
pub(crate) struct UserquakeAggregator {
    pub(crate) reports: Vec<(i64, String)>, // 受信時刻ミリ秒, 地域コード
    pub(crate) detecting: bool,
}
impl UserquakeAggregator {
    pub(crate) fn add(
        &mut self,
        at_ms: i64,
        area_code: &str,
        area_peers: &HashMap<String, i32>,
        positions: &HashMap<String, (i32, i32)>,
    ) -> Option<UserquakeEmit> {
        // 本家 Aggregator.AddUserquake。未知地域は集計対象外。
        if !positions.contains_key(area_code) {
            return None;
        }
        if self
            .reports
            .last()
            .map(|(last, _)| at_ms - last > 40_000)
            .unwrap_or(true)
        {
            self.reports.clear();
            self.detecting = false;
        }
        self.reports.push((at_ms, area_code.to_string()));
        let evaluation = evaluate_userquakes(&self.reports, area_peers, positions);
        // 信頼度レベル3未満は一覧・通知・音の対象にしない。
        if confidence_level(evaluation.confidence) < 3 {
            return None;
        }
        if self.detecting {
            Some(UserquakeEmit::Update(evaluation))
        } else {
            self.detecting = true;
            Some(UserquakeEmit::New(evaluation))
        }
    }
}
pub(crate) fn aggregate(
    userquakes: &[(i64, String)],
    area_peers: &HashMap<String, i32>,
    positions: &HashMap<String, (i32, i32)>,
    now: i64,
) -> Aggregation {
    // デモ・旧履歴表示用。実受信は UserquakeAggregator を通す。
    let mut reports: Vec<(i64, String)> = userquakes
        .iter()
        .map(|(t, code)| (*t * 1000, code.clone()))
        .collect();
    reports.sort();
    let mut agg = evaluate_userquakes(&reports, area_peers, positions);
    agg.detecting = agg.detecting && now - agg.last_at <= 40;
    agg
}
/// 9611集計の符号化 raw ("history-uq:started;updated;count;conf;code,n,conf;...")
/// を Aggregation に復元する。
pub(crate) fn parse_legacy_uq_evaluation(raw: &str) -> Option<Aggregation> {
    let body = raw.split_once("-uq:")?.1;
    let mut it = body.split(';');
    let started: i64 = it.next()?.parse().ok()?;
    let updated: i64 = it.next()?.parse().ok()?;
    let count: usize = it.next()?.parse().ok()?;
    let confidence: f64 = it.next()?.parse().ok()?;
    let mut area_counts: Vec<(String, usize, f64)> = it
        .filter_map(|a| {
            let f: Vec<&str> = a.split(',').collect();
            if f.len() != 3 {
                return None;
            }
            Some((f[0].to_string(), f[1].parse().ok()?, f[2].parse().ok()?))
        })
        .collect();
    area_counts.sort_by(|a, b| {
        b.2.partial_cmp(&a.2)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(b.1.cmp(&a.1))
    });
    let diff = (updated - started) as f64;
    Some(Aggregation {
        count,
        rate: if diff > 0.0 { count as f64 / diff } else { 0.0 },
        first_at: started,
        last_at: updated,
        confidence,
        area_counts,
        detecting: now_unix() - updated < 40,
    })
}

pub(crate) fn userquake_evaluation_event(agg: &Aggregation) -> EpspEvent {
    let area_code = agg
        .area_counts
        .iter()
        .find(|(_, _, conf)| *conf >= 0.0)
        .or_else(|| agg.area_counts.first())
        .map(|(code, _, _)| code.clone())
        .unwrap_or_default();
    EpspEvent::Userquake {
        received_at: agg.first_at,
        origin: EventOrigin::Live,
        valid_signature: true,
        expired: false,
        area_code,
        duplicate: false,
        aggregation: Some(agg.clone()),
        raw: String::new(),
    }
}
impl App {
    pub(crate) fn userquake_aggregation(&self) -> Aggregation {
        // テスト表示の感知情報は本家固定集計を表示する
        let selected_is_test = self
            .selected
            .and_then(|i| self.events.get(i))
            .map(|e| matches!(e, EpspEvent::Userquake { area_code, .. } if area_code == "-1"))
            .unwrap_or(false);
        if selected_is_test {
            if let Some(agg) = &self.demo.test_userquake {
                return agg.clone();
            }
        }
        if let Some(agg) = self
            .selected
            .and_then(|i| self.events.get(i))
            .and_then(|e| match e {
                EpspEvent::Userquake { aggregation, .. } => aggregation.clone(),
                _ => None,
            })
        {
            return agg;
        }
        let now = now_unix();
        if self.demo.enabled {
            return aggregate(
                &self.demo.userquakes,
                &self.demo.peers,
                &self.assets.userquake_positions,
                now,
            );
        }
        let peers = self
            .core
            .as_ref()
            .map(|c| c.state.area_peers.lock().unwrap().clone())
            .unwrap_or_default();
        let mut v: Vec<(i64, String)> = self
            .events
            .iter()
            .filter_map(|e| match e {
                EpspEvent::Userquake {
                    received_at,
                    area_code,
                    duplicate: false,
                    aggregation: None,
                    ..
                } => Some((*received_at, area_code.clone())),
                _ => None,
            })
            .collect();
        v.sort();
        aggregate(&v, &peers, &self.assets.userquake_positions, now)
    }
}
