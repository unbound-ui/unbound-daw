use unbound_daw_core::drum_trigger_model::{
    DrumPieceKind as CoreDrumPieceKind, DrumTriggerChannel, DrumTriggerCommand,
    DrumTriggerStudioState, PhaseAlignMode as CorePhaseAlignMode,
    RoundRobinMode as CoreRoundRobinMode, apply_drum_trigger_command,
};
use unbound_daw_dsp::drum_trigger_engine_dsp::{
    DrumTriggerTelemetryFrame, TELEMETRY_SLOT_COUNT, TELEMETRY_WAVEFORM_BUCKETS,
};

use crate::views::drum_trigger_mixer_ui::{
    DrumPieceKind as MixerDrumPieceKind, DrumTriggerMixerAction, DrumTriggerMixerState,
    MAX_MIXER_SLOTS, PhaseAlignMode as MixerPhaseAlignMode, RoundRobinMode as MixerRoundRobinMode,
    apply_drum_trigger_mixer_action,
};
use crate::views::drum_trigger_waveform_ui::{
    DrumPieceLabelKind, DrumTriggerHitMarkerVm, DrumTriggerWaveformAction,
    DrumTriggerWaveformUiState, MAX_VISIBLE_GHOST_MARKERS, MAX_VISIBLE_TRIGGER_MARKERS,
    MAX_WAVEFORM_BUCKETS, PhaseAlignModeVm, PhaseLockStateVm, SuppressedBleedMarkerVm,
    WaveformBucketVm, apply_waveform_action,
};

fn core_piece_to_waveform(piece: CoreDrumPieceKind) -> DrumPieceLabelKind {
    match piece {
        CoreDrumPieceKind::Kick => DrumPieceLabelKind::Kick,
        CoreDrumPieceKind::SnareTop => DrumPieceLabelKind::SnareTop,
        CoreDrumPieceKind::SnareBottom => DrumPieceLabelKind::SnareBottom,
        CoreDrumPieceKind::RackTom => DrumPieceLabelKind::RackTom,
        CoreDrumPieceKind::FloorTom => DrumPieceLabelKind::FloorTom,
        CoreDrumPieceKind::HiHat
        | CoreDrumPieceKind::Crash
        | CoreDrumPieceKind::Ride
        | CoreDrumPieceKind::OverheadLeft
        | CoreDrumPieceKind::OverheadRight
        | CoreDrumPieceKind::Room
        | CoreDrumPieceKind::Percussion => DrumPieceLabelKind::Overhead,
    }
}

fn core_piece_to_mixer(piece: CoreDrumPieceKind) -> MixerDrumPieceKind {
    match piece {
        CoreDrumPieceKind::Kick => MixerDrumPieceKind::Kick,
        CoreDrumPieceKind::SnareTop => MixerDrumPieceKind::SnareTop,
        CoreDrumPieceKind::SnareBottom => MixerDrumPieceKind::SnareBottom,
        CoreDrumPieceKind::RackTom => MixerDrumPieceKind::RackTom,
        CoreDrumPieceKind::FloorTom => MixerDrumPieceKind::FloorTom,
        CoreDrumPieceKind::HiHat => MixerDrumPieceKind::HiHat,
        CoreDrumPieceKind::Crash => MixerDrumPieceKind::Crash,
        CoreDrumPieceKind::Ride => MixerDrumPieceKind::Ride,
        CoreDrumPieceKind::OverheadLeft => MixerDrumPieceKind::OverheadLeft,
        CoreDrumPieceKind::OverheadRight => MixerDrumPieceKind::OverheadRight,
        CoreDrumPieceKind::Room => MixerDrumPieceKind::Room,
        CoreDrumPieceKind::Percussion => MixerDrumPieceKind::Percussion,
    }
}

fn core_phase_to_waveform(mode: CorePhaseAlignMode) -> PhaseAlignModeVm {
    match mode {
        CorePhaseAlignMode::AutoCrossCorr => PhaseAlignModeVm::AutoCrossCorr,
        CorePhaseAlignMode::ManualSamples => PhaseAlignModeVm::ManualSamples,
        CorePhaseAlignMode::Disabled => PhaseAlignModeVm::Disabled,
    }
}

fn waveform_phase_to_core(mode: PhaseAlignModeVm) -> CorePhaseAlignMode {
    match mode {
        PhaseAlignModeVm::AutoCrossCorr => CorePhaseAlignMode::AutoCrossCorr,
        PhaseAlignModeVm::ManualSamples => CorePhaseAlignMode::ManualSamples,
        PhaseAlignModeVm::Disabled => CorePhaseAlignMode::Disabled,
    }
}

