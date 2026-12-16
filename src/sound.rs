//! Optional sounds (`behavior.sound`, default off): short 16-bit mono WAVs synthesized in memory on first use (pitch sweep + envelope):
//! the rising "bloop" and the shorter "pop", the bell-like "ding" and the low "boop", each cached in a `OnceLock` and played with
//! `PlaySoundW(SND_MEMORY | SND_ASYNC | SND_NODEFAULT)`.

use crate::frame::SoundId;
use std::f32::consts::TAU;
use std::sync::OnceLock;
use windows::core::PCWSTR;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};

const SAMPLE_RATE: u32 = 22_050;
const BITS_PER_SAMPLE: u16 = 16;
const WAV_HEADER_BYTES: usize = 44;
const ATTACK_MS: f32 = 6.0;
/// Fraction of full scale: soft enough for an office.
const PEAK: f32 = 0.45;

/// One sound: a pitch sweep under a decaying envelope.
struct Tone {
    from_hz: f32,
    to_hz: f32,
    duration_ms: u32,
}

/// A water drop's pitch rises as its air cavity closes.
const BLOOP: Tone = Tone { from_hz: 380.0, to_hz: 1_150.0, duration_ms: 150 };
/// A bubble bursting: a quick fall.
const POP: Tone = Tone { from_hz: 900.0, to_hz: 420.0, duration_ms: 90 };
/// A small bell: high and held a little longer.
const DING: Tone = Tone { from_hz: 1_320.0, to_hz: 1_480.0, duration_ms: 240 };
/// A soft low bump.
const BOOP: Tone = Tone { from_hz: 260.0, to_hz: 180.0, duration_ms: 130 };

fn tone_of(id: SoundId) -> &'static Tone {
    match id {
        SoundId::Bloop => &BLOOP,
        SoundId::Pop => &POP,
        SoundId::Ding => &DING,
        SoundId::Boop => &BOOP,
    }
}

/// Pure synthesis of the bloop as a complete RIFF/WAVE file.
pub fn synth_bloop() -> Vec<u8> {
    synth(&BLOOP)
}

fn synth(tone: &Tone) -> Vec<u8> {
    let samples = (SAMPLE_RATE * tone.duration_ms / 1000) as usize;
    let data_len = samples * 2;
    let mut wav = Vec::with_capacity(WAV_HEADER_BYTES + data_len);
    write_header(&mut wav, data_len as u32);

    let sr = SAMPLE_RATE as f32;
    let total = samples as f32;
    let attack = ATTACK_MS / 1000.0 * sr;
    let mut phase = 0.0f32;
    for i in 0..samples {
        let x = i as f32 / total;
        let freq = tone.from_hz * (tone.to_hz / tone.from_hz).powf(x);
        let envelope = (i as f32 / attack).min(1.0) * (1.0 - x) * (1.0 - x);
        let value = (phase.sin() * envelope * PEAK * i16::MAX as f32).round() as i16;
        wav.extend_from_slice(&value.to_le_bytes());
        phase = (phase + TAU * freq / sr) % TAU;
    }
    wav
}

fn write_header(wav: &mut Vec<u8>, data_len: u32) {
    let block_align: u16 = BITS_PER_SAMPLE / 8;
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(WAV_HEADER_BYTES as u32 - 8 + data_len).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    wav.extend_from_slice(&(SAMPLE_RATE * block_align as u32).to_le_bytes());
    wav.extend_from_slice(&block_align.to_le_bytes());
    wav.extend_from_slice(&BITS_PER_SAMPLE.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
}

/// Cached bytes (the buffer must outlive async playback).
pub fn bloop_wav() -> &'static [u8] {
    wav_of(SoundId::Bloop)
}

fn wav_of(id: SoundId) -> &'static [u8] {
    static WAVS: [OnceLock<Vec<u8>>; 4] = [OnceLock::new(), OnceLock::new(), OnceLock::new(), OnceLock::new()];
    let slot = match id {
        SoundId::Bloop => 0,
        SoundId::Pop => 1,
        SoundId::Ding => 2,
        SoundId::Boop => 3,
    };
    WAVS[slot].get_or_init(|| synth(tone_of(id)))
}

