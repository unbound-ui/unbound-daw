use thiserror::Error;
use unbound_daw_core::sidechain_routing::SidechainFilterSpec;

use crate::mastering_chain::{
    MasteringChainError, SidechainCompressor, SidechainCompressorConfig, SidechainSource,
};
use crate::pdc_graph::{
    PdcGraphError, SidechainAlignBridge, SidechainAlignPlan, SidechainAlignSpec, StereoSlice,
    StereoSliceMut,
};
use crate::smoother::flush_denormal;

use super::filter::SidechainKeyFilter;
use super::ring_buffer::{DuckingTelemetryFrame, DuckingTelemetryRing};

pub const DEFAULT_MAX_BLOCK_SIZE: usize = 2_048;
pub const DEFAULT_TELEMETRY_HOP_SAMPLES: usize = 64;

#[inline]
pub fn db_to_linear(db: f64) -> f64 {
    if db.is_finite() {
        10.0_f64.powf(db / 20.0)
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
    #[error(transparent)]
    PdcAlign(#[from] PdcGraphError),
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
    main_aligned_l: Vec<f64>,
    main_aligned_r: Vec<f64>,
    key_aligned_l: Vec<f64>,
    key_aligned_r: Vec<f64>,
    pdc_align: Option<SidechainAlignBridge>,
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
            main_aligned_l: vec![0.0; cap],
            main_aligned_r: vec![0.0; cap],
            key_aligned_l: vec![0.0; cap],
            key_aligned_r: vec![0.0; cap],
            pdc_align: None,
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

    pub fn configure_pdc_alignment(
        &mut self,
        main_path_latency_samples: usize,
        key_path_latency_samples: usize,
        max_delay_samples: usize,
    ) -> Result<SidechainAlignPlan, SidechainBusError> {
        let cap = self.key_scratch_l.len();
        let bridge = SidechainAlignBridge::new(SidechainAlignSpec {
            main_path_latency_samples,
            key_path_latency_samples,
            max_delay_samples: max_delay_samples
                .max(main_path_latency_samples)
                .max(key_path_latency_samples),
            max_block_size: cap,
        })?;
        let plan = bridge.plan();
        self.pdc_align = Some(bridge);
        Ok(plan)
    }

    pub fn pdc_align_plan(&self) -> Option<SidechainAlignPlan> {
        self.pdc_align.as_ref().map(SidechainAlignBridge::plan)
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
        for i in 0..len {
            out_l[i] = 0.0;
            out_r[i] = 0.0;
        }
        for src in sources {
            if src.left.len() < len || src.right.len() < len {
                return Err(SidechainBusError::KeySourceLengthMismatch {
                    expected: len,
                    actual: src.left.len().min(src.right.len()),
                });
            }
            let gain = if src.gain_linear.is_finite() {
                src.gain_linear
            } else {
                0.0
            };
            for i in 0..len {
                let sl = if src.left[i].is_finite() {
                    src.left[i]
                } else {
                    0.0
                };
                let sr = if src.right[i].is_finite() {
                    src.right[i]
                } else {
                    0.0
                };
                out_l[i] += sl * gain;
                out_r[i] += sr * gain;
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
        if main_in_r.len() != len || out_l.len() != len || out_r.len() != len {
            return Err(SidechainBusError::BufferLengthMismatch {
                input_len: len,
                output_len: out_l.len().min(out_r.len()).min(main_in_r.len()),
            });
        }
        if len > self.key_scratch_l.len() {
            return Err(SidechainBusError::BlockExceedsCapacity {
                actual: len,
                max_block_size: self.key_scratch_l.len(),
            });
        }

        Self::extract_key_sum_into(
            key_sources,
            len,
            &mut self.key_scratch_l[..len],
            &mut self.key_scratch_r[..len],
        )?;

        let (main_src_l, main_src_r, key_src_l, key_src_r): (&[f64], &[f64], &[f64], &[f64]) =
            if let Some(align) = &mut self.pdc_align {
                align.align_block(
                    StereoSlice {
                        left: main_in_l,
                        right: main_in_r,
                    },
                    StereoSlice {
                        left: &self.key_scratch_l[..len],
                        right: &self.key_scratch_r[..len],
                    },
                    StereoSliceMut {
                        left: &mut self.main_aligned_l[..len],
                        right: &mut self.main_aligned_r[..len],
                    },
                    StereoSliceMut {
                        left: &mut self.key_aligned_l[..len],
                        right: &mut self.key_aligned_r[..len],
                    },
                )?;
                (
                    &self.main_aligned_l[..len],
                    &self.main_aligned_r[..len],
                    &self.key_aligned_l[..len],
                    &self.key_aligned_r[..len],
                )
            } else {
                (
                    main_in_l,
                    main_in_r,
                    &self.key_scratch_l[..len],
                    &self.key_scratch_r[..len],
                )
            };

        for i in 0..len {
            let ml = if main_src_l[i].is_finite() {
                main_src_l[i]
            } else {
                0.0
            };
            let mr = if main_src_r[i].is_finite() {
                main_src_r[i]
            } else {
                0.0
            };
            let (fk_l, fk_r) = self.key_filter.process_frame(key_src_l[i], key_src_r[i]);

            let (ol, or, gr_db) = if !self.sidechain_enabled {
                (ml, mr, 0.0)
            } else {
                let (comp_l, comp_r) = self.compressor.process_frame(ml, mr, fk_l, fk_r);
                let gr = self.compressor.last_gain_reduction_db();
                if self.key_listen {
                    (flush_denormal(fk_l), flush_denormal(fk_r), gr)
                } else {
                    (comp_l, comp_r, gr)
                }
            };

            out_l[i] = ol;
            out_r[i] = or;

            let key_peak = fk_l.abs().max(fk_r.abs());
            let main_peak = ml.abs().max(mr.abs());
            if key_peak > self.hop_peak_key {
                self.hop_peak_key = key_peak;
            }
            if main_peak > self.hop_peak_main {
                self.hop_peak_main = main_peak;
            }
            if gr_db > self.hop_peak_gr {
                self.hop_peak_gr = gr_db;
            }

            self.hop_counter += 1;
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
        }

        Ok(())
    }
}
