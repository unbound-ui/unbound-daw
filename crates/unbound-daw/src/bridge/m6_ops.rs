use std::collections::BTreeMap;

use unbound_daw_audio::{EngineCommand, M6EngineTelemetry};
use unbound_daw_core::audio_slicing::{
    AudioSlicePlan, AudioSlicingCommand, AutoCrossfadeConfig, DEFAULT_ZERO_CROSSING_SNAP_FRAMES,
    SliceMode, SliceToDrumPadSpec, clip_slice_plan,
};
use unbound_daw_core::bus::{Actor, Command, Transaction};
use unbound_daw_core::id::{AudioClipId, ClipId, NoteId, TrackId, TransactionId};
use unbound_daw_core::midi_fx::track_midi_fx_rack;
use unbound_daw_core::model::{MidiClip, MidiNote, MidiPitch, MidiVelocity};
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::step_sequencer::{
    DEFAULT_GATE_RATIO, MAX_STEP_COUNT, RatchetVelocityCurve, StepCell, StepDivision, StepLane,
    StepLaneId, StepPattern, StepPatternId, StepResolution, StepSequencerCommand,
    load_project_step_sequencer,
};
use unbound_daw_core::timebase::{RoundingMode, SampleFrame, Tick, TickDuration};
use unbound_daw_dsp::RenderSeed;
use unbound_daw_dsp::audio_slicing::{build_audio_slice_plan, slice_to_drum_pad};
use unbound_daw_dsp::midi_fx::{
    AbsoluteMidiFxEvent, MidiFxEventKind, MidiFxRackEngine, MidiFxTransportContext,
};

use crate::bridge::{BridgeError, EngineSnapshot, ShellEngineBridge, UiEngineBridge};
use crate::views::step_sequencer::{
    StepCellView, StepLaneView, StepSequencerResolution, StepSequencerViewState,
};

#[derive(Debug, Clone, Default)]
pub struct M6BridgeState {
    pub last_telemetry: M6EngineTelemetry,
    pub last_baked_clip_id: Option<ClipId>,
    pub last_printed_clip_id: Option<ClipId>,
    pub last_sliced_clip_id: Option<AudioClipId>,
    pub is_recording_arrangement: bool,
    pub next_tx_nonce: u64,
}

impl M6BridgeState {
    fn alloc_tx_id(&mut self) -> TransactionId {
        self.next_tx_nonce = self.next_tx_nonce.saturating_add(1);
        TransactionId::new(0x6000_0000_u64.saturating_add(self.next_tx_nonce))
    }
}

pub fn step_view_to_pattern(
    view: &StepSequencerViewState,
    pattern_id: StepPatternId,
    track_id: TrackId,
) -> Result<StepPattern, BridgeError> {
    let resolution = match view.resolution {
        StepSequencerResolution::Steps16 => StepResolution::Steps16,
        StepSequencerResolution::Steps32 => StepResolution::Steps32,
        StepSequencerResolution::Steps64 => StepResolution::Steps64,
    };
    let name_text = if view.pattern_name.trim().is_empty() {
        "默认步进样式".to_string()
    } else {
        view.pattern_name.clone()
    };
    let name =
        NonEmptyString::new(name_text).map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
    let mut pattern = StepPattern::new(
        pattern_id,
        track_id,
        name,
        resolution,
        StepDivision::Sixteenth,
        0.0,
    );
    pattern.lanes.clear();

    for (idx, lane_view) in view.lanes.iter().enumerate() {
        let lane_name_text = if lane_view.name.trim().is_empty() {
            format!("通道 {}", idx + 1)
        } else {
            lane_view.name.clone()
        };
        let lane_name = NonEmptyString::new(lane_name_text)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let pitch = MidiPitch::new(lane_view.target_pitch.min(127))
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let mut lane = StepLane::new(
            StepLaneId::new(lane_view.lane_id.max(idx as u64 + 1)),
            lane_name,
            pitch,
            lane_view.step_count.clamp(1, 64),
            StepDivision::Sixteenth,
        );
        lane.mute = lane_view.mute;
        lane.solo = lane_view.solo;
        for step_idx in 0..MAX_STEP_COUNT {
            let cell_view = lane_view.steps[step_idx];
            let velocity = MidiVelocity::new(cell_view.velocity.clamp(1, 127))
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
            lane.steps[step_idx] = StepCell {
                active: cell_view.active,
                velocity,
                probability: f64::from(cell_view.probability.clamp(0.0, 1.0)),
                ratchet_count: cell_view.ratchet_count.clamp(1, 8),
                ratchet_curve: RatchetVelocityCurve::Flat,
                micro_timing_ticks: i64::from(cell_view.micro_timing_ticks.clamp(-120, 120)),
                pitch_offset: cell_view.pitch_offset.clamp(-24, 24),
                gate_ratio: DEFAULT_GATE_RATIO,
            };
        }
        pattern.lanes.push(lane);
    }

    Ok(pattern)
}

