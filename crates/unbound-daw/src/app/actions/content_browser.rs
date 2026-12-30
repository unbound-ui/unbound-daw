use std::collections::BTreeMap;

use unbound_app::prelude::DirtyFlags;
use unbound_daw_core::bus::{Actor, Command, Transaction};
use unbound_daw_core::id::{PatchEdgeId, PatchNodeId, TrackId, TransactionId};
use unbound_daw_core::model::{GainDb, Pan, Project};
use unbound_daw_core::patch::{
    NonEmptyString, PatchEdge, PatchGraph, PatchNode, PortName, PortRef,
};
use unbound_daw_core::preset_library::{
    PresetId, PresetPayload, factory_instruments::preview_notes_for_preset,
};
use unbound_daw_dsp::demo_songs::{DemoSongId, build_demo_song};
use unbound_daw_dsp::{NODE_KIND_OUTPUT, PORT_AUDIO_IN, PORT_AUDIO_OUT};

use crate::app::actions::m5::ProjectViewAdapter;
use crate::app::{DawApp, DawAppState};
use crate::bridge::UiEngineCommand;
use crate::views::content_browser::{ContentBrowserAction, EmittedBrowserEvent};
use crate::views::layout::ToastNotice;

fn audition_velocity_from_db(volume_db: f32) -> u8 {
    let clamped = volume_db.clamp(-48.0, 0.0);
    let gain = 10.0_f32.powf(clamped / 20.0);
    ((gain * 110.0).round() as i32).clamp(24, 127) as u8
}

fn make_browser_tx(project: &Project, label: String, commands: Vec<Command>) -> Transaction {
    let mut alloc = project.id_allocator.clone();
    let id = alloc
        .allocate_transaction()
        .unwrap_or_else(|_| TransactionId::new(1));
    let label = NonEmptyString::new(&label)
        .unwrap_or_else(|_| NonEmptyString::new("内容浏览器操作").unwrap());
    Transaction {
        id,
        actor: Actor::Human,
        label,
        commands,
    }
}

fn next_available_track_id(project: &Project) -> TrackId {
    let max_existing = project.tracks.keys().map(|id| id.get()).max().unwrap_or(0);
    let candidate = project.id_allocator.peek_next();
    TrackId::new(candidate.max(max_existing.saturating_add(1)))
}

fn append_fx_chain_to_patch(base: &PatchGraph, fx_chain: &PatchGraph) -> PatchGraph {
    let mut merged = base.clone();
    let mut next_node_id = merged
        .nodes
        .keys()
        .map(|id| id.get())
        .max()
        .unwrap_or(0)
        .max(merged.output_node.get())
        .saturating_add(1);
    let mut next_edge_id = merged
        .edges
        .keys()
        .map(|id| id.get())
        .max()
        .unwrap_or(0)
        .saturating_add(1);

    let mut fx_non_output_ids: Vec<PatchNodeId> = fx_chain
        .nodes
        .iter()
        .filter(|(nid, node)| {
            **nid != fx_chain.output_node && node.kind.as_str() != NODE_KIND_OUTPUT
        })
        .map(|(&nid, _)| nid)
        .collect();
    fx_non_output_ids.sort_by_key(|id| id.get());

    if fx_non_output_ids.is_empty() {
        return merged;
    }

    let mut id_map: BTreeMap<PatchNodeId, PatchNodeId> = BTreeMap::new();
    for old_id in &fx_non_output_ids {
        let new_id = PatchNodeId::new(next_node_id);
        next_node_id = next_node_id.saturating_add(1);
        id_map.insert(*old_id, new_id);
        if let Some(orig_node) = fx_chain.nodes.get(old_id) {
            merged.nodes.insert(
                new_id,
                PatchNode {
                    id: new_id,
                    kind: orig_node.kind.clone(),
                    bypass: orig_node.bypass,
                    params: orig_node.params.clone(),
                    extra_fields: orig_node.extra_fields.clone(),
                },
            );
        }
    }

    let first_fx_new_id = id_map[&fx_non_output_ids[0]];
    let last_fx_new_id = id_map[fx_non_output_ids.last().unwrap()];

    let audio_in = PortName::new(PORT_AUDIO_IN).expect("audio_in port name");
    let audio_out = PortName::new(PORT_AUDIO_OUT).expect("audio_out port name");

    for edge in merged.edges.values_mut() {
        if edge.to.node_id == merged.output_node {
            edge.to.node_id = first_fx_new_id;
            edge.to.port = audio_in.clone();
        }
    }

    let mut internal_edges_added = 0usize;
    for orig_edge in fx_chain.edges.values() {
        if let (Some(&mapped_from), Some(&mapped_to)) = (
            id_map.get(&orig_edge.from.node_id),
            id_map.get(&orig_edge.to.node_id),
        ) {
            let eid = PatchEdgeId::new(next_edge_id);
            next_edge_id = next_edge_id.saturating_add(1);
            merged.edges.insert(
                eid,
                PatchEdge {
                    id: eid,
                    from: PortRef {
                        node_id: mapped_from,
                        port: orig_edge.from.port.clone(),
                    },
                    to: PortRef {
                        node_id: mapped_to,
                        port: orig_edge.to.port.clone(),
                    },
                    extra_fields: BTreeMap::new(),
                },
            );
            internal_edges_added += 1;
        }
    }

    if internal_edges_added == 0 && fx_non_output_ids.len() > 1 {
        for pair in fx_non_output_ids.windows(2) {
            let eid = PatchEdgeId::new(next_edge_id);
            next_edge_id = next_edge_id.saturating_add(1);
            merged.edges.insert(
                eid,
                PatchEdge {
                    id: eid,
                    from: PortRef {
                        node_id: id_map[&pair[0]],
                        port: audio_out.clone(),
                    },
                    to: PortRef {
                        node_id: id_map[&pair[1]],
                        port: audio_in.clone(),
                    },
                    extra_fields: BTreeMap::new(),
                },
            );
        }
    }

    let final_eid = PatchEdgeId::new(next_edge_id);
    merged.edges.insert(
        final_eid,
        PatchEdge {
            id: final_eid,
            from: PortRef {
                node_id: last_fx_new_id,
                port: audio_out,
            },
            to: PortRef {
                node_id: merged.output_node,
                port: audio_in,
            },
            extra_fields: BTreeMap::new(),
        },
    );

    merged
}

