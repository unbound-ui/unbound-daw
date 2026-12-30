use crate::numeric_stability::{sanitize_and_flush_f32, sanitize_and_flush_f64};
use crate::polyrhythm_midi_gen_dsp::compiled_table::{
    DEFAULT_BPM, DEFAULT_SAMPLE_RATE_HZ, MAX_BPM, MAX_LANES, MAX_MICROTIMING_MS,
    MAX_SAMPLE_RATE_HZ, MIN_BPM, MIN_SAMPLE_RATE_HZ,
};
use crate::smoother::flush_denormal;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PolyrhythmTelemetryFrame {
    pub lane_current_step: [u8; MAX_LANES],
    pub lane_phase: [f32; MAX_LANES],
    pub lane_hit_mask: u8,
    pub markov_state_index: u8,
    pub lsystem_cursor: u16,
    pub active_voice_count: u8,
    pub total_notes_triggered: u64,
    pub transport_frame: u64,
    pub is_playing: bool,
}

impl Default for PolyrhythmTelemetryFrame {
    fn default() -> Self {
        Self {
            lane_current_step: [0; MAX_LANES],
            lane_phase: [0.0; MAX_LANES],
            lane_hit_mask: 0,
            markov_state_index: 0,
            lsystem_cursor: 0,
            active_voice_count: 0,
            total_notes_triggered: 0,
            transport_frame: 0,
            is_playing: false,
        }
    }
}

#[inline]
pub fn sanitize_unit_f32(value: f32) -> f32 {
    let clean = sanitize_and_flush_f32(value);
    clean.clamp(0.0, 1.0)
}

#[inline]
pub fn sanitize_gate_ratio(value: f32) -> f32 {
    if !value.is_finite() {
        return 0.5;
    }
    let clean = sanitize_and_flush_f32(value);
    clean.clamp(0.05, 1.0)
}

#[inline]
pub fn sanitize_swing(value: f32) -> f32 {
    let clean = sanitize_and_flush_f32(value);
    clean.clamp(0.0, 0.5)
}

#[inline]
pub fn sanitize_microtiming_ms(value: f32) -> f32 {
    let clean = sanitize_and_flush_f32(value);
    clean.clamp(-MAX_MICROTIMING_MS, MAX_MICROTIMING_MS)
}

#[inline]
pub fn sanitize_bpm(value: f64) -> f64 {
    if !value.is_finite() {
        return DEFAULT_BPM;
    }
    let clean = flush_denormal(sanitize_and_flush_f64(value));
    clean.clamp(MIN_BPM, MAX_BPM)
}

#[inline]
pub fn sanitize_sample_rate(value: f64) -> f64 {
    if !value.is_finite() {
        return DEFAULT_SAMPLE_RATE_HZ;
    }
    let clean = flush_denormal(sanitize_and_flush_f64(value));
    clean.clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ)
}

#[inline]
pub fn clamp_midi_u8(value: i32) -> u8 {
    value.clamp(0, 127) as u8
}
