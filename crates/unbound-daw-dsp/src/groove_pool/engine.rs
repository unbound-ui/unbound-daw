use std::collections::BTreeMap;

use unbound_daw_core::groove_pool::{
    GrooveBinding, GroovePoint, GrooveTemplate, MAX_GROOVE_STEPS, validate_groove_binding,
    validate_groove_template,
};
use unbound_daw_core::id::{ClipId, NoteId};
use unbound_daw_core::model::{MidiClip, MidiNote, MidiVelocity};
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{Tick, TickDuration};

use super::error::GrooveDspError;

const HASH_CHANNEL_TIMING: u64 = 0x517C_C1B7_2722_0A95;
const HASH_CHANNEL_VELOCITY: u64 = 0x9E37_79B9_7F4A_7C15;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GrooveEvent {
    pub note_id: u64,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub pitch: u8,
    pub velocity: u8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompiledGrooveTable {
    step_ticks: u64,
    step_count: usize,
    points: [GroovePoint; MAX_GROOVE_STEPS],
}

impl CompiledGrooveTable {
    pub fn compile(template: &GrooveTemplate) -> Result<Self, GrooveDspError> {
        validate_groove_template(template)?;
        let mut points = [GroovePoint::neutral(); MAX_GROOVE_STEPS];
        for (idx, &point) in template.points.iter().enumerate() {
            points[idx] = point;
        }
        Ok(Self {
            step_ticks: template.grid.step_ticks(),
            step_count: template.points.len(),
            points,
        })
    }

    pub const fn step_ticks(&self) -> u64 {
        self.step_ticks
    }

    pub const fn step_count(&self) -> usize {
        self.step_count
    }

    pub const fn point_at_step(&self, step: usize) -> GroovePoint {
        if self.step_count == 0 {
            return GroovePoint::neutral();
        }
        self.points[step % self.step_count]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompiledGrooveParams {
    pub quantize_amount: f64,
    pub timing_amount: f64,
    pub velocity_amount: f64,
    pub humanize_timing_ticks: u16,
    pub humanize_velocity: u8,
    pub seed: u64,
}

impl CompiledGrooveParams {
    pub fn from_binding(binding: &GrooveBinding) -> Result<Self, GrooveDspError> {
        validate_groove_binding(binding)?;
        Ok(Self {
            quantize_amount: binding.quantize_amount,
            timing_amount: binding.timing_amount,
            velocity_amount: binding.velocity_amount,
            humanize_timing_ticks: binding.humanize_timing_ticks,
            humanize_velocity: binding.humanize_velocity,
            seed: binding.seed,
        })
    }
}

pub const fn groove_humanize_hash(
    seed: u64,
    note_index: u64,
    step_index: u64,
    channel: u64,
) -> u64 {
    let mut h = seed ^ 0x9E37_79B9_7F4A_7C15;
    h = mix64(h ^ note_index.wrapping_mul(0xD6E8_FEB8_6659_FD93));
    h = mix64(h ^ step_index.wrapping_mul(0xA076_1D64_78BD_642F));
    mix64(h ^ channel.wrapping_mul(0xE703_7ED1_A0B4_28DB))
}

pub fn groove_humanize_bipolar(seed: u64, note_index: u64, step_index: u64, channel: u64) -> f64 {
    let bits = groove_humanize_hash(seed, note_index, step_index, channel) >> 11;
    let unit = (bits as f64) * (1.0 / ((1_u64 << 53) as f64));
    unit * 2.0 - 1.0
}

pub fn apply_groove_event_in_place(
    event: &mut GrooveEvent,
    note_index: u64,
    table: &CompiledGrooveTable,
    params: &CompiledGrooveParams,
) {
    if table.step_ticks == 0 || table.step_count == 0 {
        return;
    }
    let step_ticks = table.step_ticks;
    let half_step = step_ticks / 2;
    let grid_index = event.start_tick.saturating_add(half_step) / step_ticks;
    let grid_tick = grid_index.saturating_mul(step_ticks);
    let step_index = (grid_index % (table.step_count as u64)) as usize;
    let point = table.points[step_index];

    let raw_start = i128::from(event.start_tick);
    let quantize_delta =
        ((i128::from(grid_tick) - raw_start) as f64 * params.quantize_amount).round() as i128;
    let groove_delta = (point.timing_offset_ticks as f64 * params.timing_amount).round() as i128;
    let humanize_delta = if params.humanize_timing_ticks == 0 {
        0_i128
    } else {
        let jitter = groove_humanize_bipolar(
            params.seed,
            note_index,
            step_index as u64,
            HASH_CHANNEL_TIMING,
        );
        (jitter * f64::from(params.humanize_timing_ticks)).round() as i128
    };
    let shifted_start = (raw_start + quantize_delta + groove_delta + humanize_delta)
        .clamp(0, i128::from(u64::MAX)) as u64;

    let effective_duration_scale = 1.0 + (point.duration_scale - 1.0) * params.timing_amount;
    let scaled_duration = ((event.duration_ticks as f64) * effective_duration_scale)
        .round()
        .clamp(1.0, u64::MAX as f64) as u64;

    let effective_velocity_scale = 1.0 + (point.velocity_scale - 1.0) * params.velocity_amount;
    let base_velocity = f64::from(event.velocity.clamp(1, 127)) * effective_velocity_scale;
    let velocity_jitter = if params.humanize_velocity == 0 {
        0.0
    } else {
        let jitter = groove_humanize_bipolar(
            params.seed,
            note_index,
            step_index as u64,
            HASH_CHANNEL_VELOCITY,
        );
        jitter * f64::from(params.humanize_velocity)
    };
    let final_velocity = (base_velocity + velocity_jitter).round().clamp(1.0, 127.0) as u8;

    event.start_tick = shifted_start;
    event.duration_ticks = scaled_duration;
    event.velocity = final_velocity;
}

pub fn apply_groove_block_in_place(
    events: &mut [GrooveEvent],
    base_note_index: u64,
    table: &CompiledGrooveTable,
    params: &CompiledGrooveParams,
) {
    for (idx, event) in events.iter_mut().enumerate() {
        apply_groove_event_in_place(
            event,
            base_note_index.saturating_add(idx as u64),
            table,
            params,
        );
    }
}

pub fn canonical_clip_groove_events(clip: &MidiClip) -> Vec<GrooveEvent> {
    let mut notes: Vec<&MidiNote> = clip.notes.values().collect();
    notes.sort_by_key(|note| (note.start_offset.get(), note.pitch.get(), note.id.get()));
    notes
        .into_iter()
        .map(|note| GrooveEvent {
            note_id: note.id.get(),
            start_tick: note.start_offset.get(),
            duration_ticks: note.duration.get(),
            pitch: note.pitch.get(),
            velocity: note.velocity.get(),
        })
        .collect()
}

pub fn evaluate_clip_with_groove(
    clip: &MidiClip,
    template: &GrooveTemplate,
    binding: &GrooveBinding,
) -> Result<Vec<GrooveEvent>, GrooveDspError> {
    let table = CompiledGrooveTable::compile(template)?;
    let params = CompiledGrooveParams::from_binding(binding)?;
    let mut events = canonical_clip_groove_events(clip);
    apply_groove_block_in_place(&mut events, 0, &table, &params);
    Ok(events)
}

pub fn bake_midi_clip_with_groove(
    clip: &MidiClip,
    template: &GrooveTemplate,
    binding: &GrooveBinding,
    new_clip_id: ClipId,
    new_name: NonEmptyString,
) -> Result<MidiClip, GrooveDspError> {
    let evaluated = evaluate_clip_with_groove(clip, template, binding)?;
    let mut notes = BTreeMap::new();
    let mut max_end_tick = clip.duration.get();

    for event in evaluated {
        let note_id = NoteId::new(event.note_id);
        let Some(orig) = clip.notes.get(&note_id) else {
            continue;
        };
        let duration = TickDuration::new(event.duration_ticks)?;
        let velocity = MidiVelocity::new(event.velocity)?;
        let end_tick = event.start_tick.saturating_add(duration.get());
        if end_tick > max_end_tick {
            max_end_tick = end_tick;
        }
        notes.insert(
            note_id,
            MidiNote {
                id: note_id,
                start_offset: Tick::new(event.start_tick),
                duration,
                pitch: orig.pitch,
                velocity,
                extra_fields: orig.extra_fields.clone(),
            },
        );
    }

    let baked_duration = TickDuration::new(max_end_tick)?;
    Ok(MidiClip {
        id: new_clip_id,
        name: new_name,
        start: clip.start,
        duration: baked_duration,
        notes,
        extra_fields: clip.extra_fields.clone(),
    })
}

const fn mix64(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}