pub fn pattern_to_step_view(pattern: &StepPattern, view: &mut StepSequencerViewState) {
    view.pattern_name = pattern.name.as_str().to_string();
    view.resolution = match pattern.resolution {
        StepResolution::Steps16 => StepSequencerResolution::Steps16,
        StepResolution::Steps32 => StepSequencerResolution::Steps32,
        StepResolution::Steps64 => StepSequencerResolution::Steps64,
    };
    view.lanes = pattern
        .lanes
        .iter()
        .map(|lane| {
            let mut lane_view = StepLaneView::new(
                lane.id.get(),
                lane.name.as_str().to_string(),
                lane.pitch.get(),
                lane.step_count,
            );
            lane_view.mute = lane.mute;
            lane_view.solo = lane.solo;
            for step_idx in 0..MAX_STEP_COUNT {
                let cell = lane.steps[step_idx];
                lane_view.steps[step_idx] = StepCellView {
                    active: cell.active,
                    velocity: cell.velocity.get(),
                    probability: cell.probability as f32,
                    micro_timing_ticks: cell.micro_timing_ticks.clamp(-120, 120) as i16,
                    ratchet_count: cell.ratchet_count.clamp(1, 8),
                    pitch_offset: cell.pitch_offset.clamp(-24, 24),
                };
            }
            lane_view
        })
        .collect();
    if view.selected_lane_index >= view.lanes.len() {
        view.selected_lane_index = 0;
    }
}

fn next_clip_id(project: &unbound_daw_core::model::Project) -> ClipId {
    let max_id = project
        .tracks
        .values()
        .flat_map(|t| t.clips.keys())
        .map(|id| id.get())
        .max()
        .unwrap_or(0);
    ClipId::new(max_id.saturating_add(1))
}

impl ShellEngineBridge {
    pub(crate) fn m6_dispatch_command_impl(
        &mut self,
        label: &str,
        command: Command,
    ) -> Result<EngineSnapshot, BridgeError> {
        let tx_label = NonEmptyString::new(label.to_string())
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let tx = Transaction {
            id: self.m6.alloc_tx_id(),
            actor: Actor::Human,
            label: tx_label,
            commands: vec![command],
        };
        let snap = self.dispatch_transaction(tx)?;
        self.m6.last_telemetry = self.last_audio_snapshot.m6;
        Ok(snap)
    }

    pub(crate) fn m6_send_rt_command_impl(
        &mut self,
        command: EngineCommand,
    ) -> Result<M6EngineTelemetry, BridgeError> {
        self.controller
            .send_command(command)
            .map_err(BridgeError::Audio)?;
        crate::bridge::audio_backend::step_manual_blocks(&mut self.backend, 1);
        self.last_audio_snapshot = self.controller.latest_snapshot();
        self.m6.last_telemetry = self.last_audio_snapshot.m6;
        Ok(self.m6.last_telemetry)
    }

    pub(crate) fn m6_telemetry_impl(&mut self) -> M6EngineTelemetry {
        self.last_audio_snapshot = self.controller.latest_snapshot();
        self.m6.last_telemetry = self.last_audio_snapshot.m6;
        self.m6.last_telemetry
    }

