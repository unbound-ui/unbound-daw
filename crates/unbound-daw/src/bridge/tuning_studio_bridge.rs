use std::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, Ordering};

use unbound_daw_audio::MicrotonalTuningRtSnapshot;
use unbound_daw_core::scala_exchange::ScalaExchangeError;
use unbound_daw_core::tuning_studio_bridge::{
    compute_project_tuning_table, export_tuning_state_to_kbm, export_tuning_state_to_scl,
    export_tuning_table_to_mts_bulk_sysex, find_builtin_tuning_by_id, import_kbm_into_state,
    import_scl_into_state, recommended_mpe_range_for_table, showcase_tuning_system_state,
    table_to_freq_array,
};
use unbound_daw_core::tuning_system::{
    PitchInterval, ReferencePitchPreset, TuningCategory, TuningScaleDefinition, TuningSystemState,
    TuningTable128, builtin_tuning_presets,
};

use crate::views::tuning_keyboard_panel_ui::{
    ScaleStepRow, TUNING_CATEGORY_LABELS_ZH, TuningKeyboardPanelAction, TuningKeyboardPanelState,
    TuningPresetListItem, deviation_from_nearest_12tet_cents, parse_pitch_step_input,
};
use crate::views::tuning_wheel_ui::{
    ChordPurityLink, TuningWheelAction, TuningWheelDegreeNode, TuningWheelViewState,
};

const NO_PENDING_MIDI_KEY: u8 = 0xFF;

fn category_label_zh(category: TuningCategory) -> &'static str {
    match category {
        TuningCategory::ChineseTraditional => TUNING_CATEGORY_LABELS_ZH[1],
        TuningCategory::EqualTemperament => TUNING_CATEGORY_LABELS_ZH[2],
        TuningCategory::JustAndPythagorean | TuningCategory::HistoricalWellTemperament => {
            TUNING_CATEGORY_LABELS_ZH[3]
        }
        TuningCategory::MiddleEasternMaqam | TuningCategory::IndonesianGamelan => {
            TUNING_CATEGORY_LABELS_ZH[4]
        }
        TuningCategory::Experimental | TuningCategory::CustomImported => {
            TUNING_CATEGORY_LABELS_ZH[5]
        }
    }
}

fn build_preset_items(active_id: &str) -> Vec<TuningPresetListItem> {
    builtin_tuning_presets()
        .into_iter()
        .map(|scale| {
            let max_dev = TuningTable128::compute(
                &scale,
                &unbound_daw_core::tuning_system::TuningKeyboardMap::linear_default(),
                ReferencePitchPreset::Standard440,
            )
            .map_or(0.0, |t| t.max_abs_deviation_cents);
            let is_active = scale.id == active_id;
            TuningPresetListItem {
                id: scale.id,
                name_zh: scale.name_zh,
                category_label_zh: category_label_zh(scale.category).to_owned(),
                degree_count: scale.degrees.len(),
                max_deviation_cents: max_dev,
                is_active,
            }
        })
        .collect()
}

fn build_step_rows(scale: &TuningScaleDefinition) -> Vec<ScaleStepRow> {
    scale
        .degrees
        .iter()
        .enumerate()
        .map(|(idx, interval)| {
            let (raw_input, resolved_cents, is_ratio) = match *interval {
                PitchInterval::Cents(cents) => (format!("{cents:.2}"), cents, false),
                PitchInterval::Ratio {
                    numerator,
                    denominator,
                } => {
                    let cents = interval.to_cents(idx).unwrap_or(0.0);
                    (format!("{numerator}/{denominator}"), cents, true)
                }
            };
            let label_zh = scale
                .degree_labels_zh
                .get(idx)
                .cloned()
                .unwrap_or_else(|| format!("音级 {}", idx + 1));
            ScaleStepRow {
                degree_index: idx + 1,
                label_zh,
                raw_input,
                resolved_cents,
                deviation_12tet_cents: deviation_from_nearest_12tet_cents(resolved_cents),
                is_ratio,
            }
        })
        .collect()
}

