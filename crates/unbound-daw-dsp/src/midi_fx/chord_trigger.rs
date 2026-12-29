use unbound_daw_core::midi_fx::{ChordTriggerParams, MAX_CHORD_VOICES, StrumDirection};

use crate::midi_fx::types::{MidiFxEvent, MidiFxEventBuffer, MidiFxEventKind};

const MAX_PENDING_CHORD_EVENTS: usize = 64;
const MAX_HELD_CHORDS: usize = 32;

#[derive(Debug, Clone, Copy)]
struct PendingChordEvent {
    active: bool,
    frame: u64,
    pitch: u8,
    velocity: u8,
}

impl PendingChordEvent {
    const EMPTY: Self = Self {
        active: false,
        frame: 0,
        pitch: 0,
        velocity: 0,
    };
}

#[derive(Debug, Clone, Copy)]
struct HeldChordEntry {
    active: bool,
    source_pitch: u8,
    voice_count: usize,
    voices: [u8; MAX_CHORD_VOICES],
}

impl HeldChordEntry {
    const EMPTY: Self = Self {
        active: false,
        source_pitch: 0,
        voice_count: 0,
        voices: [0; MAX_CHORD_VOICES],
    };
}

#[derive(Debug, Clone)]
pub struct ChordTriggerProcessor {
    offsets: [i8; MAX_CHORD_VOICES],
    offset_count: usize,
    inversion: i8,
    strum_frames: u32,
    strum_direction: StrumDirection,
    velocity_decay: f64,
    strum_toggle: bool,
    pending: [PendingChordEvent; MAX_PENDING_CHORD_EVENTS],
    held: [HeldChordEntry; MAX_HELD_CHORDS],
    voice_ref_count: [u8; 128],
}

impl ChordTriggerProcessor {
    pub fn new(params: &ChordTriggerParams) -> Self {
        let mut offsets = [0_i8; MAX_CHORD_VOICES];
        let src = params.effective_offsets();
        let count = src.len().min(MAX_CHORD_VOICES);
        offsets[..count].copy_from_slice(&src[..count]);
        Self {
            offsets,
            offset_count: count,
            inversion: params.inversion,
            strum_frames: params.strum_frames,
            strum_direction: params.strum_direction,
            velocity_decay: params.velocity_decay,
            strum_toggle: false,
            pending: [PendingChordEvent::EMPTY; MAX_PENDING_CHORD_EVENTS],
            held: [HeldChordEntry::EMPTY; MAX_HELD_CHORDS],
            voice_ref_count: [0; 128],
        }
    }

    fn build_chord_pitches(&mut self, root_pitch: u8) -> ([u8; MAX_CHORD_VOICES], usize) {
        let mut notes = [0_i16; MAX_CHORD_VOICES];
        let mut count = 0;
        for &offset in self.offsets.iter().take(self.offset_count) {
            let candidate = i16::from(root_pitch) + i16::from(offset);
            notes[count] = candidate;
            count += 1;
        }
        sort_i16_slice(&mut notes[..count]);

        if count > 0 {
            if self.inversion > 0 {
                for _ in 0..self.inversion {
                    notes[0] += 12;
                    sort_i16_slice(&mut notes[..count]);
                }
            } else if self.inversion < 0 {
                for _ in 0..(-self.inversion) {
                    notes[count - 1] -= 12;
                    sort_i16_slice(&mut notes[..count]);
                }
            }
        }

        let mut dedup = [0_u8; MAX_CHORD_VOICES];
        let mut dedup_count = 0;
        for &n in &notes[..count] {
            let clamped = n.clamp(0, 127) as u8;
            let mut exists = false;
            for &prev in &dedup[..dedup_count] {
                if prev == clamped {
                    exists = true;
                    break;
                }
            }
            if !exists {
                dedup[dedup_count] = clamped;
                dedup_count += 1;
            }
        }

        let reverse = match self.strum_direction {
            StrumDirection::Up => false,
            StrumDirection::Down => true,
            StrumDirection::Alternate => {
                let r = self.strum_toggle;
                self.strum_toggle = !self.strum_toggle;
                r
            }
        };
        if reverse && dedup_count > 1 {
            dedup[..dedup_count].reverse();
        }
        (dedup, dedup_count)
    }

    fn release_source_pitch(
        &mut self,
        source_pitch: u8,
        frame_offset: u32,
        output: &mut MidiFxEventBuffer,
    ) {
        let mut found_idx = None;
        for (idx, entry) in self.held.iter().enumerate() {
            if entry.active && entry.source_pitch == source_pitch {
                found_idx = Some(idx);
                break;
            }
        }
        let Some(idx) = found_idx else {
            return;
        };
        let entry = self.held[idx];
        self.held[idx] = HeldChordEntry::EMPTY;

        for &pitch in entry.voices.iter().take(entry.voice_count) {
            let mut cancelled_pending = false;
            for p in &mut self.pending {
                if p.active && p.pitch == pitch {
                    p.active = false;
                    cancelled_pending = true;
                    break;
                }
            }
            if !cancelled_pending {
                let p_idx = usize::from(pitch);
                if self.voice_ref_count[p_idx] > 0 {
                    self.voice_ref_count[p_idx] -= 1;
                    if self.voice_ref_count[p_idx] == 0 {
                        let _ = output.push(MidiFxEvent::note_off(frame_offset, pitch, 0));
                    }
                }
            }
        }
    }

