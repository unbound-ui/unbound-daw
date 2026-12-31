use core::fmt::Write;

use super::{
    ABSOLUTE_GATE_LUFS, AbSource, DEFAULT_SAMPLE_RATE_HZ, LOUDNESS_FLOOR_LUFS, MasterAbConfig,
    MasterAbError, MasterAbMatcher, PhaseCorrelationMeter, SHORT_TERM_SUBBLOCK_COUNT,
    SlidingLoudnessMeter, measure_stereo_phase, sanitize_sample,
};

const TWO_PI: f64 = core::f64::consts::TAU;

struct StackWriter<const N: usize> {
    buf: [u8; N],
    len: usize,
}

impl<const N: usize> StackWriter<N> {
    fn new() -> Self {
        Self {
            buf: [0; N],
            len: 0,
        }
    }

    fn as_str(&self) -> &str {
        match core::str::from_utf8(&self.buf[..self.len]) {
            Ok(s) => s,
            Err(_) => "",
        }
    }
}

impl<const N: usize> Write for StackWriter<N> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let bytes = s.as_bytes();
        let avail = N.saturating_sub(self.len);
        let take = if bytes.len() < avail {
            bytes.len()
        } else {
            avail
        };
        self.buf[self.len..self.len + take].copy_from_slice(&bytes[..take]);
        self.len += take;
        Ok(())
    }
}

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
}

#[test]
fn config_validation_and_chinese_errors() {
    let errors = [
        MasterAbError::InvalidSampleRate(1_000),
        MasterAbError::InvalidCrossfadeMs(f64::NAN),
        MasterAbError::InvalidMaxMatchGainDb(99.0),
        MasterAbError::InvalidGainSmoothingMs(0.1),
        MasterAbError::BufferLengthMismatch {
            left_a: 4,
            right_a: 4,
            left_b: 4,
            right_b: 2,
        },
        MasterAbError::OutputLengthMismatch {
            expected: 8,
            actual_left: 8,
            actual_right: 4,
        },
    ];
    for err in errors {
        let mut w = StackWriter::<256>::new();
        let _ = write!(&mut w, "{err}");
        let msg = w.as_str();
        assert!(!msg.is_empty());
        assert!(contains_cjk(msg));
    }

    let mut bad = MasterAbConfig::default();
    bad.sample_rate_hz = 4_000;
    assert_eq!(bad.validate(), Err(MasterAbError::InvalidSampleRate(4_000)));
}

#[test]
fn sanitize_non_finite_and_denormal_samples() {
    let (v_nan, bad_nan) = sanitize_sample(f64::NAN);
    assert_eq!(v_nan, 0.0);
    assert!(bad_nan);

    let (v_pos, bad_pos) = sanitize_sample(f64::INFINITY);
    assert_eq!(v_pos, 0.0);
    assert!(bad_pos);

    let (v_neg, bad_neg) = sanitize_sample(f64::NEG_INFINITY);
    assert_eq!(v_neg, 0.0);
    assert!(bad_neg);

    let (v_den, bad_den) = sanitize_sample(1.0e-30);
    assert_eq!(v_den, 0.0);
    assert!(!bad_den);

    let (v_ok, bad_ok) = sanitize_sample(-0.25);
    assert_eq!(v_ok, -0.25);
    assert!(!bad_ok);
}

#[test]
fn k_weighted_loudness_tracks_1khz_sine_and_silence() -> Result<(), MasterAbError> {
    let sr = DEFAULT_SAMPLE_RATE_HZ;
    let mut meter = SlidingLoudnessMeter::new(sr)?;
    assert_eq!(meter.short_term_lufs(), LOUDNESS_FLOOR_LUFS);

    let freq = 1_000.0;
    let total_frames = (sr as usize) * 3;
    let mut n = 0;
    while n < total_frames {
        let t = (n as f64) / (sr as f64);
        let sample = (TWO_PI * freq * t).sin() * 0.5;
        meter.push_stereo(sample, sample);
        n += 1;
    }

    assert_eq!(meter.filled_subblocks(), SHORT_TERM_SUBBLOCK_COUNT);
    let st = meter.short_term_lufs();
    let mo = meter.momentary_lufs();
    assert!(st.is_finite());
    assert!(mo.is_finite());
    assert!((st - mo).abs() < 0.25);
    assert!(st > -8.0 && st < -4.0);

    meter.reset();
    let mut z = 0;
    while z < (sr as usize) {
        meter.push_stereo(0.0, 0.0);
        z += 1;
    }
    assert!(meter.short_term_lufs() <= ABSOLUTE_GATE_LUFS);
    Ok(())
}

