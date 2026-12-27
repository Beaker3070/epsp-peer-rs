//! JSON API v2 の /history 変換。本家 WpfClient Program.ReadHistories 相当の
//! 起動時過去記録取得 (api.p2pquake.net) と、サンドボックス
//! (api-v2-sandbox.p2pquake.net、GUI の --sandbox) の両方で使う。
//! サンドボックスは過去データを再生し、time は再生時刻になる (2026-12-24 実測)。
//! 対応コード: 551 地震 / 552 津波 / 554 EEW発表検出 / 556 EEW警報 /
//! 9611 地震感知情報集計 (本家 JsonApi.Code.UserquakeEvaluation)。

mod codes;
mod convert;
mod fetch;
mod json;

pub use convert::{convert_history, convert_history_as};
pub use fetch::{fetch_sandbox, fetch_startup_history};

#[cfg(test)]
mod tests;
