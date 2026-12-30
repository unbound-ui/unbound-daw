use std::collections::BTreeMap;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw_core::id::{ClipId, NoteId, PatchNodeId, TrackId};
use unbound_daw_core::midi_compose_pro::{
    ClipEditRole, ClipKey, MultiClipSession, ScaleKind, ScaleLockMode,
};
use unbound_daw_core::model::{
    BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, Project, Track,
};
use unbound_daw_core::patch::{NodeKindId, NonEmptyString, PatchGraph, PatchNode};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, PPQ, Tick, TickDuration, TimeSignature, Timebase,
};
use unbound_ui::math::Rect;
use unbound_ui::theme::ThemeKind;

use super::canvas::{MidiComposeProCanvasProps, build_midi_compose_pro_canvas_commands};
use super::copy::UI_COPY_CATALOG;
use super::{
    KEY_MIDI_COMPOSE_PRO_CANVAS, KEY_MIDI_COMPOSE_PRO_MULTI_CLIP_PANEL,
    KEY_MIDI_COMPOSE_PRO_PREVIEW_CARD, KEY_MIDI_COMPOSE_PRO_ROOT, KEY_MIDI_COMPOSE_PRO_TOOLBAR,
    MidiComposeProAction, MidiComposeProViewState, MidiComposeProViewportMetrics,
    TransformPreviewMode, build_midi_compose_pro_view,
};

fn demo_note(id: u64, start: u64, dur: u64, pitch: u8, vel: u8) -> MidiNote {
    MidiNote {
        id: NoteId::new(id),
        start_offset: Tick::new(start),
        duration: TickDuration::new(dur).expect("dur"),
        pitch: MidiPitch::new(pitch).expect("pitch"),
        velocity: MidiVelocity::new(vel).expect("vel"),
        extra_fields: BTreeMap::new(),
    }
}

fn demo_patch(node_id: u64) -> PatchGraph {
    PatchGraph::new(PatchNode {
        id: PatchNodeId::new(node_id),
        kind: NodeKindId::new("daw.output").expect("kind"),
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    })
}

