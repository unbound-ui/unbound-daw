use unbound_daw_audio::EngineCommand;
use unbound_daw_core::bus::Command;
use unbound_daw_core::model::{BusSend, GainDb, MidiPitch, MidiVelocity, Pan};
use unbound_daw_core::patch::{FiniteF64, ParamKey, ParamValue};
use unbound_daw_core::timebase::{
    BpmMilli, MAX_BPM_MILLI, MIN_BPM_MILLI, RoundingMode, Tick, Timebase,
};
use unbound_daw_dsp::param_key_hash;

use crate::bridge::ShellEngineBridge;
use crate::bridge::export::export_wav_file;
use crate::bridge::types::{
    BridgeError, EngineSnapshot, EngineStatus, ExportState, UiEngineCommand,
};

impl ShellEngineBridge {
    pub(crate) fn dispatch_command_impl(
        &mut self,
        command: UiEngineCommand,
    ) -> Result<EngineSnapshot, BridgeError> {
        let mut needs_plan_sync = false;
        let mut needs_loop_sync = false;

        match command {
            UiEngineCommand::Play if self.status == EngineStatus::Ready => {
                self.controller.send_command(EngineCommand::Play)?;
                if self.backend.is_hardware() {
                    self.pending_transport_playing = Some(true);
                }
            }
            UiEngineCommand::Play => {}
            UiEngineCommand::Stop => {
                self.controller.send_command(EngineCommand::Stop)?;
                if self.backend.is_hardware() {
                    self.pending_transport_playing = Some(false);
                }
            }
            UiEngineCommand::TogglePlay => {
                if self.effective_is_playing() {
                    self.controller.send_command(EngineCommand::Pause)?;
                    if self.backend.is_hardware() {
                        self.pending_transport_playing = Some(false);
                    }
                } else if self.status == EngineStatus::Ready {
                    self.controller.send_command(EngineCommand::Play)?;
                    if self.backend.is_hardware() {
                        self.pending_transport_playing = Some(true);
                    }
                }
            }
            UiEngineCommand::SeekTick(tick) => {
                let target_frame = self
                    .host
                    .active_audio_snapshot()
                    .timebase
                    .tick_to_sample(Tick::new(tick), self.sample_rate, RoundingMode::Floor)
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                self.controller
                    .send_command(EngineCommand::SeekFrame(target_frame))?;
            }
            UiEngineCommand::SetLoop(enabled) => {
                self.loop_enabled = enabled;
                needs_loop_sync = true;
            }
            UiEngineCommand::ToggleLoop => {
                self.loop_enabled = !self.loop_enabled;
                needs_loop_sync = true;
            }
            UiEngineCommand::SetBpmMilli { bpm_milli, actor } => {
                let clamped = bpm_milli.clamp(MIN_BPM_MILLI, MAX_BPM_MILLI);
                let current_sig = self.host.bus().snapshot().timebase.time_signature();
                let next_bpm = BpmMilli::new(clamped)
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                let timebase = Timebase::new(next_bpm, current_sig);
                self.dispatch_single_command(actor, "调整速度", Command::SetTimebase { timebase })?;
                needs_plan_sync = true;
                needs_loop_sync = true;
            }
            UiEngineCommand::SelectTrack(index) => {
                let _ = self.track_id_at(index)?;
                self.active_track_index = index;
            }
            UiEngineCommand::SetTrackGainDb {
                track_index,
                gain_db,
                actor,
            } => {
                let track_id = self.track_id_at(track_index)?;
                let current_pan = self
                    .host
                    .bus()
                    .snapshot()
                    .tracks
                    .get(&track_id)
                    .map(|t| t.pan.get())
                    .unwrap_or(0.0);
                let gain = GainDb::new(gain_db.clamp(-96.0, 12.0))
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                self.dispatch_single_command(
                    actor,
                    "调整轨道增益",
                    Command::SetTrackParams {
                        track_id,
                        name: None,
                        mute: None,
                        solo: None,
                        gain_db: Some(gain),
                        pan: None,
                    },
                )?;
                self.controller
                    .send_command(EngineCommand::SetTrackGainPan {
                        track_id,
                        gain_db: gain.get(),
                        pan: current_pan,
                    })?;
                needs_plan_sync = true;
            }
            UiEngineCommand::SetTrackPan {
                track_index,
                pan,
                actor,
            } => {
                let track_id = self.track_id_at(track_index)?;
                let current_gain = self
                    .host
                    .bus()
                    .snapshot()
                    .tracks
                    .get(&track_id)
                    .map(|t| t.gain_db.get())
                    .unwrap_or(0.0);
                let pan = Pan::new(pan.clamp(-1.0, 1.0))
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                self.dispatch_single_command(
                    actor,
                    "调整声像",
                    Command::SetTrackParams {
                        track_id,
                        name: None,
                        mute: None,
                        solo: None,
                        gain_db: None,
                        pan: Some(pan),
                    },
                )?;
                self.controller
                    .send_command(EngineCommand::SetTrackGainPan {
                        track_id,
                        gain_db: current_gain,
                        pan: pan.get(),
                    })?;
                needs_plan_sync = true;
            }
            UiEngineCommand::ToggleTrackMute { track_index, actor } => {
                let track_id = self.track_id_at(track_index)?;
                let mute = !self
                    .host
                    .bus()
                    .snapshot()
                    .tracks
                    .get(&track_id)
                    .map(|t| t.mute)
                    .unwrap_or(false);
                self.dispatch_single_command(
                    actor,
                    "切换轨道静音",
                    Command::SetTrackParams {
                        track_id,
                        name: None,
                        mute: Some(mute),
                        solo: None,
                        gain_db: None,
                        pan: None,
                    },
                )?;
                needs_plan_sync = true;
            }
            UiEngineCommand::ToggleTrackSolo { track_index, actor } => {
                let track_id = self.track_id_at(track_index)?;
                let solo = !self
                    .host
                    .bus()
                    .snapshot()
                    .tracks
                    .get(&track_id)
                    .map(|t| t.solo)
                    .unwrap_or(false);
                self.dispatch_single_command(
                    actor,
                    "切换轨道独奏",
                    Command::SetTrackParams {
                        track_id,
                        name: None,
                        mute: None,
                        solo: Some(solo),
                        gain_db: None,
                        pan: None,
                    },
                )?;
                needs_plan_sync = true;
            }
            UiEngineCommand::SetSynthParam { key, value, actor } => {
                let Some((track_id, target_node_id)) = self.resolve_synth_param_target(key) else {
                    return Err(BridgeError::InvalidParam(format!(
                        "当前工程中未找到可调参数 {}",
                        key.as_param_key()
                    )));
                };
                let (min, max) = key.range();
                let clamped = value.clamp(min, max);
                let finite = FiniteF64::new(clamped)
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                let param_key = ParamKey::new(key.dsp_param_key())
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                self.dispatch_single_command(
                    actor,
                    "调节合成器参数",
                    Command::SetPatchNodeParam {
                        track_id,
                        node_id: target_node_id,
                        key: param_key,
                        value: ParamValue::Float(finite),
                    },
                )?;
                self.controller
                    .send_command(EngineCommand::SetNodeFloatParam {
                        node_id: target_node_id,
                        param_hash: param_key_hash(key.dsp_param_key()),
                        value: clamped,
                    })?;
                needs_plan_sync = true;
            }
            UiEngineCommand::SetNodeFloatParam {
                track_id,
                node_id,
                param_key,
                value,
                actor,
            } => {
                let finite = FiniteF64::new(value)
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                let key = ParamKey::new(param_key.clone())
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                self.dispatch_single_command(
                    actor,
                    "调节白盒节点参数",
                    Command::SetPatchNodeParam {
                        track_id,
                        node_id,
                        key,
                        value: ParamValue::Float(finite),
                    },
                )?;
                self.controller
                    .send_command(EngineCommand::SetNodeFloatParam {
                        node_id,
                        param_hash: param_key_hash(&param_key),
                        value,
                    })?;
                needs_plan_sync = true;
            }
            UiEngineCommand::SetNodeBypass {
                track_id,
                node_id,
                bypass,
                actor,
            } => {
                self.dispatch_single_command(
                    actor,
                    "切换效果器旁路",
                    Command::SetPatchNodeBypass {
                        track_id,
                        node_id,
                        bypass,
                    },
                )?;
                self.controller
                    .send_command(EngineCommand::SetNodeBypass { node_id, bypass })?;
                needs_plan_sync = true;
            }
            UiEngineCommand::LiveNoteOn {
                track_index,
                pitch,
                velocity,
            } => {
                let track_id = self.track_id_at(track_index)?;
                let midi_pitch = MidiPitch::new(pitch)
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                let midi_velocity = MidiVelocity::new(velocity)
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                if self.status == EngineStatus::Ready {
                    self.controller.send_command(EngineCommand::LiveNoteOn {
                        track_id,
                        pitch: midi_pitch,
                        velocity: midi_velocity,
                    })?;
                }
            }
            UiEngineCommand::LiveNoteOff { track_index, pitch } => {
                let track_id = self.track_id_at(track_index)?;
                let midi_pitch = MidiPitch::new(pitch)
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                self.controller.send_command(EngineCommand::LiveNoteOff {
                    track_id,
                    pitch: midi_pitch,
                })?;
            }
            UiEngineCommand::Undo => {
                let _ = self.host.history_undo()?;
                needs_plan_sync = true;
                needs_loop_sync = true;
            }
            UiEngineCommand::Redo => {
                let _ = self.host.history_redo()?;
                needs_plan_sync = true;
                needs_loop_sync = true;
            }
            UiEngineCommand::ExportWav {
                output_dir,
                file_name,
            } => {
                let project = self.host.active_audio_snapshot();
                match export_wav_file(
                    &project,
                    self.host.registry(),
                    self.sample_rate,
                    &output_dir,
                    &file_name,
                ) {
                    Ok((path, bytes, report, detailed)) => {
                        self.last_export_report = Some(report);
                        self.last_detailed_export_report = Some(detailed);
                        self.export_state = ExportState::Completed { path, bytes };
                    }
                    Err(err) => {
                        self.export_state = ExportState::Failed {
                            message: err.to_string(),
                        };
                        return Err(err);
                    }
                }
            }
            UiEngineCommand::SetOffline(offline) => {
                if offline {
                    self.status = EngineStatus::Offline;
                    self.controller.send_command(EngineCommand::Pause)?;
                    if self.backend.is_hardware() {
                        self.pending_transport_playing = Some(false);
                    }
                } else {
                    self.status = EngineStatus::Ready;
                }
            }
            UiEngineCommand::ReorderTrackFxSlot {
                track_id,
                node_id,
                from_index,
                to_index,
                actor,
            } => {
                let project = self.host.bus().snapshot();
                let Some(track) = project.tracks.get(&track_id) else {
                    return Err(BridgeError::InvalidParam("未找到目标音轨".to_string()));
                };
                if !track.patch.nodes.contains_key(&node_id) {
                    return Err(BridgeError::InvalidParam(
                        "未找到目标效果器节点".to_string(),
                    ));
                }
                let patch = track.patch.clone();
                if from_index != to_index {
                    let mut fx_ids: Vec<_> = patch
                        .nodes
                        .iter()
                        .filter(|(_, n)| crate::views::mixer::is_fx_node_kind(n.kind.as_str()))
                        .map(|(&id, _)| id)
                        .collect();
                    if crate::views::mixer::apply_fx_reorder(&mut fx_ids, from_index, to_index) {
                        self.dispatch_single_command(
                            actor,
                            "调整效果器顺序",
                            Command::ReplaceTrackPatch { track_id, patch },
                        )?;
                        needs_plan_sync = true;
                    }
                }
            }
            UiEngineCommand::SetFxWetDry {
                track_id,
                node_id,
                wet_dry,
                actor,
            } => {
                let clamped = f64::from(wet_dry.clamp(0.0, 1.0));
                let finite = FiniteF64::new(clamped)
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                let key = ParamKey::new("wet_dry")
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                self.dispatch_single_command(
                    actor,
                    "调节效果器干湿比",
                    Command::SetPatchNodeParam {
                        track_id,
                        node_id,
                        key,
                        value: ParamValue::Float(finite),
                    },
                )?;
                self.controller
                    .send_command(EngineCommand::SetNodeFloatParam {
                        node_id,
                        param_hash: param_key_hash("wet_dry"),
                        value: clamped,
                    })?;
                needs_plan_sync = true;
            }
            UiEngineCommand::AddTrackSend {
                track_id,
                target_bus,
                tap,
                actor,
            } => {
                let send_id = self
                    .allocator
                    .allocate_send()
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                let gain_db =
                    GainDb::new(-6.0).map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                let send = BusSend {
                    id: send_id,
                    target_bus,
                    gain_db,
                    tap,
                    enabled: true,
                    extra_fields: std::collections::BTreeMap::new(),
                };
                self.dispatch_single_command(
                    actor,
                    "新增音轨发送",
                    Command::UpsertTrackSend { track_id, send },
                )?;
                needs_plan_sync = true;
            }
            UiEngineCommand::RemoveTrackSend {
                track_id,
                send_id,
                actor,
            } => {
                self.dispatch_single_command(
                    actor,
                    "移除音轨发送",
                    Command::RemoveTrackSend { track_id, send_id },
                )?;
                needs_plan_sync = true;
            }
            UiEngineCommand::SetTrackSendGainDb {
                track_id,
                send_id,
                gain_db,
                actor,
            } => {
                let project = self.host.bus().snapshot();
                let mut send = project
                    .tracks
                    .get(&track_id)
                    .and_then(|t| t.sends.get(&send_id).cloned())
                    .ok_or_else(|| BridgeError::InvalidParam("未找到目标发送槽".to_string()))?;
                send.gain_db = GainDb::new(gain_db.clamp(-60.0, 6.0))
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                self.dispatch_single_command(
                    actor,
                    "调节发送增益",
                    Command::UpsertTrackSend { track_id, send },
                )?;
                needs_plan_sync = true;
            }
            UiEngineCommand::SetTrackSendTap {
                track_id,
                send_id,
                tap,
                actor,
            } => {
                let project = self.host.bus().snapshot();
                let mut send = project
                    .tracks
                    .get(&track_id)
                    .and_then(|t| t.sends.get(&send_id).cloned())
                    .ok_or_else(|| BridgeError::InvalidParam("未找到目标发送槽".to_string()))?;
                send.tap = tap;
                self.dispatch_single_command(
                    actor,
                    "切换发送采样点",
                    Command::UpsertTrackSend { track_id, send },
                )?;
                needs_plan_sync = true;
            }
            UiEngineCommand::ToggleTrackSendEnabled {
                track_id,
                send_id,
                actor,
            } => {
                let project = self.host.bus().snapshot();
                let mut send = project
                    .tracks
                    .get(&track_id)
                    .and_then(|t| t.sends.get(&send_id).cloned())
                    .ok_or_else(|| BridgeError::InvalidParam("未找到目标发送槽".to_string()))?;
                send.enabled = !send.enabled;
                self.dispatch_single_command(
                    actor,
                    "切换发送开关",
                    Command::UpsertTrackSend { track_id, send },
                )?;
                needs_plan_sync = true;
            }
            UiEngineCommand::SetMetronomeConfig {
                enabled,
                volume_percent,
                count_in_bars,
            } => {
                self.metronome_enabled = enabled;
                self.metronome_volume_percent = volume_percent.min(100);
                self.metronome_count_in_bars = count_in_bars.min(4);
            }
            UiEngineCommand::SetTrackColorIndex {
                track_id,
                color_index,
                actor,
            } => {
                self.dispatch_single_command(
                    actor,
                    "修改轨道色带",
                    Command::SetTrackColor {
                        track_id,
                        color_index: color_index % 12,
                    },
                )?;
            }
            UiEngineCommand::SetTrackRecordArm {
                track_id,
                armed,
                actor,
            } => {
                let mut record_arm = self
                    .host
                    .bus()
                    .snapshot()
                    .tracks
                    .get(&track_id)
                    .map(|t| t.record_arm.clone())
                    .unwrap_or_default();
                record_arm.armed = armed;
                self.dispatch_single_command(
                    actor,
                    "切换录音预备状态",
                    Command::SetTrackRecordArm {
                        track_id,
                        record_arm,
                    },
                )?;
            }
            UiEngineCommand::SetTrackMonitor {
                track_id,
                monitoring,
                actor,
            } => {
                let mut record_arm = self
                    .host
                    .bus()
                    .snapshot()
                    .tracks
                    .get(&track_id)
                    .map(|t| t.record_arm.clone())
                    .unwrap_or_default();
                record_arm.monitor_input = monitoring;
                self.dispatch_single_command(
                    actor,
                    "切换输入监听",
                    Command::SetTrackRecordArm {
                        track_id,
                        record_arm,
                    },
                )?;
            }
        }

        self.sync_after_mutation(needs_plan_sync, needs_loop_sync)?;
        Ok(self.build_snapshot())
    }
}
