//! 本家 P2PQuake の効果音・EEW読み上げ音声 (assets/sounds、出典は
//! assets/LICENSES.md)。mp3 をバイナリに埋め込み、初回再生時に
//! キャッシュへ展開して外部プレイヤーで再生する。
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

pub static SOUNDS: &[(&str, &[u8])] = &[
    (
        "EEW/160",
        include_bytes!("../../../assets/sounds/EEW/160.mp3"),
    ),
    (
        "EEW/161",
        include_bytes!("../../../assets/sounds/EEW/161.mp3"),
    ),
    (
        "EEW/162",
        include_bytes!("../../../assets/sounds/EEW/162.mp3"),
    ),
    (
        "EEW/163",
        include_bytes!("../../../assets/sounds/EEW/163.mp3"),
    ),
    (
        "EEW/164",
        include_bytes!("../../../assets/sounds/EEW/164.mp3"),
    ),
    (
        "EEW/165",
        include_bytes!("../../../assets/sounds/EEW/165.mp3"),
    ),
    (
        "EEW/166",
        include_bytes!("../../../assets/sounds/EEW/166.mp3"),
    ),
    (
        "EEW/167",
        include_bytes!("../../../assets/sounds/EEW/167.mp3"),
    ),
    (
        "EEW/168",
        include_bytes!("../../../assets/sounds/EEW/168.mp3"),
    ),
    (
        "EEW/169",
        include_bytes!("../../../assets/sounds/EEW/169.mp3"),
    ),
    (
        "EEW/170",
        include_bytes!("../../../assets/sounds/EEW/170.mp3"),
    ),
    (
        "EEW/171",
        include_bytes!("../../../assets/sounds/EEW/171.mp3"),
    ),
    (
        "EEW/172",
        include_bytes!("../../../assets/sounds/EEW/172.mp3"),
    ),
    (
        "EEW/173",
        include_bytes!("../../../assets/sounds/EEW/173.mp3"),
    ),
    (
        "EEW/174",
        include_bytes!("../../../assets/sounds/EEW/174.mp3"),
    ),
    (
        "EEW/175",
        include_bytes!("../../../assets/sounds/EEW/175.mp3"),
    ),
    (
        "EEW/176",
        include_bytes!("../../../assets/sounds/EEW/176.mp3"),
    ),
    (
        "EEW/177",
        include_bytes!("../../../assets/sounds/EEW/177.mp3"),
    ),
    (
        "EEW/178",
        include_bytes!("../../../assets/sounds/EEW/178.mp3"),
    ),
    (
        "EEW/179",
        include_bytes!("../../../assets/sounds/EEW/179.mp3"),
    ),
    (
        "EEW/180",
        include_bytes!("../../../assets/sounds/EEW/180.mp3"),
    ),
    (
        "EEW/181",
        include_bytes!("../../../assets/sounds/EEW/181.mp3"),
    ),
    (
        "EEW/182",
        include_bytes!("../../../assets/sounds/EEW/182.mp3"),
    ),
    (
        "EEW/183",
        include_bytes!("../../../assets/sounds/EEW/183.mp3"),
    ),
    (
        "EEW/184",
        include_bytes!("../../../assets/sounds/EEW/184.mp3"),
    ),
    (
        "EEW/185",
        include_bytes!("../../../assets/sounds/EEW/185.mp3"),
    ),
    (
        "EEW/186",
        include_bytes!("../../../assets/sounds/EEW/186.mp3"),
    ),
    (
        "EEW/187",
        include_bytes!("../../../assets/sounds/EEW/187.mp3"),
    ),
    (
        "EEW/188",
        include_bytes!("../../../assets/sounds/EEW/188.mp3"),
    ),
    (
        "EEW/189",
        include_bytes!("../../../assets/sounds/EEW/189.mp3"),
    ),
    (
        "EEW/190",
        include_bytes!("../../../assets/sounds/EEW/190.mp3"),
    ),
    (
        "EEW/191",
        include_bytes!("../../../assets/sounds/EEW/191.mp3"),
    ),
    (
        "EEW/192",
        include_bytes!("../../../assets/sounds/EEW/192.mp3"),
    ),
    (
        "EEW/193",
        include_bytes!("../../../assets/sounds/EEW/193.mp3"),
    ),
    (
        "EEW/194",
        include_bytes!("../../../assets/sounds/EEW/194.mp3"),
    ),
    (
        "EEW/195",
        include_bytes!("../../../assets/sounds/EEW/195.mp3"),
    ),
    (
        "EEW/196",
        include_bytes!("../../../assets/sounds/EEW/196.mp3"),
    ),
    (
        "EEW/197",
        include_bytes!("../../../assets/sounds/EEW/197.mp3"),
    ),
    (
        "EEW/198",
        include_bytes!("../../../assets/sounds/EEW/198.mp3"),
    ),
    (
        "EEW/199",
        include_bytes!("../../../assets/sounds/EEW/199.mp3"),
    ),
    (
        "EEW/360",
        include_bytes!("../../../assets/sounds/EEW/360.mp3"),
    ),
    (
        "EEW/361",
        include_bytes!("../../../assets/sounds/EEW/361.mp3"),
    ),
    (
        "EEW/362",
        include_bytes!("../../../assets/sounds/EEW/362.mp3"),
    ),
    (
        "EEW/363",
        include_bytes!("../../../assets/sounds/EEW/363.mp3"),
    ),
    (
        "EEW/364",
        include_bytes!("../../../assets/sounds/EEW/364.mp3"),
    ),
    (
        "EEW/365",
        include_bytes!("../../../assets/sounds/EEW/365.mp3"),
    ),
    (
        "EEW/366",
        include_bytes!("../../../assets/sounds/EEW/366.mp3"),
    ),
    (
        "EEW/367",
        include_bytes!("../../../assets/sounds/EEW/367.mp3"),
    ),
    (
        "EEW/368",
        include_bytes!("../../../assets/sounds/EEW/368.mp3"),
    ),
    (
        "EEW/369",
        include_bytes!("../../../assets/sounds/EEW/369.mp3"),
    ),
    (
        "EEW/370",
        include_bytes!("../../../assets/sounds/EEW/370.mp3"),
    ),
    (
        "EEW/371",
        include_bytes!("../../../assets/sounds/EEW/371.mp3"),
    ),
    (
        "EEW/372",
        include_bytes!("../../../assets/sounds/EEW/372.mp3"),
    ),
    (
        "EEW/373",
        include_bytes!("../../../assets/sounds/EEW/373.mp3"),
    ),
    (
        "EEW/374",
        include_bytes!("../../../assets/sounds/EEW/374.mp3"),
    ),
    (
        "EEW/375",
        include_bytes!("../../../assets/sounds/EEW/375.mp3"),
    ),
    (
        "EEW/announce_areas",
        include_bytes!("../../../assets/sounds/EEW/announce_areas.mp3"),
    ),
    (
        "EEW/eew",
        include_bytes!("../../../assets/sounds/EEW/eew.mp3"),
    ),
    (
        "EEW/eew_cancelled",
        include_bytes!("../../../assets/sounds/EEW/eew_cancelled.mp3"),
    ),
    (
        "EEW/eew_followup",
        include_bytes!("../../../assets/sounds/EEW/eew_followup.mp3"),
    ),
    (
        "EEW/guidance",
        include_bytes!("../../../assets/sounds/EEW/guidance.mp3"),
    ),
    (
        "EEW_Beta",
        include_bytes!("../../../assets/sounds/EEW_Beta.mp3"),
    ),
    (
        "P2PQ_Snd0",
        include_bytes!("../../../assets/sounds/P2PQ_Snd0.mp3"),
    ),
    (
        "P2PQ_Snd1",
        include_bytes!("../../../assets/sounds/P2PQ_Snd1.mp3"),
    ),
    (
        "P2PQ_Snd2",
        include_bytes!("../../../assets/sounds/P2PQ_Snd2.mp3"),
    ),
    (
        "P2PQ_Snd3",
        include_bytes!("../../../assets/sounds/P2PQ_Snd3.mp3"),
    ),
    (
        "P2PQ_Snd4",
        include_bytes!("../../../assets/sounds/P2PQ_Snd4.mp3"),
    ),
    (
        "P2PQ_Snd9",
        include_bytes!("../../../assets/sounds/P2PQ_Snd9.mp3"),
    ),
    (
        "P2PQ_Sndt",
        include_bytes!("../../../assets/sounds/P2PQ_Sndt.mp3"),
    ),
];