pub fn play(id: SoundId) {
    let wav = wav_of(id);
    // SND_MEMORY reinterprets the string pointer as the in-memory file image.
    let _ = unsafe { PlaySoundW(PCWSTR(wav.as_ptr().cast()), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT) };
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u16_at(b: &[u8], at: usize) -> u16 {
        u16::from_le_bytes([b[at], b[at + 1]])
    }

    fn u32_at(b: &[u8], at: usize) -> u32 {
        u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
    }

    fn samples(wav: &[u8]) -> Vec<i16> {
        wav[WAV_HEADER_BYTES..].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect()
    }

    fn zero_crossings(s: &[i16]) -> usize {
        s.windows(2).filter(|w| (w[0] < 0) != (w[1] < 0)).count()
    }

    #[test]
    fn header_describes_16_bit_mono_pcm() {
        let wav = synth_bloop();
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(u32_at(&wav, 4) as usize, wav.len() - 8);
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(&wav[12..16], b"fmt ");
        assert_eq!(u32_at(&wav, 16), 16);
        assert_eq!(u16_at(&wav, 20), 1, "PCM");
        assert_eq!(u16_at(&wav, 22), 1, "mono");
        let rate = u32_at(&wav, 24);
        assert_eq!(u32_at(&wav, 28), rate * 2, "byte rate");
        assert_eq!(u16_at(&wav, 32), 2, "block align");
        assert_eq!(u16_at(&wav, 34), 16, "bits per sample");
        assert_eq!(&wav[36..40], b"data");
        assert_eq!(u32_at(&wav, 40) as usize, wav.len() - WAV_HEADER_BYTES);
    }

    #[test]
    fn length_is_about_150_ms() {
        let wav = synth_bloop();
        let seconds = samples(&wav).len() as f32 / u32_at(&wav, 24) as f32;
        assert!((0.14..=0.16).contains(&seconds), "{seconds} s");
        assert_eq!((wav.len() - WAV_HEADER_BYTES) % 2, 0);
    }

    #[test]
    fn starts_and_ends_silent_without_clipping() {
        let s = samples(&synth_bloop());
        assert!(s[0].unsigned_abs() < 200, "click at start: {}", s[0]);
        assert!(s.iter().rev().take(20).all(|v| v.unsigned_abs() < 200), "click at end");
        let peak = s.iter().map(|v| v.unsigned_abs()).max().unwrap_or(0);
        assert!(peak > i16::MAX as u16 / 5, "too quiet: {peak}");
        assert!(peak < i16::MAX as u16 / 2, "too loud for an office: {peak}");
    }

    #[test]
    fn pitch_sweeps_upward() {
        let s = samples(&synth_bloop());
        let quarter = s.len() / 4;
        let first = zero_crossings(&s[..quarter]);
        let last = zero_crossings(&s[s.len() - quarter..]);
        assert!(last * 2 > first * 3, "first quarter {first} crossings, last quarter {last}");
    }

    #[test]
    fn every_sound_has_its_own_clean_wav() {
        let wavs: Vec<&[u8]> = [SoundId::Bloop, SoundId::Pop, SoundId::Ding, SoundId::Boop].into_iter().map(wav_of).collect();
        for (i, a) in wavs.iter().enumerate() {
            assert!(wavs[i + 1..].iter().all(|b| a != b), "sounds differ");
            let s = samples(a);
            assert!(s[0].unsigned_abs() < 200 && s.iter().rev().take(20).all(|v| v.unsigned_abs() < 200), "no clicks at the ends");
        }
    }

    #[test]
    fn cached_wav_is_built_once_and_matches_synthesis() {
        let a = bloop_wav();
        let b = bloop_wav();
        assert!(std::ptr::eq(a, b));
        assert_eq!(a, synth_bloop().as_slice());
    }
}
