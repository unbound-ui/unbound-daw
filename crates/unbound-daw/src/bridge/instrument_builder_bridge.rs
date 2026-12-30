use unbound_daw_core::instrument_builder::{
    InstrumentBuilderDocument, KeyswitchGroupId, ZoneId, ZoneLoopMode, ZoneTriggerKind,
    compile_autosampler_jobs,
};
use unbound_daw_dsp::loop_seam_dsp::SeamOverlaySnapshot;
use unbound_daw_dsp::multisample_voice_dsp::{
    RtZoneDescriptor, SvfFilterMode, VoiceEngineConfig, VoiceEngineTelemetry, VoicePlayMode,
    db_to_linear,
};

use crate::views::keyzone_mapper_ui::{
    KeyswitchChipVm, KeyzoneMapperAction, KeyzoneMapperUiState, KeyzoneTileVm, ZoneEdgeHandle,
};
use crate::views::loop_editor_autosampler_ui::{
    LoopEditorAutoSamplerAction, LoopEditorAutoSamplerUiState, SEAM_WAVE_POINTS,
};

fn midi_key_name(midi_key: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let pitch = usize::from(midi_key % 12);
    let octave = i16::from(midi_key / 12) - 1;
    format!("{}{octave}", NAMES[pitch])
}

#[must_use]
pub fn build_rt_zone_descriptors(
    doc: &InstrumentBuilderDocument,
    sample_rate_hz: u32,
    bank_count: usize,
) -> Vec<RtZoneDescriptor> {
    let safe_banks = bank_count.max(1);
    let safe_sr = sample_rate_hz.clamp(8000, 384_000);
    doc.zones
        .values()
        .enumerate()
        .map(|(idx, zone)| {
            let start_frame = zone.loop_spec.sample_start_frame as usize;
            let end_frame = (zone.loop_spec.sample_end_frame as usize).max(start_frame + 64);
            let loop_enabled = matches!(
                zone.loop_spec.mode,
                ZoneLoopMode::LoopContinuous | ZoneLoopMode::LoopSustain
            );
            let loop_start = (zone.loop_spec.loop_start_frame as usize)
                .clamp(start_frame, end_frame.saturating_sub(32));
            let loop_end =
                (zone.loop_spec.loop_end_frame as usize).clamp(loop_start + 32, end_frame);
            RtZoneDescriptor {
                sample_bank_index: (idx % safe_banks) as u16,
                sample_rate_hz: safe_sr,
                root_key: zone.root_key.min(127),
                low_key: zone.low_key.min(127),
                high_key: zone.high_key.min(127),
                low_vel: zone.low_vel.min(127),
                high_vel: zone.high_vel.min(127),
                rr_index: zone.round_robin_index.saturating_sub(1),
                rr_total: zone.round_robin_total.max(1),
                keyswitch_group: zone.keyswitch_group.map_or(0, |id| id.0),
                is_release_trigger: zone.trigger_kind == ZoneTriggerKind::Release,
                tune_cents: zone.tune_cents,
                gain_linear: db_to_linear(f64::from(zone.volume_db)) as f32,
                pan: zone.pan.clamp(-1.0, 1.0),
                start_frame,
                end_frame,
                loop_enabled,
                loop_start,
                loop_end,
                loop_crossfade: zone.loop_spec.crossfade_frames as usize,
            }
        })
        .collect()
}