fn core_phase_to_mixer(mode: CorePhaseAlignMode) -> MixerPhaseAlignMode {
    match mode {
        CorePhaseAlignMode::AutoCrossCorr => MixerPhaseAlignMode::AutoCrossCorr,
        CorePhaseAlignMode::ManualSamples => MixerPhaseAlignMode::ManualSamples,
        CorePhaseAlignMode::Disabled => MixerPhaseAlignMode::Disabled,
    }
}

fn mixer_phase_to_core(mode: MixerPhaseAlignMode) -> CorePhaseAlignMode {
    match mode {
        MixerPhaseAlignMode::AutoCrossCorr => CorePhaseAlignMode::AutoCrossCorr,
        MixerPhaseAlignMode::ManualSamples => CorePhaseAlignMode::ManualSamples,
        MixerPhaseAlignMode::Disabled => CorePhaseAlignMode::Disabled,
    }
}

fn core_rr_to_mixer(mode: CoreRoundRobinMode) -> MixerRoundRobinMode {
    match mode {
        CoreRoundRobinMode::Sequential => MixerRoundRobinMode::Sequential,
        CoreRoundRobinMode::NoRepeatDeterministic => MixerRoundRobinMode::NoRepeatDeterministic,
        CoreRoundRobinMode::AlternatingLeftRight => MixerRoundRobinMode::AlternatingLeftRight,
        CoreRoundRobinMode::WeightedCycle => MixerRoundRobinMode::WeightedCycle,
    }
}

fn mixer_rr_to_core(mode: MixerRoundRobinMode) -> CoreRoundRobinMode {
    match mode {
        MixerRoundRobinMode::Sequential => CoreRoundRobinMode::Sequential,
        MixerRoundRobinMode::NoRepeatDeterministic => CoreRoundRobinMode::NoRepeatDeterministic,
        MixerRoundRobinMode::AlternatingLeftRight => CoreRoundRobinMode::AlternatingLeftRight,
        MixerRoundRobinMode::WeightedCycle => CoreRoundRobinMode::WeightedCycle,
    }
}

fn active_channel(state: &DrumTriggerStudioState) -> Option<&DrumTriggerChannel> {
    state.channels.values().next()
}

pub fn sync_views_from_drum_trigger_state(
    state: &DrumTriggerStudioState,
    waveform: &mut DrumTriggerWaveformUiState,
    mixer: &mut DrumTriggerMixerState,
) {
    let Some(channel) = active_channel(state) else {
        return;
    };

    waveform.piece = core_piece_to_waveform(channel.piece_kind);
    waveform.threshold_db = channel.bleed_config.threshold_db.clamp(-60.0, 0.0);
    waveform.hysteresis_db = channel.bleed_config.hysteresis_db.clamp(1.0, 18.0);
    waveform.retrigger_guard_ms = channel.retrigger_holdoff_ms.clamp(5.0, 80.0);
    waveform.bleed.enabled = channel.bleed_config.enabled;
    waveform.phase.mode = core_phase_to_waveform(channel.phase_config.mode);

    mixer.drum_piece = core_piece_to_mixer(channel.piece_kind);
    mixer.phase_align_mode = core_phase_to_mixer(channel.phase_config.mode);
    mixer.master_polarity_inverted = channel.phase_config.master_polarity_inverted;
    mixer.dry_wet_mix = channel.phase_config.dry_wet_mix.clamp(0.0, 1.0);
    mixer.dynamics_preserve = channel.phase_config.dynamics_preserve.clamp(0.0, 1.0);

    for slot in &channel.slots {
        let idx = usize::from(slot.slot_index);
        if idx < MAX_MIXER_SLOTS && idx < mixer.slots.len() {
            let dst = &mut mixer.slots[idx];
            dst.enabled = slot.enabled;
            dst.gain_db = (slot.gain_db_milli as f32 / 1000.0).clamp(-60.0, 12.0);
            dst.pan = (f32::from(slot.pan_milli) / 1000.0).clamp(-1.0, 1.0);
            dst.tune_semitones = (slot.tune_semitones_milli as f32 / 1000.0).clamp(-24.0, 24.0);
            dst.attack_ms = slot.attack_ms.clamp(0.0, 100.0);
            dst.decay_ms = slot.decay_ms.clamp(10.0, 5000.0);
            dst.mute = slot.mute;
            dst.solo = slot.solo;
            dst.polarity_inverted = slot.polarity_inverted;
            dst.fine_delay_samples = slot.fine_delay_samples.clamp(-256.0, 256.0);
            dst.rr_mode = core_rr_to_mixer(slot.rr_mode);
        }
    }
}

