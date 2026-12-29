use unbound_daw_core::midi_fx::{ScaleQuantizerParams, ScaleSnapMode};

use crate::midi_fx::types::{MidiFxEvent, MidiFxEventBuffer, MidiFxEventKind};

pub fn quantize_pitch_to_scale(pitch: u8, params: &ScaleQuantizerParams) -> Option<u8> {
    if pitch > 127 {
        return None;
    }
    let root = params.root.semitone();
    let interval = (pitch + 12 - root) % 12;
    if params.scale.contains_interval(interval) {
        return Some(pitch);
    }

    match params.snap_mode {
        ScaleSnapMode::DropOutOfScale => None,
        ScaleSnapMode::SnapUp => {
            for delta in 1..=12_u8 {
                let candidate = pitch.saturating_add(delta);
                if candidate <= 127 {
                    let cand_int = (candidate + 12 - root) % 12;
                    if params.scale.contains_interval(cand_int) {
                        return Some(candidate);
                    }
                }
            }
            for delta in 1..=12_u8 {
                if let Some(candidate) = pitch.checked_sub(delta) {
                    let cand_int = (candidate + 12 - root) % 12;
                    if params.scale.contains_interval(cand_int) {
                        return Some(candidate);
                    }
                }
            }
            Some(pitch)
        }
        ScaleSnapMode::SnapDown => {
            for delta in 1..=12_u8 {
                if let Some(candidate) = pitch.checked_sub(delta) {
                    let cand_int = (candidate + 12 - root) % 12;
                    if params.scale.contains_interval(cand_int) {
                        return Some(candidate);
                    }
                }
            }
            for delta in 1..=12_u8 {
                let candidate = pitch.saturating_add(delta);
                if candidate <= 127 {
                    let cand_int = (candidate + 12 - root) % 12;
                    if params.scale.contains_interval(cand_int) {
                        return Some(candidate);
                    }
                }
            }
            Some(pitch)
        }
        ScaleSnapMode::Nearest => {
            for delta in 1..=12_u8 {
                if let Some(down) = pitch.checked_sub(delta) {
                    let down_int = (down + 12 - root) % 12;
                    if params.scale.contains_interval(down_int) {
                        return Some(down);
                    }
                }
                let up = pitch.saturating_add(delta);
                if up <= 127 {
                    let up_int = (up + 12 - root) % 12;
                    if params.scale.contains_interval(up_int) {
                        return Some(up);
                    }
                }
            }
            Some(pitch)
        }
    }
}

#[derive(Debug, Clone)]
pub struct ScaleQuantizerProcessor {
    params: ScaleQuantizerParams,
    mapped_pitch: [Option<u8>; 128],
    active_ref_count: [u8; 128],
}

impl ScaleQuantizerProcessor {
    pub fn new(params: ScaleQuantizerParams) -> Self {
        Self {
            params,
            mapped_pitch: [None; 128],
            active_ref_count: [0; 128],
        }
    }

    pub fn set_params(&mut self, params: ScaleQuantizerParams) {
        self.params = params;
    }

    pub fn process_block(&mut self, input: &[MidiFxEvent], output: &mut MidiFxEventBuffer) {
        output.clear();
        for &ev in input {
            let p_idx = usize::from(ev.pitch);
            if p_idx >= 128 {
                continue;
            }
            match ev.kind {
                MidiFxEventKind::NoteOn => {
                    if let Some(prev) = self.mapped_pitch[p_idx].take() {
                        let prev_idx = usize::from(prev);
                        self.active_ref_count[prev_idx] =
                            self.active_ref_count[prev_idx].saturating_sub(1);
                        if self.active_ref_count[prev_idx] == 0 {
                            let _ = output.push(MidiFxEvent::note_off(ev.frame_offset, prev, 0));
                        }
                    }
                    if let Some(mapped) = quantize_pitch_to_scale(ev.pitch, &self.params) {
                        let m_idx = usize::from(mapped);
                        self.mapped_pitch[p_idx] = Some(mapped);
                        self.active_ref_count[m_idx] =
                            self.active_ref_count[m_idx].saturating_add(1);
                        let _ = output.push(MidiFxEvent::note_on(
                            ev.frame_offset,
                            mapped,
                            ev.velocity.clamp(1, 127),
                        ));
                    }
                }
                MidiFxEventKind::NoteOff => {
                    if let Some(mapped) = self.mapped_pitch[p_idx].take() {
                        let m_idx = usize::from(mapped);
                        self.active_ref_count[m_idx] =
                            self.active_ref_count[m_idx].saturating_sub(1);
                        if self.active_ref_count[m_idx] == 0 {
                            let _ = output.push(MidiFxEvent::note_off(
                                ev.frame_offset,
                                mapped,
                                ev.velocity,
                            ));
                        }
                    }
                }
            }
        }
        output.sort_stable_in_place();
    }

    pub fn all_notes_off(&mut self, frame_offset: u32, output: &mut MidiFxEventBuffer) {
        for pitch in 0..128_u8 {
            let idx = usize::from(pitch);
            if self.active_ref_count[idx] > 0 {
                let _ = output.push(MidiFxEvent::note_off(frame_offset, pitch, 0));
                self.active_ref_count[idx] = 0;
            }
            self.mapped_pitch[idx] = None;
        }
    }
}
