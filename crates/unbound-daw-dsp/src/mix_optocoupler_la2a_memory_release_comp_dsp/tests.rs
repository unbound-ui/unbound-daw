use core::fmt::{self, Write};

use super::{
    OptoCompressor, OptoConfig, OptoError, OptoMode, abs_f64, db_to_linear, exp_approx,
    linear_to_db, ln_approx, tanh_approx,
};

struct FixedTextBuf<'a> {
    bytes: &'a mut [u8],
    len: usize,
}

impl<'a> FixedTextBuf<'a> {
    fn new(bytes: &'a mut [u8]) -> Self {
        Self { bytes, len: 0 }
    }

    fn as_str(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.len]).unwrap_or("")
    }
}

impl Write for FixedTextBuf<'_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let src = s.as_bytes();
        let end = self.len.saturating_add(src.len());
        if end > self.bytes.len() {
            return Err(fmt::Error);
        }
        self.bytes[self.len..end].copy_from_slice(src);
        self.len = end;
        Ok(())
    }
}

fn err_contains(err: OptoError, needle: &str) -> bool {
    let mut raw = [0u8; 256];
    let mut buf = FixedTextBuf::new(&mut raw);
    write!(buf, "{err}").is_ok() && buf.as_str().contains(needle)
}

fn sine_sample(sample_rate: f64, freq_hz: f64, frame: usize, amp: f64) -> f32 {
    let phase = 2.0 * 3.141_592_653_589_793 * freq_hz * (frame as f64) / sample_rate;
    let wrapped = phase - ((phase / 6.283_185_307_179_586) as i64 as f64) * 6.283_185_307_179_586;
    let s = sin_approx(wrapped);
    (s * amp) as f32
}

fn sin_approx(x: f64) -> f64 {
    let mut t = x;
    if t > 3.141_592_653_589_793 {
        t -= 6.283_185_307_179_586;
    } else if t < -3.141_592_653_589_793 {
        t += 6.283_185_307_179_586;
    }
    let t2 = t * t;
    t * (1.0 - t2 * (1.0 / 6.0 - t2 * (1.0 / 120.0 - t2 * (1.0 / 5_040.0 - t2 / 362_880.0))))
}

#[test]
fn math_helpers_accuracy() {
    assert!(abs_f64(exp_approx(0.0) - 1.0) < 1.0e-6);
    assert!(abs_f64(ln_approx(1.0)) < 1.0e-6);
    assert!(abs_f64(ln_approx(exp_approx(2.3)) - 2.3) < 1.0e-5);
    assert!(abs_f64(db_to_linear(0.0) - 1.0) < 1.0e-6);
    assert!(abs_f64(db_to_linear(-6.0) - 0.501_187_2) < 1.0e-4);
    assert!(abs_f64(linear_to_db(db_to_linear(-12.5)) - (-12.5)) < 1.0e-4);
    assert!(abs_f64(tanh_approx(0.0)) < 1.0e-6);
    assert!(abs_f64(tanh_approx(12.0) - 1.0) < 1.0e-6);
    assert!(abs_f64(tanh_approx(-12.0) + 1.0) < 1.0e-6);
}

#[test]
fn config_validation_and_chinese_errors() {
    let default_cfg = OptoConfig::default();
    assert!(OptoCompressor::new(default_cfg).is_ok());

    let mut bad_sr = default_cfg;
    bad_sr.sample_rate_hz = 1_000.0;
    assert_eq!(
        OptoCompressor::new(bad_sr).err(),
        Some(OptoError::InvalidSampleRate)
    );
    assert!(err_contains(OptoError::InvalidSampleRate, "采样率"));

    let mut bad_pr = default_cfg;
    bad_pr.peak_reduction = 120.0;
    assert_eq!(
        OptoCompressor::new(bad_pr).err(),
        Some(OptoError::InvalidPeakReduction)
    );
    assert!(err_contains(OptoError::InvalidPeakReduction, "峰值衰减量"));

    let mut bad_mix = default_cfg;
    bad_mix.mix = f64::NAN;
    assert_eq!(
        OptoCompressor::new(bad_mix).err(),
        Some(OptoError::InvalidMix)
    );

    let mut bad_link = default_cfg;
    bad_link.stereo_link = -0.1;
    assert_eq!(
        OptoCompressor::new(bad_link).err(),
        Some(OptoError::InvalidStereoLink)
    );

    let mut bad_tau = default_cfg;
    bad_tau.memory_tau_sec = 99.0;
    assert_eq!(
        OptoCompressor::new(bad_tau).err(),
        Some(OptoError::InvalidMemoryTauSec)
    );
}

