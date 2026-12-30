use std::collections::{BTreeMap, BTreeSet};

use unbound_daw_core::id::{BusId, TrackId};
use unbound_daw_core::midi_record::TrackRecordArm;
use unbound_daw_core::mix_ergonomics::{
    LinkAttributes, MixErgonomicsCommand, MixErgonomicsError, MixErgonomicsHistory,
    ProjectMixErgonomicsState, RecallScope, apply_mix_ergonomics_command, redo_mix_ergonomics,
    undo_mix_ergonomics,
};
use unbound_daw_core::model::{BusKind, BusTarget, GainDb, MixerBus, Pan, Project, SendTap, Track};
use unbound_daw_core::patch::{FiniteF64, NodeKindId, NonEmptyString, PatchGraph, PatchNode};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use crate::views::mix_ergonomics::copy::{
    COPY_NOTICE_CLUTCH_OFF, COPY_NOTICE_CLUTCH_ON, COPY_NOTICE_GROUP_CREATED,
    COPY_NOTICE_MUTE_CLEARED, COPY_NOTICE_MUTE_RESTORED, COPY_NOTICE_READY, COPY_NOTICE_REDONE,
    COPY_NOTICE_REORDERED, COPY_NOTICE_ROUTED, COPY_NOTICE_SEND_ADDED,
    COPY_NOTICE_SNAPSHOT_CAPTURED, COPY_NOTICE_SNAPSHOT_RECALLED, COPY_NOTICE_SOLO_CLEARED,
    COPY_NOTICE_SOLO_RESTORED, COPY_NOTICE_UNDONE, snapshot_slot_short_label,
};
use crate::views::mix_ergonomics::types::MixErgonomicsAction;
use crate::views::mix_ergonomics::types::MixErgonomicsTheme;

#[derive(Debug, Clone)]
pub struct MixErgonomicsViewState {
    pub project: Project,
    pub core: ProjectMixErgonomicsState,
    pub history: MixErgonomicsHistory,
    pub selected_tracks: BTreeSet<TrackId>,
    pub hovered_track: Option<TrackId>,
    pub drag_reorder_source: Option<TrackId>,
    pub drag_reorder_target_index: Option<usize>,
    pub primary_group_bus: Option<BusId>,
    pub primary_return_bus: Option<BusId>,
    pub theme: MixErgonomicsTheme,
    pub status_notice: String,
    pub track_meter_levels_db: BTreeMap<TrackId, f32>,
}

fn make_pass_graph(project: &mut Project) -> Result<PatchGraph, MixErgonomicsError> {
    let node_id = project.id_allocator.allocate_patch_node()?;
    Ok(PatchGraph::new(PatchNode {
        id: node_id,
        kind: NodeKindId::new("audio.pass")?,
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    }))
}