#[must_use]
pub fn voice_config_from_core_document(doc: &InstrumentBuilderDocument) -> VoiceEngineConfig {
    let mut cfg = VoiceEngineConfig::default();
    if let Some(&v) = doc.macro_params.get("attack_norm")
        && v.is_finite()
    {
        cfg.amp_env.attack_ms = (v.clamp(0.0, 1.0) as f32) * 1500.0;
    }
    if let Some(&v) = doc.macro_params.get("hold_norm")
        && v.is_finite()
    {
        cfg.amp_env.hold_ms = (v.clamp(0.0, 1.0) as f32) * 1000.0;
    }
    if let Some(&v) = doc.macro_params.get("decay_norm")
        && v.is_finite()
    {
        cfg.amp_env.decay_ms = (v.clamp(0.0, 1.0) as f32) * 3000.0;
    }
    if let Some(&v) = doc.macro_params.get("sustain_norm")
        && v.is_finite()
    {
        cfg.amp_env.sustain_level = v.clamp(0.0, 1.0) as f32;
    }
    if let Some(&v) = doc.macro_params.get("release_norm")
        && v.is_finite()
    {
        cfg.amp_env.release_ms = 0.5 + (v.clamp(0.0, 1.0) as f32) * 4000.0;
    }
    if let Some(&v) = doc.macro_params.get("cutoff_norm")
        && v.is_finite()
    {
        let n = v.clamp(0.0, 1.0);
        cfg.filter.cutoff_hz = (20.0 * (1000.0_f64).powf(n)) as f32;
    }
    if let Some(&v) = doc.macro_params.get("resonance_norm")
        && v.is_finite()
    {
        cfg.filter.resonance_q = 0.5 + (v.clamp(0.0, 1.0) as f32) * 17.5;
    }
    if let Some(&v) = doc.macro_params.get("glide_norm")
        && v.is_finite()
    {
        cfg.glide_time_ms = (v.clamp(0.0, 1.0) as f32) * 2000.0;
    }
    if let Some(&v) = doc.macro_params.get("legato_enabled")
        && v.is_finite()
    {
        cfg.play_mode = if v >= 0.5 {
            VoicePlayMode::LegatoGlide
        } else {
            VoicePlayMode::Poly
        };
    }
    if let Some(&v) = doc.macro_params.get("filter_mode_index")
        && v.is_finite()
    {
        cfg.filter.mode = match v.round().clamp(0.0, 4.0) as u8 {
            0 => SvfFilterMode::LowPass,
            1 => SvfFilterMode::HighPass,
            2 => SvfFilterMode::BandPass,
            3 => SvfFilterMode::Notch,
            _ => SvfFilterMode::Bypass,
        };
    }
    cfg
}

