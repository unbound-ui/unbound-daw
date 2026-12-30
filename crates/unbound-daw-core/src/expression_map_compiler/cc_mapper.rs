use std::collections::BTreeMap;

use super::{
    CcCurveShape, CompiledCcCurvePoint, CompiledMidiEvent, CompiledMidiKind, DynamicCrossfadeSpec,
    SORT_ORDER_CC,
};

pub const CC1_MODULATION: u8 = 1;
pub const CC11_EXPRESSION: u8 = 11;
pub const CC21_VIBRATO: u8 = 21;

pub fn evaluate_velocity_curve(velocity: u8, shape: CcCurveShape, gamma: f64) -> f64 {
    let v = (f64::from(velocity.min(127)) / 127.0).clamp(0.0, 1.0);
    let safe_gamma = if gamma.is_finite() && gamma > 0.0 {
        gamma
    } else {
        1.0
    };
    let shaped = match shape {
        CcCurveShape::Linear => v,
        CcCurveShape::Power => v.powf(safe_gamma),
        CcCurveShape::SCurve => {
            let p = v.powf(safe_gamma);
            p * p * (3.0 - 2.0 * p)
        }
    };
    shaped.clamp(0.0, 1.0)
}

#[derive(Debug, Default)]
pub struct CcCrossfadeGenerator {
    last_emitted_cc: BTreeMap<(u8, u8), u8>,
    points: Vec<CompiledCcCurvePoint>,
}

impl CcCrossfadeGenerator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn generate_for_note(
        &mut self,
        velocity: u8,
        sample_frame: u64,
        tick: i64,
        channel: u8,
        slot_id: u32,
        rule: &DynamicCrossfadeSpec,
    ) -> Vec<CompiledMidiEvent> {
        let mut events = Vec::new();
        let curved = evaluate_velocity_curve(velocity, rule.curve_shape, rule.cc1_gamma);

        if rule.enable_velocity_to_cc1 {
            let (midi_val, norm_val) = map_range(curved, rule.cc1_min, rule.cc1_max);
            self.maybe_emit_cc(
                &mut events,
                sample_frame,
                tick,
                channel,
                CC1_MODULATION,
                midi_val,
                norm_val,
                rule.curve_shape,
                rule.min_delta_threshold,
                slot_id,
            );
        }

        if rule.enable_velocity_to_cc11 {
            let (midi_val, norm_val) = map_range(curved, rule.cc11_floor, rule.cc11_ceil);
            self.maybe_emit_cc(
                &mut events,
                sample_frame,
                tick,
                channel,
                CC11_EXPRESSION,
                midi_val,
                norm_val,
                rule.curve_shape,
                rule.min_delta_threshold,
                slot_id,
            );
        }

        if let Some(vibrato) = rule.cc21_vibrato_default {
            let clamped_vib = vibrato.min(127);
            let norm_val = f64::from(clamped_vib) / 127.0;
            self.maybe_emit_cc(
                &mut events,
                sample_frame,
                tick,
                channel,
                CC21_VIBRATO,
                clamped_vib,
                norm_val,
                CcCurveShape::Linear,
                1,
                slot_id,
            );
        }

        events
    }

    pub fn into_points(mut self) -> Vec<CompiledCcCurvePoint> {
        self.points.sort_by(|a, b| {
            a.sample_frame
                .cmp(&b.sample_frame)
                .then_with(|| a.channel.cmp(&b.channel))
                .then_with(|| a.controller.cmp(&b.controller))
                .then_with(|| a.source_slot_id.cmp(&b.source_slot_id))
        });
        self.points
    }

    #[allow(clippy::too_many_arguments)]
    fn maybe_emit_cc(
        &mut self,
        events: &mut Vec<CompiledMidiEvent>,
        sample_frame: u64,
        tick: i64,
        channel: u8,
        controller: u8,
        midi_value: u8,
        normalized_value: f64,
        curve_shape: CcCurveShape,
        min_delta_threshold: u8,
        slot_id: u32,
    ) {
        let key = (channel, controller);
        if let Some(&prev) = self.last_emitted_cc.get(&key)
            && min_delta_threshold > 0
            && prev.abs_diff(midi_value) < min_delta_threshold
        {
            return;
        }

        self.last_emitted_cc.insert(key, midi_value);
        self.points.push(CompiledCcCurvePoint {
            sample_frame,
            tick,
            channel,
            controller,
            midi_value,
            normalized_value,
            curve_shape,
            source_slot_id: slot_id,
        });
        events.push(CompiledMidiEvent {
            sample_frame,
            tick,
            sort_order: SORT_ORDER_CC,
            channel,
            kind: CompiledMidiKind::ControlChange {
                controller,
                value: midi_value,
            },
            source_slot_id: slot_id,
        });
    }
}

fn map_range(curved: f64, min_val: u8, max_val: u8) -> (u8, f64) {
    let lo = f64::from(min_val.min(127)) / 127.0;
    let hi = f64::from(max_val.min(127)) / 127.0;
    let norm = (lo + curved * (hi - lo)).clamp(0.0, 1.0);
    let midi = (norm * 127.0).round().clamp(0.0, 127.0) as u8;
    (midi, norm)
}
