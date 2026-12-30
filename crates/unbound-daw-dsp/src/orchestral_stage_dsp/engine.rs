use crate::orchestral_stage_dsp::expression::SectionExpressionProcessor;
use crate::orchestral_stage_dsp::hall_er::HadamardFdnHall;
use crate::orchestral_stage_dsp::mic_array::{
    SectionSpatialProcessor, compute_decca_center_delay_ms, compute_earliest_reflection_ms,
};
use crate::orchestral_stage_dsp::params::{
    ExpressionControlFrame, MAX_ORCHESTRAL_SECTIONS, MAX_SAMPLE_RATE_HZ, MIN_SAMPLE_RATE_HZ,
    MicMixLevels, SectionStagePlacement, StageAcousticTelemetry, StageDspError, StagePolarPosition,
    linear_peak_to_db, sanitize_input_sample, sanitize_output_sample,
};
use crate::smoother::ParamSmoother;

const MIX_SMOOTH_TAU_MS: f64 = 12.0;

#[derive(Debug, Clone)]
struct SectionChain {
    placement: SectionStagePlacement,
    expression: SectionExpressionProcessor,
    spatial: SectionSpatialProcessor,
}

#[derive(Debug, Clone)]
pub struct OrchestralStageDsp {
    sample_rate: f32,
    sections: Vec<SectionChain>,
    close_gain: ParamSmoother,
    decca_gain: ParamSmoother,
    outrigger_gain: ParamSmoother,
    ambient_gain: ParamSmoother,
    stereo_width: ParamSmoother,
    hall: HadamardFdnHall,
    has_processed_audio: bool,
}

impl OrchestralStageDsp {
    pub fn new(sample_rate: f32, section_count: usize) -> Result<Self, StageDspError> {
        if !sample_rate.is_finite()
            || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate)
        {
            return Err(StageDspError::InvalidSampleRate(sample_rate));
        }
        if section_count == 0 || section_count > MAX_ORCHESTRAL_SECTIONS {
            return Err(StageDspError::InvalidSectionCount {
                requested: section_count,
                max: MAX_ORCHESTRAL_SECTIONS,
            });
        }

        let mut sections = Vec::with_capacity(section_count);
        for _ in 0..section_count {
            sections.push(SectionChain {
                placement: SectionStagePlacement::default(),
                expression: SectionExpressionProcessor::new(sample_rate),
                spatial: SectionSpatialProcessor::new(sample_rate),
            });
        }

