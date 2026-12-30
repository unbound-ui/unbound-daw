use unbound_daw_core::NonEmptyString;
use unbound_daw_core::adaptive_layout_solver::{
    AdaptiveLayoutSolverPort, AdaptiveViewportInput, CommercialAdaptiveLayoutSolver, ViewportTier,
    WORKSPACE_TOTAL_PRIMITIVE_CEILING,
};
use unbound_daw_core::command_palette_index::{
    CommandPaletteQueryPort, CommercialCommandPaletteIndex, PaletteActionTarget,
};
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_core::workspace_perspective::{
    ActiveStudioSlotId, CommercialPerspectiveId, DefaultPerspectiveRegistry,
    PerspectiveRegistryPort, WorkspacePerspectiveState, load_workspace_perspective_or_default,
    save_workspace_perspective_to_project,
};

#[test]
fn m14a_core_end_to_end_perspective_layout_palette_and_persistence() {
    let reg = DefaultPerspectiveRegistry;
    let solver = CommercialAdaptiveLayoutSolver;
    let mut index = CommercialCommandPaletteIndex::with_default_catalog();
    assert!(index.audit_shortcut_conflicts().is_clean());

    let hits = index.search("kzs", 5);
    assert!(!hits.is_empty());
    let first = &hits[0];
    assert_eq!(
        first.target,
        PaletteActionTarget::OpenStudioSlot(ActiveStudioSlotId::ControlRoom)
    );
    index.record_recent(&first.action_id);

    let mut state = WorkspacePerspectiveState::for_perspective(CommercialPerspectiveId::Mixing);
    if let PaletteActionTarget::OpenStudioSlot(slot) = first.target {
        state.activate_slot(slot, &reg);
    }

    let bpm = BpmMilli::new(120_000).expect("bpm");
    let sig = TimeSignature::new(4, BeatUnit::Quarter).expect("sig");
    let mut project = Project::new(
        NonEmptyString::new("集成测试工程").expect("project name"),
        Timebase::new(bpm, sig),
    );
    let checksum = save_workspace_perspective_to_project(&mut project, &state).expect("save");
    assert_eq!(checksum.len(), 16);

    let restored = load_workspace_perspective_or_default(&project);
    assert_eq!(restored.active_perspective, CommercialPerspectiveId::Mixing);
    assert_eq!(restored.active_slot, ActiveStudioSlotId::ControlRoom);

    for (w, h, scale) in [
        (1024.0_f32, 720.0_f32, 1.0_f32),
        (1920.0, 1080.0, 1.25),
        (3840.0, 2160.0, 2.0),
    ] {
        let grid = solver.solve_grid(AdaptiveViewportInput {
            width_px: w,
            height_px: h,
            scale_factor: scale,
            perspective: restored.active_perspective,
            active_slot: restored.active_slot,
            bottom_drawer_expanded: restored.bottom_drawer_expanded,
            requested_left_open: restored.left_sidebar_open,
            requested_right_open: restored.right_sidebar_open,
        });
        assert!(grid.all_finite());
        assert!(grid.all_within_viewport());
        assert!(!grid.has_overlap());

        let budget = solver.allocate_draw2d_budget(grid.tier, restored.active_slot);
        assert!(budget.is_within_hard_ceiling());
        assert!(budget.total_budget <= WORKSPACE_TOTAL_PRIMITIVE_CEILING);
        assert_eq!(budget.slot_budget(ActiveStudioSlotId::PianoRoll), 0);
    }

    assert_eq!(
        solver.classify_tier(1024.0, 1.0),
        ViewportTier::CompactNarrow
    );
    assert_eq!(
        reg.resolve_legacy_drawer_key(0xD2A0_002C),
        Some(ActiveStudioSlotId::ControlRoom)
    );
}
