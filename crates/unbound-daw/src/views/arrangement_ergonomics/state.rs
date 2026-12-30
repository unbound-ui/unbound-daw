use std::collections::{BTreeMap, BTreeSet};

use unbound_daw_core::arrangement_ergonomics::{
    ArrangementHistory, ArrangerChainPlan, ArrangerFlattenReport, AudioCrossfadeZone,
    AutoCrossfadeConfig, ClickFreeVerificationReport, CrossfadeCurveKind,
    MAX_ARRANGER_REPEAT_COUNT, MIN_ARRANGER_REPEAT_COUNT, RippleEditConfig, RippleEditMode,
    RippleImpactPreview, RippleOperation, apply_auto_crossfades_to_project,
    apply_micro_crossfade_at_abutments, apply_ripple_operation, detect_project_crossfades,
    flatten_arranger_chain, preview_ripple_operation, redo_arrangement, undo_arrangement,
    verify_crossfade_click_free,
};
use unbound_daw_core::arranger_track::{
    ArrangerSection, ArrangerSectionKind, ArrangerTrackDocument, load_arranger_track,
    store_arranger_track,
};
use unbound_daw_core::audio_clip::{AudioAssetRef, AudioClip, AudioFadeCurve};
use unbound_daw_core::automation::{
    AutomationCurve, AutomationLane, AutomationPoint, AutomationTarget,
};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::{
    GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, Project, Track,
};
use unbound_daw_core::patch::{FiniteF64, NodeKindId, NonEmptyString, PatchGraph, PatchNode};
use unbound_daw_core::tempo_map::{TempoCurve, TempoMap, TempoPoint, TimeSignaturePoint};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, PPQ, Tick, TickDuration, TimeSignature, Timebase,
};
use unbound_ui::theme::ThemeKind;

use super::copy::{
    COPY_STATUS_AUTO_FADE_DONE, COPY_STATUS_FLATTEN_DONE, COPY_STATUS_MICRO_FADE_DONE,
    COPY_STATUS_READY, COPY_STATUS_REDO_DONE, COPY_STATUS_RIPPLE_DONE, COPY_STATUS_UNDO_DONE,
};
use super::types::{ArrangementErgonomicsAction, ArrangementErgonomicsTab};

pub const DEMO_BAR_TICKS: u64 = PPQ * 4;

#[derive(Debug, Clone)]
pub struct ArrangementErgonomicsViewState {
    pub theme: ThemeKind,
    pub active_tab: ArrangementErgonomicsTab,
    pub ripple_config: RippleEditConfig,
    pub crossfade_config: AutoCrossfadeConfig,
    pub crossfade_center_bias: f64,
    pub selected_track_id: TrackId,
    pub detected_crossfades: Vec<AudioCrossfadeZone>,
    pub last_click_report: Option<ClickFreeVerificationReport>,
    pub chain_plan: ArrangerChainPlan,
    pub history: ArrangementHistory,
    pub last_preview: Option<RippleImpactPreview>,
    pub last_flatten_report: Option<ArrangerFlattenReport>,
    pub status_message: String,
}

impl ArrangementErgonomicsViewState {
    pub fn refresh_derived(&mut self, project: &Project) {
        let op = RippleOperation::InsertGap {
            track_id: self.selected_track_id,
            at_tick: Tick::new(DEMO_BAR_TICKS * 4),
            duration_ticks: TickDuration::new(DEMO_BAR_TICKS * 2).expect("gap dur"),
        };
        self.last_preview = preview_ripple_operation(project, &self.ripple_config, &op).ok();

        let mut zones =
            detect_project_crossfades(project, &self.crossfade_config).unwrap_or_default();
        for zone in &mut zones {
            zone.curve = self.crossfade_config.default_curve;
            zone.center_bias = self.crossfade_center_bias;
        }
        self.last_click_report = zones.first().map(|z| {
            verify_crossfade_click_free(z, 48_000, project.timebase.bpm_milli().get(), 440.0)
        });
        self.detected_crossfades = zones;
    }

