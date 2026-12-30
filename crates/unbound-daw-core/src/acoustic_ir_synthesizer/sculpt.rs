use std::f64::consts::PI;

use super::types::{AcousticSynthError, EnvelopeNode, IrSculptParams, TrueStereoIrBuffer};

pub fn apply_ir_sculpting(
    raw: &TrueStereoIrBuffer,
    sculpt: &IrSculptParams,
) -> Result<TrueStereoIrBuffer, AcousticSynthError> {
    raw.validate()?;
    validate_sculpt_params(sculpt)?;

    let sr = raw.sample_rate as f64;
    let mut ll = resample_channel(&raw.ll, sculpt.time_stretch_ratio);
    let mut lr = resample_channel(&raw.lr, sculpt.time_stretch_ratio);
    let mut rl = resample_channel(&raw.rl, sculpt.time_stretch_ratio);
    let mut rr = resample_channel(&raw.rr, sculpt.time_stretch_ratio);

    if sculpt.reverse {
        ll.reverse();
        lr.reverse();
        rl.reverse();
        rr.reverse();
    }

    let len = ll.len();
    apply_early_late_and_amp_envelope(&mut ll, sr, sculpt);
    apply_early_late_and_amp_envelope(&mut lr, sr, sculpt);
    apply_early_late_and_amp_envelope(&mut rl, sr, sculpt);
    apply_early_late_and_amp_envelope(&mut rr, sr, sculpt);

    apply_tone_and_filter_envelope(&mut ll, sr, sculpt);
    apply_tone_and_filter_envelope(&mut lr, sr, sculpt);
    apply_tone_and_filter_envelope(&mut rl, sr, sculpt);
    apply_tone_and_filter_envelope(&mut rr, sr, sculpt);

    apply_stereo_width(&mut ll, &mut lr, sculpt.stereo_width_pct);
    apply_stereo_width(&mut rl, &mut rr, sculpt.stereo_width_pct);

    let pre_delay_frames =
        ((sculpt.pre_delay_ms * 0.001 * sr).round() as usize).min(sr as usize * 2);
    if pre_delay_frames > 0 {
        ll = prepend_zeros(ll, pre_delay_frames);
        lr = prepend_zeros(lr, pre_delay_frames);
        rl = prepend_zeros(rl, pre_delay_frames);
        rr = prepend_zeros(rr, pre_delay_frames);
    }

    let out_frames = len + pre_delay_frames;
    Ok(TrueStereoIrBuffer {
        sample_rate: raw.sample_rate,
        frame_count: out_frames,
        ll: ll.into_iter().map(|v| v as f32).collect(),
        lr: lr.into_iter().map(|v| v as f32).collect(),
        rl: rl.into_iter().map(|v| v as f32).collect(),
        rr: rr.into_iter().map(|v| v as f32).collect(),
    })
}

fn validate_sculpt_params(sculpt: &IrSculptParams) -> Result<(), AcousticSynthError> {
    if !sculpt.pre_delay_ms.is_finite() || sculpt.pre_delay_ms < 0.0 || sculpt.pre_delay_ms > 2000.0
    {
        return Err(AcousticSynthError::InvalidSculptParam("pre_delay_ms"));
    }
    if !sculpt.time_stretch_ratio.is_finite()
        || sculpt.time_stretch_ratio < 0.1
        || sculpt.time_stretch_ratio > 8.0
    {
        return Err(AcousticSynthError::InvalidSculptParam("time_stretch_ratio"));
    }
    if !sculpt.early_late_split_ms.is_finite() || sculpt.early_late_split_ms < 0.0 {
        return Err(AcousticSynthError::InvalidSculptParam(
            "early_late_split_ms",
        ));
    }
    if !sculpt.early_gain_db.is_finite() || !sculpt.late_gain_db.is_finite() {
        return Err(AcousticSynthError::InvalidSculptParam("early_or_late_gain"));
    }
    if !sculpt.stereo_width_pct.is_finite()
        || sculpt.stereo_width_pct < 0.0
        || sculpt.stereo_width_pct > 200.0
    {
        return Err(AcousticSynthError::InvalidSculptParam("stereo_width_pct"));
    }
    if !sculpt.low_cut_hz.is_finite()
        || !sculpt.high_cut_hz.is_finite()
        || sculpt.low_cut_hz < 10.0
        || sculpt.high_cut_hz <= sculpt.low_cut_hz
    {
        return Err(AcousticSynthError::InvalidSculptParam("cut_frequencies"));
    }
    Ok(())
}

fn resample_channel(input: &[f32], ratio: f64) -> Vec<f64> {
    let n = input.len();
    if n == 0 {
        return Vec::new();
    }
    if (ratio - 1.0).abs() <= 1e-12 {
        return input.iter().map(|&v| v as f64).collect();
    }
    let out_len = ((n as f64) * ratio).round().max(1.0) as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let pos = (i as f64) / ratio;
        let idx = pos.floor() as isize;
        let frac = pos - (idx as f64);
        let p0 = sample_clamped(input, idx - 1);
        let p1 = sample_clamped(input, idx);
        let p2 = sample_clamped(input, idx + 1);
        let p3 = sample_clamped(input, idx + 2);
        let val = catmull_rom(p0, p1, p2, p3, frac);
        out.push(val);
    }
    out
}

fn sample_clamped(buf: &[f32], idx: isize) -> f64 {
    let clamped = idx.clamp(0, (buf.len().saturating_sub(1)) as isize) as usize;
    buf[clamped] as f64
}

