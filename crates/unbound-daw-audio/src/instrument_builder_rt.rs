use rtrb::{Consumer, Producer, RingBuffer};
use triple_buffer::{Input, Output, TripleBuffer};
use unbound_daw_dsp::multisample_voice_dsp::VoiceEngineTelemetry;
use unbound_daw_dsp::nodes::multisample_builder::MultisampleBuilderProcessor;

pub const DEFAULT_INSTRUMENT_BUILDER_CMD_CAPACITY: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InstrumentBuilderRtCommand {
    NoteOn { midi_key: u8, velocity: u8 },
    NoteOff { midi_key: u8 },
    AllNotesOff,
    SetPitchBend { semitones: f32 },
    SetModWheel { value_norm: f32 },
    SetAftertouch { value_norm: f32 },
    SetKeyswitchGroup { group: u8 },
    SetParamFloat { param_hash: u64, value: f64 },
    SetParamEnum { param_hash: u64, index: u16 },
    Reset,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct InstrumentBuilderRtTelemetry {
    pub voice: VoiceEngineTelemetry,
    pub published_frames: u64,
    pub processed_commands: u64,
}

pub struct InstrumentBuilderRtProcessor {
    processor: MultisampleBuilderProcessor,
    cmd_rx: Consumer<InstrumentBuilderRtCommand>,
    telemetry_tx: Input<InstrumentBuilderRtTelemetry>,
    published_frames: u64,
    processed_commands: u64,
}

impl InstrumentBuilderRtProcessor {
    fn drain_commands(&mut self) {
        while let Ok(cmd) = self.cmd_rx.pop() {
            match cmd {
                InstrumentBuilderRtCommand::NoteOn { midi_key, velocity } => {
                    self.processor.note_on(midi_key, velocity);
                }
                InstrumentBuilderRtCommand::NoteOff { midi_key } => {
                    self.processor.note_off(midi_key);
                }
                InstrumentBuilderRtCommand::AllNotesOff => {
                    self.processor.all_notes_off();
                }
                InstrumentBuilderRtCommand::SetPitchBend { semitones } => {
                    self.processor.set_pitch_bend(semitones);
                }
                InstrumentBuilderRtCommand::SetModWheel { value_norm } => {
                    self.processor.set_mod_wheel(value_norm);
                }
                InstrumentBuilderRtCommand::SetAftertouch { value_norm } => {
                    self.processor.set_aftertouch(value_norm);
                }
                InstrumentBuilderRtCommand::SetKeyswitchGroup { group } => {
                    self.processor.set_keyswitch_group(group);
                }
                InstrumentBuilderRtCommand::SetParamFloat { param_hash, value } => {
                    let _ = self.processor.set_float_param_by_hash(param_hash, value);
                }
                InstrumentBuilderRtCommand::SetParamEnum { param_hash, index } => {
                    let _ = self.processor.set_enum_index_by_hash(param_hash, index);
                }
                InstrumentBuilderRtCommand::Reset => {
                    self.processor.reset();
                }
            }
            self.processed_commands = self.processed_commands.saturating_add(1);
        }
    }

    pub fn process_rt_block(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        self.drain_commands();
        let frames = out_l.len().min(out_r.len());
        self.processor.process_range_f32(out_l, out_r, 0, frames);
        self.published_frames = self.published_frames.saturating_add(1);
        self.telemetry_tx.write(InstrumentBuilderRtTelemetry {
            voice: self.processor.telemetry_snapshot(),
            published_frames: self.published_frames,
            processed_commands: self.processed_commands,
        });
    }

    pub fn reset(&mut self) {
        self.processor.reset();
        self.telemetry_tx.write(InstrumentBuilderRtTelemetry {
            voice: self.processor.telemetry_snapshot(),
            published_frames: self.published_frames,
            processed_commands: self.processed_commands,
        });
    }

    #[must_use]
    pub const fn published_frames(&self) -> u64 {
        self.published_frames
    }

    #[must_use]
    pub const fn processor(&self) -> &MultisampleBuilderProcessor {
        &self.processor
    }

    pub fn processor_mut(&mut self) -> &mut MultisampleBuilderProcessor {
        &mut self.processor
    }
}

pub struct InstrumentBuilderUiControlHandle {
    cmd_tx: Producer<InstrumentBuilderRtCommand>,
    telemetry_rx: Output<InstrumentBuilderRtTelemetry>,
    dropped_commands: u64,
}

impl InstrumentBuilderUiControlHandle {
    pub fn push_command(&mut self, command: InstrumentBuilderRtCommand) -> bool {
        if self.cmd_tx.push(command).is_ok() {
            true
        } else {
            self.dropped_commands = self.dropped_commands.saturating_add(1);
            false
        }
    }

    pub fn pull_latest_telemetry(&mut self) -> InstrumentBuilderRtTelemetry {
        *self.telemetry_rx.read()
    }

    #[must_use]
    pub const fn dropped_commands(&self) -> u64 {
        self.dropped_commands
    }
}

#[must_use]
pub fn create_instrument_builder_rt_channel(
    processor: MultisampleBuilderProcessor,
) -> (
    InstrumentBuilderRtProcessor,
    InstrumentBuilderUiControlHandle,
) {
    let initial = InstrumentBuilderRtTelemetry {
        voice: processor.telemetry_snapshot(),
        published_frames: 0,
        processed_commands: 0,
    };
    let (cmd_tx, cmd_rx) = RingBuffer::new(DEFAULT_INSTRUMENT_BUILDER_CMD_CAPACITY);
    let (telemetry_tx, telemetry_rx) = TripleBuffer::new(&initial).split();
    (
        InstrumentBuilderRtProcessor {
            processor,
            cmd_rx,
            telemetry_tx,
            published_frames: 0,
            processed_commands: 0,
        },
        InstrumentBuilderUiControlHandle {
            cmd_tx,
            telemetry_rx,
            dropped_commands: 0,
        },
    )
}
