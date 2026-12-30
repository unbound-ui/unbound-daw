use std::collections::BTreeMap;

const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AudioInputFingerprintSpec {
    pub display_name: String,
    pub channels: u16,
    pub default_sample_rate_hz: u32,
}

fn fnv1a_64_normalized(input: &str) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    let mut prev_space = false;
    for byte in input.trim().bytes() {
        let lower = byte.to_ascii_lowercase();
        let is_space = lower.is_ascii_whitespace();
        if is_space {
            if prev_space {
                continue;
            }
            prev_space = true;
            hash ^= u64::from(b' ');
        } else {
            prev_space = false;
            hash ^= u64::from(lower);
        }
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

pub fn build_stable_audio_input_id(
    display_name: &str,
    channels: u16,
    default_sample_rate_hz: u32,
    duplicate_ordinal: usize,
) -> String {
    let name_hash = fnv1a_64_normalized(display_name);
    if duplicate_ordinal == 0 {
        format!("hw:audio-in:{name_hash:016x}:{channels}:{default_sample_rate_hz}")
    } else {
        format!(
            "hw:audio-in:{name_hash:016x}:{channels}:{default_sample_rate_hz}:{duplicate_ordinal}"
        )
    }
}

pub fn assign_stable_audio_input_ids(specs: &[AudioInputFingerprintSpec]) -> Vec<String> {
    let mut seen: BTreeMap<(u64, u16, u32), usize> = BTreeMap::new();
    let mut ids = Vec::with_capacity(specs.len());
    for spec in specs {
        let key = (
            fnv1a_64_normalized(&spec.display_name),
            spec.channels,
            spec.default_sample_rate_hz,
        );
        let ordinal = seen.entry(key).or_insert(0);
        let id = build_stable_audio_input_id(
            &spec.display_name,
            spec.channels,
            spec.default_sample_rate_hz,
            *ordinal,
        );
        *ordinal = ordinal.saturating_add(1);
        ids.push(id);
    }
    ids
}

pub fn convert_i32_to_f32(sample: i32) -> f32 {
    const INV_I32_SCALE: f64 = 1.0 / 2_147_483_648.0;
    ((f64::from(sample)) * INV_I32_SCALE).clamp(-1.0, 1.0) as f32
}

pub fn convert_f64_to_f32(sample: f64) -> f32 {
    if sample.is_finite() {
        (sample as f32).clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

pub fn push_interleaved_i32_into_tap(
    tap: &mut crate::audio_input::AudioRecorderTap,
    samples: &[i32],
    input_channels: u16,
) -> usize {
    let ch = usize::from(input_channels);
    if ch == 0 || samples.len() < ch {
        return 0;
    }
    const SCRATCH_SAMPLES: usize = 512;
    let mut scratch = [0.0_f32; SCRATCH_SAMPLES];
    let frames_per_chunk = (SCRATCH_SAMPLES / ch).max(1);
    let chunk_samples = frames_per_chunk * ch;
    let mut total_pushed = 0usize;

    for chunk in samples.chunks(chunk_samples) {
        let usable = (chunk.len() / ch) * ch;
        if usable == 0 {
            break;
        }
        if usable <= SCRATCH_SAMPLES {
            for (dst, &src) in scratch[..usable].iter_mut().zip(&chunk[..usable]) {
                *dst = convert_i32_to_f32(src);
            }
            total_pushed = total_pushed
                .saturating_add(tap.push_interleaved_f32(&scratch[..usable], input_channels));
        } else {
            for frame in chunk[..usable].chunks_exact(ch) {
                let mut sum_l = 0.0_f32;
                let mut sum_r = 0.0_f32;
                let mut cnt_l = 0_u32;
                let mut cnt_r = 0_u32;
                for (idx, &raw) in frame.iter().enumerate() {
                    let s = convert_i32_to_f32(raw);
                    if idx % 2 == 0 {
                        sum_l += s;
                        cnt_l += 1;
                    } else {
                        sum_r += s;
                        cnt_r += 1;
                    }
                }
                let l = if cnt_l > 0 { sum_l / cnt_l as f32 } else { 0.0 };
                let r = if cnt_r > 0 { sum_r / cnt_r as f32 } else { l };
                let pair = [l, r];
                total_pushed = total_pushed.saturating_add(tap.push_interleaved_f32(&pair, 2));
            }
        }
    }
    total_pushed
}

pub fn push_interleaved_f64_into_tap(
    tap: &mut crate::audio_input::AudioRecorderTap,
    samples: &[f64],
    input_channels: u16,
) -> usize {
    let ch = usize::from(input_channels);
    if ch == 0 || samples.len() < ch {
        return 0;
    }
    const SCRATCH_SAMPLES: usize = 512;
    let mut scratch = [0.0_f32; SCRATCH_SAMPLES];
    let frames_per_chunk = (SCRATCH_SAMPLES / ch).max(1);
    let chunk_samples = frames_per_chunk * ch;
    let mut total_pushed = 0usize;

    for chunk in samples.chunks(chunk_samples) {
        let usable = (chunk.len() / ch) * ch;
        if usable == 0 {
            break;
        }
        if usable <= SCRATCH_SAMPLES {
            for (dst, &src) in scratch[..usable].iter_mut().zip(&chunk[..usable]) {
                *dst = convert_f64_to_f32(src);
            }
            total_pushed = total_pushed
                .saturating_add(tap.push_interleaved_f32(&scratch[..usable], input_channels));
        } else {
            for frame in chunk[..usable].chunks_exact(ch) {
                let mut sum_l = 0.0_f32;
                let mut sum_r = 0.0_f32;
                let mut cnt_l = 0_u32;
                let mut cnt_r = 0_u32;
                for (idx, &raw) in frame.iter().enumerate() {
                    let s = convert_f64_to_f32(raw);
                    if idx % 2 == 0 {
                        sum_l += s;
                        cnt_l += 1;
                    } else {
                        sum_r += s;
                        cnt_r += 1;
                    }
                }
                let l = if cnt_l > 0 { sum_l / cnt_l as f32 } else { 0.0 };
                let r = if cnt_r > 0 { sum_r / cnt_r as f32 } else { l };
                let pair = [l, r];
                total_pushed = total_pushed.saturating_add(tap.push_interleaved_f32(&pair, 2));
            }
        }
    }
    total_pushed
}
