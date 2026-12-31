use serde::{Deserialize, Serialize};
use unbound_daw_core::acoustic::{AcousticGatePolicy, AcousticGateVerdict, DetailedAcousticReport};
use unbound_daw_core::timebase::SampleRate;

use crate::mastering_chain::dynamic_eq::{DynamicEq, DynamicEqConfig, MAX_DYNAMIC_EQ_BANDS};
use crate::mastering_chain::error::MasteringChainError;
use crate::mastering_chain::limiter::{MasteringLimiter, MasteringLimiterConfig};
use crate::mastering_chain::macros::{
    MAX_MAPPINGS_PER_MACRO, MacroEvaluatedParam, MacroRouter, MacroSlot, MacroSlotSpec,
    MasteringParamId,
};
use crate::mastering_chain::presets::{MasteringPresetKind, build_mastering_preset};
use crate::mastering_chain::sidechain_compressor::{
    SidechainCompressor, SidechainCompressorConfig, SidechainSource, resolve_key_slices,
    validate_sample_rate, validate_stereo_io,
};
use crate::simd_kernels::{FastMasteringLimiter, FastSidechainCompressor};
use crate::telemetry::analyze_stereo_slices_detailed;

const MASTERING_BLOCK_FRAMES: usize = 64;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MasteringChainConfig {
    pub sample_rate_hz: f64,
    pub compressor: SidechainCompressorConfig,
    pub dynamic_eq: DynamicEqConfig,
    pub limiter: MasteringLimiterConfig,
}

