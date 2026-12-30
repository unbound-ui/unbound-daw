use unbound_daw_core::preset_library::{PresetCatalog, PresetId, PresetKind};
use unbound_daw_core::sampler_mastering::{
    MACRO_SLOT_COUNT, MasteringPresetKind as CoreMasteringPreset, SamplerMasteringCommand,
    SamplerMasteringHistory,
};
use unbound_daw_core::timebase::SampleRate;
use unbound_daw_dsp::kernel::BlockOutput;
use unbound_daw_dsp::mastering_chain::{
    MacroSlot, MasteringChain, MasteringChainTelemetry, MasteringPresetKind as DspMasteringPreset,
    SidechainSource, build_mastering_preset, default_mastering_acoustic_policy,
    render_mastering_offline,
};
use unbound_daw_dsp::sampler_matrix::{
    ChokeGroupId, CompiledSamplerMatrix, KeyVelocityZone, SamplerAdsrConfig, SamplerFilterConfig,
    SamplerFilterMode, SamplerMatrixEngine, SamplerMatrixPatch, SamplerNoteEvent,
    SamplerNoteEventKind, SamplerPitchTune, SamplerSlot, SamplerSlotSource, WhiteboxDrumKind,
};
use unbound_daw_dsp::{AudioAssetStore, BLOCK_FRAMES, NoteSource, RenderSeed};

use crate::bridge::ShellEngineBridge;
use crate::bridge::types::BridgeError;
use crate::views::mastering_rack::{
    MasteringPresetKind as UiMasteringPreset, MasteringRackAction, MasteringRackViewState,
};
use crate::views::sampler_matrix::{
    MockSamplerMatrixAdapter, SamplerMatrixAction, SamplerMatrixMode, SamplerMatrixViewState,
};
use crate::views::viewmodel::FrameInvalidationTracker;

#[derive(Debug, Clone, PartialEq)]
pub struct M3ParityReport {
    pub sampler_max_abs_diff: f32,
    pub sampler_peak: f32,
    pub mastering_max_abs_diff: f32,
    pub mastering_peak: f32,
    pub compressor_peak_gr_db: f64,
    pub limiter_peak_gr_db: f64,
    pub true_peak_dbtp: f64,
}

#[derive(Debug, Clone)]
pub struct M3BridgeState {
    pub history: SamplerMasteringHistory,
    pub preset_catalog: PresetCatalog,
    pub active_preset_id: Option<String>,
    pub active_dsp_preset: DspMasteringPreset,
    pub sidechain_external: bool,
    pub macro_values: [f64; MACRO_SLOT_COUNT],
    pub last_telemetry: MasteringChainTelemetry,
    pub last_sampler_peak: f32,
    pub last_status: String,
}

impl Default for M3BridgeState {
    fn default() -> Self {
        let preset_catalog = PresetCatalog::with_factory_m7()
            .or_else(|_| PresetCatalog::with_builtins())
            .unwrap_or_else(|_| PresetCatalog::new());
        let active_preset_id = preset_catalog
            .list_all()
            .first()
            .map(|p| p.id.as_str().to_string());
        let last_telemetry = MasteringChainTelemetry {
            compressor_peak_gain_reduction_db: 0.0,
            dynamic_eq_peak_delta_db: [0.0; 6],
            limiter_peak_gain_reduction_db: 0.0,
            max_output_true_peak_dbtp: -120.0,
        };
        Self {
            history: SamplerMasteringHistory::new(),
            preset_catalog,
            active_preset_id,
            active_dsp_preset: DspMasteringPreset::StreamingBalanced,
            sidechain_external: true,
            macro_values: [0.5; MACRO_SLOT_COUNT],
            last_telemetry,
            last_sampler_peak: 0.0,
            last_status: "采样与母带总装已就绪".to_string(),
        }
    }
}