fn catmull_rom(p0: f64, p1: f64, p2: f64, p3: f64, t: f64) -> f64 {
    let t2 = t * t;
    let t3 = t2 * t;
    0.5 * ((2.0 * p1)
        + (-p0 + p2) * t
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3)
}

fn db_to_linear(db: f64) -> f64 {
    if db <= -120.0 {
        0.0
    } else {
        10.0_f64.powf(db / 20.0)
    }
}

fn apply_early_late_and_amp_envelope(buf: &mut [f64], sr: f64, sculpt: &IrSculptParams) {
    let len = buf.len();
    if len == 0 {
        return;
    }
    let early_gain = db_to_linear(sculpt.early_gain_db);
    let late_gain = db_to_linear(sculpt.late_gain_db);
    let split_sample = sculpt.early_late_split_ms * 0.001 * sr;
    let xfade_half = (0.0025 * sr).max(1.0);
    let denom = (len.saturating_sub(1)).max(1) as f64;
    let amp_is_unity = is_flat_unity(&sculpt.amp_envelope);
    let gains_unity = (early_gain - 1.0).abs() <= 1e-12 && (late_gain - 1.0).abs() <= 1e-12;
    if amp_is_unity && gains_unity {
        return;
    }
    for (i, sample) in buf.iter_mut().enumerate() {
        let i_f = i as f64;
        let split_gain = if gains_unity {
            1.0
        } else if i_f <= split_sample - xfade_half {
            early_gain
        } else if i_f >= split_sample + xfade_half {
            late_gain
        } else {
            let u = (i_f - (split_sample - xfade_half)) / (2.0 * xfade_half);
            let blend = 0.5 - 0.5 * (PI * u).cos();
            early_gain + (late_gain - early_gain) * blend
        };
        let env_gain = if amp_is_unity {
            1.0
        } else {
            IrSculptParams::sample_envelope(&sculpt.amp_envelope, i_f / denom)
        };
        *sample *= split_gain * env_gain;
    }
}

fn is_flat_unity(nodes: &[EnvelopeNode]) -> bool {
    nodes.is_empty() || nodes.iter().all(|n| (n.value_norm - 1.0).abs() <= 1e-9)
}

fn apply_tone_and_filter_envelope(buf: &mut [f64], sr: f64, sculpt: &IrSculptParams) {
    let len = buf.len();
    if len == 0 {
        return;
    }
    let nyquist = 0.5 * sr;
    let apply_hp = sculpt.low_cut_hz > 20.5;
    let filter_env_flat = is_flat_unity(&sculpt.filter_envelope);
    let apply_lp = sculpt.high_cut_hz < (nyquist * 0.82) || !filter_env_flat;

    if apply_hp {
        let fc = sculpt.low_cut_hz.clamp(20.0, nyquist * 0.45);
        let mut ic1 = 0.0_f64;
        let mut ic2 = 0.0_f64;
        let g = (PI * fc / sr).tan();
        let k = std::f64::consts::SQRT_2;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        for sample in buf.iter_mut() {
            let v0 = *sample;
            let v3 = v0 - ic2;
            let v1 = a1 * ic1 + a2 * v3;
            let v2 = ic2 + a2 * ic1 + a3 * v3;
            ic1 = 2.0 * v1 - ic1;
            ic2 = 2.0 * v2 - ic2;
            *sample = v0 - k * v1 - v2;
        }
    }

    if apply_lp {
        let max_fc = sculpt.high_cut_hz.clamp(100.0, nyquist * 0.45);
        let min_fc = (sculpt.low_cut_hz * 1.5).clamp(80.0, max_fc);
        let denom = (len.saturating_sub(1)).max(1) as f64;
        let mut ic1 = 0.0_f64;
        let mut ic2 = 0.0_f64;
        let k = std::f64::consts::SQRT_2;
        for (i, sample) in buf.iter_mut().enumerate() {
            let env = if filter_env_flat {
                1.0
            } else {
                IrSculptParams::sample_envelope(&sculpt.filter_envelope, (i as f64) / denom)
            };
            let fc = (min_fc * (max_fc / min_fc).powf(env)).clamp(80.0, nyquist * 0.45);
            let g = (PI * fc / sr).tan();
            let a1 = 1.0 / (1.0 + g * (g + k));
            let a2 = g * a1;
            let a3 = g * a2;
            let v0 = *sample;
            let v3 = v0 - ic2;
            let v1 = a1 * ic1 + a2 * v3;
            let v2 = ic2 + a2 * ic1 + a3 * v3;
            ic1 = 2.0 * v1 - ic1;
            ic2 = 2.0 * v2 - ic2;
            *sample = v2;
        }
    }
}

fn apply_stereo_width(ch_a: &mut [f64], ch_b: &mut [f64], stereo_width_pct: f64) {
    let width = (stereo_width_pct / 100.0).clamp(0.0, 2.0);
    if (width - 1.0).abs() <= 1e-12 {
        return;
    }
    for (a, b) in ch_a.iter_mut().zip(ch_b.iter_mut()) {
        let mid = 0.5 * (*a + *b);
        let side = 0.5 * (*a - *b) * width;
        *a = mid + side;
        *b = mid - side;
    }
}

fn prepend_zeros(data: Vec<f64>, count: usize) -> Vec<f64> {
    let mut out = vec![0.0_f64; count + data.len()];
    out[count..].copy_from_slice(&data);
    out
}
