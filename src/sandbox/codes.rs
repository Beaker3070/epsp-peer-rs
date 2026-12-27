//! EEW地域コードと震源コード表。表本体は assets/*.csv。
use std::collections::HashMap;
use std::sync::OnceLock;

fn table(csv: &str) -> HashMap<&str, i32> {
    csv.lines()
        .skip(1)
        .filter_map(|line| {
            let (name, code) = line.rsplit_once(',')?;
            Some((name, code.parse().ok()?))
        })
        .collect()
}

pub fn eew_area_code(name: &str) -> Option<i32> {
    static TABLE: OnceLock<HashMap<&str, i32>> = OnceLock::new();
    TABLE
        .get_or_init(|| table(include_str!("../../assets/eew-area-codes.csv")))
        .get(name)
        .copied()
}

pub fn hypocenter_code(name: &str) -> Option<i32> {
    static TABLE: OnceLock<HashMap<&str, i32>> = OnceLock::new();
    TABLE
        .get_or_init(|| table(include_str!("../../assets/hypocenter-codes.csv")))
        .get(name)
        .copied()
}