impl MixErgonomicsViewState {
    pub fn demo_studio_session(theme: MixErgonomicsTheme) -> Self {
        let timebase = Timebase::new(
            BpmMilli::new(124_000).unwrap_or_else(|_| unreachable!()),
            TimeSignature::new(4, BeatUnit::Quarter).unwrap_or_else(|_| unreachable!()),
        );
        let mut project = Project::new(
            NonEmptyString::new("商业流行缩混工程").unwrap_or_else(|_| unreachable!()),
            timebase,
        );

        let drum_bus = project
            .id_allocator
            .allocate_bus()
            .unwrap_or_else(|_| unreachable!());
        let drum_fx = make_pass_graph(&mut project).unwrap_or_else(|_| unreachable!());
        project.buses.insert(
            drum_bus,
            MixerBus {
                id: drum_bus,
                name: NonEmptyString::new("鼓组总线").unwrap_or_else(|_| unreachable!()),
                kind: BusKind::Group,
                mute: false,
                solo: false,
                gain_db: GainDb::new(-1.5).unwrap_or_else(|_| unreachable!()),
                pan: Pan::new(0.0).unwrap_or_else(|_| unreachable!()),
                output_target: BusTarget::Master,
                fx_chain: drum_fx,
                extra_fields: BTreeMap::new(),
            },
        );

        let vocal_bus = project
            .id_allocator
            .allocate_bus()
            .unwrap_or_else(|_| unreachable!());
        let vocal_fx = make_pass_graph(&mut project).unwrap_or_else(|_| unreachable!());
        project.buses.insert(
            vocal_bus,
            MixerBus {
                id: vocal_bus,
                name: NonEmptyString::new("人声总线").unwrap_or_else(|_| unreachable!()),
                kind: BusKind::Group,
                mute: false,
                solo: false,
                gain_db: GainDb::new(0.0).unwrap_or_else(|_| unreachable!()),
                pan: Pan::new(0.0).unwrap_or_else(|_| unreachable!()),
                output_target: BusTarget::Master,
                fx_chain: vocal_fx,
                extra_fields: BTreeMap::new(),
            },
        );

        let reverb_bus = project
            .id_allocator
            .allocate_bus()
            .unwrap_or_else(|_| unreachable!());
        let reverb_fx = make_pass_graph(&mut project).unwrap_or_else(|_| unreachable!());
        project.buses.insert(
            reverb_bus,
            MixerBus {
                id: reverb_bus,
                name: NonEmptyString::new("板式混响").unwrap_or_else(|_| unreachable!()),
                kind: BusKind::Return,
                mute: false,
                solo: false,
                gain_db: GainDb::new(-6.0).unwrap_or_else(|_| unreachable!()),
                pan: Pan::new(0.0).unwrap_or_else(|_| unreachable!()),
                output_target: BusTarget::Master,
                fx_chain: reverb_fx,
                extra_fields: BTreeMap::new(),
            },
        );

        let track_specs: [(&str, f64, f64, bool, bool, BusTarget, f32); 8] = [
            (
                "底鼓",
                -2.4,
                0.0,
                false,
                false,
                BusTarget::Bus(drum_bus),
                -7.2,
            ),
            (
                "军鼓",
                -4.1,
                -0.08,
                false,
                false,
                BusTarget::Bus(drum_bus),
                -9.5,
            ),
            (
                "吊镲",
                -7.8,
                0.25,
                false,
                false,
                BusTarget::Bus(drum_bus),
                -14.0,
            ),
            ("贝斯", -3.2, 0.0, false, false, BusTarget::Master, -8.4),
            (
                "主唱",
                0.6,
                0.0,
                false,
                true,
                BusTarget::Bus(vocal_bus),
                -5.8,
            ),
            (
                "和声左",
                -5.5,
                -0.58,
                false,
                false,
                BusTarget::Bus(vocal_bus),
                -11.2,
            ),
            (
                "和声右",
                -5.5,
                0.58,
                false,
                false,
                BusTarget::Bus(vocal_bus),
                -11.4,
            ),
            (
                "合成垫音",
                -9.2,
                0.12,
                true,
                false,
                BusTarget::Master,
                -18.5,
            ),
        ];

        let mut track_ids = Vec::with_capacity(track_specs.len());
        let mut track_meter_levels_db = BTreeMap::new();
        for (idx, (name, gain, pan, mute, solo, target, meter_db)) in
            track_specs.into_iter().enumerate()
        {
            let tid = project
                .id_allocator
                .allocate_track()
                .unwrap_or_else(|_| unreachable!());
            let patch = make_pass_graph(&mut project).unwrap_or_else(|_| unreachable!());
            project.tracks.insert(
                tid,
                Track {
                    id: tid,
                    name: NonEmptyString::new(name).unwrap_or_else(|_| unreachable!()),
                    mute,
                    solo,
                    gain_db: GainDb::new(gain).unwrap_or_else(|_| unreachable!()),
                    pan: Pan::new(pan).unwrap_or_else(|_| unreachable!()),
                    color_index: (idx % 12) as u8,
                    output_target: target,
                    sends: BTreeMap::new(),
                    record_arm: TrackRecordArm::default(),
                    patch,
                    clips: BTreeMap::new(),
                    audio_clips: BTreeMap::new(),
                    freeze_state: Default::default(),
                    extra_fields: BTreeMap::new(),
                },
            );
            track_meter_levels_db.insert(tid, meter_db);
            track_ids.push(tid);
        }

        let mut core = ProjectMixErgonomicsState::new_for_project(&project);

        let drum_members: BTreeSet<TrackId> = track_ids[0..3].iter().copied().collect();
        let _ = apply_mix_ergonomics_command(
            &mut project,
            &mut core,
            MixErgonomicsCommand::CreateLinkGroup {
                name: NonEmptyString::new("鼓组联组").unwrap_or_else(|_| unreachable!()),
                color_index: 1,
                temporary: false,
                attributes: LinkAttributes::all_mix(),
                members: drum_members,
            },
            None,
        );

        let vocal_members: BTreeSet<TrackId> = track_ids[4..7].iter().copied().collect();
        let _ = apply_mix_ergonomics_command(
            &mut project,
            &mut core,
            MixErgonomicsCommand::CreateLinkGroup {
                name: NonEmptyString::new("人声和声联组").unwrap_or_else(|_| unreachable!()),
                color_index: 7,
                temporary: false,
                attributes: LinkAttributes::mirrored_stereo_pair(),
                members: vocal_members,
            },
            None,
        );

        let _ = apply_mix_ergonomics_command(
            &mut project,
            &mut core,
            MixErgonomicsCommand::BatchAddOrUpdateSend {
                track_ids: vec![track_ids[4], track_ids[5], track_ids[6]],
                target_bus: reverb_bus,
                gain_db: GainDb::new(-10.5).unwrap_or_else(|_| unreachable!()),
                tap: SendTap::PostFader,
            },
            None,
        );

        let _ = apply_mix_ergonomics_command(
            &mut project,
            &mut core,
            MixErgonomicsCommand::CaptureSnapshot {
                slot: 0,
                label: NonEmptyString::new("初始平衡").unwrap_or_else(|_| unreachable!()),
                reference_lufs: Some(FiniteF64::new(-14.2).unwrap_or_else(|_| unreachable!())),
            },
            None,
        );
        let _ = apply_mix_ergonomics_command(
            &mut project,
            &mut core,
            MixErgonomicsCommand::CaptureSnapshot {
                slot: 1,
                label: NonEmptyString::new("人声突出").unwrap_or_else(|_| unreachable!()),
                reference_lufs: Some(FiniteF64::new(-12.8).unwrap_or_else(|_| unreachable!())),
            },
            None,
        );
        let _ = apply_mix_ergonomics_command(
            &mut project,
            &mut core,
            MixErgonomicsCommand::CaptureSnapshot {
                slot: 2,
                label: NonEmptyString::new("鼓组紧凑").unwrap_or_else(|_| unreachable!()),
                reference_lufs: Some(FiniteF64::new(-13.6).unwrap_or_else(|_| unreachable!())),
            },
            None,
        );
        let _ = apply_mix_ergonomics_command(
            &mut project,
            &mut core,
            MixErgonomicsCommand::CaptureSnapshot {
                slot: 3,
                label: NonEmptyString::new("宽广氛围").unwrap_or_else(|_| unreachable!()),
                reference_lufs: Some(FiniteF64::new(-15.0).unwrap_or_else(|_| unreachable!())),
            },
            None,
        );
        let _ = apply_mix_ergonomics_command(
            &mut project,
            &mut core,
            MixErgonomicsCommand::RecallSnapshot {
                slot: 0,
                scope: RecallScope::All,
            },
            None,
        );
        core.previous_snapshot_slot = Some(1);
        core.last_compensation_db = 1.4;

        let mut selected_tracks = BTreeSet::new();
        selected_tracks.insert(track_ids[0]);
        selected_tracks.insert(track_ids[1]);
        selected_tracks.insert(track_ids[2]);

        Self {
            project,
            core,
            history: MixErgonomicsHistory::new(),
            selected_tracks,
            hovered_track: Some(track_ids[0]),
            drag_reorder_source: Some(track_ids[3]),
            drag_reorder_target_index: Some(6),
            primary_group_bus: Some(drum_bus),
            primary_return_bus: Some(reverb_bus),
            theme,
            status_notice: COPY_NOTICE_READY.to_string(),
            track_meter_levels_db,
        }
    }