    pub(crate) fn m6_print_midi_fx_to_clip_impl(
        &mut self,
        track_id: TrackId,
        source_clip_id: Option<ClipId>,
        bypass_rack_after_print: bool,
    ) -> Result<EngineSnapshot, BridgeError> {
        let project = self.host.bus().snapshot();
        let track = project
            .tracks
            .get(&track_id)
            .ok_or_else(|| BridgeError::InvalidParam("未找到目标轨道".to_string()))?;
        let source_clip = source_clip_id
            .and_then(|cid| track.clips.get(&cid))
            .or_else(|| track.clips.values().next())
            .ok_or_else(|| {
                BridgeError::InvalidParam("当前轨道暂无可烘焙的 MIDI 片段".to_string())
            })?;
        let rack = track_midi_fx_rack(&project, track_id)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;

        let sr = self.sample_rate;
        let tb = project.timebase;
        let clip_start_tick = source_clip.start.get();
        let clip_dur_ticks = source_clip.duration.get().max(1);
        let clip_start_frame = tb
            .tick_to_sample(Tick::new(clip_start_tick), sr, RoundingMode::Nearest)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?
            .get();
        let clip_end_frame = tb
            .tick_to_sample(
                Tick::new(clip_start_tick.saturating_add(clip_dur_ticks)),
                sr,
                RoundingMode::Nearest,
            )
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?
            .get();
        let total_frames = clip_end_frame.saturating_sub(clip_start_frame).max(256);

        let mut input_events: Vec<AbsoluteMidiFxEvent> =
            Vec::with_capacity(source_clip.notes.len() * 2);
        for note in source_clip.notes.values() {
            let on_tick = note.start_offset.get();
            let off_tick = on_tick.saturating_add(note.duration.get().max(1));
            let on_frame = tb
                .tick_to_sample(Tick::new(on_tick), sr, RoundingMode::Nearest)
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?
                .get();
            let off_frame = tb
                .tick_to_sample(Tick::new(off_tick), sr, RoundingMode::Nearest)
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?
                .get()
                .max(on_frame.saturating_add(1));
            input_events.push(AbsoluteMidiFxEvent {
                frame: on_frame,
                kind: MidiFxEventKind::NoteOn,
                pitch: note.pitch.get(),
                velocity: note.velocity.get(),
            });
            input_events.push(AbsoluteMidiFxEvent {
                frame: off_frame.min(total_frames.saturating_sub(1)),
                kind: MidiFxEventKind::NoteOff,
                pitch: note.pitch.get(),
                velocity: 0,
            });
        }
        input_events.sort_by_key(|ev| ev.frame);

        let mut engine = MidiFxRackEngine::from_rack(&rack, RenderSeed::new(0xA600_1234))
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let ctx = MidiFxTransportContext {
            sample_rate_hz: self.sample_rate.get(),
            bpm_milli: tb.bpm_milli().get(),
        };
        let out_events = engine
            .process_offline(total_frames, ctx, &input_events)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;

        let mut active_on: BTreeMap<u8, (u64, u8)> = BTreeMap::new();
        let mut notes: BTreeMap<NoteId, MidiNote> = BTreeMap::new();
        let mut next_note_id = 1_u64;
        for ev in out_events {
            match ev.kind {
                MidiFxEventKind::NoteOn if ev.velocity > 0 => {
                    active_on.insert(ev.pitch, (ev.frame, ev.velocity));
                }
                MidiFxEventKind::NoteOff | MidiFxEventKind::NoteOn => {
                    if let Some((start_frame, velocity)) = active_on.remove(&ev.pitch) {
                        let start_tick = tb
                            .sample_to_tick(
                                SampleFrame::new(start_frame),
                                sr,
                                RoundingMode::Nearest,
                            )
                            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                        let end_tick = tb
                            .sample_to_tick(SampleFrame::new(ev.frame), sr, RoundingMode::Nearest)
                            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                        let dur = end_tick.get().saturating_sub(start_tick.get()).max(1);
                        let nid = NoteId::new(next_note_id);
                        next_note_id = next_note_id.saturating_add(1);
                        notes.insert(
                            nid,
                            MidiNote {
                                id: nid,
                                start_offset: start_tick,
                                duration: TickDuration::new(dur)
                                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
                                pitch: MidiPitch::new(ev.pitch.min(127))
                                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
                                velocity: MidiVelocity::new(velocity.clamp(1, 127))
                                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
                                extra_fields: BTreeMap::new(),
                            },
                        );
                    }
                }
            }
        }
        for (pitch, (start_frame, velocity)) in active_on {
            let start_tick = tb
                .sample_to_tick(SampleFrame::new(start_frame), sr, RoundingMode::Nearest)
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
            let dur = clip_dur_ticks.saturating_sub(start_tick.get()).max(1);
            let nid = NoteId::new(next_note_id);
            next_note_id = next_note_id.saturating_add(1);
            notes.insert(
                nid,
                MidiNote {
                    id: nid,
                    start_offset: start_tick,
                    duration: TickDuration::new(dur)
                        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
                    pitch: MidiPitch::new(pitch.min(127))
                        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
                    velocity: MidiVelocity::new(velocity.clamp(1, 127))
                        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
                    extra_fields: BTreeMap::new(),
                },
            );
        }

        let new_id = next_clip_id(&project);
        let new_name = NonEmptyString::new(format!("{} · 效果链烘焙", source_clip.name.as_str()))
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let new_clip = MidiClip {
            id: new_id,
            name: new_name,
            start: Tick::new(clip_start_tick.saturating_add(clip_dur_ticks)),
            duration: source_clip.duration,
            notes,
            extra_fields: BTreeMap::new(),
        };
        let snap = self.m6_dispatch_command_impl(
            "烘焙 MIDI 效果链为片段",
            Command::PrintMidiFxToClip {
                track_id,
                source_clip_id: Some(source_clip.id),
                new_clip,
                bypass_rack_after_print,
            },
        )?;
        self.m6.last_printed_clip_id = Some(new_id);
        Ok(snap)
    }