fn build_wheel_state_from_core(
    core: &TuningSystemState,
    rt: &MicrotonalTuningRtSnapshot,
) -> TuningWheelViewState {
    let ref_hz = core.reference_pitch.freq_hz().unwrap_or(440.0);
    let scale = &core.active_scale;
    let degree_count = scale.degrees.len().max(1);
    let mut degrees = Vec::with_capacity(degree_count);

    for idx in 0..degree_count {
        let cents_in_period = if idx == 0 {
            0.0
        } else {
            scale.degree_cents(idx).unwrap_or(0.0)
        };
        let label_zh = if idx == 0 {
            scale
                .degree_labels_zh
                .last()
                .cloned()
                .unwrap_or_else(|| "主音 1/1".to_owned())
        } else {
            scale
                .degree_labels_zh
                .get(idx - 1)
                .cloned()
                .unwrap_or_else(|| format!("音级 {idx}"))
        };
        let dev = deviation_from_nearest_12tet_cents(cents_in_period);
        let mut is_active = false;
        let mut adaptive_pull_cents = 0.0_f32;
        for v in &rt.beat_monitor.voices {
            if v.active && usize::from(v.midi_key) % degree_count == idx {
                is_active = true;
                adaptive_pull_cents = v.adaptive_offset_cents;
            }
        }
        degrees.push(TuningWheelDegreeNode {
            degree_index: idx,
            label_zh,
            cents_in_period,
            deviation_12tet_cents: dev,
            adaptive_pull_cents,
            is_active,
            is_root: idx == 0,
        });
    }

    let mut chord_links = Vec::new();
    let active_indices: Vec<usize> = degrees
        .iter()
        .filter(|d| d.is_active)
        .map(|d| d.degree_index)
        .collect();
    for i in 0..active_indices.len() {
        for j in (i + 1)..active_indices.len() {
            chord_links.push(ChordPurityLink {
                from_degree: active_indices[i],
                to_degree: active_indices[j],
                beat_freq_hz: rt.beat_monitor.max_beat_freq_hz,
                purity_score: rt.beat_monitor.mean_purity_score,
            });
        }
    }

    TuningWheelViewState {
        scale_name_zh: scale.name_zh.clone(),
        reference_a4_hz: ref_hz,
        period_cents: scale.period_cents,
        degrees,
        chord_links,
        hovered_degree: None,
        selected_degree: Some(0),
        show_12tet_ghost_ticks: true,
        show_adaptive_pull_overlay: core.adaptive_just_enabled,
        mean_purity_score: rt.beat_monitor.mean_purity_score,
        max_beat_freq_hz: rt.beat_monitor.max_beat_freq_hz,
    }
}

fn build_panel_state_from_core(core: &TuningSystemState) -> TuningKeyboardPanelState {
    let ref_hz = core.reference_pitch.freq_hz().unwrap_or(440.0);
    let table = compute_project_tuning_table(core).ok();
    let mpe_range = table.as_ref().map_or(48, recommended_mpe_range_for_table);
    let adaptive_mode_index = if core.adaptive_just_enabled { 1 } else { 0 };
    TuningKeyboardPanelState {
        active_category_index: 0,
        search_query: String::new(),
        presets: build_preset_items(&core.active_scale.id),
        selected_reference_hz: ref_hz,
        adaptive_mode_index,
        adaptive_depth: core.adaptive_just_depth,
        audition_timbre_index: 1,
        mpe_bend_range_semitones: mpe_range,
        mpe_max_error_cents: 0.008,
        step_rows: build_step_rows(&core.active_scale),
        selected_step_index: Some(0),
        status_banner_zh: Some(format!(
            "已加载{}（{} 音级 · A4 = {:.1} Hz）",
            core.active_scale.name_zh,
            core.active_scale.degrees.len(),
            ref_hz
        )),
    }
}

pub struct TuningStudioLockFreeBridge {
    generation: AtomicU64,
    reference_a4_milli_hz: AtomicU32,
    adaptive_mode_index: AtomicU8,
    adaptive_depth_bits: AtomicU32,
    audition_timbre_index: AtomicU8,
    active_voice_count: AtomicU8,
    max_beat_freq_bits: AtomicU32,
    mean_purity_bits: AtomicU32,
    pending_audition_key: AtomicU8,
    pending_release_key: AtomicU8,
    core_state: TuningSystemState,
    wheel_state: TuningWheelViewState,
    panel_state: TuningKeyboardPanelState,
    last_rt_snapshot: MicrotonalTuningRtSnapshot,
}