impl DawApp {
    pub fn apply_content_browser_action(
        &mut self,
        state: &mut DawAppState,
        action: ContentBrowserAction,
    ) -> DirtyFlags {
        state.notice_message = None;
        let apply_result = self.workspace.content_browser.apply_action(action);
        if let Err(err) = apply_result {
            let msg = err.to_string();
            state.notice_message = Some(msg.clone());
            self.workspace.layout.toast_notice = Some(ToastNotice {
                message: msg,
                detail: None,
                is_error: true,
            });
            return DirtyFlags::PAINT;
        }

        let events = self.workspace.content_browser.drain_emitted_events();
        let mut dirty = if matches!(apply_result, Ok(true)) || !events.is_empty() {
            DirtyFlags::PAINT | DirtyFlags::LAYOUT
        } else {
            DirtyFlags::NONE
        };

        for event in events {
            dirty |= self.handle_content_browser_event(state, event);
        }
        dirty
    }

    pub(crate) fn handle_content_browser_event(
        &mut self,
        state: &mut DawAppState,
        event: EmittedBrowserEvent,
    ) -> DirtyFlags {
        match event {
            EmittedBrowserEvent::StartAudition {
                item_id,
                audition_volume_db,
            } => {
                self.stop_active_audition_note(state);
                let project = self.bridge.active_project();
                let track_index = self
                    .workspace
                    .timeline
                    .selected_track_id
                    .and_then(|tid| ProjectViewAdapter::track_id_to_index(&project, tid))
                    .unwrap_or(0);
                if track_index < project.tracks.len() {
                    let pitch = PresetId::new(&item_id)
                        .ok()
                        .and_then(|pid| preview_notes_for_preset(&pid).ok())
                        .and_then(|notes| notes.first().map(|n| n.pitch))
                        .unwrap_or(60);
                    let velocity = audition_velocity_from_db(audition_volume_db);
                    if self
                        .dispatch_bridge(
                            state,
                            UiEngineCommand::LiveNoteOn {
                                track_index,
                                pitch,
                                velocity,
                            },
                        )
                        .is_ok()
                    {
                        self.audition_note = Some((track_index, pitch));
                    }
                }
                DirtyFlags::PAINT
            }
            EmittedBrowserEvent::StopAudition { .. } => {
                self.stop_active_audition_note(state);
                DirtyFlags::PAINT
            }
            EmittedBrowserEvent::LoadInstrumentToTrack { item_id, track_id } => {
                self.load_instrument_preset_to_track(state, &item_id, Some(track_id))
            }
            EmittedBrowserEvent::LoadInstrumentToNewTrack { item_id } => {
                self.load_instrument_preset_to_track(state, &item_id, None)
            }
            EmittedBrowserEvent::LoadFxToTrackInsert {
                item_id, track_id, ..
            } => self.load_fx_preset_to_track(state, &item_id, track_id),
            EmittedBrowserEvent::LoadFxToMasterInsert { item_id, .. } => {
                self.load_fx_preset_to_master(state, &item_id)
            }
            EmittedBrowserEvent::LoadMasteringToMasterInsert { item_id, .. } => {
                self.apply_m3_preset_load(state, &item_id)
            }
            EmittedBrowserEvent::OpenDemoSong { item_id } => {
                self.open_factory_demo_song(state, &item_id, true)
            }
        }
    }