        let defaults = MicMixLevels::default();
        let sr64 = f64::from(sample_rate);
        Ok(Self {
            sample_rate,
            sections,
            close_gain: ParamSmoother::new(f64::from(defaults.close_gain), MIX_SMOOTH_TAU_MS, sr64),
            decca_gain: ParamSmoother::new(
                f64::from(defaults.decca_tree_gain),
                MIX_SMOOTH_TAU_MS,
                sr64,
            ),
            outrigger_gain: ParamSmoother::new(
                f64::from(defaults.outrigger_gain),
                MIX_SMOOTH_TAU_MS,
                sr64,
            ),
            ambient_gain: ParamSmoother::new(
                f64::from(defaults.ambient_gain),
                MIX_SMOOTH_TAU_MS,
                sr64,
            ),
            stereo_width: ParamSmoother::new(
                f64::from(defaults.stereo_width),
                MIX_SMOOTH_TAU_MS,
                sr64,
            ),
            hall: HadamardFdnHall::new(sample_rate, defaults.hall_decay_seconds),
            has_processed_audio: false,
        })
    }

    pub fn section_count(&self) -> usize {
        self.sections.len()
    }

    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    pub fn reset(&mut self) {
        for section in &mut self.sections {
            section.expression.reset();
            section.spatial.reset();
        }
        self.close_gain.reset(self.close_gain.target());
        self.decca_gain.reset(self.decca_gain.target());
        self.outrigger_gain.reset(self.outrigger_gain.target());
        self.ambient_gain.reset(self.ambient_gain.target());
        self.stereo_width.reset(self.stereo_width.target());
        self.hall.reset();
        self.has_processed_audio = false;
    }

    pub fn set_section_placement(&mut self, section_idx: usize, placement: SectionStagePlacement) {
        let Some(section) = self.sections.get_mut(section_idx) else {
            return;
        };
        let clean = placement.sanitized();
        let snap = !self.has_processed_audio;
        section.placement = clean;
        section
            .expression
            .set_solo_or_mute_gain(clean.solo_or_mute_gain, snap);
        section.spatial.set_placement(clean, snap);
    }

    pub fn set_section_polar_placement(
        &mut self,
        section_idx: usize,
        polar: StagePolarPosition,
        solo_or_mute_gain: f32,
    ) {
        let placement = SectionStagePlacement::from_polar(
            polar.radius_meters,
            polar.azimuth_degrees,
            solo_or_mute_gain,
        );
        self.set_section_placement(section_idx, placement);
    }

    pub fn set_section_expression(&mut self, section_idx: usize, expr: ExpressionControlFrame) {
        let Some(section) = self.sections.get_mut(section_idx) else {
            return;
        };
        let snap = !self.has_processed_audio;
        section.expression.set_expression(expr, snap);
    }

    pub fn set_mic_mix(&mut self, mix: MicMixLevels) {
        let clean = mix.sanitized();
        let snap = !self.has_processed_audio;
        if snap {
            self.close_gain.reset(f64::from(clean.close_gain));
            self.decca_gain.reset(f64::from(clean.decca_tree_gain));
            self.outrigger_gain.reset(f64::from(clean.outrigger_gain));
            self.ambient_gain.reset(f64::from(clean.ambient_gain));
            self.stereo_width.reset(f64::from(clean.stereo_width));
        } else {
            self.close_gain.set_target(f64::from(clean.close_gain));
            self.decca_gain.set_target(f64::from(clean.decca_tree_gain));
            self.outrigger_gain
                .set_target(f64::from(clean.outrigger_gain));
            self.ambient_gain.set_target(f64::from(clean.ambient_gain));
            self.stereo_width.set_target(f64::from(clean.stereo_width));
        }
        self.hall.set_decay_seconds(clean.hall_decay_seconds);
    }

    pub fn process_block(
        &mut self,
        section_inputs: &[&[f32]],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> StageAcousticTelemetry {
        let frames = out_left.len().min(out_right.len());
        let active_sections = self.sections.len().min(section_inputs.len());

        let mut close_peak = 0.0_f32;
        let mut decca_peak = 0.0_f32;
        let mut outrigger_peak = 0.0_f32;
        let mut ambient_peak = 0.0_f32;

        if frames > 0 {
            self.has_processed_audio = true;
        }

        for frame_idx in 0..frames {
            let mut sum_close_l = 0.0_f32;
            let mut sum_close_r = 0.0_f32;
            let mut sum_decca_l = 0.0_f32;
            let mut sum_decca_r = 0.0_f32;
            let mut sum_outrigger_l = 0.0_f32;
            let mut sum_outrigger_r = 0.0_f32;
            let mut sum_ambient_l = 0.0_f32;
            let mut sum_ambient_r = 0.0_f32;

            for sec_idx in 0..active_sections {
                let raw_in = section_inputs[sec_idx]
                    .get(frame_idx)
                    .copied()
                    .unwrap_or(0.0);
                let clean_in = sanitize_input_sample(raw_in);
                let section = &mut self.sections[sec_idx];
                let expressed = section.expression.process_sample(clean_in);
                let bus = section.spatial.process_sample(expressed);

                sum_close_l += bus.close_l;
                sum_close_r += bus.close_r;
                sum_decca_l += bus.decca_l;
                sum_decca_r += bus.decca_r;
                sum_outrigger_l += bus.outrigger_l;
                sum_outrigger_r += bus.outrigger_r;
                sum_ambient_l += bus.ambient_l;
                sum_ambient_r += bus.ambient_r;
            }

            let (hall_l, hall_r) = self.hall.process_stereo(sum_ambient_l, sum_ambient_r);

            let g_close = self.close_gain.next() as f32;
            let g_decca = self.decca_gain.next() as f32;
            let g_out = self.outrigger_gain.next() as f32;
            let g_amb = self.ambient_gain.next() as f32;
            let width = self.stereo_width.next() as f32;

            let c_l = sum_close_l * g_close;
            let c_r = sum_close_r * g_close;
            let d_l = sum_decca_l * g_decca;
            let d_r = sum_decca_r * g_decca;
            let o_l = sum_outrigger_l * g_out;
            let o_r = sum_outrigger_r * g_out;
            let a_l = hall_l * g_amb;
            let a_r = hall_r * g_amb;

            close_peak = close_peak.max(c_l.abs().max(c_r.abs()));
            decca_peak = decca_peak.max(d_l.abs().max(d_r.abs()));
            outrigger_peak = outrigger_peak.max(o_l.abs().max(o_r.abs()));
            ambient_peak = ambient_peak.max(a_l.abs().max(a_r.abs()));

            let mix_l = c_l + d_l + o_l + a_l;
            let mix_r = c_r + d_r + o_r + a_r;

            let mid = 0.5 * (mix_l + mix_r);
            let side = 0.5 * (mix_l - mix_r) * width;

            out_left[frame_idx] = sanitize_output_sample(mid + side);
            out_right[frame_idx] = sanitize_output_sample(mid - side);
        }

        let (ref_x, ref_y) = self.reference_section_position();
        StageAcousticTelemetry {
            decca_center_delay_ms: compute_decca_center_delay_ms(ref_x, ref_y),
            early_reflection_ms: compute_earliest_reflection_ms(ref_x, ref_y),
            close_peak_db: linear_peak_to_db(close_peak),
            decca_peak_db: linear_peak_to_db(decca_peak),
            outrigger_peak_db: linear_peak_to_db(outrigger_peak),
            ambient_peak_db: linear_peak_to_db(ambient_peak),
        }
    }

    pub fn render_offline(
        &mut self,
        section_inputs: &[&[f32]],
    ) -> (Vec<f32>, Vec<f32>, StageAcousticTelemetry) {
        let frames = section_inputs
            .iter()
            .map(|slice| slice.len())
            .max()
            .unwrap_or(0);
        let mut out_left = vec![0.0_f32; frames];
        let mut out_right = vec![0.0_f32; frames];
        let telemetry = self.process_block(section_inputs, &mut out_left, &mut out_right);
        (out_left, out_right, telemetry)
    }

    fn reference_section_position(&self) -> (f32, f32) {
        for section in &self.sections {
            if section.placement.solo_or_mute_gain > 0.0 {
                return section.spatial.current_position();
            }
        }
        self.sections
            .first()
            .map(|section| section.spatial.current_position())
            .unwrap_or((0.0, 4.0))
    }
}