#[test]
fn equal_loudness_ab_matching_and_crossfade() -> Result<(), MasterAbError> {
    let sr = DEFAULT_SAMPLE_RATE_HZ;
    let config = MasterAbConfig {
        sample_rate_hz: sr,
        crossfade_ms: 10.0,
        max_match_gain_db: 18.0,
        gain_smoothing_ms: 20.0,
        loudness_match_enabled: true,
    };
    let mut matcher = MasterAbMatcher::new(config)?;

    let freq = 1_000.0;
    let warmup_frames = sr as usize;
    let mut n = 0;
    while n < warmup_frames {
        let t = (n as f64) / (sr as f64);
        let s = (TWO_PI * freq * t).sin();
        let a = s * 0.25;
        let b = s * 0.5;
        let (out_l, out_r) = matcher.process_frame(a, a, b, b);
        assert!(out_l.is_finite() && out_r.is_finite());
        n += 1;
    }

    let snap_a = matcher.snapshot();
    assert_eq!(snap_a.active_source, AbSource::Program);
    assert!((snap_a.mix_position - 0.0).abs() < 1.0e-9);
    assert!(snap_a.match_gain_db < -5.0 && snap_a.match_gain_db > -7.0);

    matcher.set_source(AbSource::Reference);
    let mid_frame = (sr as usize) / 200;
    let mut m = 0;
    while m < mid_frame {
        let t = ((warmup_frames + m) as f64) / (sr as f64);
        let s = (TWO_PI * freq * t).sin();
        let _ = matcher.process_frame(s * 0.25, s * 0.25, s * 0.5, s * 0.5);
        m += 1;
    }
    let snap_mid = matcher.snapshot();
    assert!(snap_mid.mix_position > 0.1 && snap_mid.mix_position < 0.9);

    let settle_frames = (sr as usize) / 5;
    let mut k = 0;
    while k < settle_frames {
        let t = ((warmup_frames + mid_frame + k) as f64) / (sr as f64);
        let s = (TWO_PI * freq * t).sin();
        let _ = matcher.process_frame(s * 0.25, s * 0.25, s * 0.5, s * 0.5);
        k += 1;
    }

    let mut tail = 0;
    while tail < (sr as usize) / 4 {
        let t = ((warmup_frames + mid_frame + settle_frames + tail) as f64) / (sr as f64);
        let s = (TWO_PI * freq * t).sin();
        let (out_l, out_r) = matcher.process_frame(s * 0.25, s * 0.25, s * 0.5, s * 0.5);
        assert!((out_l - s * 0.25).abs() < 0.03);
        assert!((out_r - s * 0.25).abs() < 0.03);
        tail += 1;
    }
    let snap_b = matcher.snapshot();
    assert!((snap_b.mix_position - 1.0).abs() < 1.0e-9);
    Ok(())
}

