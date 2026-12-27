use std::collections::{BTreeMap, VecDeque};

use rtrb::{Consumer, Producer, RingBuffer};
use unbound_daw_core::bus::Command;
use unbound_daw_core::id::{IdError, TrackId};
use unbound_daw_core::midi_record::{
    CountInBars, MidiQuantizeGrid, MidiRecordError, MidiRecordMode, RecordedMidiNote,
    quantize_recorded_notes,
};
use unbound_daw_core::model::{MidiPitch, MidiVelocity, Project};
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{
    RoundingMode, SampleFrame, SampleRate, Tick, TickDuration, TickRange, Timebase, TimebaseError,
};

use crate::backend::AudioError;
use crate::bridge::AudioEngineController;
use crate::command::EngineCommand;
use crate::midi_input::{MidiInputConsumer, MidiInputEvent, MidiInputRoute};

pub const DEFAULT_MIDI_RECORD_RING_CAPACITY: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimestampedMidiEvent {
    pub frame: SampleFrame,
    pub event: MidiInputEvent,
}

pub struct MidiRecordProducer {
    tx: Producer<TimestampedMidiEvent>,
}

impl MidiRecordProducer {
    pub fn push(&mut self, event: TimestampedMidiEvent) -> Result<(), TimestampedMidiEvent> {
        self.tx.push(event).map_err(|err| match err {
            rtrb::PushError::Full(val) => val,
        })
    }

    pub fn is_full(&self) -> bool {
        self.tx.is_full()
    }

    pub fn slots(&self) -> usize {
        self.tx.slots()
    }
}

pub struct MidiRecordConsumer {
    rx: Consumer<TimestampedMidiEvent>,
}

impl MidiRecordConsumer {
    pub fn pop(&mut self) -> Option<TimestampedMidiEvent> {
        self.rx.pop().ok()
    }

    pub fn is_empty(&self) -> bool {
        self.rx.is_empty()
    }

    pub fn slots(&self) -> usize {
        self.rx.slots()
    }

    pub fn drain_all(&mut self) -> Vec<TimestampedMidiEvent> {
        let mut events = Vec::with_capacity(self.rx.slots());
        while let Ok(ev) = self.rx.pop() {
            events.push(ev);
        }
        events
    }
}