pub fn map_ui_preset_to_dsp(preset: UiMasteringPreset) -> DspMasteringPreset {
    match preset {
        UiMasteringPreset::StreamingBalanced => DspMasteringPreset::StreamingBalanced,
        UiMasteringPreset::WarmTape => DspMasteringPreset::WarmTape,
        UiMasteringPreset::HighDynamicAcoustic => DspMasteringPreset::HighDynamicAcoustic,
    }
}

pub fn map_ui_preset_to_core(preset: UiMasteringPreset) -> CoreMasteringPreset {
    match preset {
        UiMasteringPreset::StreamingBalanced => CoreMasteringPreset::StreamingBalanced,
        UiMasteringPreset::WarmTape => CoreMasteringPreset::WarmTape,
        UiMasteringPreset::HighDynamicAcoustic => CoreMasteringPreset::HighDynamicAcoustic,
    }
}

pub fn build_whitebox_drum_patch(sample_rate: SampleRate) -> SamplerMatrixPatch {
    let default_adsr = SamplerAdsrConfig {
        attack_ms: 1.0,
        decay_ms: 160.0,
        sustain_level: 0.0,
        release_ms: 60.0,
    };
    let default_filter = SamplerFilterConfig {
        enabled: false,
        mode: SamplerFilterMode::Lowpass,
        cutoff_hz: 16_000.0,
        resonance_q: 0.707,
        env_depth_hz: 0.0,
        env_adsr: default_adsr,
    };
    let sr_hz = f64::from(sample_rate.get());
    let make_zone = |zone_id: u32,
                     key: u8,
                     kind: WhiteboxDrumKind,
                     duration_ms: f64,
                     gain_db: f64,
                     choke: Option<u16>| {
        let end_frame = ((duration_ms * sr_hz) / 1000.0).round().max(1.0) as u64;
        KeyVelocityZone {
            zone_id,
            key_min: key,
            key_max: key,
            root_key: key,
            pitch_track: false,
            vel_min: 1,
            vel_max: 127,
            round_robin_group_id: None,
            choke_group: choke.and_then(|id| ChokeGroupId::new(id).ok()),
            slots: vec![SamplerSlot {
                slot_id: zone_id,
                source: SamplerSlotSource::WhiteboxPercussion { kind, duration_ms },
                sample_start_frame: 0,
                sample_end_frame: end_frame,
                loop_range: None,
                pitch_tune: SamplerPitchTune {
                    semitones: 0,
                    cents: 0.0,
                },
                gain_db,
                pan: 0.0,
                amp_adsr: default_adsr,
                filter: default_filter,
                output_sends: Vec::new(),
            }],
        }
    };
    SamplerMatrixPatch {
        name: "白盒电子鼓组".to_string(),
        master_gain_db: -3.0,
        choke_fade_ms: 4.0,
        dc_block_enabled: true,
        safety_limiter_enabled: true,
        send_bus_count: 0,
        round_robin_groups: Vec::new(),
        zones: vec![
            make_zone(1, 36, WhiteboxDrumKind::Kick, 280.0, 0.0, None),
            make_zone(2, 38, WhiteboxDrumKind::Snare, 220.0, -1.5, None),
            make_zone(3, 42, WhiteboxDrumKind::ClosedHat, 90.0, -4.0, Some(1)),
            make_zone(4, 46, WhiteboxDrumKind::OpenHat, 320.0, -4.0, Some(1)),
        ],
    }
}