    fn trigger_source_pitch(
        &mut self,
        source_pitch: u8,
        velocity: u8,
        abs_frame: u64,
        frame_offset: u32,
        output: &mut MidiFxEventBuffer,
    ) {
        self.release_source_pitch(source_pitch, frame_offset, output);
        let (voices, voice_count) = self.build_chord_pitches(source_pitch);
        if voice_count == 0 {
            return;
        }
        for slot in &mut self.held {
            if !slot.active {
                *slot = HeldChordEntry {
                    active: true,
                    source_pitch,
                    voice_count,
                    voices,
                };
                break;
            }
        }

        for (v_idx, &pitch) in voices[..voice_count].iter().enumerate() {
            let decay = (1.0 - self.velocity_decay).powi(v_idx as i32);
            let vel = (f64::from(velocity) * decay).round().clamp(1.0, 127.0) as u8;
            let delay = (v_idx as u64).saturating_mul(u64::from(self.strum_frames));
            if delay == 0 {
                let p_idx = usize::from(pitch);
                let prev = self.voice_ref_count[p_idx];
                self.voice_ref_count[p_idx] = prev.saturating_add(1);
                if prev == 0 {
                    let _ = output.push(MidiFxEvent::note_on(frame_offset, pitch, vel));
                }
            } else {
                for p in &mut self.pending {
                    if !p.active {
                        *p = PendingChordEvent {
                            active: true,
                            frame: abs_frame.saturating_add(delay),
                            pitch,
                            velocity: vel,
                        };
                        break;
                    }
                }
            }
        }
    }

    pub fn process_block(
        &mut self,
        block_start_frame: u64,
        block_frames: usize,
        input: &[MidiFxEvent],
        output: &mut MidiFxEventBuffer,
    ) {
        output.clear();
        let block_end = block_start_frame.saturating_add(block_frames as u64);
        let mut in_idx = 0;

        loop {
            let next_in_frame = if in_idx < input.len() {
                let f = block_start_frame.saturating_add(u64::from(input[in_idx].frame_offset));
                if f < block_end { Some(f) } else { None }
            } else {
                None
            };

            let mut next_pending_frame: Option<u64> = None;
            for p in &self.pending {
                if p.active && p.frame < block_end {
                    next_pending_frame = Some(match next_pending_frame {
                        Some(cur) => cur.min(p.frame),
                        None => p.frame,
                    });
                }
            }

            let next_frame = match (next_in_frame, next_pending_frame) {
                (Some(a), Some(b)) => a.min(b),
                (Some(a), None) => a,
                (None, Some(b)) => b,
                (None, None) => break,
            };
            let rel_offset = (next_frame.saturating_sub(block_start_frame)) as u32;

            while in_idx < input.len() {
                let ev = input[in_idx];
                let ev_frame = block_start_frame.saturating_add(u64::from(ev.frame_offset));
                if ev_frame != next_frame || ev.kind != MidiFxEventKind::NoteOff {
                    break;
                }
                self.release_source_pitch(ev.pitch, rel_offset, output);
                in_idx += 1;
            }

            for p in &mut self.pending {
                if p.active && p.frame == next_frame {
                    let p_idx = usize::from(p.pitch);
                    let prev = self.voice_ref_count[p_idx];
                    self.voice_ref_count[p_idx] = prev.saturating_add(1);
                    if prev == 0 {
                        let _ = output.push(MidiFxEvent::note_on(rel_offset, p.pitch, p.velocity));
                    }
                    p.active = false;
                }
            }

            while in_idx < input.len() {
                let ev = input[in_idx];
                let ev_frame = block_start_frame.saturating_add(u64::from(ev.frame_offset));
                if ev_frame != next_frame {
                    break;
                }
                match ev.kind {
                    MidiFxEventKind::NoteOff => {
                        self.release_source_pitch(ev.pitch, rel_offset, output);
                    }
                    MidiFxEventKind::NoteOn => {
                        self.trigger_source_pitch(
                            ev.pitch,
                            ev.velocity,
                            next_frame,
                            rel_offset,
                            output,
                        );
                    }
                }
                in_idx += 1;
            }
        }

        output.sort_stable_in_place();
    }

    pub fn all_notes_off(&mut self, frame_offset: u32, output: &mut MidiFxEventBuffer) {
        self.pending = [PendingChordEvent::EMPTY; MAX_PENDING_CHORD_EVENTS];
        self.held = [HeldChordEntry::EMPTY; MAX_HELD_CHORDS];
        for pitch in 0..128_u8 {
            let idx = usize::from(pitch);
            if self.voice_ref_count[idx] > 0 {
                let _ = output.push(MidiFxEvent::note_off(frame_offset, pitch, 0));
                self.voice_ref_count[idx] = 0;
            }
        }
    }
}

fn sort_i16_slice(slice: &mut [i16]) {
    let mut i = 1;
    while i < slice.len() {
        let key = slice[i];
        let mut j = i;
        while j > 0 && slice[j - 1] > key {
            slice[j] = slice[j - 1];
            j -= 1;
        }
        slice[j] = key;
        i += 1;
    }
}