#[test]
fn silence_stays_silent() {
    let mut comp = OptoCompressor::new(OptoConfig::default()).ok();
    if let Some(ref mut c) = comp {
        for _ in 0..4096 {
            let (l, r) = c.process_stereo_frame(0.0, 0.0);
            assert_eq!(l, 0.0);
            assert_eq!(r, 0.0);
        }
        let tel = c.telemetry();
        assert!(tel.gain_reduction_db < 1.0e-6);
        assert!(tel.memory_charge < 1.0e-6);
        assert_eq!(tel.processed_frames, 4096);
    } else {
        assert!(comp.is_some());
    }
}

#[test]
fn limit_mode_compresses_harder_than_compress_mode() {
    let base = OptoConfig {
        peak_reduction: 65.0,
        threshold_db: -20.0,
        tube_drive: 0.0,
        ..OptoConfig::default()
    };
    let mut comp = OptoCompressor::new(OptoConfig {
        mode: OptoMode::Compress,
        ..base
    })
    .ok();
    let mut lim = OptoCompressor::new(OptoConfig {
        mode: OptoMode::Limit,
        ..base
    })
    .ok();
    if let (Some(c), Some(l)) = (comp.as_mut(), lim.as_mut()) {
        for i in 0..24_000 {
            let s = sine_sample(48_000.0, 440.0, i, 0.85);
            let _ = c.process_mono_sample(s);
            let _ = l.process_mono_sample(s);
        }
        assert!(c.telemetry().gain_reduction_db > 4.0);
        assert!(l.telemetry().gain_reduction_db > c.telemetry().gain_reduction_db + 2.0);
    } else {
        assert!(comp.is_some() && lim.is_some());
    }
}

#[test]
fn t4b_memory_release_slows_after_sustained_overload() {
    let cfg = OptoConfig {
        peak_reduction: 75.0,
        threshold_db: -24.0,
        memory_amount: 1.0,
        fast_release_ms: 40.0,
        slow_release_ms: 900.0,
        memory_tau_sec: 3.0,
        ..OptoConfig::default()
    };
    let mut short_burst = OptoCompressor::new(cfg).ok();
    let mut long_burst = OptoCompressor::new(cfg).ok();
    if let (Some(short_c), Some(long_c)) = (short_burst.as_mut(), long_burst.as_mut()) {
        for i in 0..2_400 {
            let s = sine_sample(48_000.0, 500.0, i, 0.9);
            let _ = short_c.process_mono_sample(s);
        }
        for i in 0..96_000 {
            let s = sine_sample(48_000.0, 500.0, i, 0.9);
            let _ = long_c.process_mono_sample(s);
        }
        assert!(long_c.telemetry().memory_charge > short_c.telemetry().memory_charge);

        for _ in 0..14_400 {
            let _ = short_c.process_mono_sample(0.0);
            let _ = long_c.process_mono_sample(0.0);
        }
        assert!(long_c.telemetry().gain_reduction_db > short_c.telemetry().gain_reduction_db);
    } else {
        assert!(short_burst.is_some() && long_burst.is_some());
    }
}

#[test]
fn emphasis_increases_high_frequency_sensitivity() {
    let cfg = OptoConfig {
        peak_reduction: 60.0,
        emphasis: 100.0,
        threshold_db: -20.0,
        tube_drive: 0.0,
        ..OptoConfig::default()
    };
    let mut low_c = OptoCompressor::new(cfg).ok();
    let mut high_c = OptoCompressor::new(cfg).ok();
    if let (Some(lo), Some(hi)) = (low_c.as_mut(), high_c.as_mut()) {
        for i in 0..16_000 {
            let s_lo = sine_sample(48_000.0, 120.0, i, 0.6);
            let s_hi = sine_sample(48_000.0, 6_000.0, i, 0.6);
            let _ = lo.process_mono_sample(s_lo);
            let _ = hi.process_mono_sample(s_hi);
        }
        assert!(hi.telemetry().gain_reduction_db > lo.telemetry().gain_reduction_db + 1.0);
    } else {
        assert!(low_c.is_some() && high_c.is_some());
    }
}