impl TuningStudioLockFreeBridge {
    #[must_use]
    pub fn new(core_state: TuningSystemState) -> Self {
        let rt_snap = MicrotonalTuningRtSnapshot::default();
        let ref_hz = core_state.reference_pitch.freq_hz().unwrap_or(440.0);
        let wheel_state = build_wheel_state_from_core(&core_state, &rt_snap);
        let panel_state = build_panel_state_from_core(&core_state);
        Self {
            generation: AtomicU64::new(1),
            reference_a4_milli_hz: AtomicU32::new((ref_hz * 1000.0).round() as u32),
            adaptive_mode_index: AtomicU8::new(if core_state.adaptive_just_enabled {
                1
            } else {
                0
            }),
            adaptive_depth_bits: AtomicU32::new(core_state.adaptive_just_depth.to_bits()),
            audition_timbre_index: AtomicU8::new(1),
            active_voice_count: AtomicU8::new(0),
            max_beat_freq_bits: AtomicU32::new(0.0_f32.to_bits()),
            mean_purity_bits: AtomicU32::new(1.0_f32.to_bits()),
            pending_audition_key: AtomicU8::new(NO_PENDING_MIDI_KEY),
            pending_release_key: AtomicU8::new(NO_PENDING_MIDI_KEY),
            core_state,
            wheel_state,
            panel_state,
            last_rt_snapshot: rt_snap,
        }
    }

    #[must_use]
    pub fn showcase() -> Self {
        let mut bridge = Self::new(showcase_tuning_system_state());
        for idx in [0_usize, 4, 7] {
            if let Some(node) = bridge.wheel_state.degrees.get_mut(idx) {
                node.is_active = true;
            }
        }
        bridge.wheel_state.chord_links = vec![
            ChordPurityLink {
                from_degree: 0,
                to_degree: 4,
                beat_freq_hz: 0.08,
                purity_score: 0.96,
            },
            ChordPurityLink {
                from_degree: 0,
                to_degree: 7,
                beat_freq_hz: 0.04,
                purity_score: 0.99,
            },
            ChordPurityLink {
                from_degree: 4,
                to_degree: 7,
                beat_freq_hz: 0.12,
                purity_score: 0.94,
            },
        ];
        bridge.wheel_state.mean_purity_score = 0.96;
        bridge.wheel_state.max_beat_freq_hz = 0.12;
        bridge
    }