    pub fn apply_action(&mut self, project: &mut Project, action: ArrangementErgonomicsAction) {
        match action {
            ArrangementErgonomicsAction::SelectTab(tab) => {
                self.active_tab = tab;
            }
            ArrangementErgonomicsAction::SetTheme(theme) => {
                self.theme = theme;
            }
            ArrangementErgonomicsAction::SetRippleMode(mode) => {
                self.ripple_config.mode = mode;
                self.refresh_derived(project);
            }
            ArrangementErgonomicsAction::ToggleTrackLock(track_id) => {
                if self.ripple_config.locked_tracks.contains(&track_id) {
                    self.ripple_config.locked_tracks.remove(&track_id);
                } else if track_id != self.selected_track_id {
                    self.ripple_config.locked_tracks.insert(track_id);
                }
                self.refresh_derived(project);
            }
            ArrangementErgonomicsAction::ApplyRippleInsertTwoBars => {
                let op = RippleOperation::InsertGap {
                    track_id: self.selected_track_id,
                    at_tick: Tick::new(DEMO_BAR_TICKS * 4),
                    duration_ticks: TickDuration::new(DEMO_BAR_TICKS * 2).expect("dur"),
                };
                if apply_ripple_operation(
                    project,
                    &self.ripple_config,
                    &op,
                    Some(&mut self.history),
                )
                .is_ok()
                {
                    self.status_message = COPY_STATUS_RIPPLE_DONE.to_string();
                }
                self.refresh_derived(project);
            }
            ArrangementErgonomicsAction::ApplyRippleDeleteTwoBars => {
                let op = RippleOperation::DeleteRange {
                    track_id: self.selected_track_id,
                    start_tick: Tick::new(DEMO_BAR_TICKS * 4),
                    duration_ticks: TickDuration::new(DEMO_BAR_TICKS * 2).expect("dur"),
                };
                if apply_ripple_operation(
                    project,
                    &self.ripple_config,
                    &op,
                    Some(&mut self.history),
                )
                .is_ok()
                {
                    self.status_message = COPY_STATUS_RIPPLE_DONE.to_string();
                }
                self.refresh_derived(project);
            }
            ArrangementErgonomicsAction::SetCrossfadeCurve(curve) => {
                self.crossfade_config.default_curve = curve;
                self.refresh_derived(project);
            }
            ArrangementErgonomicsAction::SetCrossfadeCenterBias(bias) => {
                self.crossfade_center_bias = bias.clamp(-0.6, 0.6);
                self.refresh_derived(project);
            }
            ArrangementErgonomicsAction::ApplyAutoCrossfades => {
                if apply_auto_crossfades_to_project(
                    project,
                    &self.crossfade_config,
                    Some(&mut self.history),
                )
                .is_ok()
                {
                    self.status_message = COPY_STATUS_AUTO_FADE_DONE.to_string();
                }
                self.refresh_derived(project);
            }
            ArrangementErgonomicsAction::ApplyMicroCrossfades => {
                if apply_micro_crossfade_at_abutments(
                    project,
                    self.selected_track_id,
                    &self.crossfade_config,
                    Some(&mut self.history),
                )
                .is_ok()
                {
                    self.status_message = COPY_STATUS_MICRO_FADE_DONE.to_string();
                }
                self.refresh_derived(project);
            }
            ArrangementErgonomicsAction::MoveChainEntryUp(entry_id) => {
                if let Some(idx) = self
                    .chain_plan
                    .entries
                    .iter()
                    .position(|e| e.id == entry_id)
                    && idx > 0
                {
                    let _ = self.chain_plan.move_entry(entry_id, idx - 1);
                }
            }
            ArrangementErgonomicsAction::MoveChainEntryDown(entry_id) => {
                if let Some(idx) = self
                    .chain_plan
                    .entries
                    .iter()
                    .position(|e| e.id == entry_id)
                    && idx + 1 < self.chain_plan.entries.len()
                {
                    let _ = self.chain_plan.move_entry(entry_id, idx + 1);
                }
            }
            ArrangementErgonomicsAction::IncrementChainRepeat(entry_id) => {
                if let Some(entry) = self.chain_plan.entries.iter().find(|e| e.id == entry_id) {
                    let next = entry
                        .repeat_count
                        .saturating_add(1)
                        .min(MAX_ARRANGER_REPEAT_COUNT);
                    let _ = self.chain_plan.set_repeat_count(entry_id, next);
                }
            }
            ArrangementErgonomicsAction::DecrementChainRepeat(entry_id) => {
                if let Some(entry) = self.chain_plan.entries.iter().find(|e| e.id == entry_id) {
                    let next = entry
                        .repeat_count
                        .saturating_sub(1)
                        .max(MIN_ARRANGER_REPEAT_COUNT);
                    let _ = self.chain_plan.set_repeat_count(entry_id, next);
                }
            }
            ArrangementErgonomicsAction::ToggleChainMute(entry_id) => {
                let _ = self.chain_plan.toggle_mute(entry_id);
            }
            ArrangementErgonomicsAction::FlattenArrangerChain => {
                if let Ok(report) =
                    flatten_arranger_chain(project, &self.chain_plan, Some(&mut self.history))
                {
                    self.last_flatten_report = Some(report);
                    self.status_message = COPY_STATUS_FLATTEN_DONE.to_string();
                }
                self.refresh_derived(project);
            }
            ArrangementErgonomicsAction::Undo => {
                if undo_arrangement(project, &mut self.history).unwrap_or(false) {
                    self.status_message = COPY_STATUS_UNDO_DONE.to_string();
                    self.refresh_derived(project);
                }
            }
            ArrangementErgonomicsAction::Redo => {
                if redo_arrangement(project, &mut self.history).unwrap_or(false) {
                    self.status_message = COPY_STATUS_REDO_DONE.to_string();
                    self.refresh_derived(project);
                }
            }
        }
    }
}

