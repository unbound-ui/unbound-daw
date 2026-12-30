pub mod palm_mute_damping;
pub mod pitch_curve;
pub mod strum_scheduler;
pub mod sympathetic_resonance;

#[cfg(test)]
mod tests;

use crate::RenderSeed;
use crate::smoother::flush_denormal;

pub use palm_mute_damping::PalmMuteDampingProcessor;
pub use pitch_curve::{
    BendControlPoint, BendCurve, MAX_BEND_CONTROL_POINTS, PitchCurveModulator, SlideMode,
};
pub use strum_scheduler::{
    MAX_PENDING_STRUM_EVENTS, MAX_STRUM_STRINGS, PickDirection, ScheduledStringTrigger,
    StrumHumanizeParams, StrumPendingTrigger, StrumScheduler,
};
pub use sympathetic_resonance::{SYMPATHETIC_MAX_DELAY_SAMPLES, SympatheticResonanceBank};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArticulationModulatorParams {
    pub sympathetic_resonance_mix: f32,
    pub sympathetic_decay_seconds: f32,
    pub palm_mute_depth: f32,
    pub bend_semitones: f32,
    pub vibrato_depth_cents: f32,
    pub vibrato_rate_hz: f32,
    pub slide_glide_ms: f32,
}

impl Default for ArticulationModulatorParams {
    fn default() -> Self {
        Self {
            sympathetic_resonance_mix: 0.18,
            sympathetic_decay_seconds: 1.8,
            palm_mute_depth: 0.0,
            bend_semitones: 0.0,
            vibrato_depth_cents: 0.0,
            vibrato_rate_hz: 5.5,
            slide_glide_ms: 45.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GuitarDspTelemetry {
    pub active_string_mask: u8,
    pub current_bend_semitones: f32,
    pub sympathetic_energy: f32,
    pub palm_mute_attenuation_db: f32,
    pub peak_level: f32,
}

#[derive(Debug, Clone)]
pub struct GuitarStrumArticulationEngine {
    sample_rate: f32,
    strum_scheduler: StrumScheduler,
    sympathetic_bank: SympatheticResonanceBank,
    pitch_modulator: PitchCurveModulator,
    palm_mute: PalmMuteDampingProcessor,
}

impl GuitarStrumArticulationEngine {
    pub fn new(sample_rate: f32, seed: RenderSeed) -> Self {
        let safe_sr = sanitize_sample_rate(sample_rate);
        Self {
            sample_rate: safe_sr,
            strum_scheduler: StrumScheduler::new(safe_sr, seed),
            sympathetic_bank: SympatheticResonanceBank::new(safe_sr),
            pitch_modulator: PitchCurveModulator::new(safe_sr),
            palm_mute: PalmMuteDampingProcessor::new(safe_sr),
        }
    }

    pub fn reset(&mut self) {
        self.strum_scheduler.reset();
        self.sympathetic_bank.reset();
        self.pitch_modulator.reset();
        self.palm_mute.reset();
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        let safe_sr = sanitize_sample_rate(sample_rate);
        self.sample_rate = safe_sr;
        self.strum_scheduler.set_sample_rate(safe_sr);
        self.sympathetic_bank.set_sample_rate(safe_sr);
        self.pitch_modulator.set_sample_rate(safe_sr);
        self.palm_mute.set_sample_rate(safe_sr);
    }

    pub fn set_open_string_frequencies(
        &mut self,
        string_count: u8,
        freqs_hz: [f32; MAX_STRUM_STRINGS],
    ) {
        self.sympathetic_bank
            .set_open_string_frequencies(string_count, freqs_hz);
    }

    pub fn set_strum_params(&mut self, params: StrumHumanizeParams) {
        self.strum_scheduler.set_params(params);
        self.palm_mute
            .set_pick_angle_brightness(self.strum_scheduler.params().pick_angle_brightness);
    }

    pub fn set_articulation_params(&mut self, params: ArticulationModulatorParams) {
        self.sympathetic_bank.set_params(
            params.sympathetic_resonance_mix,
            params.sympathetic_decay_seconds,
        );
        self.palm_mute.set_palm_mute_depth(params.palm_mute_depth);
        self.pitch_modulator.set_params(
            params.bend_semitones,
            params.vibrato_depth_cents,
            params.vibrato_rate_hz,
            params.slide_glide_ms,
        );
    }

    pub fn trigger_bend_curve(&mut self, curve: BendCurve, duration_ms: f32) {
        self.pitch_modulator.trigger_bend_curve(curve, duration_ms);
    }

    pub fn trigger_slide(&mut self, from_semitones: f32, to_semitones: f32, mode: SlideMode) {
        self.pitch_modulator
            .trigger_slide(from_semitones, to_semitones, mode);
    }

    pub fn trigger_chord_strum(
        &mut self,
        frets: [Option<u8>; MAX_STRUM_STRINGS],
        string_count: u8,
        base_velocity: f32,
        direction: PickDirection,
    ) -> usize {
        self.strum_scheduler
            .trigger_chord_strum(frets, string_count, base_velocity, direction)
    }

    pub fn pop_block_triggers(
        &mut self,
        block_frames: usize,
        out: &mut [ScheduledStringTrigger],
    ) -> usize {
        self.strum_scheduler.pop_block_triggers(block_frames, out)
    }

    pub fn process_block(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> GuitarDspTelemetry {
        let frames = in_left
            .len()
            .min(in_right.len())
            .min(out_left.len())
            .min(out_right.len());

        let mut peak_level = 0.0_f32;
        for i in 0..frames {
            let in_l = sanitize_sample(in_left[i]);
            let in_r = sanitize_sample(in_right[i]);

            let (p_l, p_r) = self.pitch_modulator.process_stereo_sample(in_l, in_r);
            let (d_l, d_r) = self.palm_mute.process_stereo_sample(p_l, p_r);
            let (s_l, s_r) = self.sympathetic_bank.process_stereo_sample(d_l, d_r);

            let final_l = sanitize_output(s_l);
            let final_r = sanitize_output(s_r);
            out_left[i] = final_l;
            out_right[i] = final_r;

            let sample_peak = final_l.abs().max(final_r.abs());
            if sample_peak > peak_level {
                peak_level = sample_peak;
            }
        }

        GuitarDspTelemetry {
            active_string_mask: self.strum_scheduler.active_string_mask(),
            current_bend_semitones: self.pitch_modulator.current_pitch_semitones(),
            sympathetic_energy: self.sympathetic_bank.current_energy(),
            palm_mute_attenuation_db: self.palm_mute.current_attenuation_db(),
            peak_level,
        }
    }
}

#[inline]
fn sanitize_sample(sample: f32) -> f64 {
    if sample.is_finite() {
        flush_denormal(f64::from(sample.clamp(-16.0, 16.0)))
    } else {
        0.0
    }
}

#[inline]
fn sanitize_output(sample: f64) -> f32 {
    if sample.is_finite() {
        flush_denormal(sample.clamp(-16.0, 16.0)) as f32
    } else {
        0.0
    }
}

fn sanitize_sample_rate(sample_rate: f32) -> f32 {
    if sample_rate.is_finite() && sample_rate >= 8_000.0 {
        sample_rate.min(384_000.0)
    } else {
        48_000.0
    }
}