    fn stop_active_audition_note(&mut self, state: &mut DawAppState) {
        if let Some((track_index, pitch)) = self.audition_note.take() {
            let _ =
                self.dispatch_bridge(state, UiEngineCommand::LiveNoteOff { track_index, pitch });
        }
    }

    fn load_instrument_preset_to_track(
        &mut self,
        state: &mut DawAppState,
        item_id: &str,
        target_track: Option<TrackId>,
    ) -> DirtyFlags {
        let Ok(pid) = PresetId::new(item_id) else {
            return self.report_browser_error(state, format!("无效的预设编号：{item_id}"));
        };
        let Some(envelope) = self.workspace.preset_browser.catalog.get(&pid).cloned() else {
            return self.report_browser_error(state, format!("未找到预设：{item_id}"));
        };
        let preset_name = envelope.metadata.name.as_str().to_string();

        match envelope.payload {
            PresetPayload::SynthPatch(payload) => {
                let project = self.bridge.active_project();
                let (cmd, selected_tid, label) = match target_track {
                    Some(tid) if project.tracks.contains_key(&tid) => (
                        Command::ReplaceTrackPatch {
                            track_id: tid,
                            patch: payload.patch,
                        },
                        tid,
                        format!("载入音色预设：{preset_name}"),
                    ),
                    _ => {
                        let new_tid = next_available_track_id(&project);
                        let name = NonEmptyString::new(&preset_name)
                            .unwrap_or_else(|_| NonEmptyString::new("新建乐器轨").unwrap());
                        (
                            Command::AddTrack {
                                track_id: new_tid,
                                name,
                                gain_db: GainDb::new(-3.0).unwrap(),
                                pan: Pan::new(0.0).unwrap(),
                                patch: payload.patch,
                            },
                            new_tid,
                            format!("新建音轨并载入：{preset_name}"),
                        )
                    }
                };
                let tx = make_browser_tx(&project, label, vec![cmd]);
                match self.bridge.dispatch_transaction(tx) {
                    Ok(snap) => {
                        state.snapshot = snap;
                        self.workspace.timeline.selected_track_id = Some(selected_tid);
                        self.workspace.preset_browser.selected_preset_id =
                            Some(item_id.to_string());
                        self.workspace.preset_browser.status_message =
                            format!("已载入音色：{preset_name}");
                        self.sync_workspace_from_bridge();
                        self.workspace.layout.toast_notice = Some(ToastNotice {
                            message: format!("已载入音色：{preset_name}"),
                            detail: None,
                            is_error: false,
                        });
                        DirtyFlags::PAINT | DirtyFlags::LAYOUT
                    }
                    Err(err) => self.report_browser_error(state, err.to_string()),
                }
            }
            PresetPayload::DrumSamplerKit(_) | PresetPayload::MasteringChain(_) => {
                self.apply_m3_preset_load(state, item_id)
            }
        }
    }