fn sound_path(name: &str) -> Option<PathBuf> {
    let (_, bytes) = SOUNDS.iter().find(|(n, _)| *n == name)?;
    let dir = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))?
        .join("epsp-peer-rs")
        .join("sounds");
    let path = dir.join(format!("{}.mp3", name));
    if std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0) != bytes.len() as u64 {
        std::fs::create_dir_all(path.parent()?).ok()?;
        std::fs::write(&path, bytes).ok()?;
    }
    Some(path)
}

pub trait AudioPlayer: Send + Sync {
    fn play_file_blocking(&self, path: &std::path::Path) -> bool;
}

#[cfg(not(feature = "native-audio"))]
pub struct ExternalAudioPlayer;
#[cfg(not(feature = "native-audio"))]
impl AudioPlayer for ExternalAudioPlayer {
    fn play_file_blocking(&self, path: &std::path::Path) -> bool {
        play_file_external(path)
    }
}

#[cfg(feature = "native-audio")]
pub struct RodioAudioPlayer;
#[cfg(feature = "native-audio")]
impl AudioPlayer for RodioAudioPlayer {
    fn play_file_blocking(&self, path: &std::path::Path) -> bool {
        let Ok(file) = std::fs::File::open(path) else {
            return false;
        };
        let Ok((_stream, handle)) = rodio::OutputStream::try_default() else {
            return false;
        };
        let Ok(sink) = rodio::Sink::try_new(&handle) else {
            return false;
        };
        let Ok(source) = rodio::Decoder::new(std::io::BufReader::new(file)) else {
            return false;
        };
        sink.append(source);
        sink.sleep_until_end();
        true
    }
}

