use std::io::Cursor;

use hound::{SampleFormat, WavSpec, WavWriter};
use unbound_daw_core::sha256_hex;
use unbound_daw_core::timebase::SampleRate;

use crate::DspError;

use super::{FREEZE_STEREO_CHANNELS, FreezeRenderError};

fn canonical_sample(sample: f32) -> f32 {
    if sample == 0.0 { 0.0_f32 } else { sample }
}

pub fn encode_stereo_f32_wav_bytes(
    sample_rate: SampleRate,
    left: &[f32],
    right: &[f32],
) -> Result<Vec<u8>, FreezeRenderError> {
    let spec = WavSpec {
        channels: FREEZE_STEREO_CHANNELS,
        sample_rate: sample_rate.get(),
        bits_per_sample: 32,
        sample_format: SampleFormat::Float,
    };
    let frames = left.len().min(right.len());
    let estimated_bytes = 64 + frames.saturating_mul(8);
    let mut cursor = Cursor::new(Vec::with_capacity(estimated_bytes));
    {
        let mut writer =
            WavWriter::new(&mut cursor, spec).map_err(|e| DspError::Wav(e.to_string()))?;
        for i in 0..frames {
            writer
                .write_sample(canonical_sample(left[i]))
                .map_err(|e| DspError::Wav(e.to_string()))?;
            writer
                .write_sample(canonical_sample(right[i]))
                .map_err(|e| DspError::Wav(e.to_string()))?;
        }
        writer
            .finalize()
            .map_err(|e| DspError::Wav(e.to_string()))?;
    }
    Ok(cursor.into_inner())
}

pub fn compute_wav_sha256_hex(wav_bytes: &[u8]) -> String {
    sha256_hex(wav_bytes)
}
