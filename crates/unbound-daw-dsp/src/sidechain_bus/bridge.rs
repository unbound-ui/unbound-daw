use thiserror::Error;
use unbound_daw_core::sidechain_routing::SidechainFilterSpec;

use crate::mastering_chain::{
    MasteringChainError, SidechainCompressor, SidechainCompressorConfig, SidechainSource,
};
use crate::simd_kernels::SIMD_LANE_WIDTH;
use crate::smoother::flush_denormal;

use super::filter::SidechainKeyFilter;
use super::ring_buffer::{DuckingTelemetryFrame, DuckingTelemetryRing};

pub const DEFAULT_MAX_BLOCK_SIZE: usize = 2_048;
pub const DEFAULT_TELEMETRY_HOP_SAMPLES: usize = 64;
const SIDECHAIN_BLOCK_FRAMES: usize = 64;

#[inline]
fn sanitize_sample(value: f64) -> f64 {
    if value.is_finite() {
        flush_denormal(value)
    } else {
        0.0
    }
}

#[inline]
fn sanitize_copy_chunk(src: &[f64], dst: &mut [f64]) {
    let (sc, sr) = src.as_chunks::<SIMD_LANE_WIDTH>();
    let (dc, dr) = dst.as_chunks_mut::<SIMD_LANE_WIDTH>();
    for (s_arr, d_arr) in sc.iter().zip(dc.iter_mut()) {
        for lane in 0..SIMD_LANE_WIDTH {
            d_arr[lane] = sanitize_sample(s_arr[lane]);
        }
    }
    for (s, d) in sr.iter().zip(dr.iter_mut()) {
        *d = sanitize_sample(*s);
    }
}

#[inline]
fn stereo_abs_peak(left: &[f64], right: &[f64]) -> f64 {
    let (lc, lr) = left.as_chunks::<SIMD_LANE_WIDTH>();
    let (rc, rr) = right.as_chunks::<SIMD_LANE_WIDTH>();
    let mut peaks = [0.0_f64; SIMD_LANE_WIDTH];
    for (l_arr, r_arr) in lc.iter().zip(rc.iter()) {
        for lane in 0..SIMD_LANE_WIDTH {
            let p = l_arr[lane].abs().max(r_arr[lane].abs());
            if p > peaks[lane] {
                peaks[lane] = p;
            }
        }
    }
    let mut peak = 0.0_f64;
    for &p in &peaks {
        if p > peak {
            peak = p;
        }
    }
    for (&l, &r) in lr.iter().zip(rr.iter()) {
        let p = l.abs().max(r.abs());
        if p > peak {
            peak = p;
        }
    }
    peak
}

#[inline]
pub fn db_to_linear(db: f64) -> f64 {
    if db.is_finite() {
        let linear = 10.0_f64.powf(db / 20.0);
        if linear.is_finite() {
            flush_denormal(linear)
        } else {
            0.0
        }
    } else {
        0.0
    }
}