    pub fn active_solo_count(&self) -> usize {
        let t = self.project.tracks.values().filter(|tr| tr.solo).count();
        let b = self.project.buses.values().filter(|bus| bus.solo).count();
        t + b
    }

    pub fn active_mute_count(&self) -> usize {
        let t = self.project.tracks.values().filter(|tr| tr.mute).count();
        let b = self.project.buses.values().filter(|bus| bus.mute).count();
        t + b
    }

    pub fn apply_action(&mut self, action: MixErgonomicsAction) -> Result<(), MixErgonomicsError> {
        match action {
            MixErgonomicsAction::RecallSnapshotSlot(slot) => {
                let scope = self.core.recall_scope.clone();
                apply_mix_ergonomics_command(
                    &mut self.project,
                    &mut self.core,
                    MixErgonomicsCommand::RecallSnapshot { slot, scope },
                    Some(&mut self.history),
                )?;
                self.status_notice = COPY_NOTICE_SNAPSHOT_RECALLED.to_string();
            }
            MixErgonomicsAction::CaptureActiveSnapshot => {
                let slot = self.core.active_snapshot_slot.unwrap_or(0);
                let label = NonEmptyString::new(snapshot_slot_short_label(slot))?;
                let prev_lufs = self
                    .core
                    .snapshots
                    .get(&slot)
                    .and_then(|snap| snap.reference_lufs);
                apply_mix_ergonomics_command(
                    &mut self.project,
                    &mut self.core,
                    MixErgonomicsCommand::CaptureSnapshot {
                        slot,
                        label,
                        reference_lufs: prev_lufs,
                    },
                    Some(&mut self.history),
                )?;
                self.status_notice = COPY_NOTICE_SNAPSHOT_CAPTURED.to_string();
            }
            MixErgonomicsAction::ToggleAbSnapshot => {
                apply_mix_ergonomics_command(
                    &mut self.project,
                    &mut self.core,
                    MixErgonomicsCommand::ToggleAbSnapshot,
                    Some(&mut self.history),
                )?;
                self.status_notice = COPY_NOTICE_SNAPSHOT_RECALLED.to_string();
            }
            MixErgonomicsAction::ToggleLoudnessMatch => {
                let next = !self.core.loudness_match_enabled;
                apply_mix_ergonomics_command(
                    &mut self.project,
                    &mut self.core,
                    MixErgonomicsCommand::SetLoudnessMatchEnabled { enabled: next },
                    None,
                )?;
            }
            MixErgonomicsAction::CycleRecallScope => {
                let selected = self.selected_tracks.clone();
                self.core.recall_scope = match self.core.recall_scope {
                    RecallScope::All => RecallScope::LevelsAndPan,
                    RecallScope::LevelsAndPan => RecallScope::SendsOnly,
                    RecallScope::SendsOnly => RecallScope::SelectedTracksOnly(selected),
                    RecallScope::SelectedTracksOnly(_) => RecallScope::All,
                };
            }
            MixErgonomicsAction::ToggleClutch => {
                let next = !self.core.clutch_active;
                apply_mix_ergonomics_command(
                    &mut self.project,
                    &mut self.core,
                    MixErgonomicsCommand::SetClutchActive { active: next },
                    None,
                )?;
                self.status_notice = if next {
                    COPY_NOTICE_CLUTCH_ON.to_string()
                } else {
                    COPY_NOTICE_CLUTCH_OFF.to_string()
                };
            }
            MixErgonomicsAction::HoverTrack(track_id) => {
                self.hovered_track = track_id;
            }
            MixErgonomicsAction::ToggleSelectTrack(track_id) => {
                if !self.selected_tracks.remove(&track_id) {
                    self.selected_tracks.insert(track_id);
                }
            }
            MixErgonomicsAction::AdjustLinkedFader { track_id, delta_db } => {
                apply_mix_ergonomics_command(
                    &mut self.project,
                    &mut self.core,
                    MixErgonomicsCommand::ApplyLinkedFaderDelta {
                        anchor_track_id: track_id,
                        delta_db,
                    },
                    Some(&mut self.history),
                )?;
            }
            MixErgonomicsAction::PreviewReorder {
                track_id,
                target_index,
            } => {
                self.drag_reorder_source = Some(track_id);
                self.drag_reorder_target_index = Some(target_index);
            }
            MixErgonomicsAction::CommitReorder {
                track_id,
                target_index,
            } => {
                apply_mix_ergonomics_command(
                    &mut self.project,
                    &mut self.core,
                    MixErgonomicsCommand::ReorderChannelStrip {
                        track_id,
                        target_index,
                    },
                    Some(&mut self.history),
                )?;
                self.drag_reorder_source = None;
                self.drag_reorder_target_index = None;
                self.status_notice = COPY_NOTICE_REORDERED.to_string();
            }
            MixErgonomicsAction::BatchAssignOutput(target) => {
                let track_ids: Vec<TrackId> = self.selected_tracks.iter().copied().collect();
                apply_mix_ergonomics_command(
                    &mut self.project,
                    &mut self.core,
                    MixErgonomicsCommand::BatchAssignOutputBus {
                        track_ids,
                        bus_ids: Vec::new(),
                        target,
                    },
                    Some(&mut self.history),
                )?;
                self.status_notice = COPY_NOTICE_ROUTED.to_string();
            }
            MixErgonomicsAction::CreateGroupBusForSelected => {
                let track_ids: Vec<TrackId> = self.selected_tracks.iter().copied().collect();
                let next_idx = self.project.buses.len() + 1;
                let name = NonEmptyString::new(format!("新建编组 {next_idx}"))?;
                let outcome = apply_mix_ergonomics_command(
                    &mut self.project,
                    &mut self.core,
                    MixErgonomicsCommand::CreateGroupBusAndRoute { name, track_ids },
                    Some(&mut self.history),
                )?;
                if let Some(bus_id) = outcome.created_bus {
                    self.primary_group_bus = Some(bus_id);
                }
                self.status_notice = COPY_NOTICE_GROUP_CREATED.to_string();
            }
            MixErgonomicsAction::BatchAddSend(target_bus) => {
                let track_ids: Vec<TrackId> = self.selected_tracks.iter().copied().collect();
                apply_mix_ergonomics_command(
                    &mut self.project,
                    &mut self.core,
                    MixErgonomicsCommand::BatchAddOrUpdateSend {
                        track_ids,
                        target_bus,
                        gain_db: GainDb::new(-12.0)?,
                        tap: SendTap::PostFader,
                    },
                    Some(&mut self.history),
                )?;
                self.status_notice = COPY_NOTICE_SEND_ADDED.to_string();
            }
            MixErgonomicsAction::ToggleClearAllSolo => {
                let outcome = apply_mix_ergonomics_command(
                    &mut self.project,
                    &mut self.core,
                    MixErgonomicsCommand::ToggleClearAllSolo,
                    Some(&mut self.history),
                )?;
                self.status_notice = if outcome.restored_from_memory {
                    COPY_NOTICE_SOLO_RESTORED.to_string()
                } else {
                    COPY_NOTICE_SOLO_CLEARED.to_string()
                };
            }
            MixErgonomicsAction::ToggleClearAllMute => {
                let outcome = apply_mix_ergonomics_command(
                    &mut self.project,
                    &mut self.core,
                    MixErgonomicsCommand::ToggleClearAllMute,
                    Some(&mut self.history),
                )?;
                self.status_notice = if outcome.restored_from_memory {
                    COPY_NOTICE_MUTE_RESTORED.to_string()
                } else {
                    COPY_NOTICE_MUTE_CLEARED.to_string()
                };
            }
            MixErgonomicsAction::Undo => {
                if undo_mix_ergonomics(&mut self.project, &mut self.core, &mut self.history) {
                    self.status_notice = COPY_NOTICE_UNDONE.to_string();
                }
            }
            MixErgonomicsAction::Redo => {
                if redo_mix_ergonomics(&mut self.project, &mut self.core, &mut self.history) {
                    self.status_notice = COPY_NOTICE_REDONE.to_string();
                }
            }
            MixErgonomicsAction::ToggleTheme => {
                self.theme = self.theme.toggled();
            }
        }
        Ok(())
    }
}
