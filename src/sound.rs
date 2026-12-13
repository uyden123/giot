//! Optional "bloop" (`behavior.sound`, default off): a ~0.15 s 16-bit mono WAV synthesized in memory on first use
//! (pitch sweep + envelope), cached in a `OnceLock`, played with `PlaySoundW(SND_MEMORY | SND_ASYNC | SND_NODEFAULT)`.

use crate::frame::SoundId;
use std::f32::consts::TAU;
use std::sync::OnceLock;
use windows::core::PCWSTR;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};

const SAMPLE_RATE: u32 = 22_050;
const DURATION_MS: u32 = 150;
const BITS_PER_SAMPLE: u16 = 16;
const WAV_HEADER_BYTES: usize = 44;
/// A water drop's pitch rises as its air cavity closes.
const SWEEP_FROM_HZ: f32 = 380.0;
const SWEEP_TO_HZ: f32 = 1_150.0;
const ATTACK_MS: f32 = 6.0;
/// Fraction of full scale: soft enough for an office.
const PEAK: f32 = 0.45;

/// Pure synthesis of a complete RIFF/WAVE file.
pub fn synth_bloop() -> Vec<u8> {
    let samples = (SAMPLE_RATE * DURATION_MS / 1000) as usize;
    let data_len = samples * 2;
    let mut wav = Vec::with_capacity(WAV_HEADER_BYTES + data_len);
    write_header(&mut wav, data_len as u32);

    let sr = SAMPLE_RATE as f32;
    let total = samples as f32;
    let attack = ATTACK_MS / 1000.0 * sr;
    let mut phase = 0.0f32;
    for i in 0..samples {
        let x = i as f32 / total;
        let freq = SWEEP_FROM_HZ * (SWEEP_TO_HZ / SWEEP_FROM_HZ).powf(x);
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
    static BLOOP: OnceLock<Vec<u8>> = OnceLock::new();
    BLOOP.get_or_init(synth_bloop)
}

pub fn play(id: SoundId) {
    let wav = match id {
        SoundId::Bloop => bloop_wav(),
    };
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
    fn cached_wav_is_built_once_and_matches_synthesis() {
        let a = bloop_wav();
        let b = bloop_wav();
        assert!(std::ptr::eq(a, b));
        assert_eq!(a, synth_bloop().as_slice());
    }
}
