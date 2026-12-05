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
pub fn concat_gaps(paths: &[std::path::PathBuf], out: &Path, gaps_ms: &[u32]) -> Result<()> {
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
}