pub fn sync_views_from_core_document(
    doc: &InstrumentBuilderDocument,
    telemetry: Option<VoiceEngineTelemetry>,
    seam_snapshot: Option<&SeamOverlaySnapshot>,
    keyzone_state: &mut KeyzoneMapperUiState,
    loop_state: &mut LoopEditorAutoSamplerUiState,
) {
    keyzone_state.keyswitch_chips = doc
        .keyswitch_groups
        .values()
        .map(|ks| KeyswitchChipVm {
            group_id: ks.id.0,
            name_zh: ks.name_zh.clone(),
            trigger_key: ks.trigger_midi_key,
            active: doc.default_keyswitch_group == Some(ks.id),
        })
        .collect();

    keyzone_state.active_keyswitch_group = doc.default_keyswitch_group.map(|id| id.0);

    if let Some(tel) = telemetry {
        keyzone_state.active_midi_keys_lo = tel.active_key_mask_lo;
        keyzone_state.active_midi_keys_hi = tel.active_key_mask_hi;
    }

    if !doc.zones.is_empty() {
        keyzone_state.zones = doc
            .zones
            .values()
            .map(|zone| {
                let is_selected = keyzone_state.selected_zone_ids.contains(&zone.id.0);
                let active_sounding = keyzone_state.is_midi_key_active(zone.root_key);
                KeyzoneTileVm {
                    zone_id: zone.id.0,
                    label_zh: zone.label_zh.clone(),
                    root_key: zone.root_key,
                    low_key: zone.low_key,
                    high_key: zone.high_key,
                    low_vel: zone.low_vel,
                    high_vel: zone.high_vel,
                    round_robin_group: zone.round_robin_group,
                    round_robin_index: zone.round_robin_index,
                    is_release_trigger: zone.trigger_kind == ZoneTriggerKind::Release,
                    tune_cents: zone.tune_cents,
                    selected: is_selected,
                    active_sounding,
                }
            })
            .collect();
    }

    if let Some(first_zone) = doc.zones.values().next() {
        loop_state.loop_editor.zone_label_zh = first_zone.label_zh.clone();
        loop_state.loop_editor.fine_tune_cents = first_zone.tune_cents;
        loop_state.loop_editor.seam_correlation = first_zone.loop_spec.seam_correlation;
        let total = first_zone
            .loop_spec
            .sample_end_frame
            .saturating_sub(first_zone.loop_spec.sample_start_frame)
            .max(1);
        let start_norm = first_zone
            .loop_spec
            .loop_start_frame
            .saturating_sub(first_zone.loop_spec.sample_start_frame)
            as f32
            / total as f32;
        let end_norm = first_zone
            .loop_spec
            .loop_end_frame
            .saturating_sub(first_zone.loop_spec.sample_start_frame) as f32
            / total as f32;
        loop_state.loop_editor.loop_start_norm = start_norm.clamp(0.02, 0.90);
        loop_state.loop_editor.loop_end_norm =
            end_norm.clamp(loop_state.loop_editor.loop_start_norm + 0.05, 0.98);
        loop_state.loop_editor.crossfade_ms =
            (first_zone.loop_spec.crossfade_frames as f32 / 48.0).clamp(0.5, 500.0);
        loop_state.loop_editor.detected_pitch_label_zh = format!(
            "{} ({:+} 音分)",
            midi_key_name(first_zone.root_key),
            first_zone.tune_cents
        );
    }

    if let Some(snap) = seam_snapshot {
        loop_state.loop_editor.seam_correlation = snap.seam_correlation;
        for idx in 0..SEAM_WAVE_POINTS {
            let src_idx = (idx * snap.pre_seam_tail.len()) / SEAM_WAVE_POINTS;
            loop_state.loop_editor.pre_seam_wave[idx] = snap.pre_seam_tail[src_idx];
            loop_state.loop_editor.post_seam_wave[idx] = snap.post_seam_head[src_idx];
            loop_state.loop_editor.blended_seam_wave[idx] = snap.blended_seam[src_idx];
        }
    }

    loop_state.wizard.low_key_label = midi_key_name(doc.scan_plan.low_midi_key);
    loop_state.wizard.high_key_label = midi_key_name(doc.scan_plan.high_midi_key);
    loop_state.wizard.pitch_step_semitones = doc.scan_plan.pitch_step_semitones;
    loop_state.wizard.velocity_layer_count = doc.scan_plan.velocity_layers.len().min(255) as u8;
    loop_state.wizard.round_robin_takes = doc.scan_plan.round_robin_takes;
    loop_state.wizard.sustain_ms = doc.scan_plan.sustain_duration_ms;
    loop_state.wizard.tail_ms = doc.scan_plan.release_tail_ms;
    loop_state.wizard.auto_trim_db = doc.scan_plan.auto_trim_silence_db;
    if let Ok(jobs) = compile_autosampler_jobs(&doc.scan_plan) {
        loop_state.wizard.total_jobs = jobs.len().min(u16::MAX as usize) as u16;
    }

    if let Some(&v) = doc.macro_params.get("attack_norm") {
        loop_state.synth_macro.attack_norm = (v as f32).clamp(0.0, 1.0);
    }
    if let Some(&v) = doc.macro_params.get("hold_norm") {
        loop_state.synth_macro.hold_norm = (v as f32).clamp(0.0, 1.0);
    }
    if let Some(&v) = doc.macro_params.get("decay_norm") {
        loop_state.synth_macro.decay_norm = (v as f32).clamp(0.0, 1.0);
    }
    if let Some(&v) = doc.macro_params.get("sustain_norm") {
        loop_state.synth_macro.sustain_norm = (v as f32).clamp(0.0, 1.0);
    }
    if let Some(&v) = doc.macro_params.get("release_norm") {
        loop_state.synth_macro.release_norm = (v as f32).clamp(0.0, 1.0);
    }
    if let Some(&v) = doc.macro_params.get("cutoff_norm") {
        loop_state.synth_macro.cutoff_norm = (v as f32).clamp(0.0, 1.0);
    }
    if let Some(&v) = doc.macro_params.get("resonance_norm") {
        loop_state.synth_macro.resonance_norm = (v as f32).clamp(0.0, 1.0);
    }
    if let Some(&v) = doc.macro_params.get("glide_norm") {
        loop_state.synth_macro.glide_norm = (v as f32).clamp(0.0, 1.0);
    }
    if let Some(&v) = doc.macro_params.get("legato_enabled") {
        loop_state.synth_macro.legato_enabled = v >= 0.5;
    }
    if let Some(&v) = doc.macro_params.get("filter_mode_index") {
        loop_state.synth_macro.filter_mode_index = v.round().clamp(0.0, 4.0) as u8;
    }
}