    fn load_fx_preset_to_track(
        &mut self,
        state: &mut DawAppState,
        item_id: &str,
        track_id: TrackId,
    ) -> DirtyFlags {
        let Ok(pid) = PresetId::new(item_id) else {
            return self.report_browser_error(state, format!("无效的效果链编号：{item_id}"));
        };
        let Some(envelope) = self.workspace.preset_browser.catalog.get(&pid).cloned() else {
            return self.report_browser_error(state, format!("未找到效果链预设：{item_id}"));
        };
        let preset_name = envelope.metadata.name.as_str().to_string();
        let project = self.bridge.active_project();
        let Some(track) = project.tracks.get(&track_id) else {
            return self.report_browser_error(state, "目标音轨不存在".to_string());
        };

        match envelope.payload {
            PresetPayload::SynthPatch(payload) => {
                let merged_patch = append_fx_chain_to_patch(&track.patch, &payload.patch);
                let tx = make_browser_tx(
                    &project,
                    format!("挂载效果链：{preset_name}"),
                    vec![Command::ReplaceTrackPatch {
                        track_id,
                        patch: merged_patch,
                    }],
                );
                match self.bridge.dispatch_transaction(tx) {
                    Ok(snap) => {
                        state.snapshot = snap;
                        self.workspace.preset_browser.selected_preset_id =
                            Some(item_id.to_string());
                        self.sync_workspace_from_bridge();
                        self.workspace.layout.toast_notice = Some(ToastNotice {
                            message: format!("已挂载效果链：{preset_name}"),
                            detail: None,
                            is_error: false,
                        });
                        DirtyFlags::PAINT | DirtyFlags::LAYOUT
                    }
                    Err(err) => self.report_browser_error(state, err.to_string()),
                }
            }
            _ => self.report_browser_error(state, "所选预设不是音轨效果链".to_string()),
        }
    }

    fn load_fx_preset_to_master(&mut self, state: &mut DawAppState, item_id: &str) -> DirtyFlags {
        let Ok(pid) = PresetId::new(item_id) else {
            return self.report_browser_error(state, format!("无效的效果链编号：{item_id}"));
        };
        let Some(envelope) = self.workspace.preset_browser.catalog.get(&pid).cloned() else {
            return self.report_browser_error(state, format!("未找到效果链预设：{item_id}"));
        };
        let preset_name = envelope.metadata.name.as_str().to_string();

        match envelope.payload {
            PresetPayload::SynthPatch(payload) => {
                let project = self.bridge.active_project();
                let tx = make_browser_tx(
                    &project,
                    format!("挂载主总线效果链：{preset_name}"),
                    vec![Command::ReplaceMasterFx {
                        master_fx: Some(payload.patch),
                    }],
                );
                match self.bridge.dispatch_transaction(tx) {
                    Ok(snap) => {
                        state.snapshot = snap;
                        self.sync_workspace_from_bridge();
                        self.workspace.layout.toast_notice = Some(ToastNotice {
                            message: format!("已挂载至主总线：{preset_name}"),
                            detail: None,
                            is_error: false,
                        });
                        DirtyFlags::PAINT | DirtyFlags::LAYOUT
                    }
                    Err(err) => self.report_browser_error(state, err.to_string()),
                }
            }
            PresetPayload::MasteringChain(_) => self.apply_m3_preset_load(state, item_id),
            PresetPayload::DrumSamplerKit(_) => {
                self.report_browser_error(state, "鼓组预设无法挂载到主总线".to_string())
            }
        }
    }

    pub fn open_factory_demo_song(
        &mut self,
        state: &mut DawAppState,
        item_id: &str,
        autoplay: bool,
    ) -> DirtyFlags {
        let raw_id = item_id.strip_prefix("demo.").unwrap_or(item_id);
        let Some(song_id) = DemoSongId::from_id_str(raw_id) else {
            return self.report_browser_error(state, format!("未找到示范曲：{item_id}"));
        };
        let project = match build_demo_song(song_id) {
            Ok(p) => p,
            Err(err) => return self.report_browser_error(state, err.to_string()),
        };
        let title = project.name.as_str().to_string();
        match self.bridge.load_generated_project((*project).clone()) {
            Ok(snap) => {
                state.snapshot = snap;
                self.workspace.welcome_hub_visible = false;
                self.workspace.project_bundle.project_name = title.clone();
                self.sync_workspace_from_bridge();
                if autoplay {
                    let _ = self.dispatch_bridge(state, UiEngineCommand::Play);
                }
                self.workspace.layout.toast_notice = Some(ToastNotice {
                    message: format!("已加载示范曲：{title}"),
                    detail: None,
                    is_error: false,
                });
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            Err(err) => self.report_browser_error(state, err.to_string()),
        }
    }

    fn report_browser_error(&mut self, state: &mut DawAppState, msg: String) -> DirtyFlags {
        state.notice_message = Some(msg.clone());
        self.workspace.layout.toast_notice = Some(ToastNotice {
            message: msg,
            detail: None,
            is_error: true,
        });
        DirtyFlags::PAINT
    }
}
