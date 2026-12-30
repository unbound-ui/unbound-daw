use crate::BLOCK_FRAMES;
use crate::smoother::flush_denormal;

use super::ab_autogain::{AbCrossfadeState, AutoGainMatchController};
use super::lr4_transient_dsp::Lr4TransientShaperDsp;
use super::params::{
    AuditionListenMode, EqFilterShape, SPECDYN_FFT_SIZE, SpectralDynamicsDspError,
    SpectralDynamicsDspParams, SpectralDynamicsSlotParams, validate_dsp_params,
};
use super::resonance_ola_dsp::SpectralResonanceOlaDsp;
use super::telemetry::{SpectralDynamicsTelemetrySnapshot, TELEMETRY_FLOOR_DB};
use super::tpt_svf_dyn_eq::{TptSvfDynamicEqBank, TptSvfState, compute_tpt_svf_coeffs};

#[derive(Debug, Clone)]
struct SidechainFilter {
    sample_rate_hz: f64,
    hpf_l: TptSvfState,
    hpf_r: TptSvfState,
    lpf_l: TptSvfState,
    lpf_r: TptSvfState,
}

impl SidechainFilter {
    fn new(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            hpf_l: TptSvfState::default(),
            hpf_r: TptSvfState::default(),
            lpf_l: TptSvfState::default(),
            lpf_r: TptSvfState::default(),
        }
    }

    fn reset(&mut self) {
        self.hpf_l.reset();
        self.hpf_r.reset();
        self.lpf_l.reset();
        self.lpf_r.reset();
    }

    #[inline]
    fn process(&mut self, l: f64, r: f64, hpf_hz: f64, lpf_hz: f64) -> (f64, f64) {
        let mut out_l = l;
        let mut out_r = r;
        if hpf_hz > 20.5 {
            let hc = compute_tpt_svf_coeffs(
                EqFilterShape::LowCut,
                hpf_hz,
                std::f64::consts::FRAC_1_SQRT_2,
                0.0,
                self.sample_rate_hz,
            );
            out_l = self.hpf_l.process(out_l, &hc);
            out_r = self.hpf_r.process(out_r, &hc);
        }
        if lpf_hz < 19_990.0 {
            let lc = compute_tpt_svf_coeffs(
                EqFilterShape::HighCut,
                lpf_hz,
                std::f64::consts::FRAC_1_SQRT_2,
                0.0,
                self.sample_rate_hz,
            );
            out_l = self.lpf_l.process(out_l, &lc);
            out_r = self.lpf_r.process(out_r, &lc);
        }
        (out_l, out_r)
    }
}

#[derive(Debug, Clone)]
struct SlotProcessingPipeline {
    sc_filter: SidechainFilter,
    dyn_eq: TptSvfDynamicEqBank,
    resonance: SpectralResonanceOlaDsp,
    transient: Lr4TransientShaperDsp,
}

impl SlotProcessingPipeline {
    fn new(sample_rate_hz: f64) -> Self {
        Self {
            sc_filter: SidechainFilter::new(sample_rate_hz),
            dyn_eq: TptSvfDynamicEqBank::new(sample_rate_hz),
            resonance: SpectralResonanceOlaDsp::new(sample_rate_hz),
            transient: Lr4TransientShaperDsp::new(sample_rate_hz),
        }
    }

    fn reset(&mut self) {
        self.sc_filter.reset();
        self.dyn_eq.reset();
        self.resonance.reset();
        self.transient.reset();
    }