pub fn apply_keyzone_action_to_document(
    doc: &mut InstrumentBuilderDocument,
    action: &KeyzoneMapperAction,
) -> bool {
    match action {
        KeyzoneMapperAction::ResizeZoneEdge {
            zone_id,
            edge,
            target_key,
            target_vel,
        } => {
            let Some(zone) = doc.zones.get_mut(&ZoneId(*zone_id)) else {
                return false;
            };
            let k = (*target_key).min(127);
            let v = (*target_vel).min(127);
            match edge {
                ZoneEdgeHandle::LeftKey => zone.low_key = k.min(zone.high_key),
                ZoneEdgeHandle::RightKey => zone.high_key = k.max(zone.low_key),
                ZoneEdgeHandle::LowVelocity => zone.low_vel = v.min(zone.high_vel),
                ZoneEdgeHandle::HighVelocity => zone.high_vel = v.max(zone.low_vel),
                ZoneEdgeHandle::BodyMove => {
                    let span = zone.high_key.saturating_sub(zone.low_key);
                    let new_low = k.min(127u8.saturating_sub(span));
                    zone.low_key = new_low;
                    zone.high_key = (new_low + span).min(127);
                }
            }
            true
        }
        KeyzoneMapperAction::SetZoneRootKey { zone_id, root_key } => {
            if let Some(zone) = doc.zones.get_mut(&ZoneId(*zone_id)) {
                zone.root_key = (*root_key).min(127);
                true
            } else {
                false
            }
        }
        KeyzoneMapperAction::AutoFillSelectedGroup => {
            doc.auto_fill_key_ranges(doc.default_keyswitch_group) > 0
        }
        KeyzoneMapperAction::BatchAdjustTuneCents(delta) => {
            let ids: Vec<ZoneId> = doc.zones.keys().copied().collect();
            doc.batch_adjust_tuning(&ids, *delta) > 0
        }
        KeyzoneMapperAction::SelectKeyswitchGroup(group) => {
            doc.default_keyswitch_group = group.map(KeyswitchGroupId);
            true
        }
        KeyzoneMapperAction::SelectZone { .. }
        | KeyzoneMapperAction::FilterRoundRobinGroup(_)
        | KeyzoneMapperAction::ToggleReleaseLayer(_)
        | KeyzoneMapperAction::AuditionMidiKey { .. } => false,
    }
}

pub fn apply_loop_editor_action_to_document(
    doc: &mut InstrumentBuilderDocument,
    action: &LoopEditorAutoSamplerAction,
) -> bool {
    match action {
        LoopEditorAutoSamplerAction::SetMacroParam {
            param_index,
            value_norm,
        } => {
            if !value_norm.is_finite() {
                return false;
            }
            let key = match param_index {
                0 => "attack_norm",
                1 => "hold_norm",
                2 => "decay_norm",
                3 => "sustain_norm",
                4 => "release_norm",
                5 => "cutoff_norm",
                6 => "resonance_norm",
                7 => "glide_norm",
                _ => return false,
            };
            doc.macro_params
                .insert(String::from(key), f64::from(value_norm.clamp(0.0, 1.0)));
            true
        }
        LoopEditorAutoSamplerAction::SelectFilterMode(mode_idx) => {
            doc.macro_params.insert(
                String::from("filter_mode_index"),
                f64::from((*mode_idx).min(4)),
            );
            true
        }
        LoopEditorAutoSamplerAction::ToggleLegatoGlide => {
            let cur = doc
                .macro_params
                .get("legato_enabled")
                .copied()
                .unwrap_or(0.0);
            let next = if cur >= 0.5 { 0.0 } else { 1.0 };
            doc.macro_params
                .insert(String::from("legato_enabled"), next);
            true
        }
        LoopEditorAutoSamplerAction::SetCrossfadeMs(ms) => {
            if !ms.is_finite() {
                return false;
            }
            let frames = (ms.clamp(0.5, 500.0) * 48.0).round() as u32;
            if let Some(zone) = doc.zones.values_mut().next() {
                zone.loop_spec.crossfade_frames = frames;
                true
            } else {
                false
            }
        }
        LoopEditorAutoSamplerAction::SetLoopBoundsNorm {
            start_norm,
            end_norm,
        } => {
            if !start_norm.is_finite() || !end_norm.is_finite() {
                return false;
            }
            if let Some(zone) = doc.zones.values_mut().next() {
                let total = zone
                    .loop_spec
                    .sample_end_frame
                    .saturating_sub(zone.loop_spec.sample_start_frame)
                    .max(64);
                let s = start_norm.clamp(0.01, 0.90);
                let e = end_norm.clamp(s + 0.04, 0.99);
                zone.loop_spec.loop_start_frame =
                    zone.loop_spec.sample_start_frame + (total as f64 * f64::from(s)) as u64;
                zone.loop_spec.loop_end_frame =
                    zone.loop_spec.sample_start_frame + (total as f64 * f64::from(e)) as u64;
                true
            } else {
                false
            }
        }
        LoopEditorAutoSamplerAction::TriggerAutoBestLoop
        | LoopEditorAutoSamplerAction::TriggerYinAutoTune
        | LoopEditorAutoSamplerAction::StartAutoSamplerCapture
        | LoopEditorAutoSamplerAction::CancelAutoSamplerCapture
        | LoopEditorAutoSamplerAction::TriggerExportSfz2 => false,
    }
}