#[inline]
pub fn linear_to_db(amplitude: f64) -> f32 {
    let abs = amplitude.abs();
    if abs.is_finite() && abs > 1e-6 {
        (20.0 * abs.log10()).clamp(-60.0, 0.0) as f32
    } else {
        -60.0
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SidechainKeySourceBuffer<'a> {
    pub left: &'a [f64],
    pub right: &'a [f64],
    pub gain_linear: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SidechainBusConfig {
    pub compressor: SidechainCompressorConfig,
    pub filter: SidechainFilterSpec,
    pub sidechain_enabled: bool,
    pub key_listen: bool,
    pub max_block_size: usize,
    pub telemetry_hop_samples: usize,
}

impl Default for SidechainBusConfig {
    fn default() -> Self {
        Self {
            compressor: SidechainCompressorConfig {
                enabled: true,
                sidechain_source: SidechainSource::External,
                threshold_db: -24.0,
                ratio: 8.0,
                attack_ms: 2.0,
                release_ms: 90.0,
                knee_db: 3.0,
                makeup_gain_db: 0.0,
                dry_wet: 1.0,
                sidechain_hpf_hz: 20.0,
                smoothing_tau_ms: 2.0,
            },
            filter: SidechainFilterSpec::default(),
            sidechain_enabled: true,
            key_listen: false,
            max_block_size: DEFAULT_MAX_BLOCK_SIZE,
            telemetry_hop_samples: DEFAULT_TELEMETRY_HOP_SAMPLES,
        }
    }
}

#[derive(Debug, Error)]
pub enum SidechainBusError {
    #[error(transparent)]
    Compressor(#[from] MasteringChainError),
    #[error("侧链音频块长度 {actual} 超出预分配容量 {max_block_size}")]
    BlockExceedsCapacity {
        actual: usize,
        max_block_size: usize,
    },
    #[error("侧链输入输出缓冲区长度不一致：输入 {input_len}，输出 {output_len}")]
    BufferLengthMismatch { input_len: usize, output_len: usize },
    #[error("侧链键控源缓冲区长度不足：期望 {expected}，实际 {actual}")]
    KeySourceLengthMismatch { expected: usize, actual: usize },
}

#[derive(Debug, Clone)]
pub struct SidechainBusProcessor {
    compressor: SidechainCompressor,
    key_filter: SidechainKeyFilter,
    telemetry: DuckingTelemetryRing,
    sidechain_enabled: bool,
    key_listen: bool,
    key_scratch_l: Vec<f64>,
    key_scratch_r: Vec<f64>,
    telemetry_hop_samples: usize,
    hop_counter: usize,
    hop_peak_key: f64,
    hop_peak_main: f64,
    hop_peak_gr: f64,
}

impl SidechainBusProcessor {
    pub fn new(config: SidechainBusConfig, sample_rate_hz: f64) -> Result<Self, SidechainBusError> {
        let mut comp_cfg = config.compressor;
        comp_cfg.sidechain_source = SidechainSource::External;
        let compressor = SidechainCompressor::new(comp_cfg, sample_rate_hz)?;
        let key_filter = SidechainKeyFilter::new(config.filter, sample_rate_hz);
        let cap = config.max_block_size.max(64);
        let hop = config.telemetry_hop_samples.max(1);
        Ok(Self {
            compressor,
            key_filter,
            telemetry: DuckingTelemetryRing::new(),
            sidechain_enabled: config.sidechain_enabled,
            key_listen: config.key_listen,
            key_scratch_l: vec![0.0; cap],
            key_scratch_r: vec![0.0; cap],
            telemetry_hop_samples: hop,
            hop_counter: 0,
            hop_peak_key: 0.0,
            hop_peak_main: 0.0,
            hop_peak_gr: 0.0,
        })
    }

    pub const fn sidechain_enabled(&self) -> bool {
        self.sidechain_enabled
    }

    pub fn set_sidechain_enabled(&mut self, enabled: bool) {
        self.sidechain_enabled = enabled;
        self.compressor.set_enabled(enabled);
    }

    pub const fn key_listen(&self) -> bool {
        self.key_listen
    }

    pub fn set_key_listen(&mut self, key_listen: bool) {
        self.key_listen = key_listen;
    }

    pub fn set_filter_spec(&mut self, spec: SidechainFilterSpec) {
        self.key_filter.set_spec(spec);
    }

    pub const fn filter_spec(&self) -> SidechainFilterSpec {
        self.key_filter.spec()
    }

    pub fn compressor_mut(&mut self) -> &mut SidechainCompressor {
        &mut self.compressor
    }

    pub const fn compressor(&self) -> &SidechainCompressor {
        &self.compressor
    }

    pub const fn telemetry(&self) -> &DuckingTelemetryRing {
        &self.telemetry
    }

    pub fn telemetry_mut(&mut self) -> &mut DuckingTelemetryRing {
        &mut self.telemetry
    }

    pub fn max_block_size(&self) -> usize {
        self.key_scratch_l.len()
    }

    pub fn extract_key_sum_into(
        sources: &[SidechainKeySourceBuffer<'_>],
        len: usize,
        out_l: &mut [f64],
        out_r: &mut [f64],
    ) -> Result<(), SidechainBusError> {
        if out_l.len() < len || out_r.len() < len {
            return Err(SidechainBusError::BlockExceedsCapacity {
                actual: len,
                max_block_size: out_l.len().min(out_r.len()),
            });
        }
        for src in sources {
            if src.left.len() < len || src.right.len() < len {
                return Err(SidechainBusError::KeySourceLengthMismatch {
                    expected: len,
                    actual: src.left.len().min(src.right.len()),
                });
            }
        }
        let (ol_chunks, ol_rem) = out_l[..len].as_chunks_mut::<SIMD_LANE_WIDTH>();
        let (or_chunks, or_rem) = out_r[..len].as_chunks_mut::<SIMD_LANE_WIDTH>();
        for arr in ol_chunks {
            *arr = [0.0_f64; SIMD_LANE_WIDTH];
        }
        for v in ol_rem {
            *v = 0.0_f64;
        }
        for arr in or_chunks {
            *arr = [0.0_f64; SIMD_LANE_WIDTH];
        }
        for v in or_rem {
            *v = 0.0_f64;
        }

        for src in sources {
            let gain = sanitize_sample(src.gain_linear);
            if gain == 0.0 {
                continue;
            }
            let (sl_chunks, sl_rem) = src.left[..len].as_chunks::<SIMD_LANE_WIDTH>();
            let (sr_chunks, sr_rem) = src.right[..len].as_chunks::<SIMD_LANE_WIDTH>();
            let (ol_chunks, ol_rem) = out_l[..len].as_chunks_mut::<SIMD_LANE_WIDTH>();
            let (or_chunks, or_rem) = out_r[..len].as_chunks_mut::<SIMD_LANE_WIDTH>();

            for (((sl, sr), ol), or) in sl_chunks
                .iter()
                .zip(sr_chunks.iter())
                .zip(ol_chunks.iter_mut())
                .zip(or_chunks.iter_mut())
            {
                for lane in 0..SIMD_LANE_WIDTH {
                    let s_l = sanitize_sample(sl[lane]);
                    let s_r = sanitize_sample(sr[lane]);
                    let term_l = sanitize_sample(s_l * gain);
                    let term_r = sanitize_sample(s_r * gain);
                    ol[lane] = sanitize_sample(ol[lane] + term_l);
                    or[lane] = sanitize_sample(or[lane] + term_r);
                }
            }
            for (((&sl, &sr), ol), or) in sl_rem
                .iter()
                .zip(sr_rem.iter())
                .zip(ol_rem.iter_mut())
                .zip(or_rem.iter_mut())
            {
                let s_l = sanitize_sample(sl);
                let s_r = sanitize_sample(sr);
                let term_l = sanitize_sample(s_l * gain);
                let term_r = sanitize_sample(s_r * gain);
                *ol = sanitize_sample(*ol + term_l);
                *or = sanitize_sample(*or + term_r);
            }
        }
        Ok(())
    }

    pub fn process_block_rt(
        &mut self,
        main_in_l: &[f64],
        main_in_r: &[f64],
        key_sources: &[SidechainKeySourceBuffer<'_>],
        out_l: &mut [f64],
        out_r: &mut [f64],
    ) -> Result<(), SidechainBusError> {
        let len = main_in_l.len();
        if main_in_r.len() != len {
            return Err(SidechainBusError::BufferLengthMismatch {
                input_len: len,
                output_len: main_in_r.len(),
            });
        }
        if out_l.len() != len {
            return Err(SidechainBusError::BufferLengthMismatch {
                input_len: len,
                output_len: out_l.len(),
            });
        }
        if out_r.len() != len {
            return Err(SidechainBusError::BufferLengthMismatch {
                input_len: len,
                output_len: out_r.len(),
            });
        }
        if len > self.key_scratch_l.len() {
            return Err(SidechainBusError::BlockExceedsCapacity {
                actual: len,
                max_block_size: self.key_scratch_l.len(),
            });
        }
        if len == 0 {
            return Ok(());
        }

        Self::extract_key_sum_into(
            key_sources,
            len,
            &mut self.key_scratch_l[..len],
            &mut self.key_scratch_r[..len],
        )?;

        let mut main_buf_l = [0.0_f64; SIDECHAIN_BLOCK_FRAMES];
        let mut main_buf_r = [0.0_f64; SIDECHAIN_BLOCK_FRAMES];
        let mut fk_buf_l = [0.0_f64; SIDECHAIN_BLOCK_FRAMES];
        let mut fk_buf_r = [0.0_f64; SIDECHAIN_BLOCK_FRAMES];
        let mut comp_buf_l = [0.0_f64; SIDECHAIN_BLOCK_FRAMES];
        let mut comp_buf_r = [0.0_f64; SIDECHAIN_BLOCK_FRAMES];

        let mut offset = 0usize;
        while offset < len {
            let remaining_hop = self.telemetry_hop_samples - self.hop_counter;
            let chunk_len = (len - offset)
                .min(remaining_hop)
                .min(SIDECHAIN_BLOCK_FRAMES);
            let end = offset + chunk_len;

            sanitize_copy_chunk(&main_in_l[offset..end], &mut main_buf_l[..chunk_len]);
            sanitize_copy_chunk(&main_in_r[offset..end], &mut main_buf_r[..chunk_len]);

            for i in 0..chunk_len {
                let (raw_fk_l, raw_fk_r) = self.key_filter.process_frame(
                    self.key_scratch_l[offset + i],
                    self.key_scratch_r[offset + i],
                );
                if raw_fk_l.is_finite() && raw_fk_r.is_finite() {
                    fk_buf_l[i] = flush_denormal(raw_fk_l);
                    fk_buf_r[i] = flush_denormal(raw_fk_r);
                } else {
                    self.key_filter.reset();
                    fk_buf_l[i] = 0.0;
                    fk_buf_r[i] = 0.0;
                }
            }

            let gr_db = if !self.sidechain_enabled {
                out_l[offset..end].copy_from_slice(&main_buf_l[..chunk_len]);
                out_r[offset..end].copy_from_slice(&main_buf_r[..chunk_len]);
                0.0
            } else {
                self.compressor.process_block(
                    &main_buf_l[..chunk_len],
                    &main_buf_r[..chunk_len],
                    Some((&fk_buf_l[..chunk_len], &fk_buf_r[..chunk_len])),
                    &mut comp_buf_l[..chunk_len],
                    &mut comp_buf_r[..chunk_len],
                )?;
                let raw_gr = self.compressor.last_gain_reduction_db();
                let gr = if raw_gr.is_finite() {
                    raw_gr.max(0.0)
                } else {
                    0.0
                };
                if self.key_listen {
                    out_l[offset..end].copy_from_slice(&fk_buf_l[..chunk_len]);
                    out_r[offset..end].copy_from_slice(&fk_buf_r[..chunk_len]);
                } else {
                    sanitize_copy_chunk(&comp_buf_l[..chunk_len], &mut out_l[offset..end]);
                    sanitize_copy_chunk(&comp_buf_r[..chunk_len], &mut out_r[offset..end]);
                }
                gr
            };

            let key_peak = stereo_abs_peak(&fk_buf_l[..chunk_len], &fk_buf_r[..chunk_len]);
            let main_peak = stereo_abs_peak(&main_buf_l[..chunk_len], &main_buf_r[..chunk_len]);
            if key_peak > self.hop_peak_key {
                self.hop_peak_key = key_peak;
            }
            if main_peak > self.hop_peak_main {
                self.hop_peak_main = main_peak;
            }
            if gr_db > self.hop_peak_gr {
                self.hop_peak_gr = gr_db;
            }

            self.hop_counter += chunk_len;
            if self.hop_counter >= self.telemetry_hop_samples {
                self.telemetry.push(DuckingTelemetryFrame::sanitized(
                    linear_to_db(self.hop_peak_key),
                    linear_to_db(self.hop_peak_main),
                    self.hop_peak_gr as f32,
                ));
                self.hop_counter = 0;
                self.hop_peak_key = 0.0;
                self.hop_peak_main = 0.0;
                self.hop_peak_gr = 0.0;
            }

            offset = end;
        }

        Ok(())
    }
}

#[cfg(test)]
mod bridge_tests {
    use std::f64::consts::PI;

    use assert_no_alloc::assert_no_alloc;
    use unbound_daw_core::sidechain_routing::{SidechainFilterMode, SidechainFilterSpec};

    use super::*;
    use crate::sidechain_bus::TELEMETRY_RING_CAPACITY;

    fn make_processor(block_size: usize, hop_samples: usize) -> SidechainBusProcessor {
        let cfg = SidechainBusConfig {
            filter: SidechainFilterSpec {
                mode: SidechainFilterMode::HighPass,
                cutoff_hz: 120.0,
                q: 0.707,
            },
            max_block_size: block_size,
            telemetry_hop_samples: hop_samples,
            ..SidechainBusConfig::default()
        };
        SidechainBusProcessor::new(cfg, 48_000.0).expect("create processor")
    }

    #[test]
    fn db_to_linear_and_linear_to_db_handle_non_finite_and_overflow() {
        assert_eq!(db_to_linear(f64::NAN), 0.0);
        assert_eq!(db_to_linear(f64::INFINITY), 0.0);
        assert_eq!(db_to_linear(f64::NEG_INFINITY), 0.0);
        assert_eq!(db_to_linear(1.0e10), 0.0);
        assert_eq!(db_to_linear(-1.0e10), 0.0);
        assert!((db_to_linear(0.0) - 1.0).abs() < 1e-12);
        assert!((db_to_linear(-20.0) - 0.1).abs() < 1e-12);

        assert_eq!(linear_to_db(f64::NAN), -60.0);
        assert_eq!(linear_to_db(f64::INFINITY), -60.0);
        assert_eq!(linear_to_db(f64::NEG_INFINITY), -60.0);
        assert_eq!(linear_to_db(0.0), -60.0);
        assert_eq!(linear_to_db(1e-9), -60.0);
        assert_eq!(linear_to_db(2.0), 0.0);
        assert!((linear_to_db(0.1) + 20.0).abs() < 1e-4);
    }

    #[test]
    fn extract_key_sum_rejects_short_source_without_mutating_outputs() {
        let valid = [0.5_f64; 16];
        let short = [0.25_f64; 8];
        let sources = [
            SidechainKeySourceBuffer {
                left: &valid,
                right: &valid,
                gain_linear: 1.0,
            },
            SidechainKeySourceBuffer {
                left: &valid,
                right: &short,
                gain_linear: 1.0,
            },
        ];
        let mut out_l = [0.75_f64; 16];
        let mut out_r = [-0.75_f64; 16];
        let err = SidechainBusProcessor::extract_key_sum_into(&sources, 16, &mut out_l, &mut out_r)
            .expect_err("short key source must fail");
        assert!(matches!(
            err,
            SidechainBusError::KeySourceLengthMismatch {
                expected: 16,
                actual: 8
            }
        ));
        assert!(out_l.iter().all(|&v| v == 0.75));
        assert!(out_r.iter().all(|&v| v == -0.75));
    }

    #[test]
    fn extract_key_sum_rejects_insufficient_output_capacity() {
        let valid = [0.5_f64; 16];
        let sources = [SidechainKeySourceBuffer {
            left: &valid,
            right: &valid,
            gain_linear: 1.0,
        }];
        let mut out_l = [0.0_f64; 16];
        let mut out_r = [0.0_f64; 12];
        let err = SidechainBusProcessor::extract_key_sum_into(&sources, 16, &mut out_l, &mut out_r)
            .expect_err("insufficient output buffer must fail");
        assert!(matches!(
            err,
            SidechainBusError::BlockExceedsCapacity {
                actual: 16,
                max_block_size: 12
            }
        ));
    }

    #[test]
    fn extract_key_sum_sanitizes_non_finite_denormals_and_gain_overflow() {
        let subnormal = f64::MIN_POSITIVE * 0.5;
        let bad_l = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, subnormal];
        let bad_r = [f64::NEG_INFINITY, f64::NAN, subnormal, f64::INFINITY];
        let huge = [f64::MAX, -f64::MAX, 1.0e200, -1.0e200];
        let sources = [
            SidechainKeySourceBuffer {
                left: &bad_l,
                right: &bad_r,
                gain_linear: 1.0,
            },
            SidechainKeySourceBuffer {
                left: &bad_l,
                right: &bad_r,
                gain_linear: f64::NAN,
            },
            SidechainKeySourceBuffer {
                left: &bad_l,
                right: &bad_r,
                gain_linear: 0.0,
            },
            SidechainKeySourceBuffer {
                left: &huge,
                right: &huge,
                gain_linear: 1.0e200,
            },
        ];
        let mut out_l = [9.0_f64; 4];
        let mut out_r = [9.0_f64; 4];
        SidechainBusProcessor::extract_key_sum_into(&sources, 4, &mut out_l, &mut out_r)
            .expect("sanitize key sum");
        assert!(out_l.iter().all(|&v| v == 0.0));
        assert!(out_r.iter().all(|&v| v == 0.0));
    }

    #[test]
    fn process_block_rt_rejects_mismatched_lengths_accurately() {
        let mut proc = make_processor(128, 32);
        let main_l = [0.1_f64; 16];
        let main_r_bad = [0.1_f64; 12];
        let main_r_ok = [0.1_f64; 16];
        let mut out_l_short = [0.5_f64; 14];
        let mut out_l_ok = [0.5_f64; 16];
        let mut out_r_long = [0.5_f64; 20];
        let mut out_r_ok = [0.5_f64; 16];

        let err1 = proc
            .process_block_rt(&main_l, &main_r_bad, &[], &mut out_l_ok, &mut out_r_ok)
            .expect_err("main_r mismatch");
        assert!(matches!(
            err1,
            SidechainBusError::BufferLengthMismatch {
                input_len: 16,
                output_len: 12
            }
        ));

        let err2 = proc
            .process_block_rt(&main_l, &main_r_ok, &[], &mut out_l_short, &mut out_r_ok)
            .expect_err("out_l mismatch");
        assert!(matches!(
            err2,
            SidechainBusError::BufferLengthMismatch {
                input_len: 16,
                output_len: 14
            }
        ));

        let err3 = proc
            .process_block_rt(&main_l, &main_r_ok, &[], &mut out_l_ok, &mut out_r_long)
            .expect_err("out_r longer mismatch");
        assert!(matches!(
            err3,
            SidechainBusError::BufferLengthMismatch {
                input_len: 16,
                output_len: 20
            }
        ));

        assert!(out_l_ok.iter().all(|&v| v == 0.5));
        assert!(out_r_long.iter().all(|&v| v == 0.5));
        assert!(proc.telemetry().is_empty());
    }

    #[test]
    fn process_block_rt_rejects_block_exceeding_capacity() {
        let mut proc = make_processor(64, 16);
        let input = [0.25_f64; 65];
        let mut out_l = [0.3_f64; 65];
        let mut out_r = [0.3_f64; 65];

        let err = proc
            .process_block_rt(&input, &input, &[], &mut out_l, &mut out_r)
            .expect_err("exceeds capacity");
        assert!(matches!(
            err,
            SidechainBusError::BlockExceedsCapacity {
                actual: 65,
                max_block_size: 64
            }
        ));
        assert!(out_l.iter().all(|&v| v == 0.3));
        assert!(proc.telemetry().is_empty());
    }

    #[test]
    fn process_block_rt_handles_zero_length_and_empty_key_sources() {
        let mut proc = make_processor(64, 16);
        let empty: [f64; 0] = [];
        let mut out_empty_l: [f64; 0] = [];
        let mut out_empty_r: [f64; 0] = [];
        proc.process_block_rt(&empty, &empty, &[], &mut out_empty_l, &mut out_empty_r)
            .expect("zero length block");
        assert!(proc.telemetry().is_empty());

        let silence = [0.0_f64; 64];
        let mut out_l = [1.0_f64; 64];
        let mut out_r = [1.0_f64; 64];
        proc.process_block_rt(&silence, &silence, &[], &mut out_l, &mut out_r)
            .expect("silent block");
        assert!(out_l.iter().all(|&v| v == 0.0));
        assert!(out_r.iter().all(|&v| v == 0.0));
        assert_eq!(proc.telemetry().len(), 4);

        let mut frames = [DuckingTelemetryFrame::default(); TELEMETRY_RING_CAPACITY];
        let count = proc.telemetry().copy_ordered_into(&mut frames);
        assert_eq!(count, 4);
        for frame in &frames[..count] {
            assert_eq!(frame.key_level_db, -60.0);
            assert_eq!(frame.main_level_db, -60.0);
            assert_eq!(frame.gain_reduction_db, 0.0);
        }
    }

    #[test]
    fn process_block_rt_sanitizes_non_finite_main_and_key_inputs() {
        let mut proc = make_processor(128, 16);
        let subnormal = f64::MIN_POSITIVE * 0.25;
        let mut main_l = [0.2_f64; 64];
        let mut main_r = [0.2_f64; 64];
        let mut key_l = [0.3_f64; 64];
        let mut key_r = [0.3_f64; 64];
        main_l[0] = f64::NAN;
        main_r[1] = f64::INFINITY;
        main_l[2] = f64::NEG_INFINITY;
        main_r[3] = subnormal;
        key_l[0] = f64::INFINITY;
        key_r[1] = f64::NAN;
        key_l[2] = subnormal;
        key_r[3] = f64::NEG_INFINITY;

        let keys = [SidechainKeySourceBuffer {
            left: &key_l,
            right: &key_r,
            gain_linear: 1.0,
        }];
        let mut out_l = [0.0_f64; 64];
        let mut out_r = [0.0_f64; 64];

        proc.process_block_rt(&main_l, &main_r, &keys, &mut out_l, &mut out_r)
            .expect("normal sanitize");
        assert!(out_l.iter().all(|v| v.is_finite() && !v.is_subnormal()));
        assert!(out_r.iter().all(|v| v.is_finite() && !v.is_subnormal()));

        proc.set_key_listen(true);
        proc.process_block_rt(&main_l, &main_r, &keys, &mut out_l, &mut out_r)
            .expect("key listen sanitize");
        assert!(out_l.iter().all(|v| v.is_finite() && !v.is_subnormal()));
        assert!(out_r.iter().all(|v| v.is_finite() && !v.is_subnormal()));

        proc.set_sidechain_enabled(false);
        proc.process_block_rt(&main_l, &main_r, &keys, &mut out_l, &mut out_r)
            .expect("bypass sanitize");
        assert_eq!(out_l[0], 0.0);
        assert_eq!(out_r[1], 0.0);
        assert_eq!(out_l[2], 0.0);
        assert_eq!(out_r[3], 0.0);

        let mut frames = [DuckingTelemetryFrame::default(); TELEMETRY_RING_CAPACITY];
        let count = proc.telemetry().copy_ordered_into(&mut frames);
        assert!(count > 0);
        for frame in &frames[..count] {
            assert!(frame.key_level_db.is_finite());
            assert!(frame.main_level_db.is_finite());
            assert!(frame.gain_reduction_db.is_finite());
        }
    }

    #[test]
    fn process_block_rt_is_deterministic_across_block_splits() {
        let total = 512;
        let sr = 48_000.0;
        let mut main_l = vec![0.0; total];
        let mut main_r = vec![0.0; total];
        let mut key_l = vec![0.0; total];
        let mut key_r = vec![0.0; total];
        for i in 0..total {
            let t = i as f64 / sr;
            main_l[i] = 0.5 * (2.0 * PI * 110.0 * t).sin();
            main_r[i] = 0.45 * (2.0 * PI * 110.0 * t + 0.3).sin();
            key_l[i] = if (64..256).contains(&i) {
                0.85 * (2.0 * PI * 60.0 * t).sin()
            } else {
                0.0
            };
            key_r[i] = key_l[i];
        }

        let mut proc_whole = make_processor(total, 32);
        let mut proc_split = make_processor(total, 32);

        let mut out_whole_l = vec![0.0; total];
        let mut out_whole_r = vec![0.0; total];
        let whole_keys = [SidechainKeySourceBuffer {
            left: &key_l,
            right: &key_r,
            gain_linear: 1.0,
        }];
        proc_whole
            .process_block_rt(
                &main_l,
                &main_r,
                &whole_keys,
                &mut out_whole_l,
                &mut out_whole_r,
            )
            .expect("whole block");

        let mut out_split_l = vec![0.0; total];
        let mut out_split_r = vec![0.0; total];
        let splits = [64, 128, 32, 288];
        let mut offset = 0;
        for chunk in splits {
            let end = offset + chunk;
            let chunk_keys = [SidechainKeySourceBuffer {
                left: &key_l[offset..end],
                right: &key_r[offset..end],
                gain_linear: 1.0,
            }];
            proc_split
                .process_block_rt(
                    &main_l[offset..end],
                    &main_r[offset..end],
                    &chunk_keys,
                    &mut out_split_l[offset..end],
                    &mut out_split_r[offset..end],
                )
                .expect("split block");
            offset = end;
        }

        let max_diff_l = out_whole_l
            .iter()
            .zip(out_split_l.iter())
            .fold(0.0_f64, |acc, (&a, &b)| acc.max((a - b).abs()));
        let max_diff_r = out_whole_r
            .iter()
            .zip(out_split_r.iter())
            .fold(0.0_f64, |acc, (&a, &b)| acc.max((a - b).abs()));
        assert!(max_diff_l <= 1e-12, "max_diff_l={max_diff_l}");
        assert!(max_diff_r <= 1e-12, "max_diff_r={max_diff_r}");
        assert_eq!(proc_whole.telemetry().len(), proc_split.telemetry().len());
    }

    #[test]
    fn process_block_rt_silence_and_key_listen_zero_alloc() {
        let mut proc = make_processor(128, 32);
        let silence = [0.0_f64; 128];
        let key_bad = [f64::NAN; 128];
        let keys = [SidechainKeySourceBuffer {
            left: &key_bad,
            right: &silence,
            gain_linear: 1.0,
        }];
        let mut out_l = [0.0_f64; 128];
        let mut out_r = [0.0_f64; 128];

        assert_no_alloc(|| {
            proc.process_block_rt(&silence, &silence, &[], &mut out_l, &mut out_r)
                .expect("silent rt");
            proc.set_key_listen(true);
            proc.process_block_rt(&silence, &silence, &keys, &mut out_l, &mut out_r)
                .expect("key listen sanitized rt");
            proc.set_sidechain_enabled(false);
            proc.process_block_rt(&key_bad, &silence, &keys, &mut out_l, &mut out_r)
                .expect("bypass sanitized rt");
        });
        assert!(out_l.iter().all(|&v| v == 0.0));
        assert!(out_r.iter().all(|&v| v == 0.0));
    }
}