impl MasteringChainConfig {
    pub fn validate(&self) -> Result<(), MasteringChainError> {
        validate_sample_rate(self.sample_rate_hz)?;
        self.compressor.validate(self.sample_rate_hz)?;
        self.dynamic_eq.validate(self.sample_rate_hz)?;
        self.limiter.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MasteringChainTelemetry {
    pub compressor_peak_gain_reduction_db: f64,
    pub dynamic_eq_peak_delta_db: [f64; MAX_DYNAMIC_EQ_BANDS],
    pub limiter_peak_gain_reduction_db: f64,
    pub max_output_true_peak_dbtp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MasteringOfflineRenderOutput {
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    pub chain_telemetry: MasteringChainTelemetry,
    pub acoustic_report: DetailedAcousticReport,
    pub gate_verdict: AcousticGateVerdict,
}

#[derive(Debug, Clone)]
pub struct MasteringChain {
    sample_rate_hz: f64,
    compressor: SidechainCompressor,
    fast_compressor: FastSidechainCompressor,
    dynamic_eq: DynamicEq,
    limiter: MasteringLimiter,
    fast_limiter: FastMasteringLimiter,
    fast_path_active: bool,
    macros: MacroRouter,
    macro_scratch: [MacroEvaluatedParam; MAX_MAPPINGS_PER_MACRO],
}

impl MasteringChain {
    pub fn new(
        config: &MasteringChainConfig,
        macro_specs: &[MacroSlotSpec],
    ) -> Result<Self, MasteringChainError> {
        config.validate()?;
        let compressor = SidechainCompressor::new(config.compressor, config.sample_rate_hz)?;
        let fast_compressor =
            FastSidechainCompressor::new(config.compressor, config.sample_rate_hz)?;
        let dynamic_eq = DynamicEq::new(&config.dynamic_eq, config.sample_rate_hz)?;
        let limiter = MasteringLimiter::new(config.limiter, config.sample_rate_hz)?;
        let fast_limiter = FastMasteringLimiter::new(config.limiter, config.sample_rate_hz)?;
        let macros = MacroRouter::new(
            macro_specs,
            config.sample_rate_hz,
            config.dynamic_eq.bands.len(),
        )?;
        Ok(Self {
            sample_rate_hz: config.sample_rate_hz,
            compressor,
            fast_compressor,
            dynamic_eq,
            limiter,
            fast_limiter,
            fast_path_active: true,
            macros,
            macro_scratch: [MacroEvaluatedParam {
                target: MasteringParamId::CompressorDryWet,
                value: 0.0,
            }; MAX_MAPPINGS_PER_MACRO],
        })
    }

    pub fn from_preset(
        kind: MasteringPresetKind,
        sample_rate: SampleRate,
    ) -> Result<Self, MasteringChainError> {
        let preset = build_mastering_preset(kind, sample_rate)?;
        Self::new(&preset.config, &preset.macro_specs)
    }

    pub const fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub const fn sidechain_source(&self) -> SidechainSource {
        self.compressor.sidechain_source()
    }

    pub fn set_sidechain_source(&mut self, source: SidechainSource) {
        self.fast_path_active = false;
        self.compressor.set_sidechain_source(source);
    }

    pub const fn macro_value(&self, slot: MacroSlot) -> f64 {
        self.macros.value(slot)
    }

    pub const fn macro_router(&self) -> &MacroRouter {
        &self.macros
    }

    pub fn set_macro(
        &mut self,
        slot: MacroSlot,
        normalized_value: f64,
    ) -> Result<(), MasteringChainError> {
        let count =
            self.macros
                .set_value_and_evaluate(slot, normalized_value, &mut self.macro_scratch)?;
        for idx in 0..count {
            let evaluated = self.macro_scratch[idx];
            self.set_param(evaluated.target, evaluated.value)?;
        }
        Ok(())
    }

    pub fn set_param(
        &mut self,
        target: MasteringParamId,
        value: f64,
    ) -> Result<(), MasteringChainError> {
        self.fast_path_active = false;
        match target {
            MasteringParamId::CompressorThresholdDb => self.compressor.set_threshold_db(value),
            MasteringParamId::CompressorRatio => self.compressor.set_ratio(value),
            MasteringParamId::CompressorAttackMs => self.compressor.set_attack_ms(value),
            MasteringParamId::CompressorReleaseMs => self.compressor.set_release_ms(value),
            MasteringParamId::CompressorKneeDb => self.compressor.set_knee_db(value),
            MasteringParamId::CompressorMakeupGainDb => self.compressor.set_makeup_gain_db(value),
            MasteringParamId::CompressorDryWet => self.compressor.set_dry_wet(value),
            MasteringParamId::DynamicEqBandFreqHz(idx) => {
                self.dynamic_eq.set_band_freq_hz(usize::from(idx), value)
            }
            MasteringParamId::DynamicEqBandQ(idx) => {
                self.dynamic_eq.set_band_q(usize::from(idx), value)
            }
            MasteringParamId::DynamicEqBandStaticGainDb(idx) => self
                .dynamic_eq
                .set_band_static_gain_db(usize::from(idx), value),
            MasteringParamId::DynamicEqBandThresholdDb(idx) => self
                .dynamic_eq
                .set_band_dynamic_threshold_db(usize::from(idx), value),
            MasteringParamId::DynamicEqBandMaxDynamicGainDb(idx) => self
                .dynamic_eq
                .set_band_max_dynamic_gain_db(usize::from(idx), value),
            MasteringParamId::DynamicEqOutputGainDb => self.dynamic_eq.set_output_gain_db(value),
            MasteringParamId::DynamicEqDryWet => self.dynamic_eq.set_dry_wet(value),
            MasteringParamId::LimiterDriveDb => self.limiter.set_drive_db(value),
            MasteringParamId::LimiterCeilingDbtp => self.limiter.set_ceiling_dbtp(value),
            MasteringParamId::LimiterReleaseMs => self.limiter.set_release_ms(value),
            MasteringParamId::LimiterTapeWarmth => self.limiter.set_tape_warmth(value),
        }
    }

    pub fn telemetry(&self) -> MasteringChainTelemetry {
        let (
            compressor_peak_gain_reduction_db,
            limiter_peak_gain_reduction_db,
            max_output_true_peak_dbtp,
        ) = if self.fast_path_active {
            (
                self.fast_compressor.peak_gain_reduction_db(),
                self.fast_limiter.peak_gain_reduction_db(),
                self.fast_limiter.max_output_true_peak_dbtp(),
            )
        } else {
            (
                self.compressor.peak_gain_reduction_db(),
                self.limiter.peak_gain_reduction_db(),
                self.limiter.max_output_true_peak_dbtp(),
            )
        };
        MasteringChainTelemetry {
            compressor_peak_gain_reduction_db,
            dynamic_eq_peak_delta_db: self.dynamic_eq.peak_dynamic_deltas_db(),
            limiter_peak_gain_reduction_db,
            max_output_true_peak_dbtp,
        }
    }

    pub fn reset_metering(&mut self) {
        self.fast_path_active = false;
        self.compressor.reset_metering();
        self.dynamic_eq.reset_metering();
        self.limiter.reset_metering();
    }

    #[inline]
    pub fn process_frame(
        &mut self,
        main_l: f64,
        main_r: f64,
        key_l: f64,
        key_r: f64,
    ) -> (f64, f64) {
        self.fast_path_active = false;
        let (comp_l, comp_r) = self.compressor.process_frame(main_l, main_r, key_l, key_r);
        let (eq_key_l, eq_key_r) = match self.compressor.sidechain_source() {
            SidechainSource::Internal => (comp_l, comp_r),
            SidechainSource::External => (key_l, key_r),
        };
        let (eq_l, eq_r) = self
            .dynamic_eq
            .process_frame(comp_l, comp_r, eq_key_l, eq_key_r);
        self.limiter.process_frame(eq_l, eq_r)
    }

    #[inline]
    fn process_chunk(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        key_l: &[f64],
        key_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
    ) -> Result<(), MasteringChainError> {
        let len = in_l.len();
        let mut comp_l = [0.0_f64; MASTERING_BLOCK_FRAMES];
        let mut comp_r = [0.0_f64; MASTERING_BLOCK_FRAMES];
        let mut eq_l = [0.0_f64; MASTERING_BLOCK_FRAMES];
        let mut eq_r = [0.0_f64; MASTERING_BLOCK_FRAMES];

        let sc_source = self.compressor.sidechain_source();
        let eq_key = match sc_source {
            SidechainSource::Internal => None,
            SidechainSource::External => Some((key_l, key_r)),
        };

        if self.fast_path_active {
            self.fast_compressor.process_block(
                in_l,
                in_r,
                key_l,
                key_r,
                &mut comp_l[..len],
                &mut comp_r[..len],
            );
            self.dynamic_eq.process_block(
                &comp_l[..len],
                &comp_r[..len],
                eq_key,
                &mut eq_l[..len],
                &mut eq_r[..len],
            )?;
            self.fast_limiter
                .process_block(&eq_l[..len], &eq_r[..len], out_l, out_r);
        } else {
            self.compressor.process_block(
                in_l,
                in_r,
                eq_key,
                &mut comp_l[..len],
                &mut comp_r[..len],
            )?;
            self.dynamic_eq.process_block(
                &comp_l[..len],
                &comp_r[..len],
                eq_key,
                &mut eq_l[..len],
                &mut eq_r[..len],
            )?;
            self.limiter
                .process_block(&eq_l[..len], &eq_r[..len], out_l, out_r)?;
        }
        Ok(())
    }

    pub fn process_block(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        external_key: Option<(&[f64], &[f64])>,
        out_l: &mut [f64],
        out_r: &mut [f64],
    ) -> Result<(), MasteringChainError> {
        let len = validate_stereo_io(in_l, in_r, out_l, out_r)?;
        let (key_l, key_r) = resolve_key_slices(
            self.compressor.sidechain_source(),
            in_l,
            in_r,
            external_key,
            len,
        )?;
        let mut offset = 0usize;
        while offset < len {
            let chunk_len = (len - offset).min(MASTERING_BLOCK_FRAMES);
            let end = offset + chunk_len;
            self.process_chunk(
                &in_l[offset..end],
                &in_r[offset..end],
                &key_l[offset..end],
                &key_r[offset..end],
                &mut out_l[offset..end],
                &mut out_r[offset..end],
            )?;
            offset = end;
        }
        Ok(())
    }

    pub fn process_block_f32(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        external_key: Option<(&[f32], &[f32])>,
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<(), MasteringChainError> {
        let len = validate_stereo_io(in_l, in_r, out_l, out_r)?;
        let (key_l, key_r) = resolve_key_slices(
            self.compressor.sidechain_source(),
            in_l,
            in_r,
            external_key,
            len,
        )?;
        let mut in_l_f64 = [0.0_f64; MASTERING_BLOCK_FRAMES];
        let mut in_r_f64 = [0.0_f64; MASTERING_BLOCK_FRAMES];
        let mut key_l_f64 = [0.0_f64; MASTERING_BLOCK_FRAMES];
        let mut key_r_f64 = [0.0_f64; MASTERING_BLOCK_FRAMES];
        let mut out_l_f64 = [0.0_f64; MASTERING_BLOCK_FRAMES];
        let mut out_r_f64 = [0.0_f64; MASTERING_BLOCK_FRAMES];

        let mut offset = 0usize;
        while offset < len {
            let chunk_len = (len - offset).min(MASTERING_BLOCK_FRAMES);
            let end = offset + chunk_len;
            for i in 0..chunk_len {
                in_l_f64[i] = f64::from(in_l[offset + i]);
                in_r_f64[i] = f64::from(in_r[offset + i]);
                key_l_f64[i] = f64::from(key_l[offset + i]);
                key_r_f64[i] = f64::from(key_r[offset + i]);
            }
            self.process_chunk(
                &in_l_f64[..chunk_len],
                &in_r_f64[..chunk_len],
                &key_l_f64[..chunk_len],
                &key_r_f64[..chunk_len],
                &mut out_l_f64[..chunk_len],
                &mut out_r_f64[..chunk_len],
            )?;
            for i in 0..chunk_len {
                out_l[offset + i] = out_l_f64[i] as f32;
                out_r[offset + i] = out_r_f64[i] as f32;
            }
            offset = end;
        }
        Ok(())
    }
}

pub fn render_mastering_offline(
    config: &MasteringChainConfig,
    macro_specs: &[MacroSlotSpec],
    macro_overrides: &[(MacroSlot, f64)],
    in_l: &[f32],
    in_r: &[f32],
    external_key: Option<(&[f32], &[f32])>,
    policy: &AcousticGatePolicy,
) -> Result<MasteringOfflineRenderOutput, MasteringChainError> {
    policy.validate()?;
    let mut chain = MasteringChain::new(config, macro_specs)?;
    for &(slot, value) in macro_overrides {
        chain.set_macro(slot, value)?;
    }

    let len = in_l.len();
    let mut out_l = vec![0.0_f32; len];
    let mut out_r = vec![0.0_f32; len];
    chain.process_block_f32(in_l, in_r, external_key, &mut out_l, &mut out_r)?;

    let sample_rate_u32 = config.sample_rate_hz.round() as u32;
    let sample_rate =
        SampleRate::new(sample_rate_u32).map_err(|_| MasteringChainError::InvalidSampleRate {
            sample_rate_hz: config.sample_rate_hz,
        })?;
    let acoustic_report = analyze_stereo_slices_detailed(&out_l, &out_r, sample_rate);
    let gate_verdict = policy.evaluate(&acoustic_report);

    Ok(MasteringOfflineRenderOutput {
        left: out_l,
        right: out_r,
        chain_telemetry: chain.telemetry(),
        acoustic_report,
        gate_verdict,
    })
}