fn build_demo_project() -> (Project, ClipKey, ClipKey, ClipKey) {
    let mut project = Project::new(
        NonEmptyString::new("流行编曲示范工程").expect("project"),
        Timebase::new(
            BpmMilli::new(124_000).expect("bpm"),
            TimeSignature::new(4, BeatUnit::Quarter).expect("ts"),
        ),
    );

    let t1 = TrackId::new(1);
    let c1 = ClipId::new(11);
    let mut notes1 = BTreeMap::new();
    for note in [
        demo_note(101, 0, PPQ, 60, 108),
        demo_note(102, 0, PPQ, 64, 98),
        demo_note(103, 0, PPQ, 67, 92),
        demo_note(104, 0, PPQ, 71, 88),
        demo_note(105, PPQ * 2, PPQ, 62, 104),
        demo_note(106, PPQ * 2, PPQ, 65, 96),
        demo_note(107, PPQ * 2, PPQ, 69, 90),
        demo_note(108, PPQ * 3, PPQ / 2, 72, 114),
    ] {
        notes1.insert(note.id, note);
    }
    let mut clips1 = BTreeMap::new();
    clips1.insert(
        c1,
        MidiClip {
            id: c1,
            name: NonEmptyString::new("主钢琴和弦").expect("c1"),
            start: Tick::new(0),
            duration: TickDuration::new(PPQ * 8).expect("d1"),
            notes: notes1,
            extra_fields: BTreeMap::new(),
        },
    );
    project.tracks.insert(
        t1,
        Track {
            id: t1,
            name: NonEmptyString::new("主奏电钢琴").expect("t1"),
            mute: false,
            solo: false,
            gain_db: GainDb::new(0.0).expect("g"),
            pan: Pan::new(0.0).expect("p"),
            color_index: 0,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: unbound_daw_core::midi_record::TrackRecordArm::default(),
            patch: demo_patch(1),
            clips: clips1,
            audio_clips: BTreeMap::new(),
            freeze_state: unbound_daw_core::freeze::TrackFreezeState::default(),
            extra_fields: BTreeMap::new(),
        },
    );

    let t2 = TrackId::new(2);
    let c2 = ClipId::new(22);
    let mut notes2 = BTreeMap::new();
    for note in [
        demo_note(201, 0, PPQ / 2, 67, 102),
        demo_note(202, PPQ / 2, PPQ / 2, 69, 96),
        demo_note(203, PPQ, PPQ, 72, 110),
        demo_note(204, PPQ * 2 + PPQ / 2, PPQ, 74, 100),
    ] {
        notes2.insert(note.id, note);
    }
    let mut clips2 = BTreeMap::new();
    clips2.insert(
        c2,
        MidiClip {
            id: c2,
            name: NonEmptyString::new("主旋律合成器").expect("c2"),
            start: Tick::new(PPQ),
            duration: TickDuration::new(PPQ * 6).expect("d2"),
            notes: notes2,
            extra_fields: BTreeMap::new(),
        },
    );
    project.tracks.insert(
        t2,
        Track {
            id: t2,
            name: NonEmptyString::new("副旋律拨弦").expect("t2"),
            mute: false,
            solo: false,
            gain_db: GainDb::new(-2.0).expect("g"),
            pan: Pan::new(0.15).expect("p"),
            color_index: 2,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: unbound_daw_core::midi_record::TrackRecordArm::default(),
            patch: demo_patch(2),
            clips: clips2,
            audio_clips: BTreeMap::new(),
            freeze_state: unbound_daw_core::freeze::TrackFreezeState::default(),
            extra_fields: BTreeMap::new(),
        },
    );

    let t3 = TrackId::new(3);
    let c3 = ClipId::new(33);
    let mut notes3 = BTreeMap::new();
    for note in [
        demo_note(301, 0, PPQ * 2, 53, 94),
        demo_note(302, PPQ * 2, PPQ * 2, 55, 92),
        demo_note(303, PPQ * 4, PPQ * 2, 57, 96),
    ] {
        notes3.insert(note.id, note);
    }
    let mut clips3 = BTreeMap::new();
    clips3.insert(
        c3,
        MidiClip {
            id: c3,
            name: NonEmptyString::new("贝斯低音参考").expect("c3"),
            start: Tick::new(0),
            duration: TickDuration::new(PPQ * 8).expect("d3"),
            notes: notes3,
            extra_fields: BTreeMap::new(),
        },
    );
    project.tracks.insert(
        t3,
        Track {
            id: t3,
            name: NonEmptyString::new("贝斯低音轨").expect("t3"),
            mute: false,
            solo: false,
            gain_db: GainDb::new(-3.0).expect("g"),
            pan: Pan::new(0.0).expect("p"),
            color_index: 4,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: unbound_daw_core::midi_record::TrackRecordArm::default(),
            patch: demo_patch(3),
            clips: clips3,
            audio_clips: BTreeMap::new(),
            freeze_state: unbound_daw_core::freeze::TrackFreezeState::default(),
            extra_fields: BTreeMap::new(),
        },
    );

    project.id_allocator.ensure_above(500).expect("allocator");
    (
        project,
        ClipKey {
            track_id: t1,
            clip_id: c1,
        },
        ClipKey {
            track_id: t2,
            clip_id: c2,
        },
        ClipKey {
            track_id: t3,
            clip_id: c3,
        },
    )
}

struct MidiComposeProHarnessApp {
    project: Project,
    state: MidiComposeProViewState,
    metrics: MidiComposeProViewportMetrics,
}

impl MidiComposeProHarnessApp {
    fn populated(theme: ThemeKind, width: f32, height: f32, scale_factor: f32) -> Self {
        let (project, k1, k2, k3) = build_demo_project();
        let mut session = MultiClipSession::from_project(&project, k1).expect("session");
        session.set_clip_role(k2, ClipEditRole::Editable);
        session.set_clip_role(k3, ClipEditRole::GhostReference);
        session.select_in_global_box(&project, 0, PPQ * 4, 58, 76, false);

        let mut state = MidiComposeProViewState::new(theme);
        state.bind_session(session);
        state.scale_lock.mode = ScaleLockMode::SnapToScale;
        state.preview_mode = TransformPreviewMode::Strum;

        Self {
            project,
            state,
            metrics: MidiComposeProViewportMetrics::from_viewport(width, height, scale_factor),
        }
    }
}

impl Application for MidiComposeProHarnessApp {
    type State = MidiComposeProViewState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<MidiComposeProAction>(ctx)
            && state.apply_action(action)
        {
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, view: &mut ViewBuilder<'_>) {
        build_midi_compose_pro_view(state, &self.project, self.metrics, view);
    }
}

#[test]
fn ui_copy_catalog_is_natural_chinese_without_jargon() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden = [
        "ADR",
        "Issue",
        "PR",
        "unbound-ui",
        "Vulkan",
        "FFI",
        "MCP",
        "ViewBuilder",
        "OffscreenTestHarness",
        "PPQ",
    ];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
            "UI copy entry must contain natural Chinese: {entry}"
        );
        for bad in forbidden {
            assert!(!entry.contains(bad), "forbidden jargon {bad} in {entry}");
        }
    }
}