    #[inline]
    fn process_sample(
        &mut self,
        input: (f64, f64),
        sidechain: (f64, f64),
        has_external_sc: bool,
        slot: &SpectralDynamicsSlotParams,
        listen_mode: AuditionListenMode,
        bypass: bool,
    ) -> (f64, f64) {
        let (in_l, in_r) = input;
        let (sc_l, sc_r) = sidechain;
        let (fsc_l, fsc_r) = if has_external_sc {
            self.sc_filter
                .process(sc_l, sc_r, slot.sidechain_hpf_hz, slot.sidechain_lpf_hz)
        } else {
            (0.0, 0.0)
        };

        if bypass {
            let mut off_res = slot.resonance;
            off_res.enabled = false;
            return self.resonance.process_sample(
                (in_l, in_r),
                (fsc_l, fsc_r),
                has_external_sc,
                &off_res,
                false,
            );
        }

        if listen_mode == AuditionListenMode::ExternalSidechain {
            let mut off_res = slot.resonance;
            off_res.enabled = false;
            let aud = if has_external_sc {
                (fsc_l, fsc_r)
            } else {
                (in_l, in_r)
            };
            return self.resonance.process_sample(
                aud,
                (fsc_l, fsc_r),
                has_external_sc,
                &off_res,
                false,
            );
        }

        let (eq_l, eq_r) =
            self.dyn_eq
                .process_sample(in_l, in_r, fsc_l, fsc_r, has_external_sc, &slot.eq_nodes);

        let res_delta = listen_mode == AuditionListenMode::ResonanceDelta;
        let (res_l, res_r) = self.resonance.process_sample(
            (eq_l, eq_r),
            (fsc_l, fsc_r),
            has_external_sc,
            &slot.resonance,
            res_delta,
        );

        let (tr_l, tr_r) = if res_delta {
            (res_l, res_r)
        } else {
            self.transient
                .process_sample(res_l, res_r, &slot.transient, listen_mode)
        };

        let trim = if slot.output_trim_db.abs() > 1e-9 {
            10.0_f64.powf(slot.output_trim_db / 20.0)
        } else {
            1.0
        };
        (tr_l * trim, tr_r * trim)
    }
}

#[inline]
fn sanitize_input(x: f32) -> f64 {
    let v = f64::from(x);
    if v.is_finite() {
        flush_denormal(v)
    } else {
        0.0
    }
}

#[inline]
fn sanitize_output(x: f64) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let clean = flush_denormal(x);
    let y = clean as f32;
    if y.is_finite() && y.abs() >= 1e-30_f32 {
        y
    } else {
        0.0
    }
}

#[derive(Debug, Clone)]
pub struct SpectralDynamicsStudioDsp {
    sample_rate_hz: f64,
    params: SpectralDynamicsDspParams,
    chain_a: SlotProcessingPipeline,
    chain_b: SlotProcessingPipeline,
    ab_fade: AbCrossfadeState,
    auto_gain: AutoGainMatchController,
}