pub fn sample_demo_workspace(theme: ThemeKind) -> (Project, ArrangementErgonomicsViewState) {
    let timebase = Timebase::new(
        BpmMilli::new(122_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    let mut project = Project::new(
        NonEmptyString::new("夏夜巡航·母带编排工程").expect("project name"),
        timebase,
    );

    let asset_id = project.id_allocator.allocate_audio_asset().expect("asset");
    project.audio_assets.insert(
        asset_id,
        AudioAssetRef {
            id: asset_id,
            name: NonEmptyString::new("主唱人声干声").expect("asset name"),
            relative_path: "audio/lead_vocal.wav".to_string(),
            sample_rate_hz: 48_000,
            channels: 2,
            frame_count: 48_000 * 180,
            content_fnv1a_64: 0x51A2_9001,
            extra_fields: BTreeMap::new(),
        },
    );

    let track_names = ["主唱人声", "原声吉他", "电贝斯低音", "鼓组律动"];
    let mut track_ids = Vec::new();
    for (idx, name) in track_names.into_iter().enumerate() {
        let tid = project.id_allocator.allocate_track().expect("track");
        track_ids.push(tid);
        let out_id = project.id_allocator.allocate_patch_node().expect("node");
        let output = PatchNode {
            id: out_id,
            kind: NodeKindId::new("core.output").expect("kind"),
            bypass: false,
            params: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        };

        let mut clips = BTreeMap::new();
        for (c_idx, start_bar) in [0u64, 4, 8, 12].into_iter().enumerate() {
            let cid = project.id_allocator.allocate_clip().expect("clip");
            let nid = project.id_allocator.allocate_note().expect("note");
            let mut notes = BTreeMap::new();
            notes.insert(
                nid,
                MidiNote {
                    id: nid,
                    start_offset: Tick::ZERO,
                    duration: TickDuration::new(PPQ * 4).expect("ndur"),
                    pitch: MidiPitch::new(56 + (idx as u8) * 5).expect("pitch"),
                    velocity: MidiVelocity::new(104).expect("vel"),
                    extra_fields: BTreeMap::new(),
                },
            );
            clips.insert(
                cid,
                MidiClip {
                    id: cid,
                    name: NonEmptyString::new(format!("{name}段{}", c_idx + 1)).expect("cname"),
                    start: Tick::new(start_bar * DEMO_BAR_TICKS),
                    duration: TickDuration::new(DEMO_BAR_TICKS * 3).expect("cdur"),
                    notes,
                    extra_fields: BTreeMap::new(),
                },
            );
        }

        let mut audio_clips = BTreeMap::new();
        if idx <= 1 {
            let ac1 = project.id_allocator.allocate_audio_clip().expect("ac1");
            let ac2 = project.id_allocator.allocate_audio_clip().expect("ac2");
            audio_clips.insert(
                ac1,
                AudioClip {
                    id: ac1,
                    asset_id,
                    name: NonEmptyString::new(format!("{name}主干甲")).expect("ac1"),
                    start: Tick::new(DEMO_BAR_TICKS * 2),
                    duration: TickDuration::new(DEMO_BAR_TICKS * 3).expect("d1"),
                    source_offset_frames: 0,
                    gain_db: GainDb::new(0.0).expect("g"),
                    fade_in_ticks: 0,
                    fade_out_ticks: PPQ * 3,
                    fade_curve: AudioFadeCurve::EqualPower,
                    muted: false,
                    stretch_mode: Default::default(),
                    stretch_ratio_milli: Default::default(),
                    source_bpm_milli: None,
                    extra_fields: BTreeMap::new(),
                },
            );
            audio_clips.insert(
                ac2,
                AudioClip {
                    id: ac2,
                    asset_id,
                    name: NonEmptyString::new(format!("{name}主干乙")).expect("ac2"),
                    start: Tick::new(DEMO_BAR_TICKS * 4 + PPQ),
                    duration: TickDuration::new(DEMO_BAR_TICKS * 3).expect("d2"),
                    source_offset_frames: 48_000 * 6,
                    gain_db: GainDb::new(0.0).expect("g"),
                    fade_in_ticks: PPQ * 3,
                    fade_out_ticks: 0,
                    fade_curve: AudioFadeCurve::EqualPower,
                    muted: false,
                    stretch_mode: Default::default(),
                    stretch_ratio_milli: Default::default(),
                    source_bpm_milli: None,
                    extra_fields: BTreeMap::new(),
                },
            );
        }

        project.tracks.insert(
            tid,
            Track {
                id: tid,
                name: NonEmptyString::new(name).expect("tname"),
                mute: false,
                solo: false,
                gain_db: GainDb::new(0.0).expect("g"),
                pan: Pan::new(0.0).expect("p"),
                color_index: (idx * 2) as u8,
                output_target: Default::default(),
                sends: BTreeMap::new(),
                record_arm: Default::default(),
                patch: PatchGraph::new(output),
                clips,
                audio_clips,
                freeze_state: Default::default(),
                extra_fields: BTreeMap::new(),
            },
        );

        let lane_id = project
            .id_allocator
            .allocate_automation_lane()
            .expect("lane");
        let mut points = BTreeMap::new();
        for (p_idx, bar) in [0u64, 4, 8, 12].into_iter().enumerate() {
            let pid = project
                .id_allocator
                .allocate_automation_point()
                .expect("pt");
            points.insert(
                pid,
                AutomationPoint {
                    id: pid,
                    tick: Tick::new(bar * DEMO_BAR_TICKS),
                    value: FiniteF64::new(-4.0 + (p_idx as f64) * 1.5).expect("val"),
                    curve: AutomationCurve::Linear,
                    extra_fields: BTreeMap::new(),
                },
            );
        }
        project.automation_lanes.insert(
            lane_id,
            AutomationLane {
                id: lane_id,
                target: AutomationTarget::TrackGainDb { track_id: tid },
                enabled: true,
                points,
                extra_fields: BTreeMap::new(),
            },
        );
    }

    project.tempo_map = Some(TempoMap {
        tempo_points: vec![
            TempoPoint {
                tick: Tick::ZERO,
                bpm_milli: BpmMilli::new(122_000).expect("bpm"),
                curve: TempoCurve::Step,
            },
            TempoPoint {
                tick: Tick::new(DEMO_BAR_TICKS * 8),
                bpm_milli: BpmMilli::new(126_000).expect("bpm"),
                curve: TempoCurve::Step,
            },
        ],
        time_signature_points: vec![TimeSignaturePoint {
            tick: Tick::ZERO,
            time_signature: TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
        }],
    });

    let mut doc = ArrangerTrackDocument::new();
    let section_specs = [
        ("前奏", ArrangerSectionKind::Intro, 0u64, 4u64),
        ("主歌甲", ArrangerSectionKind::Verse, 4, 4),
        ("副歌", ArrangerSectionKind::Chorus, 8, 4),
        ("主歌乙", ArrangerSectionKind::Verse, 12, 4),
        ("尾奏", ArrangerSectionKind::Outro, 16, 4),
    ];
    for (name, kind, start_bar, dur_bars) in section_specs {
        let sid = doc.allocate_section_id().expect("sid");
        doc.sections.push(ArrangerSection {
            id: sid,
            name: NonEmptyString::new(name).expect("sname"),
            kind,
            start_tick: Tick::new(start_bar * DEMO_BAR_TICKS),
            duration_ticks: TickDuration::new(dur_bars * DEMO_BAR_TICKS).expect("sdur"),
            color_index: kind.default_color_index(),
            extra_fields: BTreeMap::new(),
        });
    }
    store_arranger_track(&mut project, &doc).expect("store arranger");

    let loaded_doc = load_arranger_track(&project).expect("loaded doc");
    let mut plan = ArrangerChainPlan::new();
    let _ = plan.append_section(loaded_doc.sections[0].id, 1);
    let _ = plan.append_section(loaded_doc.sections[1].id, 1);
    let _ = plan.append_section(loaded_doc.sections[2].id, 1);
    let _ = plan.append_section(loaded_doc.sections[3].id, 1);
    let _ = plan.append_section(loaded_doc.sections[2].id, 2);
    let _ = plan.append_section(loaded_doc.sections[4].id, 1);

    let mut locked = BTreeSet::new();
    locked.insert(track_ids[3]);

    let mut state = ArrangementErgonomicsViewState {
        theme,
        active_tab: ArrangementErgonomicsTab::RippleEdit,
        ripple_config: RippleEditConfig {
            mode: RippleEditMode::AllTracks,
            locked_tracks: locked,
            sync_automation: true,
            sync_tempo_map: true,
            sync_arranger_sections: true,
        },
        crossfade_config: AutoCrossfadeConfig {
            enabled: true,
            default_curve: CrossfadeCurveKind::EqualPower,
            default_micro_fade_ms: 10.0,
            min_overlap_ms: 1.0,
            default_tension: 0.0,
        },
        crossfade_center_bias: 0.0,
        selected_track_id: track_ids[0],
        detected_crossfades: Vec::new(),
        last_click_report: None,
        chain_plan: plan,
        history: ArrangementHistory::new(),
        last_preview: None,
        last_flatten_report: None,
        status_message: COPY_STATUS_READY.to_string(),
    };
    state.refresh_derived(&project);
    (project, state)
}