#[test]
fn state_actions_and_canvas_commands_work_across_modes_and_themes() {
    let (project, k1, k2, k3) = build_demo_project();
    let mut session = MultiClipSession::from_project(&project, k1).expect("session");
    session.set_clip_role(k2, ClipEditRole::Editable);
    session.set_clip_role(k3, ClipEditRole::GhostReference);

    let mut state = MidiComposeProViewState::new(ThemeKind::Dark);
    state.bind_session(session);

    assert!(state.apply_action(MidiComposeProAction::SetScale(ScaleKind::Dorian)));
    assert!(state.apply_action(MidiComposeProAction::SetScaleLockMode(
        ScaleLockMode::FoldInScale
    )));
    assert!(state.apply_action(MidiComposeProAction::SetPreviewMode(
        TransformPreviewMode::Humanize
    )));
    assert!(!state.collect_preview_ghosts(&project).is_empty());

    let metrics = MidiComposeProViewportMetrics::from_viewport(1280.0, 800.0, 1.5);
    let dark_cmds = build_midi_compose_pro_canvas_commands(
        &state,
        &project,
        MidiComposeProCanvasProps {
            theme: ThemeKind::Dark,
            canvas_size: metrics.canvas_size,
            scale_factor: metrics.scale_factor,
        },
    );
    let light_cmds = build_midi_compose_pro_canvas_commands(
        &state,
        &project,
        MidiComposeProCanvasProps {
            theme: ThemeKind::Light,
            canvas_size: metrics.canvas_size,
            scale_factor: metrics.scale_factor,
        },
    );
    assert!(dark_cmds.len() > 40);
    assert_eq!(dark_cmds.len(), light_cmds.len());
}

#[test]
fn midi_compose_pro_offscreen_render_dual_theme_viewports() {
    let capture_dir =
        std::env::var_os("MIDI_COMPOSE_PRO_CAPTURE_DIR").map(std::path::PathBuf::from);
    if let Some(dir) = &capture_dir {
        std::fs::create_dir_all(dir).expect("create capture dir");
    }

    let cases = [
        (
            "standard_1280x800_dark",
            1280u32,
            800u32,
            1.5_f32,
            ThemeKind::Dark,
        ),
        (
            "standard_1280x800_light",
            1280u32,
            800u32,
            1.5_f32,
            ThemeKind::Light,
        ),
        (
            "narrow_1024x720_dark",
            1024u32,
            720u32,
            1.5_f32,
            ThemeKind::Dark,
        ),
        (
            "narrow_1024x720_light",
            1024u32,
            720u32,
            1.5_f32,
            ThemeKind::Light,
        ),
    ];

    let mut standard_dark_img = None;
    for (name, w, h, scale, theme) in cases {
        let app = MidiComposeProHarnessApp::populated(theme, w as f32, h as f32, scale);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, w, h) else {
            return;
        };
        harness.runtime_mut().set_theme(theme);
        let img = harness.render_frame(0.0).expect("render offscreen frame");

        let root_rect = harness
            .runtime_mut()
            .widget_rect(KEY_MIDI_COMPOSE_PRO_ROOT)
            .expect("root rect");
        let toolbar_rect = harness
            .runtime_mut()
            .widget_rect(KEY_MIDI_COMPOSE_PRO_TOOLBAR)
            .expect("toolbar rect");
        let canvas_rect = harness
            .runtime_mut()
            .widget_rect(KEY_MIDI_COMPOSE_PRO_CANVAS)
            .expect("canvas rect");
        let preview_rect = harness
            .runtime_mut()
            .widget_rect(KEY_MIDI_COMPOSE_PRO_PREVIEW_CARD)
            .expect("preview card rect");
        let multi_rect = harness
            .runtime_mut()
            .widget_rect(KEY_MIDI_COMPOSE_PRO_MULTI_CLIP_PANEL)
            .expect("multi clip panel rect");

        assert!(root_rect.size.x >= 600.0);
        assert!(toolbar_rect.size.x >= 400.0);
        assert!(canvas_rect.size.x >= 320.0);
        assert!(preview_rect.size.x >= 240.0);
        assert!(multi_rect.size.x >= 240.0);

        let full_rect = Rect::new(0.0, 0.0, w as f32, h as f32);
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save screenshot png");
        }

        if name == "standard_1280x800_dark" {
            standard_dark_img = Some(img);
        } else if name == "standard_1280x800_light"
            && let Some(dark_img) = &standard_dark_img
        {
            assert!(img.diff_region_ratio(dark_img, full_rect, 4) > 0.01);
        }
    }
}