pub fn run_m3_dsp_parity_check(
    sample_rate: SampleRate,
    preset: DspMasteringPreset,
    sidechain_external: bool,
    macro_values: [f64; MACRO_SLOT_COUNT],
) -> Result<M3ParityReport, BridgeError> {
    let assets = AudioAssetStore::new();
    let patch = build_whitebox_drum_patch(sample_rate);
    let compiled = CompiledSamplerMatrix::compile(
        &patch,
        sample_rate,
        &assets,
        RenderSeed::new(0x004D_3353_414D_504C),
    )
    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
    let events = vec![
        SamplerNoteEvent {
            sample_frame: 0,
            kind: SamplerNoteEventKind::NoteOn {
                pitch: 36,
                velocity: 118,
                source: NoteSource::Sequence,
            },
        },
        SamplerNoteEvent {
            sample_frame: 128,
            kind: SamplerNoteEventKind::NoteOn {
                pitch: 42,
                velocity: 100,
                source: NoteSource::Sequence,
            },
        },
        SamplerNoteEvent {
            sample_frame: 512,
            kind: SamplerNoteEventKind::NoteOn {
                pitch: 38,
                velocity: 112,
                source: NoteSource::Sequence,
            },
        },
    ];
    let total_frames = 2048usize;
    let mut offline_engine = SamplerMatrixEngine::new(compiled.clone());
    let offline_sampler = offline_engine
        .render_offline(&events, total_frames)
        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;

    let mut rt_engine = SamplerMatrixEngine::new(compiled);
    let mut rt_left = Vec::with_capacity(total_frames);
    let mut rt_right = Vec::with_capacity(total_frames);
    let mut block_out = BlockOutput::zeroed();
    let mut frame_cursor = 0usize;
    while frame_cursor < total_frames {
        let end = (frame_cursor + BLOCK_FRAMES).min(total_frames);
        rt_engine.process_block(&events, &mut block_out);
        let take = end - frame_cursor;
        rt_left.extend_from_slice(&block_out.left[..take]);
        rt_right.extend_from_slice(&block_out.right[..take]);
        frame_cursor = end;
    }

    let mut sampler_max_abs_diff = 0.0f32;
    let mut sampler_peak = 0.0f32;
    for i in 0..total_frames {
        let dl = (offline_sampler.left[i] - rt_left[i]).abs();
        let dr = (offline_sampler.right[i] - rt_right[i]).abs();
        sampler_max_abs_diff = sampler_max_abs_diff.max(dl).max(dr);
        sampler_peak = sampler_peak
            .max(offline_sampler.left[i].abs())
            .max(offline_sampler.right[i].abs());
    }

    let preset_spec = build_mastering_preset(preset, sample_rate)
        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
    let mut mastering_cfg = preset_spec.config.clone();
    mastering_cfg.compressor.sidechain_source = if sidechain_external {
        SidechainSource::External
    } else {
        SidechainSource::Internal
    };
    let in_l = &offline_sampler.left;
    let in_r = &offline_sampler.right;
    let key_l: Vec<f32> = (0..total_frames)
        .map(|i| if i < 256 { 0.85 } else { 0.05 })
        .collect();
    let key_r = key_l.clone();
    let external_key_f32 = if sidechain_external {
        Some((key_l.as_slice(), key_r.as_slice()))
    } else {
        None
    };

    let mut macro_overrides = Vec::with_capacity(MACRO_SLOT_COUNT);
    let mut rt_chain = MasteringChain::new(&mastering_cfg, &preset_spec.macro_specs)
        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
    for (idx, val) in macro_values.iter().enumerate() {
        if let Ok(slot) = MacroSlot::new(idx) {
            let clamped = val.clamp(0.0, 1.0);
            macro_overrides.push((slot, clamped));
            let _ = rt_chain.set_macro(slot, clamped);
        }
    }
    let mut rt_m_l = vec![0.0f64; total_frames];
    let mut rt_m_r = vec![0.0f64; total_frames];
    let in_l_f64: Vec<f64> = in_l.iter().map(|&v| f64::from(v)).collect();
    let in_r_f64: Vec<f64> = in_r.iter().map(|&v| f64::from(v)).collect();
    let key_l_f64: Vec<f64> = key_l.iter().map(|&v| f64::from(v)).collect();
    let key_r_f64: Vec<f64> = key_r.iter().map(|&v| f64::from(v)).collect();
    let mut cur = 0usize;
    while cur < total_frames {
        let end = (cur + BLOCK_FRAMES).min(total_frames);
        let ext = if sidechain_external {
            Some((&key_l_f64[cur..end], &key_r_f64[cur..end]))
        } else {
            None
        };
        rt_chain
            .process_block(
                &in_l_f64[cur..end],
                &in_r_f64[cur..end],
                ext,
                &mut rt_m_l[cur..end],
                &mut rt_m_r[cur..end],
            )
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        cur = end;
    }

    let policy = default_mastering_acoustic_policy();
    let offline_m = render_mastering_offline(
        &mastering_cfg,
        &preset_spec.macro_specs,
        &macro_overrides,
        in_l,
        in_r,
        external_key_f32,
        &policy,
    )
    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;

    let mut mastering_max_abs_diff = 0.0f32;
    let mut mastering_peak = 0.0f32;
    for i in 0..total_frames {
        let dl = (offline_m.left[i] - rt_m_l[i] as f32).abs();
        let dr = (offline_m.right[i] - rt_m_r[i] as f32).abs();
        mastering_max_abs_diff = mastering_max_abs_diff.max(dl).max(dr);
        mastering_peak = mastering_peak
            .max(offline_m.left[i].abs())
            .max(offline_m.right[i].abs());
    }

    let tel = rt_chain.telemetry();
    Ok(M3ParityReport {
        sampler_max_abs_diff,
        sampler_peak,
        mastering_max_abs_diff,
        mastering_peak,
        compressor_peak_gr_db: tel.compressor_peak_gain_reduction_db,
        limiter_peak_gr_db: tel.limiter_peak_gain_reduction_db,
        true_peak_dbtp: tel.max_output_true_peak_dbtp,
    })
}