    #[must_use]
    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }

    #[must_use]
    pub fn reference_a4_hz(&self) -> f64 {
        f64::from(self.reference_a4_milli_hz.load(Ordering::Relaxed)) / 1000.0
    }

    #[must_use]
    pub fn adaptive_mode_index(&self) -> usize {
        usize::from(self.adaptive_mode_index.load(Ordering::Relaxed))
    }

    #[must_use]
    pub fn adaptive_depth(&self) -> f32 {
        f32::from_bits(self.adaptive_depth_bits.load(Ordering::Relaxed))
    }

    #[must_use]
    pub fn audition_timbre_index(&self) -> usize {
        usize::from(self.audition_timbre_index.load(Ordering::Relaxed))
    }

    #[must_use]
    pub fn active_voice_count(&self) -> u8 {
        self.active_voice_count.load(Ordering::Relaxed)
    }

    #[must_use]
    pub fn mean_purity_score(&self) -> f32 {
        f32::from_bits(self.mean_purity_bits.load(Ordering::Relaxed))
    }

    #[must_use]
    pub fn max_beat_freq_hz(&self) -> f32 {
        f32::from_bits(self.max_beat_freq_bits.load(Ordering::Relaxed))
    }

    #[must_use]
    pub const fn core_state(&self) -> &TuningSystemState {
        &self.core_state
    }

    #[must_use]
    pub const fn wheel_state(&self) -> &TuningWheelViewState {
        &self.wheel_state
    }

    #[must_use]
    pub const fn panel_state(&self) -> &TuningKeyboardPanelState {
        &self.panel_state
    }

    #[must_use]
    pub const fn last_rt_snapshot(&self) -> MicrotonalTuningRtSnapshot {
        self.last_rt_snapshot
    }

    #[must_use]
    pub fn take_pending_audition_key(&self) -> Option<u8> {
        let key = self
            .pending_audition_key
            .swap(NO_PENDING_MIDI_KEY, Ordering::AcqRel);
        if key == NO_PENDING_MIDI_KEY {
            None
        } else {
            Some(key)
        }
    }

    #[must_use]
    pub fn take_pending_release_key(&self) -> Option<u8> {
        let key = self
            .pending_release_key
            .swap(NO_PENDING_MIDI_KEY, Ordering::AcqRel);
        if key == NO_PENDING_MIDI_KEY {
            None
        } else {
            Some(key)
        }
    }

    pub fn apply_core_state(&mut self, state: TuningSystemState) {
        let ref_hz = state.reference_pitch.freq_hz().unwrap_or(440.0);
        self.core_state = state;
        self.wheel_state = build_wheel_state_from_core(&self.core_state, &self.last_rt_snapshot);
        self.panel_state = build_panel_state_from_core(&self.core_state);
        self.reference_a4_milli_hz
            .store((ref_hz * 1000.0).round() as u32, Ordering::Relaxed);
        self.adaptive_mode_index.store(
            if self.core_state.adaptive_just_enabled {
                1
            } else {
                0
            },
            Ordering::Relaxed,
        );
        self.adaptive_depth_bits.store(
            self.core_state.adaptive_just_depth.to_bits(),
            Ordering::Relaxed,
        );
        self.generation.fetch_add(1, Ordering::Release);
    }

    pub fn apply_wheel_action(&mut self, action: TuningWheelAction) -> bool {
        let base_key = self.core_state.keyboard_map.middle_midi_key;
        match action {
            TuningWheelAction::AuditionDegree(deg) => {
                let midi_key = base_key.saturating_add(deg as u8).min(127);
                self.pending_audition_key.store(midi_key, Ordering::Release);
            }
            TuningWheelAction::ReleaseAuditionDegree(deg) => {
                let midi_key = base_key.saturating_add(deg as u8).min(127);
                self.pending_release_key.store(midi_key, Ordering::Release);
            }
            TuningWheelAction::ToggleAdaptivePullOverlay => {
                self.core_state.adaptive_just_enabled = !self.core_state.adaptive_just_enabled;
                self.adaptive_mode_index.store(
                    if self.core_state.adaptive_just_enabled {
                        1
                    } else {
                        0
                    },
                    Ordering::Relaxed,
                );
            }
            TuningWheelAction::SelectDegree(_) | TuningWheelAction::Toggle12TetGhostTicks => {}
        }
        let changed = self.wheel_state.apply_action(action);
        if changed {
            self.generation.fetch_add(1, Ordering::Release);
        }
        changed
    }

    pub fn apply_panel_action(&mut self, action: &TuningKeyboardPanelAction) -> bool {
        self.panel_state.apply_action(action);
        match action {
            TuningKeyboardPanelAction::SelectPreset(preset_id) => {
                if let Some(scale) = find_builtin_tuning_by_id(preset_id) {
                    self.core_state.active_scale = scale;
                    self.wheel_state =
                        build_wheel_state_from_core(&self.core_state, &self.last_rt_snapshot);
                    self.panel_state.step_rows = build_step_rows(&self.core_state.active_scale);
                }
            }
            TuningKeyboardPanelAction::SetReferenceHz(hz) => {
                if let Ok(preset) = ReferencePitchPreset::from_hz(*hz) {
                    self.core_state.reference_pitch = preset;
                    self.core_state.keyboard_map.reference_freq_hz = *hz;
                    self.wheel_state.reference_a4_hz = *hz;
                    self.reference_a4_milli_hz
                        .store((hz * 1000.0).round() as u32, Ordering::Relaxed);
                }
            }
            TuningKeyboardPanelAction::SetAdaptiveMode(mode_idx) => {
                let clamped = (*mode_idx).min(3) as u8;
                self.adaptive_mode_index.store(clamped, Ordering::Relaxed);
                self.core_state.adaptive_just_enabled = clamped > 0;
                self.wheel_state.show_adaptive_pull_overlay = clamped > 0;
            }
            TuningKeyboardPanelAction::SetAdaptiveDepth(depth) => {
                let clamped = if depth.is_finite() {
                    depth.clamp(0.0, 1.0)
                } else {
                    0.0
                };
                self.core_state.adaptive_just_depth = clamped;
                self.adaptive_depth_bits
                    .store(clamped.to_bits(), Ordering::Relaxed);
            }
            TuningKeyboardPanelAction::SetAuditionTimbre(timbre_idx) => {
                self.audition_timbre_index
                    .store((*timbre_idx).min(3) as u8, Ordering::Relaxed);
            }
            TuningKeyboardPanelAction::UpdateScaleStepInput { index, value } => {
                if let Some((cents, _)) = parse_pitch_step_input(value)
                    && let Some(slot) = self.core_state.active_scale.degrees.get_mut(*index)
                {
                    *slot = PitchInterval::Cents(cents);
                    if let Some(last) = self.core_state.active_scale.degrees.last()
                        && let Ok(period) =
                            last.to_cents(self.core_state.active_scale.degrees.len() - 1)
                    {
                        self.core_state.active_scale.period_cents = period;
                    }
                    self.wheel_state =
                        build_wheel_state_from_core(&self.core_state, &self.last_rt_snapshot);
                }
            }
            _ => {}
        }
        self.generation.fetch_add(1, Ordering::Release);
        true
    }

    pub fn ingest_rt_snapshot(&mut self, snapshot: MicrotonalTuningRtSnapshot) {
        self.last_rt_snapshot = snapshot;
        self.active_voice_count
            .store(snapshot.active_voice_count, Ordering::Relaxed);
        self.max_beat_freq_bits.store(
            snapshot.beat_monitor.max_beat_freq_hz.to_bits(),
            Ordering::Relaxed,
        );
        self.mean_purity_bits.store(
            snapshot.beat_monitor.mean_purity_score.to_bits(),
            Ordering::Relaxed,
        );
        self.wheel_state = build_wheel_state_from_core(&self.core_state, &snapshot);
        self.generation.fetch_add(1, Ordering::Release);
    }

    #[must_use]
    pub fn current_freq_table_hz(&self) -> [f64; 128] {
        compute_project_tuning_table(&self.core_state)
            .map(|table| table_to_freq_array(&table))
            .unwrap_or_else(|_| {
                unbound_daw_dsp::microtonal_synth_dsp::standard_12tet_table_hz(440.0)
            })
    }

    pub fn export_scl(&self) -> Result<String, ScalaExchangeError> {
        export_tuning_state_to_scl(&self.core_state)
    }

    pub fn import_scl(
        &mut self,
        id: &str,
        name_zh: &str,
        scl_text: &str,
    ) -> Result<TuningTable128, ScalaExchangeError> {
        let table = import_scl_into_state(&mut self.core_state, id, name_zh, scl_text)?;
        self.wheel_state = build_wheel_state_from_core(&self.core_state, &self.last_rt_snapshot);
        self.panel_state = build_panel_state_from_core(&self.core_state);
        self.generation.fetch_add(1, Ordering::Release);
        Ok(table)
    }

    pub fn export_kbm(&self) -> Result<String, ScalaExchangeError> {
        export_tuning_state_to_kbm(&self.core_state)
    }

    pub fn import_kbm(&mut self, kbm_text: &str) -> Result<TuningTable128, ScalaExchangeError> {
        let table = import_kbm_into_state(&mut self.core_state, kbm_text)?;
        self.wheel_state = build_wheel_state_from_core(&self.core_state, &self.last_rt_snapshot);
        self.panel_state = build_panel_state_from_core(&self.core_state);
        self.generation.fetch_add(1, Ordering::Release);
        Ok(table)
    }

    pub fn export_mts_bulk_sysex(&self, name_ascii: &str) -> Result<Vec<u8>, ScalaExchangeError> {
        let table = compute_project_tuning_table(&self.core_state).map_err(|err| {
            ScalaExchangeError::InvalidScale {
                message: err.to_string(),
            }
        })?;
        export_tuning_table_to_mts_bulk_sysex(&table, 0, 0, name_ascii)
    }
}