impl SpectralDynamicsStudioDsp {
    pub fn new(sample_rate_hz: f64) -> Result<Self, SpectralDynamicsDspError> {
        if !sample_rate_hz.is_finite() || !(8000.0..=384_000.0).contains(&sample_rate_hz) {
            return Err(SpectralDynamicsDspError::InvalidSampleRate(sample_rate_hz));
        }
        Ok(Self {
            sample_rate_hz,
            params: SpectralDynamicsDspParams::default(),
            chain_a: SlotProcessingPipeline::new(sample_rate_hz),
            chain_b: SlotProcessingPipeline::new(sample_rate_hz),
            ab_fade: AbCrossfadeState::new(sample_rate_hz),
            auto_gain: AutoGainMatchController::new(sample_rate_hz),
        })
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn reset(&mut self) {
        self.chain_a.reset();
        self.chain_b.reset();
        self.ab_fade.reset(self.params.use_slot_b);
        self.auto_gain.reset();
    }

    pub fn latency_samples(&self) -> usize {
        SPECDYN_FFT_SIZE
    }

    pub fn set_params(
        &mut self,
        params: &SpectralDynamicsDspParams,
    ) -> Result<(), SpectralDynamicsDspError> {
        validate_dsp_params(params)?;
        self.params = *params;
        self.ab_fade.set_target_slot(params.use_slot_b);
        Ok(())
    }

    pub fn switch_ab_slot(&mut self, use_slot_b: bool) {
        self.params.use_slot_b = use_slot_b;
        self.ab_fade.set_target_slot(use_slot_b);
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        sidechain_left: Option<&[f32]>,
        sidechain_right: Option<&[f32]>,
    ) -> Result<SpectralDynamicsTelemetrySnapshot, SpectralDynamicsDspError> {
        let len = left.len();
        if right.len() != len {
            return Err(SpectralDynamicsDspError::BufferLengthMismatch {
                left: len,
                right: right.len(),
            });
        }
        if let Some(sc_l) = sidechain_left
            && sc_l.len() != len
        {
            return Err(SpectralDynamicsDspError::SidechainLengthMismatch {
                expected: len,
                actual: sc_l.len(),
            });
        }
        if let Some(sc_r) = sidechain_right
            && sc_r.len() != len
        {
            return Err(SpectralDynamicsDspError::SidechainLengthMismatch {
                expected: len,
                actual: sc_r.len(),
            });
        }

        let has_external_sc = sidechain_left.is_some() || sidechain_right.is_some();
        let listen_mode = self.params.listen_mode;
        let bypass = self.params.bypass;
        let auto_gain_enabled =
            self.params.auto_gain_match && !bypass && listen_mode == AuditionListenMode::Program;

        let mut peak_abs = 0.0_f64;

        for i in 0..len {
            let in_l = sanitize_input(left[i]);
            let in_r = sanitize_input(right[i]);
            let sc_l = match sidechain_left {
                Some(buf) => sanitize_input(buf[i]),
                None => match sidechain_right {
                    Some(buf) => sanitize_input(buf[i]),
                    None => 0.0,
                },
            };
            let sc_r = match sidechain_right {
                Some(buf) => sanitize_input(buf[i]),
                None => match sidechain_left {
                    Some(buf) => sanitize_input(buf[i]),
                    None => 0.0,
                },
            };

            let (a_l, a_r) = self.chain_a.process_sample(
                (in_l, in_r),
                (sc_l, sc_r),
                has_external_sc,
                &self.params.slot_a,
                listen_mode,
                bypass,
            );
            let (b_l, b_r) = self.chain_b.process_sample(
                (in_l, in_r),
                (sc_l, sc_r),
                has_external_sc,
                &self.params.slot_b,
                listen_mode,
                bypass,
            );

            let (mix_l, mix_r) = self.ab_fade.blend(a_l, a_r, b_l, b_r);
            let (final_l, final_r) =
                self.auto_gain
                    .push_dry_and_apply(in_l, in_r, mix_l, mix_r, auto_gain_enabled);

            let out_l = sanitize_output(final_l);
            let out_r = sanitize_output(final_r);
            left[i] = out_l;
            right[i] = out_r;

            let sample_peak = f64::from(out_l.abs().max(out_r.abs()));
            if sample_peak > peak_abs {
                peak_abs = sample_peak;
            }
        }

        let active_chain = if self.ab_fade.target_is_b() {
            &self.chain_b
        } else {
            &self.chain_a
        };

        let peak_out_dbfs = if peak_abs > 1e-6 {
            (20.0 * peak_abs.log10()).clamp(TELEMETRY_FLOOR_DB as f64, 24.0) as f32
        } else {
            TELEMETRY_FLOOR_DB
        };

        Ok(SpectralDynamicsTelemetrySnapshot {
            main_spectrum_db: active_chain.resonance.main_spectrum_db(),
            sidechain_spectrum_db: active_chain.resonance.sidechain_spectrum_db(),
            resonance_reduction_db: active_chain.resonance.resonance_reduction_db(),
            eq_node_dynamic_gain_db: active_chain.dyn_eq.last_dynamic_gains_db(),
            transient_activity_db: active_chain.transient.transient_activity_db(),
            sustain_activity_db: active_chain.transient.sustain_activity_db(),
            auto_gain_comp_db: self.auto_gain.current_comp_db(),
            total_latency_samples: self.latency_samples(),
            peak_out_dbfs,
        })
    }

    pub fn process_offline_stereo(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        sc_l: Option<&[f32]>,
        sc_r: Option<&[f32]>,
    ) -> Result<(Vec<f32>, Vec<f32>, SpectralDynamicsTelemetrySnapshot), SpectralDynamicsDspError>
    {
        let len = in_l.len();
        if in_r.len() != len {
            return Err(SpectralDynamicsDspError::BufferLengthMismatch {
                left: len,
                right: in_r.len(),
            });
        }
        if let Some(s) = sc_l
            && s.len() != len
        {
            return Err(SpectralDynamicsDspError::SidechainLengthMismatch {
                expected: len,
                actual: s.len(),
            });
        }
        if let Some(s) = sc_r
            && s.len() != len
        {
            return Err(SpectralDynamicsDspError::SidechainLengthMismatch {
                expected: len,
                actual: s.len(),
            });
        }

        let mut out_l = in_l.to_vec();
        let mut out_r = in_r.to_vec();
        let mut last_snapshot = SpectralDynamicsTelemetrySnapshot::default();

        let mut offset = 0_usize;
        while offset < len {
            let end = (offset + BLOCK_FRAMES).min(len);
            let sc_l_slice = sc_l.map(|s| &s[offset..end]);
            let sc_r_slice = sc_r.map(|s| &s[offset..end]);
            last_snapshot = self.process_block(
                &mut out_l[offset..end],
                &mut out_r[offset..end],
                sc_l_slice,
                sc_r_slice,
            )?;
            offset = end;
        }

        Ok((out_l, out_r, last_snapshot))
    }
}