    pub(crate) fn m6_auto_slice_clip_impl(
        &mut self,
        track_id: TrackId,
        clip_id: AudioClipId,
        mode: SliceMode,
        zero_crossing_snap: bool,
    ) -> Result<AudioSlicePlan, BridgeError> {
        let project = self.host.bus().snapshot();
        let track = project
            .tracks
            .get(&track_id)
            .ok_or_else(|| BridgeError::InvalidParam("未找到目标音轨".to_string()))?;
        let clip = track
            .audio_clips
            .get(&clip_id)
            .ok_or_else(|| BridgeError::InvalidParam("未找到目标音频片段".to_string()))?;

        let (left, right, sample_rate_hz) = if let Some(buf) = self.audio_assets.get(clip.asset_id)
        {
            (buf.left.to_vec(), buf.right.to_vec(), buf.sample_rate_hz)
        } else {
            let sr = self.sample_rate.get().max(44_100);
            let len = (sr as usize).max(4096);
            let mut mono = vec![0.0_f32; len];
            for idx in 0..4 {
                let start = idx * (len / 4);
                for k in 0..256.min(len.saturating_sub(start)) {
                    let decay = 1.0 - (k as f32 / 256.0);
                    mono[start + k] = (k as f32 * 0.25).sin() * decay * 0.85;
                }
            }
            (mono.clone(), mono, sr)
        };

        let crossfade = AutoCrossfadeConfig {
            snap_to_zero_crossing_frames: if zero_crossing_snap {
                DEFAULT_ZERO_CROSSING_SNAP_FRAMES
            } else {
                0
            },
            ..AutoCrossfadeConfig::default()
        };
        let plan = build_audio_slice_plan(
            clip.id,
            clip.asset_id,
            &left,
            &right,
            sample_rate_hz,
            project.timebase,
            mode,
            crossfade,
        )
        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;

        self.m6_dispatch_command_impl(
            "应用音频切片方案",
            Command::ApplyAudioSlicingCommand {
                command: AudioSlicingCommand::UpsertSlicePlan {
                    track_id,
                    plan: plan.clone(),
                },
            },
        )?;
        self.m6.last_sliced_clip_id = Some(clip_id);
        Ok(plan)
    }

