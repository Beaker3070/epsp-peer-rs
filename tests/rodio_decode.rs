#![cfg(feature = "native-audio")]
#[test]
fn rodio_decodes_embedded_mp3() {
    let bytes = include_bytes!("../assets/sounds/P2PQ_Snd1.mp3");
    let decoder = rodio::Decoder::new(std::io::Cursor::new(bytes.to_vec())).unwrap();
    use rodio::Source;
    assert!(decoder.channels() >= 1);
    assert!(decoder.sample_rate() > 0);
    let samples: Vec<i16> = decoder.take(4096).collect();
    assert!(!samples.is_empty());
    assert!(
        samples.iter().any(|s| s.unsigned_abs() > 30),
        "無音ではない"
    );
}
