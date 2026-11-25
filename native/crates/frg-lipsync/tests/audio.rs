use frg_core::Document;
use frg_lipsync::basic::{analyze, HOP};
use frg_lipsync::map::{default_maps, merge_json};
use frg_lipsync::wav::read_wav;
use frg_lipsync::{store, tracks, Cue, Track};
use serde_json::json;

fn wav(format: u16, channels: u16, rate: u32, bits: u16, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&format.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * channels as u32 * bits as u32 / 8).to_le_bytes());
    out.extend_from_slice(&(channels * bits / 8).to_le_bytes());
    out.extend_from_slice(&bits.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(data);
    out
}

fn pcm16(samples: &[i16]) -> Vec<u8> {
    samples.iter().flat_map(|s| s.to_le_bytes()).collect()
}

#[test]
fn sixteen_bit_pcm_reads_as_unit_range_samples() {
    let audio = read_wav(&wav(1, 1, 8000, 16, &pcm16(&[0, 16384, -32768]))).unwrap();
    assert_eq!(audio.rate, 8000);
    assert_eq!(audio.samples, vec![0.0, 0.5, -1.0]);
}

#[test]
fn stereo_is_mixed_down_to_mono() {
    let audio = read_wav(&wav(1, 2, 8000, 16, &pcm16(&[16384, 0, -16384, -16384]))).unwrap();
    assert_eq!(audio.samples, vec![0.25, -0.5]);
    assert!((audio.duration() - 2.0 / 8000.0).abs() < 1e-9);
}

#[test]
fn float_samples_are_read_and_non_finite_ones_become_silence() {
    let data: Vec<u8> = [0.25f32, f32::NAN].iter().flat_map(|s| s.to_le_bytes()).collect();
    assert_eq!(read_wav(&wav(3, 1, 8000, 32, &data)).unwrap().samples, vec![0.25, 0.0]);
}

#[test]
fn files_that_are_not_usable_wav_are_refused() {
    assert!(read_wav(b"RIFF").is_err());
    assert!(read_wav(&wav(2, 1, 8000, 16, &pcm16(&[1, 2]))).is_err());
    assert!(read_wav(&wav(1, 0, 8000, 16, &pcm16(&[1, 2]))).is_err());
    assert!(read_wav(&wav(1, 1, 8000, 16, &[])).is_err());
    let mut no_data = wav(1, 1, 8000, 16, &pcm16(&[1]));
    no_data.truncate(36);
    assert!(read_wav(&no_data).is_err());
}

#[test]
fn silence_gives_closed_mouth_cues_and_a_closed_jaw_over_the_whole_length() {
    let audio = read_wav(&wav(1, 1, 16000, 16, &pcm16(&vec![0; 16000]))).unwrap();
    let out = analyze(&audio);
    assert!((out.duration - 1.0).abs() < 1e-3);
    assert!(out.jaw.iter().all(|j| *j <= 1e-6));
    assert!((out.jaw.len() as f32 * HOP - 1.0).abs() < 0.05);
    assert!(out.cues.windows(2).all(|w| w[0].end <= w[1].start + 1e-6));
}

#[test]
fn a_tone_after_silence_opens_the_jaw_only_while_it_sounds() {
    let tone: Vec<i16> = (0..16000).map(|i| if i < 8000 { 0 } else { ((i as f32 * 2.0 * std::f32::consts::PI * 220.0 / 16000.0).sin() * 20000.0) as i16 }).collect();
    let out = analyze(&read_wav(&wav(1, 1, 16000, 16, &pcm16(&tone))).unwrap());
    let half = out.jaw.len() / 2;
    assert!(out.jaw[..half - 3].iter().all(|j| *j == 0.0));
    assert!(out.jaw[half + 3..].iter().all(|j| *j > 0.5));
    assert_eq!(out.cues.first().map(|c| c.value.as_str()), Some("X"));
    assert!(out.cues.iter().any(|c| c.value != "X" && c.start >= 0.45));
}

#[test]
fn tracks_store_and_read_back_and_an_empty_list_removes_them() {
    let mut doc = Document::default();
    assert!(tracks(&doc).is_empty());
    let track = Track { clip: 0, name: "line".into(), audio: "a.wav".into(), offset: 0.5, source: "basic".into(), cues: vec![Cue { start: 0.0, end: 0.2, value: "A".into() }] };
    store(&mut doc, std::slice::from_ref(&track));
    assert_eq!(tracks(&doc), vec![track]);
    store(&mut doc, &[]);
    assert!(!doc.ext.contains_key("lipsync"));
}

#[test]
fn mapping_overrides_merge_and_malformed_ones_are_refused() {
    let mut maps = default_maps();
    assert!(!maps.rhubarb.is_empty() && !maps.visemes.is_empty());
    merge_json(&mut maps, &json!({"visemes": {"custom": {"jawOpen": 0.5}}})).unwrap();
    assert_eq!(maps.visemes["custom"], vec![("jawOpen".to_string(), 0.5)]);
    assert!(merge_json(&mut maps, &json!({"rhubarb": {"A": "wide"}})).is_err());
}