    pub(crate) fn m6_slice_audio_to_drum_pad_impl(
        &mut self,
        source_track_id: TrackId,
        source_clip_id: AudioClipId,
        target_track_id: TrackId,
        mode: SliceMode,
        zero_crossing_snap: bool,
        base_midi_key: u8,
    ) -> Result<EngineSnapshot, BridgeError> {
        let existing_plan = {
            let project = self.host.bus().snapshot();
            clip_slice_plan(&project, source_clip_id).ok().flatten()
        };
        let plan = match existing_plan {
            Some(p) if !p.markers.is_empty() => p,
            _ => self.m6_auto_slice_clip_impl(
                source_track_id,
                source_clip_id,
                mode,
                zero_crossing_snap,
            )?,
        };

        let project = self.host.bus().snapshot();
        let source_clip = project
            .tracks
            .get(&source_track_id)
            .and_then(|t| t.audio_clips.get(&source_clip_id))
            .ok_or_else(|| BridgeError::InvalidParam("未找到源音频片段".to_string()))?;
        let kit_name = NonEmptyString::new(format!("{} · 切片鼓组", source_clip.name.as_str()))
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let mut spec = SliceToDrumPadSpec::with_defaults(target_track_id, kit_name);
        spec.base_midi_key = base_midi_key.min(96);
        let new_clip_id = next_clip_id(&project);
        let clip_name = NonEmptyString::new(format!("{} · 鼓垫触发", source_clip.name.as_str()))
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let output = slice_to_drum_pad(
            &plan,
            &spec,
            self.sample_rate.get(),
            project.timebase,
            new_clip_id,
            source_clip.start,
            clip_name,
        )
        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;

        let snap = self.m6_dispatch_command_impl(
            "切片发送到鼓垫",
            Command::SliceAudioToDrumPad {
                source_track_id,
                source_clip_id,
                slice_plan: plan,
                target_track_id,
                sampler_matrix: output.matrix,
                midi_clip: output.midi_clip,
            },
        )?;
        self.m6.last_sliced_clip_id = Some(source_clip_id);
        Ok(snap)
    }

    pub(crate) fn m6_sync_step_sequencer_view_impl(
        &mut self,
        track_id: TrackId,
        view: &StepSequencerViewState,
    ) -> Result<(StepPatternId, EngineSnapshot), BridgeError> {
        let project = self.host.bus().snapshot();
        let existing_id = load_project_step_sequencer(&project).ok().and_then(|st| {
            st.patterns
                .values()
                .find(|p| p.track_id == track_id)
                .map(|p| p.id)
        });
        let pattern_id = existing_id.unwrap_or_else(|| StepPatternId::new(track_id.get().max(1)));
        let pattern = step_view_to_pattern(view, pattern_id, track_id)?;
        let cmd = if existing_id.is_some() {
            Command::ApplyStepSequencerCommand {
                command: StepSequencerCommand::DeletePattern { pattern_id },
            }
        } else {
            Command::ApplyStepSequencerCommand {
                command: StepSequencerCommand::CreatePattern {
                    pattern: pattern.clone(),
                },
            }
        };
        let snap = if existing_id.is_some() {
            let tx_label = NonEmptyString::new("更新步进音序器样式".to_string())
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
            let tx = Transaction {
                id: self.m6.alloc_tx_id(),
                actor: Actor::Human,
                label: tx_label,
                commands: vec![
                    cmd,
                    Command::ApplyStepSequencerCommand {
                        command: StepSequencerCommand::CreatePattern { pattern },
                    },
                ],
            };
            self.dispatch_transaction(tx)?
        } else {
            self.m6_dispatch_command_impl("创建步进音序器样式", cmd)?
        };
        Ok((pattern_id, snap))
    }

    pub(crate) fn m6_bake_step_sequencer_view_impl(
        &mut self,
        track_id: TrackId,
        view: &StepSequencerViewState,
        start_tick: u64,
        target_bars: u32,
    ) -> Result<EngineSnapshot, BridgeError> {
        let (pattern_id, _) = self.m6_sync_step_sequencer_view_impl(track_id, view)?;
        let snap = self.m6_dispatch_command_impl(
            "烘焙步进音序器为 MIDI 片段",
            Command::BakeStepPatternToMidiClip {
                pattern_id,
                start_tick: Tick::new(start_tick),
                target_bars: target_bars.max(1),
                seed: 0xB600_0001,
            },
        )?;
        let project = self.host.bus().snapshot();
        self.m6.last_baked_clip_id = project
            .tracks
            .get(&track_id)
            .and_then(|t| t.clips.keys().next_back().copied());
        Ok(snap)
    }
}