fn linear_peak_to_db(peak: f32) -> f32 {
    if !peak.is_finite() || peak <= 1e-4 {
        -60.0
    } else {
        (20.0 * peak.log10()).clamp(-60.0, 0.0)
    }
}

pub fn feed_telemetry_to_drum_trigger_views(
    frame: &DrumTriggerTelemetryFrame,
    sample_rate_hz: f64,
    waveform: &mut DrumTriggerWaveformUiState,
    mixer: &mut DrumTriggerMixerState,
) {
    let sr = if sample_rate_hz.is_finite() && sample_rate_hz >= 8_000.0 {
        sample_rate_hz
    } else {
        48_000.0
    };

    let bucket_count = MAX_WAVEFORM_BUCKETS.min(TELEMETRY_WAVEFORM_BUCKETS);
    waveform.waveform_buckets.clear();
    waveform.waveform_buckets.reserve(bucket_count);
    for i in 0..bucket_count {
        let src_idx = (frame.waveform_write_idx + i) % TELEMETRY_WAVEFORM_BUCKETS;
        let peak = frame.waveform_min[src_idx]
            .abs()
            .max(frame.waveform_max[src_idx].abs());
        let peak_db = linear_peak_to_db(peak);
        waveform.waveform_buckets.push(WaveformBucketVm {
            dry_peak_db: peak_db,
            dry_rms_db: (peak_db - 4.5).clamp(-60.0, 0.0),
            replaced_peak_db: peak_db,
        });
    }

    let safe_floor = if frame.bleed_floor_db.is_finite() {
        frame.bleed_floor_db.clamp(-60.0, 0.0)
    } else {
        -60.0
    };
    waveform.bleed.sidechain_floor_db = safe_floor;
    let band_db = [
        if frame.band_energies_db[0].is_finite() {
            frame.band_energies_db[0].clamp(-60.0, 0.0)
        } else {
            -60.0
        },
        if frame.band_energies_db[1].is_finite() {
            frame.band_energies_db[1].clamp(-60.0, 0.0)
        } else {
            -60.0
        },
        if frame.band_energies_db[2].is_finite() {
            frame.band_energies_db[2].clamp(-60.0, 0.0)
        } else {
            -60.0
        },
    ];
    waveform.bleed.low_band.energy_db = band_db[0];
    waveform.bleed.low_band.bleed_floor_db = safe_floor;
    waveform.bleed.mid_band.energy_db = band_db[1];
    waveform.bleed.mid_band.bleed_floor_db = safe_floor;
    waveform.bleed.high_band.energy_db = band_db[2];
    waveform.bleed.high_band.bleed_floor_db = safe_floor;

    let corr = if frame.phase_correlation.is_finite() {
        frame.phase_correlation.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let lag = if frame.estimated_lag_samples.is_finite() {
        frame.estimated_lag_samples.clamp(-256.0, 256.0)
    } else {
        0.0
    };
    let delay_ms = (lag as f64 * 1000.0 / sr) as f32;

    waveform.phase.correlation = corr;
    waveform.phase.delay_samples = lag;
    waveform.phase.delay_ms = delay_ms;
    waveform.phase.lock_state = if corr < -0.15 {
        PhaseLockStateVm::InvertedWarning
    } else if frame.phase_locked {
        PhaseLockStateVm::Locked
    } else {
        PhaseLockStateVm::Tracking
    };

    mixer.phase_correlation = corr;
    mixer.detected_offset_samples = lag;

    waveform.valid_hits.clear();
    waveform.suppressed_markers.clear();
    let window_ms = waveform.window_duration_ms.max(100.0);
    let cursor_ms = (frame.sample_cursor as f64 * 1000.0 / sr) as f32;
    let window_start_ms = (cursor_ms - window_ms).max(0.0);

    for marker in &frame.hit_ring {
        if marker.velocity == 0 && !marker.suppressed_by_bleed {
            continue;
        }
        let hit_ms = (marker.sample_pos as f64 * 1000.0 / sr) as f32;
        if hit_ms < window_start_ms || hit_ms > cursor_ms + 1.0 {
            continue;
        }
        let rel_ms = (hit_ms - window_start_ms).clamp(0.0, window_ms);
        let peak_db = if marker.peak_dbfs.is_finite() {
            marker.peak_dbfs.clamp(-60.0, 0.0)
        } else {
            -60.0
        };
        if marker.suppressed_by_bleed {
            if waveform.suppressed_markers.len() < MAX_VISIBLE_GHOST_MARKERS {
                waveform.suppressed_markers.push(SuppressedBleedMarkerVm {
                    time_ms: rel_ms,
                    peak_db,
                    rejection_db: (marker.bleed_confidence * 24.0).clamp(0.0, 36.0),
                });
            }
        } else if waveform.valid_hits.len() < MAX_VISIBLE_TRIGGER_MARKERS {
            waveform.valid_hits.push(DrumTriggerHitMarkerVm {
                time_ms: rel_ms,
                peak_db,
                velocity: marker.velocity,
                guard_window_ms: waveform.retrigger_guard_ms,
            });
        }
    }

    for idx in 0..TELEMETRY_SLOT_COUNT.min(mixer.slots.len()) {
        let level_db = if frame.slot_levels_db[idx].is_finite() {
            frame.slot_levels_db[idx].clamp(-60.0, 0.0)
        } else {
            -60.0
        };
        mixer.slots[idx].hit_peak_norm = ((level_db + 60.0) / 60.0).clamp(0.0, 1.0);
        mixer.slots[idx].last_triggered_layer =
            Some(usize::from(frame.slot_active_velocity_layer[idx]));
        mixer.slots[idx].last_triggered_rr = Some(usize::from(frame.slot_active_rr_index[idx]));
    }
}

pub fn dispatch_waveform_action_bridged(
    state: &mut DrumTriggerStudioState,
    waveform: &mut DrumTriggerWaveformUiState,
    mixer: &mut DrumTriggerMixerState,
    action: DrumTriggerWaveformAction,
) -> bool {
    apply_waveform_action(waveform, &action);
    let Some(channel) = active_channel(state).cloned() else {
        return false;
    };
    let channel_id = channel.channel_id;
    let cmd = match action {
        DrumTriggerWaveformAction::SetThresholdDb(_)
        | DrumTriggerWaveformAction::SetHysteresisDb(_)
        | DrumTriggerWaveformAction::ToggleBleedGate => {
            let mut bleed = channel.bleed_config;
            bleed.enabled = waveform.bleed.enabled;
            bleed.threshold_db = waveform.threshold_db.clamp(-60.0, 0.0);
            bleed.hysteresis_db = waveform.hysteresis_db.clamp(1.0, 18.0);
            Some(DrumTriggerCommand::UpdateBleedConfig {
                channel_id,
                bleed_config: Box::new(bleed),
            })
        }
        DrumTriggerWaveformAction::SetRetriggerGuardMs(_) => {
            Some(DrumTriggerCommand::SetRetriggerGuard {
                channel_id,
                retrigger_holdoff_ms: waveform.retrigger_guard_ms.clamp(5.0, 80.0),
                retrigger_mask_slope_db_per_ms: channel.retrigger_mask_slope_db_per_ms,
            })
        }
        DrumTriggerWaveformAction::CyclePhaseAlignMode => {
            let mut phase = channel.phase_config;
            phase.mode = waveform_phase_to_core(waveform.phase.mode);
            Some(DrumTriggerCommand::UpdatePhaseConfig {
                channel_id,
                phase_config: phase,
            })
        }
        DrumTriggerWaveformAction::BeginDrag(_)
        | DrumTriggerWaveformAction::EndDrag
        | DrumTriggerWaveformAction::SelectHitMarker(_) => None,
    };

    let applied = if let Some(command) = cmd {
        apply_drum_trigger_command(state, command).is_ok()
    } else {
        false
    };
    sync_views_from_drum_trigger_state(state, waveform, mixer);
    applied
}

pub fn dispatch_mixer_action_bridged(
    state: &mut DrumTriggerStudioState,
    waveform: &mut DrumTriggerWaveformUiState,
    mixer: &mut DrumTriggerMixerState,
    action: DrumTriggerMixerAction,
) -> bool {
    apply_drum_trigger_mixer_action(mixer, &action);
    let Some(channel) = active_channel(state).cloned() else {
        return false;
    };
    let channel_id = channel.channel_id;
    let cmd = match action {
        DrumTriggerMixerAction::SetSlotGainDb { slot_index, .. } => {
            if slot_index < mixer.slots.len() {
                let db_milli = (mixer.slots[slot_index].gain_db * 1000.0).round() as i32;
                Some(DrumTriggerCommand::SetSlotGainDbMilli {
                    channel_id,
                    slot_index: slot_index as u8,
                    gain_db_milli: db_milli.clamp(-60_000, 12_000),
                })
            } else {
                None
            }
        }
        DrumTriggerMixerAction::SetSlotPan { slot_index, .. } => {
            if slot_index < mixer.slots.len() {
                let pan_milli = (mixer.slots[slot_index].pan * 1000.0).round() as i16;
                Some(DrumTriggerCommand::SetSlotPanMilli {
                    channel_id,
                    slot_index: slot_index as u8,
                    pan_milli: pan_milli.clamp(-1000, 1000),
                })
            } else {
                None
            }
        }
        DrumTriggerMixerAction::ToggleSlotMute(slot_index) => {
            if slot_index < mixer.slots.len() {
                Some(DrumTriggerCommand::SetSlotMute {
                    channel_id,
                    slot_index: slot_index as u8,
                    mute: mixer.slots[slot_index].mute,
                })
            } else {
                None
            }
        }
        DrumTriggerMixerAction::ToggleSlotSolo(slot_index) => {
            if slot_index < mixer.slots.len() {
                Some(DrumTriggerCommand::SetSlotSolo {
                    channel_id,
                    slot_index: slot_index as u8,
                    solo: mixer.slots[slot_index].solo,
                })
            } else {
                None
            }
        }
        DrumTriggerMixerAction::ToggleSlotPolarity(slot_index) => {
            if slot_index < mixer.slots.len() {
                Some(DrumTriggerCommand::SetSlotPolarity {
                    channel_id,
                    slot_index: slot_index as u8,
                    polarity_inverted: mixer.slots[slot_index].polarity_inverted,
                })
            } else {
                None
            }
        }
        DrumTriggerMixerAction::SetSlotFineDelaySamples { slot_index, .. } => {
            if slot_index < mixer.slots.len() {
                Some(DrumTriggerCommand::SetSlotFineDelay {
                    channel_id,
                    slot_index: slot_index as u8,
                    fine_delay_samples: mixer.slots[slot_index].fine_delay_samples,
                })
            } else {
                None
            }
        }
        DrumTriggerMixerAction::CycleSlotRoundRobinMode(slot_index) => {
            if slot_index < mixer.slots.len() {
                Some(DrumTriggerCommand::SetSlotRoundRobinMode {
                    channel_id,
                    slot_index: slot_index as u8,
                    rr_mode: mixer_rr_to_core(mixer.slots[slot_index].rr_mode),
                })
            } else {
                None
            }
        }
        DrumTriggerMixerAction::SetPhaseAlignMode(_)
        | DrumTriggerMixerAction::CyclePhaseAlignMode
        | DrumTriggerMixerAction::ToggleMasterPolarity
        | DrumTriggerMixerAction::SetDryWetMix(_)
        | DrumTriggerMixerAction::SetDynamicsPreserve(_) => {
            let mut phase = channel.phase_config;
            phase.mode = mixer_phase_to_core(mixer.phase_align_mode);
            phase.master_polarity_inverted = mixer.master_polarity_inverted;
            phase.dry_wet_mix = mixer.dry_wet_mix.clamp(0.0, 1.0);
            phase.dynamics_preserve = mixer.dynamics_preserve.clamp(0.0, 1.0);
            Some(DrumTriggerCommand::UpdatePhaseConfig {
                channel_id,
                phase_config: phase,
            })
        }
        DrumTriggerMixerAction::SelectSlot(_)
        | DrumTriggerMixerAction::ToggleSlotEnabled(_)
        | DrumTriggerMixerAction::SetSlotTuneSemitones { .. }
        | DrumTriggerMixerAction::SetSlotAttackMs { .. }
        | DrumTriggerMixerAction::SetSlotDecayMs { .. }
        | DrumTriggerMixerAction::AuditionMatrixCell { .. }
        | DrumTriggerMixerAction::SelectDrumPiece(_)
        | DrumTriggerMixerAction::CycleDrumPiece
        | DrumTriggerMixerAction::ExportMidiDrumTrack
        | DrumTriggerMixerAction::ExtractGrooveTemplate => None,
    };

    let applied = if let Some(command) = cmd {
        apply_drum_trigger_command(state, command).is_ok()
    } else {
        false
    };
    sync_views_from_drum_trigger_state(state, waveform, mixer);
    applied
}