impl ShellEngineBridge {
    pub(crate) fn execute_sampler_matrix_action_impl(
        &mut self,
        sampler_state: &mut SamplerMatrixViewState,
        action: SamplerMatrixAction,
    ) -> Result<bool, BridgeError> {
        let mut invalidation = FrameInvalidationTracker::default();
        let changed = sampler_state
            .apply_action(action, &MockSamplerMatrixAdapter, &mut invalidation)
            .map_err(|err| BridgeError::InvalidParam(format!("{err:?}")))?;
        if changed {
            let parity = run_m3_dsp_parity_check(
                self.sample_rate,
                self.m3.active_dsp_preset,
                self.m3.sidechain_external,
                self.m3.macro_values,
            )?;
            self.m3.last_sampler_peak = parity.sampler_peak;
            self.m3.last_status = "采样矩阵参数已同步至混音链路".to_string();
        }
        Ok(changed)
    }

    pub(crate) fn execute_mastering_rack_action_impl(
        &mut self,
        mastering_state: &mut MasteringRackViewState,
        action: MasteringRackAction,
    ) -> Result<bool, BridgeError> {
        let prev_preset = mastering_state.active_preset;
        let _ = mastering_state.apply_action(action.clone());
        let next_preset = mastering_state.active_preset;
        if next_preset != prev_preset {
            let core_preset = map_ui_preset_to_core(next_preset);
            let cmd = SamplerMasteringCommand::ApplyMasteringPreset {
                preset: core_preset,
                sidechain: None,
            };
            let mut project = (*crate::bridge::UiEngineBridge::active_project(self)).clone();
            let _ = self
                .m3
                .history
                .apply(&mut project, &cmd)
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
            self.m3.active_dsp_preset = map_ui_preset_to_dsp(next_preset);
        }
        self.m3.sidechain_external = mastering_state.sidechain.source_id.is_some();
        for (i, slot) in mastering_state.macros.iter().enumerate() {
            if i < MACRO_SLOT_COUNT {
                self.m3.macro_values[i] = slot.value.clamp(0.0, 1.0);
            }
        }
        if matches!(
            action,
            MasteringRackAction::SelectPreset(_)
                | MasteringRackAction::SelectSidechainSource(_)
                | MasteringRackAction::ClearSidechainSource
                | MasteringRackAction::SetMacroValue { .. }
                | MasteringRackAction::ResetMacroSlot(_)
                | MasteringRackAction::ResetAllMacros
        ) {
            let parity = run_m3_dsp_parity_check(
                self.sample_rate,
                self.m3.active_dsp_preset,
                self.m3.sidechain_external,
                self.m3.macro_values,
            )?;
            self.m3.last_telemetry = MasteringChainTelemetry {
                compressor_peak_gain_reduction_db: parity.compressor_peak_gr_db,
                dynamic_eq_peak_delta_db: [0.0; 6],
                limiter_peak_gain_reduction_db: parity.limiter_peak_gr_db,
                max_output_true_peak_dbtp: parity.true_peak_dbtp,
            };
            self.m3.last_sampler_peak = parity.sampler_peak;
            self.m3.last_status = "母带链路与参数宏已实时生效".to_string();
        }
        Ok(true)
    }