#[test]
fn stereo_link_and_dual_mono_behave_correctly() {
    let linked_cfg = OptoConfig {
        peak_reduction: 70.0,
        stereo_link: 1.0,
        threshold_db: -22.0,
        ..OptoConfig::default()
    };
    let dual_cfg = OptoConfig {
        stereo_link: 0.0,
        ..linked_cfg
    };
    let mut linked = OptoCompressor::new(linked_cfg).ok();
    let mut dual = OptoCompressor::new(dual_cfg).ok();
    if let (Some(lk), Some(du)) = (linked.as_mut(), dual.as_mut()) {
        for i in 0..12_000 {
            let s = sine_sample(48_000.0, 440.0, i, 0.9);
            let _ = lk.process_stereo_frame(s, 0.0);
            let _ = du.process_stereo_frame(s, 0.0);
        }
        let lk_tel = lk.telemetry();
        let du_tel = du.telemetry();
        assert!(abs_f64(lk_tel.left_gain_reduction_db - lk_tel.right_gain_reduction_db) < 1.0e-6);
        assert!(du_tel.left_gain_reduction_db > 5.0);
        assert!(du_tel.right_gain_reduction_db < 1.0e-6);
    } else {
        assert!(linked.is_some() && dual.is_some());
    }
}

#[test]
fn bypass_and_mix_dry_passthrough() {
    let bypass_cfg = OptoConfig {
        bypass: true,
        ..OptoConfig::default()
    };
    let dry_cfg = OptoConfig {
        mix: 0.0,
        makeup_gain_db: 12.0,
        ..OptoConfig::default()
    };
    let mut bp = OptoCompressor::new(bypass_cfg).ok();
    let mut dry = OptoCompressor::new(dry_cfg).ok();
    if let (Some(b), Some(d)) = (bp.as_mut(), dry.as_mut()) {
        for i in 0..256 {
            let x = sine_sample(48_000.0, 330.0, i, 0.7);
            assert!(abs_f64((b.process_mono_sample(x) - x) as f64) < 1.0e-6);
            assert!(abs_f64((d.process_mono_sample(x) - x) as f64) < 1.0e-6);
        }
    } else {
        assert!(bp.is_some() && dry.is_some());
    }
}

#[test]
fn reset_clears_state_and_telemetry() {
    let mut comp = OptoCompressor::new(OptoConfig {
        peak_reduction: 80.0,
        ..OptoConfig::default()
    })
    .ok();
    if let Some(ref mut c) = comp {
        for i in 0..10_000 {
            let _ = c.process_mono_sample(sine_sample(48_000.0, 880.0, i, 0.9));
        }
        assert!(c.telemetry().gain_reduction_db > 3.0);
        c.reset();
        let tel = c.telemetry();
        assert_eq!(tel.gain_reduction_db, 0.0);
        assert_eq!(tel.fast_cell_state, 0.0);
        assert_eq!(tel.slow_cell_state, 0.0);
        assert_eq!(tel.memory_charge, 0.0);
        assert_eq!(tel.processed_frames, 0);
    } else {
        assert!(comp.is_some());
    }
}

#[test]
fn sanitizes_non_finite_inputs_and_validates_slice_lengths() {
    let mut comp = OptoCompressor::new(OptoConfig::default()).ok();
    if let Some(ref mut c) = comp {
        let out_nan = c.process_mono_sample(f32::NAN);
        let out_inf = c.process_mono_sample(f32::INFINITY);
        let out_ninf = c.process_mono_sample(f32::NEG_INFINITY);
        assert!(out_nan.is_finite());
        assert!(out_inf.is_finite());
        assert!(out_ninf.is_finite());

        let mut left = [0.1_f32; 8];
        let mut right = [0.1_f32; 7];
        assert_eq!(
            c.process_stereo_slice(&mut left, &mut right),
            Err(OptoError::BufferLengthMismatch)
        );
        let mut odd = [0.1_f32; 5];
        assert_eq!(
            c.process_interleaved_stereo(&mut odd),
            Err(OptoError::OddInterleavedLength)
        );
    } else {
        assert!(comp.is_some());
    }
}

#[test]
fn deterministic_processing_and_mono_slice() {
    let cfg = OptoConfig {
        peak_reduction: 60.0,
        tube_drive: 0.35,
        ..OptoConfig::default()
    };
    let mut a = OptoCompressor::new(cfg).ok();
    let mut b = OptoCompressor::new(cfg).ok();
    if let (Some(ca), Some(cb)) = (a.as_mut(), b.as_mut()) {
        let mut buf_a = [0.0_f32; 2048];
        for (i, sample) in buf_a.iter_mut().enumerate() {
            *sample = sine_sample(48_000.0, 220.0, i, 0.8);
        }
        let mut buf_b = buf_a;
        ca.process_mono_slice(&mut buf_a);
        cb.process_mono_slice(&mut buf_b);
        assert_eq!(buf_a, buf_b);
        assert_eq!(ca.telemetry(), cb.telemetry());
    } else {
        assert!(a.is_some() && b.is_some());
    }
}