pub fn create_midi_record_ring(capacity: usize) -> (MidiRecordProducer, MidiRecordConsumer) {
    let (tx, rx) = RingBuffer::new(capacity.max(1));
    (MidiRecordProducer { tx }, MidiRecordConsumer { rx })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MidiRecordTapStats {
    pub popped: usize,
    pub monitored: usize,
    pub recorded: usize,
    pub gated_count_in: usize,
    pub filtered_out: usize,
    pub dropped_monitor_full: usize,
    pub dropped_record_full: usize,
}

pub struct MidiRecorderTap {
    record_tx: MidiRecordProducer,
    route: MidiInputRoute,
    monitor_input: bool,
    recording_enabled: bool,
    record_start_frame: Option<SampleFrame>,
}

impl MidiRecorderTap {
    pub fn new(record_tx: MidiRecordProducer, route: MidiInputRoute) -> Self {
        Self {
            record_tx,
            route,
            monitor_input: true,
            recording_enabled: false,
            record_start_frame: None,
        }
    }

    pub fn set_route(&mut self, route: MidiInputRoute) {
        self.route = route;
    }

    pub fn set_monitor_input(&mut self, monitor_input: bool) {
        self.monitor_input = monitor_input;
    }

    pub fn arm_recording(&mut self, record_start_frame: SampleFrame) {
        self.recording_enabled = true;
        self.record_start_frame = Some(record_start_frame);
    }

    pub fn stop_recording(&mut self) {
        self.recording_enabled = false;
        self.record_start_frame = None;
    }

    pub const fn is_recording_enabled(&self) -> bool {
        self.recording_enabled
    }

    pub const fn record_start_frame(&self) -> Option<SampleFrame> {
        self.record_start_frame
    }

    pub fn process_block(
        &mut self,
        input: &mut MidiInputConsumer,
        block_start_frame: SampleFrame,
        block_frames: u32,
        controller: &mut AudioEngineController,
    ) -> MidiRecordTapStats {
        let mut stats = MidiRecordTapStats::default();
        let max_offset = block_frames.saturating_sub(1);

        while let Some(event) = input.pop() {
            stats.popped += 1;
            if !self.route.filter.matches(event.channel()) {
                stats.filtered_out += 1;
                continue;
            }

            if self.monitor_input {
                let cmd = match event {
                    MidiInputEvent::NoteOn {
                        pitch, velocity, ..
                    } => Some(EngineCommand::LiveNoteOn {
                        track_id: self.route.target_track,
                        pitch,
                        velocity,
                    }),
                    MidiInputEvent::NoteOff { pitch, .. } => Some(EngineCommand::LiveNoteOff {
                        track_id: self.route.target_track,
                        pitch,
                    }),
                    MidiInputEvent::AllNotesOff { .. } => Some(EngineCommand::AllNotesOff),
                    MidiInputEvent::ControlChange { .. } | MidiInputEvent::PitchBend { .. } => None,
                };
                if let Some(command) = cmd {
                    match controller.send_command(command) {
                        Ok(()) => stats.monitored += 1,
                        Err(_) => stats.dropped_monitor_full += 1,
                    }
                }
            }

            if self.recording_enabled {
                let offset = if block_frames == 0 {
                    0
                } else {
                    event.sample_offset().min(max_offset)
                };
                let event_frame =
                    SampleFrame::new(block_start_frame.get().saturating_add(u64::from(offset)));
                if let Some(start_frame) = self.record_start_frame
                    && event_frame.get() < start_frame.get()
                {
                    stats.gated_count_in += 1;
                    continue;
                }
                let stamped = TimestampedMidiEvent {
                    frame: event_frame,
                    event,
                };
                match self.record_tx.push(stamped) {
                    Ok(()) => stats.recorded += 1,
                    Err(_) => stats.dropped_record_full += 1,
                }
            }
        }

        stats
    }
}

pub fn handle_midi_port_disconnect(
    controller: &mut AudioEngineController,
) -> Result<(), AudioError> {
    controller.send_command(EngineCommand::AllNotesOff)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CountInSchedule {
    pub count_in_start_tick: Tick,
    pub record_start_tick: Tick,
    pub count_in_ticks: u64,
    pub count_in_start_frame: SampleFrame,
    pub record_start_frame: SampleFrame,
}

pub fn compute_count_in_schedule(
    timebase: &Timebase,
    sample_rate: SampleRate,
    count_in_bars: CountInBars,
    count_in_start_tick: Tick,
) -> Result<CountInSchedule, TimebaseError> {
    let ticks_per_bar = timebase.time_signature().ticks_per_bar();
    let count_in_ticks = ticks_per_bar
        .checked_mul(u64::from(count_in_bars.get()))
        .ok_or(TimebaseError::Overflow)?;
    let record_start_tick = Tick::new(
        count_in_start_tick
            .get()
            .checked_add(count_in_ticks)
            .ok_or(TimebaseError::Overflow)?,
    );
    let count_in_start_frame =
        timebase.tick_to_sample(count_in_start_tick, sample_rate, RoundingMode::Nearest)?;
    let record_start_frame =
        timebase.tick_to_sample(record_start_tick, sample_rate, RoundingMode::Nearest)?;

    Ok(CountInSchedule {
        count_in_start_tick,
        record_start_tick,
        count_in_ticks,
        count_in_start_frame,
        record_start_frame,
    })
}

pub fn assemble_recorded_notes(
    events: &[TimestampedMidiEvent],
    timebase: &Timebase,
    sample_rate: SampleRate,
    take_range: TickRange,
) -> Result<Vec<RecordedMidiNote>, MidiRecordError> {
    let take_start = take_range.start().get();
    let take_end = take_range.end().get();
    if take_end <= take_start {
        return Err(MidiRecordError::InvalidTakeRange {
            start: take_range.start(),
            end: take_range.end(),
        });
    }

    let mut active: BTreeMap<u8, VecDeque<(u64, MidiVelocity)>> = BTreeMap::new();
    let mut notes = Vec::new();

    for stamped in events {
        let tick = timebase
            .sample_to_tick(stamped.frame, sample_rate, RoundingMode::Nearest)?
            .get();
        match stamped.event {
            MidiInputEvent::NoteOn {
                pitch, velocity, ..
            } => {
                if tick < take_end {
                    let clamped_start = tick.max(take_start);
                    active
                        .entry(pitch.get())
                        .or_default()
                        .push_back((clamped_start, velocity));
                }
            }
            MidiInputEvent::NoteOff { pitch, .. } => {
                if let Some(queue) = active.get_mut(&pitch.get())
                    && let Some((start_tick, velocity)) = queue.pop_front()
                {
                    let end_tick = tick.clamp(start_tick.saturating_add(1), take_end);
                    let dur = end_tick.saturating_sub(start_tick).max(1);
                    if let Ok(duration) = TickDuration::new(dur) {
                        notes.push(RecordedMidiNote {
                            abs_start_tick: Tick::new(start_tick),
                            duration,
                            pitch,
                            velocity,
                        });
                    }
                }
            }
            MidiInputEvent::AllNotesOff { .. } => {
                for (&pitch_raw, queue) in &mut active {
                    let Ok(pitch) = MidiPitch::new(pitch_raw) else {
                        continue;
                    };
                    while let Some((start_tick, velocity)) = queue.pop_front() {
                        let end_tick = tick.clamp(start_tick.saturating_add(1), take_end);
                        let dur = end_tick.saturating_sub(start_tick).max(1);
                        if let Ok(duration) = TickDuration::new(dur) {
                            notes.push(RecordedMidiNote {
                                abs_start_tick: Tick::new(start_tick),
                                duration,
                                pitch,
                                velocity,
                            });
                        }
                    }
                }
            }
            MidiInputEvent::ControlChange { .. } | MidiInputEvent::PitchBend { .. } => {}
        }
    }

    for (pitch_raw, queue) in active {
        let Ok(pitch) = MidiPitch::new(pitch_raw) else {
            continue;
        };
        for (start_tick, velocity) in queue {
            if start_tick >= take_end {
                continue;
            }
            let dur = take_end.saturating_sub(start_tick).max(1);
            if let Ok(duration) = TickDuration::new(dur) {
                notes.push(RecordedMidiNote {
                    abs_start_tick: Tick::new(start_tick),
                    duration,
                    pitch,
                    velocity,
                });
            }
        }
    }

    notes.sort_by_key(|n| (n.abs_start_tick.get(), n.pitch.get(), n.duration.get()));
    Ok(notes)
}

#[allow(clippy::too_many_arguments)]
pub fn build_commit_recorded_midi_take_command(
    project: &Project,
    track_id: TrackId,
    mode: MidiRecordMode,
    quantize: MidiQuantizeGrid,
    take_range: TickRange,
    notes: Vec<RecordedMidiNote>,
    clip_name: NonEmptyString,
) -> Result<Command, IdError> {
    let mut allocator = project.id_allocator.clone();
    let new_clip_id = allocator.allocate_clip()?;
    let quantized_count = quantize_recorded_notes(&notes, quantize, take_range).len();
    let mut allocated_note_ids = Vec::with_capacity(quantized_count);
    for _ in 0..quantized_count {
        allocated_note_ids.push(allocator.allocate_note()?);
    }

    Ok(Command::CommitRecordedMidiTake {
        track_id,
        mode,
        quantize,
        take_range,
        notes,
        new_clip_id,
        clip_name,
        allocated_note_ids,
    })
}