#[test]
fn stereo_correlation_and_mid_side_ratios() -> Result<(), MasterAbError> {
    let mono = [0.5, -0.5, 0.25, -0.25, 0.8, -0.8];
    let (m_metrics, bad_m) = measure_stereo_phase(&mono, &mono);
    assert_eq!(bad_m, 0);
    assert!((m_metrics.correlation - 1.0).abs() < 1.0e-12);
    assert!(m_metrics.side_energy < 1.0e-20);
    assert!(m_metrics.side_to_mid_ratio < 1.0e-12);
    assert!(m_metrics.side_to_total_ratio < 1.0e-12);

    let inv = [-0.5, 0.5, -0.25, 0.25, -0.8, 0.8];
    let (i_metrics, _) = measure_stereo_phase(&mono, &inv);
    assert!((i_metrics.correlation + 1.0).abs() < 1.0e-12);
    assert!(i_metrics.mid_energy < 1.0e-20);
    assert!((i_metrics.side_to_total_ratio - 1.0).abs() < 1.0e-12);

    let mut meter = PhaseCorrelationMeter::new(DEFAULT_SAMPLE_RATE_HZ, 50.0)?;
    let mut k = 0;
    while k < 2_400 {
        let s = ((k as f64) * 0.1).sin();
        meter.push_stereo(s, 0.0);
        k += 1;
    }
    let p = meter.metrics();
    assert!(p.correlation.abs() < 1.0e-6);
    assert!((p.side_to_mid_ratio - 1.0).abs() < 0.05);
    assert!((p.side_to_total_ratio - 0.5).abs() < 0.05);
    Ok(())
}

#[test]
fn non_finite_inputs_are_contained_and_counted() -> Result<(), MasterAbError> {
    let mut matcher = MasterAbMatcher::new(MasterAbConfig::default())?;
    let a_l = [0.2, f64::NAN, 0.3, f64::INFINITY];
    let a_r = [0.2, 0.1, f64::NEG_INFINITY, 0.1];
    let b_l = [0.4, 0.2, 0.2, f64::NAN];
    let b_r = [0.4, 0.2, 0.2, 0.2];
    let mut out_l = [0.0; 4];
    let mut out_r = [0.0; 4];

    matcher.process_block(&a_l, &a_r, &b_l, &b_r, &mut out_l, &mut out_r)?;
    assert_eq!(matcher.non_finite_count(), 4);
    for sample in out_l.iter().chain(out_r.iter()) {
        assert!(sample.is_finite());
    }
    let snap = matcher.snapshot();
    assert_eq!(snap.non_finite_sanitized_count, 4);
    assert!(snap.program_phase.correlation.is_finite());
    assert!(snap.reference_phase.correlation.is_finite());
    Ok(())
}

#[test]
fn block_size_invariance_and_error_paths() -> Result<(), MasterAbError> {
    let mut single = MasterAbMatcher::new(MasterAbConfig::default())?;
    let mut chunked = MasterAbMatcher::new(MasterAbConfig::default())?;

    let a_l = [0.1, -0.2, 0.3, -0.4, 0.5, -0.3, 0.2, -0.1];
    let a_r = [0.15, -0.18, 0.28, -0.35, 0.45, -0.25, 0.18, -0.05];
    let b_l = [0.2, -0.1, 0.25, -0.3, 0.35, -0.2, 0.15, -0.12];
    let b_r = [0.18, -0.12, 0.22, -0.28, 0.33, -0.22, 0.12, -0.1];

    let mut out_sl = [0.0; 8];
    let mut out_sr = [0.0; 8];
    let mut out_cl = [0.0; 8];
    let mut out_cr = [0.0; 8];

    single.process_block(&a_l, &a_r, &b_l, &b_r, &mut out_sl, &mut out_sr)?;
    chunked.process_block(
        &a_l[..3],
        &a_r[..3],
        &b_l[..3],
        &b_r[..3],
        &mut out_cl[..3],
        &mut out_cr[..3],
    )?;
    chunked.process_block(
        &a_l[3..],
        &a_r[3..],
        &b_l[3..],
        &b_r[3..],
        &mut out_cl[3..],
        &mut out_cr[3..],
    )?;

    assert_eq!(out_sl, out_cl);
    assert_eq!(out_sr, out_cr);
    assert_eq!(single.snapshot(), chunked.snapshot());

    let err = single.process_block(&a_l, &a_r[..4], &b_l, &b_r, &mut out_sl, &mut out_sr);
    assert!(matches!(
        err,
        Err(MasterAbError::BufferLengthMismatch { .. })
    ));

    let err_out = single.process_block(&a_l, &a_r, &b_l, &b_r, &mut out_sl[..4], &mut out_sr);
    assert!(matches!(
        err_out,
        Err(MasterAbError::OutputLengthMismatch { .. })
    ));
    Ok(())
}
