use unbound_daw_core::midi_fx::{ArpMode, ArpeggiatorParams};

use crate::DeterministicRng;
use crate::midi_fx::types::{
    MidiFxEvent, MidiFxEventBuffer, MidiFxEventKind, MidiFxTransportContext,
};

const MAX_HELD_ARP_NOTES: usize = 32;
const MAX_ARP_POOL: usize = 128;

#[derive(Debug, Clone, Copy)]
struct HeldArpNote {
    active: bool,
    pitch: u8,
    velocity: u8,
    order: u64,
}

impl HeldArpNote {
    const EMPTY: Self = Self {
        active: false,
        pitch: 0,
        velocity: 0,
        order: 0,
    };
}

#[derive(Debug, Clone, Copy)]
struct ActiveArpNote {
    pitch: u8,
    off_frame: u64,
}

#[derive(Debug, Clone)]
pub struct ArpeggiatorProcessor {
    params: ArpeggiatorParams,
    held: [HeldArpNote; MAX_HELD_ARP_NOTES],
    latched: [HeldArpNote; MAX_HELD_ARP_NOTES],
    active_note: Option<ActiveArpNote>,
    next_step_frame: Option<u64>,
    step_index: u64,
    order_counter: u64,
    rng: DeterministicRng,
}

impl ArpeggiatorProcessor {
    pub const fn new(params: ArpeggiatorParams, rng: DeterministicRng) -> Self {
        Self {
            params,
            held: [HeldArpNote::EMPTY; MAX_HELD_ARP_NOTES],
            latched: [HeldArpNote::EMPTY; MAX_HELD_ARP_NOTES],
            active_note: None,
            next_step_frame: None,
            step_index: 0,
            order_counter: 0,
            rng,
        }
    }

    fn count_active(notes: &[HeldArpNote; MAX_HELD_ARP_NOTES]) -> usize {
        let mut count = 0;
        for n in notes {
            if n.active {
                count += 1;
            }
        }
        count
    }

    fn insert_note(
        notes: &mut [HeldArpNote; MAX_HELD_ARP_NOTES],
        pitch: u8,
        velocity: u8,
        order: u64,
    ) {
        for slot in notes.iter_mut() {
            if slot.active && slot.pitch == pitch {
                slot.velocity = velocity;
                slot.order = order;
                return;
            }
        }
        for slot in notes.iter_mut() {
            if !slot.active {
                *slot = HeldArpNote {
                    active: true,
                    pitch,
                    velocity,
                    order,
                };
                return;
            }
        }
    }

    fn remove_note(notes: &mut [HeldArpNote; MAX_HELD_ARP_NOTES], pitch: u8) {
        for slot in notes.iter_mut() {
            if slot.active && slot.pitch == pitch {
                *slot = HeldArpNote::EMPTY;
            }
        }
    }

    fn build_sequence(&self) -> ([(u8, u8); MAX_ARP_POOL], usize) {
        let source = if self.params.hold {
            &self.latched
        } else {
            &self.held
        };
        let mut base = [HeldArpNote::EMPTY; MAX_HELD_ARP_NOTES];
        let mut base_len = 0;
        for &n in source {
            if n.active {
                base[base_len] = n;
                base_len += 1;
            }
        }
        if base_len == 0 {
            return ([(0, 0); MAX_ARP_POOL], 0);
        }

        if self.params.mode == ArpMode::AsPlayed {
            let mut i = 1;
            while i < base_len {
                let key = base[i];
                let mut j = i;
                while j > 0 && base[j - 1].order > key.order {
                    base[j] = base[j - 1];
                    j -= 1;
                }
                base[j] = key;
                i += 1;
            }
        } else {
            let mut i = 1;
            while i < base_len {
                let key = base[i];
                let mut j = i;
                while j > 0 && base[j - 1].pitch > key.pitch {
                    base[j] = base[j - 1];
                    j -= 1;
                }
                base[j] = key;
                i += 1;
            }
        }

        let mut pool = [(0_u8, 0_u8); MAX_ARP_POOL];
        let mut len = 0;
        let octaves = self.params.octaves.clamp(1, 4);
        for oct in 0..octaves {
            let shift = oct.saturating_mul(12);
            for n in &base[..base_len] {
                if len >= MAX_ARP_POOL {
                    break;
                }
                let shifted = u16::from(n.pitch) + u16::from(shift);
                if shifted <= 127 {
                    pool[len] = (shifted as u8, n.velocity.clamp(1, 127));
                    len += 1;
                }
            }
        }
        (pool, len)
    }

    fn pick_step_note(&mut self, pool: &[(u8, u8); MAX_ARP_POOL], len: usize) -> (u8, u8) {
        if len <= 1 {
            return pool[0];
        }
        let idx = match self.params.mode {
            ArpMode::Up | ArpMode::AsPlayed => (self.step_index as usize) % len,
            ArpMode::Down => len - 1 - ((self.step_index as usize) % len),
            ArpMode::UpDown => {
                let cycle = 2 * len - 2;
                let pos = (self.step_index as usize) % cycle;
                if pos < len { pos } else { cycle - pos }
            }
            ArpMode::DownUp => {
                let cycle = 2 * len - 2;
                let pos = (self.step_index as usize) % cycle;
                let up_pos = if pos < len { pos } else { cycle - pos };
                len - 1 - up_pos
            }
            ArpMode::Random => (self.rng.next_u64() as usize) % len,
        };
        pool[idx]
    }