pub fn default_audio_player() -> Box<dyn AudioPlayer> {
    #[cfg(feature = "native-audio")]
    {
        Box::new(RodioAudioPlayer)
    }
    #[cfg(not(feature = "native-audio"))]
    {
        Box::new(ExternalAudioPlayer)
    }
}

/// mp3 を再生できるプレイヤーを探して再生し、終了まで待つ。
/// 戻り値は再生できたかどうか。
pub fn play_file_blocking(path: &std::path::Path) -> bool {
    default_audio_player().play_file_blocking(path)
}

#[cfg(not(feature = "native-audio"))]
fn play_file_external(path: &std::path::Path) -> bool {
    let p = path.to_string_lossy().into_owned();
    // ffplay/mpg123/mpv は mp3 対応。paplay は libsndfile 経由で
    // mp3 を読めない環境があるため後回し。aplay は wav 専用なので使わない。
    let candidates: Vec<(&str, Vec<&str>)> = vec![
        (
            "ffplay",
            vec!["-nodisp", "-autoexit", "-loglevel", "quiet", &p],
        ),
        ("mpg123", vec!["-q", &p]),
        ("mpv", vec!["--no-video", "--really-quiet", &p]),
        ("paplay", vec![&p]),
    ];
    for (player, args) in candidates {
        match std::process::Command::new(player)
            .args(&args)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
        {
            Ok(st) if st.success() => return true,
            Ok(_) => continue,
            Err(_) => continue,
        }
    }
    eprintln!(
        "[gui] no mp3 player found (ffplay/mpg123/mpv/paplay) for {}",
        p
    );
    false
}

pub fn play_embedded(name: &str) {
    let name = name.to_string();
    std::thread::spawn(move || {
        if let Some(path) = sound_path(&name) {
            play_file_blocking(&path);
        }
    });
}

static VOICE_GEN: AtomicU64 = AtomicU64::new(0);