    pub(crate) fn load_m3_preset_impl(
        &mut self,
        preset_id: &str,
        mastering_state: &mut MasteringRackViewState,
        sampler_state: &mut SamplerMatrixViewState,
    ) -> Result<String, BridgeError> {
        let id =
            PresetId::new(preset_id).map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let env = self
            .m3
            .preset_catalog
            .get(&id)
            .cloned()
            .ok_or_else(|| BridgeError::InvalidParam(format!("未找到预设：{preset_id}")))?;
        let name = env.metadata.name.as_str().to_string();
        match env.metadata.kind {
            PresetKind::MasteringChain => {
                let ui_preset = if name.contains("暖磁带") || preset_id.contains("warm") {
                    UiMasteringPreset::WarmTape
                } else if name.contains("高动态") || preset_id.contains("acoustic") {
                    UiMasteringPreset::HighDynamicAcoustic
                } else {
                    UiMasteringPreset::StreamingBalanced
                };
                let _ = self.execute_mastering_rack_action_impl(
                    mastering_state,
                    MasteringRackAction::SelectPreset(ui_preset),
                )?;
            }
            PresetKind::DrumSamplerKit => {
                let mut invalidation = FrameInvalidationTracker::default();
                let _ = sampler_state.apply_action(
                    SamplerMatrixAction::SwitchMode(SamplerMatrixMode::DrumPad16),
                    &MockSamplerMatrixAdapter,
                    &mut invalidation,
                );
                let _ = sampler_state.apply_action(
                    SamplerMatrixAction::TriggerPad(0),
                    &MockSamplerMatrixAdapter,
                    &mut invalidation,
                );
            }
            PresetKind::SynthPatch => {}
        }
        self.m3.active_preset_id = Some(id.as_str().to_string());
        self.m3.last_status = format!("已载入预设：{name}");
        Ok(self.m3.last_status.clone())
    }

    pub(crate) fn undo_m3_impl(&mut self) -> Result<bool, BridgeError> {
        let mut project = (*crate::bridge::UiEngineBridge::active_project(self)).clone();
        Ok(self
            .m3
            .history
            .undo(&mut project)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?
            .is_some())
    }

    pub(crate) fn redo_m3_impl(&mut self) -> Result<bool, BridgeError> {
        let mut project = (*crate::bridge::UiEngineBridge::active_project(self)).clone();
        Ok(self
            .m3
            .history
            .redo(&mut project)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?
            .is_some())
    }

    pub(crate) fn m3_state_snapshot_impl(&self) -> M3BridgeState {
        self.m3.clone()
    }

    pub(crate) fn run_m3_parity_impl(&self) -> Result<M3ParityReport, BridgeError> {
        run_m3_dsp_parity_check(
            self.sample_rate,
            self.m3.active_dsp_preset,
            self.m3.sidechain_external,
            self.m3.macro_values,
        )
    }
}
