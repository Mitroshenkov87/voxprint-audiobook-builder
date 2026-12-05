//! WAV reading, writing and concatenation on top of `hound`.

use std::path::Path;

use crate::error::{Result, VxaError};

/// Decoded samples in their on-disk format.
#[derive(Clone, Debug)]
pub enum Samples {
    I16(Vec<i16>),
    I32(Vec<i32>),
    F32(Vec<f32>),
}

impl Samples {
    pub fn len(&self) -> usize {
        match self {
            Samples::I16(v) => v.len(),
            Samples::I32(v) => v.len(),
            Samples::F32(v) => v.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// A decoded WAV file.
#[derive(Clone, Debug)]
pub struct Wav {
    pub spec: hound::WavSpec,
    pub samples: Samples,
}

impl Wav {
    /// Duration in seconds.
    pub fn seconds(&self) -> f64 {
        let per_channel = self.samples.len() as f64 / f64::from(self.spec.channels.max(1));
        per_channel / f64::from(self.spec.sample_rate.max(1))
    }
}

/// Read a WAV file, keeping the sample format.
pub fn read_wav(path: &Path) -> Result<Wav> {
    let mut reader = hound::WavReader::open(path)
        .map_err(|e| VxaError::failed(format!("cannot read {}: {e}", path.display())))?;
    let spec = reader.spec();
    let samples = match (spec.sample_format, spec.bits_per_sample) {
        (hound::SampleFormat::Float, 32) => Samples::F32(
            reader
                .samples::<f32>()
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(|e| VxaError::failed(format!("cannot decode {}: {e}", path.display())))?,
        ),
        (hound::SampleFormat::Int, bits) if bits <= 16 => Samples::I16(
            reader
                .samples::<i16>()
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(|e| VxaError::failed(format!("cannot decode {}: {e}", path.display())))?,
        ),
        (hound::SampleFormat::Int, _) => Samples::I32(
            reader
                .samples::<i32>()
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(|e| VxaError::failed(format!("cannot decode {}: {e}", path.display())))?,
        ),
        (hound::SampleFormat::Float, bits) => {
            return Err(VxaError::failed(format!(
                "unsupported {bits}-bit float WAV: {}",
                path.display()
            )));
        }
    };
    Ok(Wav { spec, samples })
}

/// Duration of a WAV file in seconds.
pub fn wav_seconds(path: &Path) -> Result<f64> {
    Ok(read_wav(path)?.seconds())
}

/// Write samples as a WAV with the given spec.
pub fn write_wav(
    path: &Path,
    spec: hound::WavSpec,
    chunks: &[&Samples],
    gap_samples: &[usize],
) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("tmp.wav");
    let mut writer = hound::WavWriter::create(&tmp, spec)
        .map_err(|e| VxaError::failed(format!("cannot write {}: {e}", tmp.display())))?;
    for (i, samples) in chunks.iter().enumerate() {
        if i > 0 {
            let gap = gap_samples
                .get(i - 1)
                .or_else(|| gap_samples.last())
                .copied()
                .unwrap_or(0);
            write_silence(&mut writer, spec, gap)?;
        }
        match samples {
            Samples::I16(v) => {
                for s in v.iter().copied() {
                    writer
                        .write_sample(s)
                        .map_err(|e| VxaError::failed(format!("cannot encode WAV: {e}")))?;
                }
            }
            Samples::I32(v) => {
                for s in v.iter().copied() {
                    writer
                        .write_sample(s)
                        .map_err(|e| VxaError::failed(format!("cannot encode WAV: {e}")))?;
                }
            }
            Samples::F32(v) => {
                for s in v.iter().copied() {
                    writer
                        .write_sample(s)
                        .map_err(|e| VxaError::failed(format!("cannot encode WAV: {e}")))?;
                }
            }
        }
    }
    writer
        .finalize()
        .map_err(|e| VxaError::failed(format!("cannot finish {}: {e}", tmp.display())))?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

fn write_silence(
    writer: &mut hound::WavWriter<std::io::BufWriter<std::fs::File>>,
    spec: hound::WavSpec,
    samples: usize,
) -> Result<()> {
    let fail = |e: hound::Error| VxaError::failed(format!("cannot encode WAV: {e}"));
    match (spec.sample_format, spec.bits_per_sample) {
        (hound::SampleFormat::Float, _) => {
            for _ in 0..samples {
                writer.write_sample(0.0f32).map_err(fail)?;
            }
        }
        (hound::SampleFormat::Int, bits) if bits <= 16 => {
            for _ in 0..samples {
                writer.write_sample(0i16).map_err(fail)?;
            }
        }
        (hound::SampleFormat::Int, _) => {
            for _ in 0..samples {
                writer.write_sample(0i32).map_err(fail)?;
            }
        }
    }
    Ok(())
}

/// Concatenate WAV files into `out`, inserting `gap_ms` of silence between
/// them. Every input must share the first file's sample rate, channels and
/// sample format (no resampling).
pub fn concat(paths: &[std::path::PathBuf], out: &Path, gap_ms: u32) -> Result<()> {
    concat_gaps(paths, out, &[gap_ms])
}

/// Like [`concat`] with one silence length per joint: `gaps_ms[i]` goes between
/// file `i` and file `i + 1` (the last value repeats when the list is short).
fn concat_gaps(paths: &[std::path::PathBuf], out: &Path, gaps_ms: &[u32]) -> Result<()> {
    if paths.is_empty() {
        return Err(VxaError::failed("nothing to concatenate".to_string()));
    }
    let first = read_wav(&paths[0])?;
    let spec = first.spec;
    let mut decoded = vec![first];
    for path in &paths[1..] {
        let wav = read_wav(path)?;
        if wav.spec.sample_rate != spec.sample_rate
            || wav.spec.channels != spec.channels
            || wav.spec.sample_format != spec.sample_format
            || wav.spec.bits_per_sample != spec.bits_per_sample
        {
            return Err(VxaError::failed(format!(
                "{} has a different sample format ({} Hz vs {} Hz); resampling is not supported",
                path.display(),
                wav.spec.sample_rate,
                spec.sample_rate
            )));
        }
        decoded.push(wav);
    }
    let gap_samples: Vec<usize> = gaps_ms
        .iter()
        .map(|gap_ms| {
            (u64::from(spec.sample_rate) * u64::from(*gap_ms) / 1000) as usize
                * usize::from(spec.channels)
        })
        .collect();
    let refs: Vec<&Samples> = decoded.iter().map(|w| &w.samples).collect();
    write_wav(out, spec, &refs, &gap_samples)
}

/// RMS (per 10 ms frame) below which a frame counts as silence: about -48 dBFS.
pub const SILENCE_RMS: f32 = 0.004;
/// Silence kept on each side of the speech when a chunk is trimmed, milliseconds.
pub const KEEP_MS: u32 = 40;
/// Fade at the cut edges of a trimmed chunk, milliseconds.
pub const FADE_MS: u32 = 8;

impl Samples {
    /// The samples as floats in -1..1 (integers scaled by their bit depth).
    pub fn to_f32(&self, bits: u16) -> Vec<f32> {
        match self {
            Samples::I16(v) => v.iter().map(|s| f32::from(*s) / 32768.0).collect(),
            Samples::I32(v) => {
                let scale = 2f32.powi(i32::from(bits.clamp(2, 32)) - 1);
                v.iter().map(|s| *s as f32 / scale).collect()
            }
            Samples::F32(v) => v.clone(),
        }
    }
}

/// A chunk with the silence around its speech cut down to [`KEEP_MS`].
#[derive(Clone, Debug)]
pub struct Trimmed {
    /// Interleaved float samples.
    pub data: Vec<f32>,
    /// Silent frames left before the first speech.
    pub lead_frames: usize,
    /// Silent frames left after the last speech.
    pub trail_frames: usize,
}

/// Cut the leading and trailing silence of `data` (interleaved, `channels`)
/// down to [`KEEP_MS`] and fade the new edges. A chunk with no speech at all
/// is returned as it is.
pub fn trim_silence(data: &[f32], channels: usize, rate: u32) -> Trimmed {
    let channels = channels.max(1);
    let frames = data.len() / channels;
    let frame = (rate as usize / 100).max(1); // 10 ms
    let loud = |from: usize| -> bool {
        let to = (from + frame).min(frames);
        if to <= from {
            return false;
        }
        let sum: f32 = data[from * channels..to * channels]
            .iter()
            .map(|s| s * s)
            .sum();
        (sum / ((to - from) * channels) as f32).sqrt() > SILENCE_RMS
    };
    let first = (0..frames).step_by(frame).find(|f| loud(*f));
    let last = (0..frames).step_by(frame).rev().find(|f| loud(*f));
    let (Some(first), Some(last)) = (first, last) else {
        return Trimmed {
            data: data.to_vec(),
            lead_frames: 0,
            trail_frames: 0,
        };
    };
    let keep = (rate as usize * KEEP_MS as usize / 1000).min(frames);
    let speech_end = (last + frame).min(frames);
    let start = first.saturating_sub(keep);
    let end = (speech_end + keep).min(frames);
    let mut out = data[start * channels..end * channels].to_vec();
    let fade = (rate as usize * FADE_MS as usize / 1000)
        .min((end - start) / 2)
        .max(1);
    let n = end - start;
    for i in 0..fade {
        let gain = i as f32 / fade as f32;
        for c in 0..channels {
            out[i * channels + c] *= gain;
            out[(n - 1 - i) * channels + c] *= gain;
        }
    }
    Trimmed {
        data: out,
        lead_frames: first - start,
        trail_frames: end - speech_end,
    }
}

fn write_float_samples(
    writer: &mut hound::WavWriter<std::io::BufWriter<std::fs::File>>,
    spec: hound::WavSpec,
    data: &[f32],
) -> Result<()> {
    let fail = |e: hound::Error| VxaError::failed(format!("cannot encode WAV: {e}"));
    match (spec.sample_format, spec.bits_per_sample) {
        (hound::SampleFormat::Float, _) => {
            for s in data {
                writer.write_sample(*s).map_err(fail)?;
            }
        }
        (hound::SampleFormat::Int, bits) if bits <= 16 => {
            for s in data {
                let v = (s * 32768.0).round().clamp(-32768.0, 32767.0) as i16;
                writer.write_sample(v).map_err(fail)?;
            }
        }
        (hound::SampleFormat::Int, bits) => {
            let scale = 2f64.powi(i32::from(bits.min(32)) - 1);
            for s in data {
                let v = (f64::from(*s) * scale).round().clamp(-scale, scale - 1.0) as i32;
                writer.write_sample(v).map_err(fail)?;
            }
        }
    }
    Ok(())
}

/// Join chunk WAVs into `out` as one speaker would read them: each chunk's
/// own leading and trailing silence is cut to [`KEEP_MS`] and the silence
/// between two chunks is made `pauses_ms[i]` long in total (measured from the
/// end of one chunk's speech to the start of the next one's). `pauses_ms[i]` goes
/// between chunk `i` and `i + 1`; the last value repeats when the list is short.
/// Every input must share the first file's rate, channels and sample format.
pub fn join_chunks(paths: &[std::path::PathBuf], out: &Path, pauses_ms: &[u32]) -> Result<()> {
    if paths.is_empty() {
        return Err(VxaError::failed("nothing to concatenate".to_string()));
    }
    let first = read_wav(&paths[0])?;
    let spec = first.spec;
    let channels = usize::from(spec.channels.max(1));
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = out.with_extension("tmp.wav");
    let mut writer = hound::WavWriter::create(&tmp, spec)
        .map_err(|e| VxaError::failed(format!("cannot write {}: {e}", tmp.display())))?;
    let mut pending = Some(first);
    let mut trail_frames = 0usize;
    for (i, path) in paths.iter().enumerate() {
        let wav = match pending.take() {
            Some(wav) => wav,
            None => {
                let wav = read_wav(path)?;
                if wav.spec.sample_rate != spec.sample_rate
                    || wav.spec.channels != spec.channels
                    || wav.spec.sample_format != spec.sample_format
                    || wav.spec.bits_per_sample != spec.bits_per_sample
                {
                    return Err(VxaError::failed(format!(
                        "{} has a different sample format ({} Hz vs {} Hz); resampling is not supported",
                        path.display(),
                        wav.spec.sample_rate,
                        spec.sample_rate
                    )));
                }
                wav
            }
        };
        let trimmed = trim_silence(
            &wav.samples.to_f32(spec.bits_per_sample),
            channels,
            spec.sample_rate,
        );
        if i > 0 {
            let pause_ms = pauses_ms
                .get(i - 1)
                .or_else(|| pauses_ms.last())
                .copied()
                .unwrap_or(0);
            let want = (u64::from(spec.sample_rate) * u64::from(pause_ms) / 1000) as usize;
            let silence = want.saturating_sub(trail_frames + trimmed.lead_frames);
            write_float_samples(&mut writer, spec, &vec![0.0; silence * channels])?;
        }
        write_float_samples(&mut writer, spec, &trimmed.data)?;
        trail_frames = trimmed.trail_frames;
    }
    writer
        .finalize()
        .map_err(|e| VxaError::failed(format!("cannot finish {}: {e}", tmp.display())))?;
    std::fs::rename(&tmp, out)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_tone(path: &Path, rate: u32, samples: usize, freq: f32) {
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer = hound::WavWriter::create(path, spec).unwrap();
        for i in 0..samples {
            let t = i as f32 / rate as f32;
            let v = (t * freq * 2.0 * std::f32::consts::PI).sin() * 0.3;
            writer.write_sample((v * 32767.0) as i16).unwrap();
        }
        writer.finalize().unwrap();
    }

    #[test]
    fn concat_gaps_per_joint() {
        let tmp = tempfile::tempdir().unwrap();
        let (a, b, c) = (
            tmp.path().join("a.wav"),
            tmp.path().join("b.wav"),
            tmp.path().join("c.wav"),
        );
        write_tone(&a, 8000, 8000, 220.0);
        write_tone(&b, 8000, 8000, 220.0);
        write_tone(&c, 8000, 8000, 220.0);
        let out = tmp.path().join("o.wav");
        concat_gaps(&[a, b, c], &out, &[500, 1000]).unwrap();
        // 3 x 1.0 s + 0.5 s + 1.0 s
        assert!((wav_seconds(&out).unwrap() - 4.5).abs() < 0.01);
    }

    #[test]
    fn concat_adds_gap() {
        let tmp = tempfile::tempdir().unwrap();
        let a = tmp.path().join("a.wav");
        let b = tmp.path().join("b.wav");
        let out = tmp.path().join("out.wav");
        write_tone(&a, 24000, 24000, 440.0); // 1 s
        write_tone(&b, 24000, 12000, 220.0); // 0.5 s
        concat(&[a.clone(), b.clone()], &out, 300).unwrap();
        let wav = read_wav(&out).unwrap();
        // 1.0 + 0.5 + 0.3 s gap
        assert!((wav.seconds() - 1.8).abs() < 0.01, "got {}", wav.seconds());
    }

    #[test]
    fn concat_rejects_mixed_rates() {
        let tmp = tempfile::tempdir().unwrap();
        let a = tmp.path().join("a.wav");
        let b = tmp.path().join("b.wav");
        write_tone(&a, 24000, 100, 440.0);
        write_tone(&b, 44100, 100, 440.0);
        let err = concat(&[a, b], &tmp.path().join("o.wav"), 0).unwrap_err();
        assert_eq!(err.code(), 2);
        assert!(err.to_string().contains("resampling"));
    }

    #[test]
    fn seconds_of_wav() {
        let tmp = tempfile::tempdir().unwrap();
        let a = tmp.path().join("a.wav");
        write_tone(&a, 24000, 36000, 440.0);
        assert!((wav_seconds(&a).unwrap() - 1.5).abs() < 0.01);
    }

    /// 16-bit mono WAV: `lead` s of silence, `speech` s of tone, `trail` s of silence.
    fn write_padded(path: &Path, rate: u32, lead: f32, speech: f32, trail: f32) {
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer = hound::WavWriter::create(path, spec).unwrap();
        let n = |s: f32| (s * rate as f32) as usize;
        for _ in 0..n(lead) {
            writer.write_sample(0i16).unwrap();
        }
        for i in 0..n(speech) {
            let v = (i as f32 / rate as f32 * 220.0 * 2.0 * std::f32::consts::PI).sin() * 0.3;
            writer.write_sample((v * 32767.0) as i16).unwrap();
        }
        for _ in 0..n(trail) {
            writer.write_sample(0i16).unwrap();
        }
        writer.finalize().unwrap();
    }

    #[test]
    fn trim_keeps_about_forty_ms_each_side() {
        let rate = 24000u32;
        let mut data = vec![0.0f32; rate as usize / 2]; // 0.5 s silence
        data.extend((0..rate as usize).map(|i| (i as f32 * 0.05).sin() * 0.3)); // 1 s speech
        data.extend(vec![0.0f32; rate as usize]); // 1 s silence
        let t = trim_silence(&data, 1, rate);
        let ms = |frames: usize| frames * 1000 / rate as usize;
        assert!(
            (38..=42).contains(&ms(t.lead_frames)),
            "lead {}",
            ms(t.lead_frames)
        );
        assert!(
            (38..=42).contains(&ms(t.trail_frames)),
            "trail {}",
            ms(t.trail_frames)
        );
        // 1 s speech + 2 x 40 ms, give or take one 10 ms frame.
        assert!(
            (1070..=1100).contains(&ms(t.data.len())),
            "len {}",
            ms(t.data.len())
        );
        // The new edges are faded in and out.
        assert!(t.data[0].abs() < 1e-6);
        assert!(t.data[t.data.len() - 1].abs() < 1e-3);
    }

    #[test]
    fn trim_leaves_a_silent_or_tight_chunk_alone() {
        let silent = vec![0.0f32; 24000];
        assert_eq!(trim_silence(&silent, 1, 24000).data.len(), 24000);
        let tight: Vec<f32> = (0..24000).map(|i| (i as f32 * 0.05).sin() * 0.3).collect();
        let t = trim_silence(&tight, 1, 24000);
        assert_eq!((t.lead_frames, t.trail_frames), (0, 0));
        assert_eq!(t.data.len(), 24000);
    }

    #[test]
    fn join_makes_the_pause_exact_whatever_the_model_left() {
        let tmp = tempfile::tempdir().unwrap();
        let (a, b) = (tmp.path().join("a.wav"), tmp.path().join("b.wav"));
        // The model left 0.6 s of silence at the end of a and 0.4 s at the start of b.
        write_padded(&a, 8000, 0.05, 1.0, 0.6);
        write_padded(&b, 8000, 0.4, 1.0, 0.05);
        let out = tmp.path().join("o.wav");
        join_chunks(&[a, b], &out, &[500]).unwrap();
        // 1.0 + 1.0 speech + 0.5 pause + 2 x 40 ms kept on the outer... the outer edges keep
        // 40 ms each (lead of a: 0.05 s -> 40 ms, trail of b: 0.05 s -> 40 ms).
        let seconds = wav_seconds(&out).unwrap();
        assert!(
            (seconds - (2.0 + 0.04 + 0.5 + 0.04)).abs() < 0.03,
            "got {seconds}"
        );
        // Silence between the two speech runs is the 500 ms asked for.
        let wav = read_wav(&out).unwrap();
        let Samples::I16(v) = wav.samples else {
            panic!()
        };
        let loud: Vec<usize> = v
            .iter()
            .enumerate()
            .filter(|(_, s)| s.unsigned_abs() > 300)
            .map(|(i, _)| i)
            .collect();
        let gap = loud.windows(2).map(|w| w[1] - w[0]).max().unwrap();
        assert!(
            (gap as f32 / 8000.0 - 0.5).abs() < 0.03,
            "gap {}",
            gap as f32 / 8000.0
        );
    }

    #[test]
    fn join_never_shortens_below_the_kept_silence() {
        let tmp = tempfile::tempdir().unwrap();
        let (a, b) = (tmp.path().join("a.wav"), tmp.path().join("b.wav"));
        write_padded(&a, 8000, 0.0, 1.0, 0.3);
        write_padded(&b, 8000, 0.3, 1.0, 0.0);
        let out = tmp.path().join("o.wav");
        join_chunks(&[a, b], &out, &[0]).unwrap();
        // Zero pause: only the 2 x 40 ms of kept silence remain between the two.
        let seconds = wav_seconds(&out).unwrap();
        assert!((seconds - 2.08).abs() < 0.03, "got {seconds}");
    }
}