/// EEW読み上げ: 本家 SoundPlayerEEW と同じ順序で連結再生する。
/// 新しい読み上げが来たら前の再生列は打ち切る (本家の UUID 制御相当)。
pub fn play_eew_voice(cancelled: bool, follow_up: bool, area_codes: &[i32]) {
    let mut ids: Vec<String> = Vec::new();
    if cancelled {
        ids.push("EEW/eew_cancelled".into());
    } else if area_codes.is_empty() {
        ids.push(
            if follow_up {
                "EEW/eew_followup"
            } else {
                "EEW/eew"
            }
            .into(),
        );
        ids.push("EEW/guidance".into());
    } else {
        ids.push(
            if follow_up {
                "EEW/eew_followup"
            } else {
                "EEW/eew"
            }
            .into(),
        );
        ids.push("EEW/announce_areas".into());
        for a in area_codes {
            if *a >= 0 {
                ids.push(format!("EEW/{}", a));
            }
        }
        // 本家は地域名を2回繰り返してから案内文を流す
        let repeat = ids.clone();
        ids.extend(repeat);
        ids.push("EEW/guidance".into());
    }
    let gen = VOICE_GEN.fetch_add(1, Ordering::SeqCst) + 1;
    std::thread::spawn(move || {
        for id in &ids {
            if VOICE_GEN.load(Ordering::SeqCst) != gen {
                return;
            }
            if let Some(path) = sound_path(id) {
                play_file_blocking(&path);
            }
        }
    });
}

/// 地震情報の本家同梱効果音 (本家 calcSoundType)。info_type: 2=震源, 5=遠地。
/// 震度コードは 45=5弱 / 50=5強 / 55=6弱 / 60=6強 / 70=7 で、
/// 本家同梱音は 5弱〜5強=Snd3、6弱以上=Snd4 の2区分。
pub fn earthquake_sound(info_type: i32, scale: i32) -> &'static str {
    if info_type == 2 || info_type == 5 {
        return "P2PQ_Snd0";
    }
    if scale >= 55 {
        "P2PQ_Snd4"
    } else if scale >= 45 {
        "P2PQ_Snd3"
    } else if scale >= 30 {
        "P2PQ_Snd2"
    } else {
        "P2PQ_Snd1"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn embedded_sounds_present() {
        for name in [
            "P2PQ_Snd0",
            "P2PQ_Snd1",
            "P2PQ_Snd2",
            "P2PQ_Snd3",
            "P2PQ_Snd4",
            "P2PQ_Snd9",
            "P2PQ_Sndt",
            "EEW_Beta",
            "EEW/eew",
            "EEW/eew_cancelled",
            "EEW/eew_followup",
            "EEW/announce_areas",
            "EEW/guidance",
            "EEW/174",
            "EEW/175",
            "EEW/360",
        ] {
            assert!(
                SOUNDS.iter().any(|(n, b)| *n == name && b.len() > 1000),
                "{}",
                name
            );
        }
        assert_eq!(SOUNDS.len(), 69);
    }
    #[test]
    fn earthquake_sound_mapping() {
        assert_eq!(earthquake_sound(2, 70), "P2PQ_Snd0");
        assert_eq!(earthquake_sound(5, 10), "P2PQ_Snd0");
        assert_eq!(earthquake_sound(3, 70), "P2PQ_Snd4");
        assert_eq!(earthquake_sound(3, 60), "P2PQ_Snd4");
        assert_eq!(earthquake_sound(3, 55), "P2PQ_Snd4"); // 6弱
        assert_eq!(earthquake_sound(3, 50), "P2PQ_Snd3"); // 5強
        assert_eq!(earthquake_sound(3, 46), "P2PQ_Snd3"); // 5弱以上（推定）
        assert_eq!(earthquake_sound(3, 45), "P2PQ_Snd3"); // 5弱
        assert_eq!(earthquake_sound(3, 30), "P2PQ_Snd2");
        assert_eq!(earthquake_sound(3, 10), "P2PQ_Snd1");
    }
}