    pub fn process_block(
        &mut self,
        block_start_frame: u64,
        block_frames: usize,
        ctx: MidiFxTransportContext,
        input: &[MidiFxEvent],
        output: &mut MidiFxEventBuffer,
    ) {
        output.clear();
        let block_end = block_start_frame.saturating_add(block_frames as u64);
        let base_step = self
            .params
            .rate
            .step_frames(ctx.sample_rate_hz, ctx.bpm_milli)
            .max(1);
        let mut in_idx = 0;

        loop {
            let next_in = if in_idx < input.len() {
                let f = block_start_frame.saturating_add(u64::from(input[in_idx].frame_offset));
                if f < block_end { Some(f) } else { None }
            } else {
                None
            };
            let next_off = self.active_note.and_then(|n| {
                if n.off_frame < block_end {
                    Some(n.off_frame)
                } else {
                    None
                }
            });
            let next_step = self.next_step_frame.filter(|&f| f < block_end);

            let mut earliest: Option<u64> = None;
            for cand in [next_in, next_off, next_step].into_iter().flatten() {
                earliest = Some(match earliest {
                    Some(cur) => cur.min(cand),
                    None => cand,
                });
            }
            let Some(now) = earliest else {
                break;
            };
            let rel_offset = (now.saturating_sub(block_start_frame)) as u32;

            if let Some(an) = self.active_note
                && an.off_frame == now
            {
                let _ = output.push(MidiFxEvent::note_off(rel_offset, an.pitch, 0));
                self.active_note = None;
            }

            while in_idx < input.len() {
                let ev = input[in_idx];
                let ev_frame = block_start_frame.saturating_add(u64::from(ev.frame_offset));
                if ev_frame != now {
                    break;
                }
                match ev.kind {
                    MidiFxEventKind::NoteOn => {
                        let was_empty = Self::count_active(&self.held) == 0;
                        if self.params.hold && was_empty {
                            self.latched = [HeldArpNote::EMPTY; MAX_HELD_ARP_NOTES];
                        }
                        self.order_counter = self.order_counter.wrapping_add(1);
                        Self::insert_note(
                            &mut self.held,
                            ev.pitch,
                            ev.velocity,
                            self.order_counter,
                        );
                        if self.params.hold {
                            Self::insert_note(
                                &mut self.latched,
                                ev.pitch,
                                ev.velocity,
                                self.order_counter,
                            );
                        }
                        if self.next_step_frame.is_none() {
                            self.next_step_frame = Some(now);
                            self.step_index = 0;
                        }
                    }
                    MidiFxEventKind::NoteOff => {
                        Self::remove_note(&mut self.held, ev.pitch);
                        if !self.params.hold && Self::count_active(&self.held) == 0 {
                            if let Some(an) = self.active_note.take() {
                                let _ = output.push(MidiFxEvent::note_off(rel_offset, an.pitch, 0));
                            }
                            self.next_step_frame = None;
                        }
                    }
                }
                in_idx += 1;
            }

            if self.next_step_frame == Some(now) {
                let (pool, len) = self.build_sequence();
                if len == 0 {
                    self.next_step_frame = None;
                } else {
                    if let Some(an) = self.active_note.take() {
                        let _ = output.push(MidiFxEvent::note_off(rel_offset, an.pitch, 0));
                    }
                    let (pitch, vel) = self.pick_step_note(&pool, len);
                    let swing_mult = if self.step_index.is_multiple_of(2) {
                        1.0 + self.params.swing
                    } else {
                        1.0 - self.params.swing
                    };
                    let step_dur = ((base_step as f64) * swing_mult).round().max(1.0) as u64;
                    let gate_dur = ((step_dur as f64) * self.params.gate).round().max(1.0) as u64;
                    let gate_dur = gate_dur.min(step_dur);

                    let _ = output.push(MidiFxEvent::note_on(rel_offset, pitch, vel));
                    self.active_note = Some(ActiveArpNote {
                        pitch,
                        off_frame: now.saturating_add(gate_dur),
                    });
                    self.next_step_frame = Some(now.saturating_add(step_dur));
                    self.step_index = self.step_index.wrapping_add(1);
                }
            }
        }

        output.sort_stable_in_place();
    }

    pub fn all_notes_off(&mut self, frame_offset: u32, output: &mut MidiFxEventBuffer) {
        if let Some(an) = self.active_note.take() {
            let _ = output.push(MidiFxEvent::note_off(frame_offset, an.pitch, 0));
        }
        self.held = [HeldArpNote::EMPTY; MAX_HELD_ARP_NOTES];
        self.latched = [HeldArpNote::EMPTY; MAX_HELD_ARP_NOTES];
        self.next_step_frame = None;
        self.step_index = 0;
    }
}
