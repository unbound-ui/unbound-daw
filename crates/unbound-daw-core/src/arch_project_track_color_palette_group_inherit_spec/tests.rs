use super::*;

#[test]
fn rgb_hex_and_hsl_roundtrip() {
    let c = RgbColor::from_hex("#3476D1").ok();
    assert_eq!(c, Some(RgbColor::new(52, 118, 209)));
    if let Some(col) = c {
        assert_eq!(col.to_hex(), "#3476D1");
        let hsl = col.to_hsl();
        let back = hsl.to_rgb();
        assert!((back.r as i16 - col.r as i16).abs() <= 1);
        assert!((back.g as i16 - col.g as i16).abs() <= 1);
        assert!((back.b as i16 - col.b as i16).abs() <= 1);
        let rotated = col.rotate_hue(120.0);
        assert_ne!(rotated, col);
        assert!(col.contrast_ratio(RgbColor::new(255, 255, 255)) > 4.0);
    }
    let bad = RgbColor::from_hex("XYZ");
    assert!(matches!(bad, Err(PaletteInheritError::InvalidHexColor(_))));
    if let Err(err) = bad {
        assert!(err.to_string().contains("十六进制颜色格式非法"));
    }
}

#[test]
fn group_inheritance_and_tint_strategy() {
    let palette = match ColorPalette::standard_studio_palette() {
        Ok(p) => p,
        Err(e) => return assert!(false, "{e}"),
    };
    let mut h = match TrackColorHierarchy::new(RgbColor::new(100, 100, 100), 8) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(h.register_palette(palette).is_ok());

    let mut drums = match TrackNode::new("grp_drums", "鼓组", TrackKind::Group, None) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    drums.binding = ColorBinding::PaletteSlot {
        palette_id: "studio.default".to_string(),
        slot_id: "drums".to_string(),
    };
    assert!(h.add_track(drums).is_ok());

    let mut kick = match TrackNode::new("trk_kick", "底鼓", TrackKind::Audio, Some("grp_drums")) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    kick.policy.tint_strategy = TintStrategy::LightenByDepth { step_percent: 15 };
    assert!(h.add_track(kick).is_ok());

    let res = match h.resolve_color("trk_kick") {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(res.source, ColorAssignmentSource::InheritedFromParent);
    assert_eq!(res.origin_track_id.as_deref(), Some("grp_drums"));
    assert_eq!(res.hops, 1);
    assert!(res.tint_applied);
    assert_eq!(res.color, RgbColor::new(214, 72, 66).lighten(15));
}

#[test]
fn override_disallowed_and_lock_protection() {
    let mut h = match TrackColorHierarchy::new(RgbColor::new(90, 90, 90), 8) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    let mut bus = match TrackNode::new("bus_vox", "人声母线", TrackKind::Bus, None) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    bus.binding = ColorBinding::Explicit(RgbColor::new(40, 160, 120));
    bus.policy.allow_child_override = false;
    assert!(h.add_track(bus).is_ok());

    let lead = match TrackNode::new("trk_lead", "主唱", TrackKind::Audio, Some("bus_vox")) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(h.add_track(lead).is_ok());

    let err = h.set_track_binding(
        "trk_lead",
        ColorBinding::Explicit(RgbColor::new(200, 50, 50)),
        false,
    );
    assert!(matches!(
        err,
        Err(PaletteInheritError::OverrideDisallowed { .. })
    ));

    assert!(h.set_track_locked("trk_lead", true).is_ok());
    let lock_err = h.set_track_binding(
        "trk_lead",
        ColorBinding::Explicit(RgbColor::new(200, 50, 50)),
        false,
    );
    assert!(matches!(lock_err, Err(PaletteInheritError::TrackLocked(_))));

    assert!(
        h.set_track_binding(
            "trk_lead",
            ColorBinding::Explicit(RgbColor::new(200, 50, 50)),
            true
        )
        .is_ok()
    );
}

#[test]
fn reparent_cycle_detection_and_depth_guard() {
    let mut h = match TrackColorHierarchy::new(RgbColor::new(80, 80, 80), 2) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    let a = match TrackNode::new("a", "A", TrackKind::Folder, None) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    let b = match TrackNode::new("b", "B", TrackKind::Folder, Some("a")) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    let c = match TrackNode::new("c", "C", TrackKind::Audio, Some("b")) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(h.add_track(a).is_ok());
    assert!(h.add_track(b).is_ok());
    assert!(h.add_track(c).is_ok());

    let cyc = h.reparent_track("a", Some("c"));
    assert!(matches!(
        cyc,
        Err(PaletteInheritError::CycleDetected { .. })
    ));

    let d = match TrackNode::new("d", "D", TrackKind::Audio, Some("c")) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    let depth_err = h.add_track(d);
    assert!(matches!(
        depth_err,
        Err(PaletteInheritError::DepthLimitExceeded { .. })
    ));
}

#[test]
fn follow_root_group_and_follow_nearest_unlocked() {
    let mut h = match TrackColorHierarchy::new(RgbColor::new(70, 70, 70), 8) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    let mut root = match TrackNode::new("root", "总分组", TrackKind::Folder, None) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    root.binding = ColorBinding::Explicit(RgbColor::new(20, 120, 220));
    assert!(h.add_track(root).is_ok());

    let mut mid = match TrackNode::new("mid", "子分组", TrackKind::Group, Some("root")) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    mid.binding = ColorBinding::Explicit(RgbColor::new(220, 60, 60));
    mid.locked = true;
    assert!(h.add_track(mid).is_ok());

    let mut leaf_root = match TrackNode::new("leaf_root", "根继承轨", TrackKind::Audio, Some("mid"))
    {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    leaf_root.policy.mode = InheritMode::FollowRootGroup;
    assert!(h.add_track(leaf_root).is_ok());

    let mut leaf_unlocked =
        match TrackNode::new("leaf_unlocked", "跳锁轨", TrackKind::Audio, Some("mid")) {
            Ok(v) => v,
            Err(e) => return assert!(false, "{e}"),
        };
    leaf_unlocked.policy.mode = InheritMode::FollowNearestUnlocked;
    assert!(h.add_track(leaf_unlocked).is_ok());

    let r1 = match h.resolve_color("leaf_root") {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(r1.color, RgbColor::new(20, 120, 220));
    assert_eq!(r1.source, ColorAssignmentSource::InheritedFromRootGroup);

    let r2 = match h.resolve_color("leaf_unlocked") {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(r2.color, RgbColor::new(20, 120, 220));
    assert_eq!(r2.origin_track_id.as_deref(), Some("root"));
}

#[test]
fn palette_swap_and_diff_tracking() {
    let mut h = match TrackColorHierarchy::new(RgbColor::new(100, 100, 100), 8) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    let p1 = match ColorPalette::standard_studio_palette() {
        Ok(p) => p,
        Err(e) => return assert!(false, "{e}"),
    };
    let mut p2 = match ColorPalette::new("studio.neon", "霓虹主题调色板", 2) {
        Ok(p) => p,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(
        p2.add_slot(
            match PaletteSlot::new("drums", "鼓组", RgbColor::new(255, 0, 128), "rhythm", false) {
                Ok(s) => s,
                Err(e) => return assert!(false, "{e}"),
            }
        )
        .is_ok()
    );
    assert!(h.register_palette(p1).is_ok());
    assert!(h.register_palette(p2).is_ok());

    let mut drums = match TrackNode::new("drums", "鼓组", TrackKind::Group, None) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    drums.binding = ColorBinding::PaletteSlot {
        palette_id: "studio.default".to_string(),
        slot_id: "drums".to_string(),
    };
    assert!(h.add_track(drums).is_ok());
    let snare = match TrackNode::new("snare", "军鼓", TrackKind::Audio, Some("drums")) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(h.add_track(snare).is_ok());

    let before = match h.resolve_all() {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    let swapped = match h.apply_palette_swap("studio.default", "studio.neon") {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(swapped, 1);
    let after = match h.resolve_all() {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    let diffs = diff_resolved_colors(&before, &after);
    assert_eq!(diffs.len(), 2);
}

#[test]
fn snapshot_roundtrip_and_tamper_detection() {
    let mut h = match TrackColorHierarchy::new(RgbColor::new(120, 120, 120), 6) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    let p = match ColorPalette::standard_studio_palette() {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(h.register_palette(p).is_ok());
    let mut g = match TrackNode::new("g_bass", "贝斯组", TrackKind::Group, None) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    g.binding = ColorBinding::PaletteSlot {
        palette_id: "studio.default".to_string(),
        slot_id: "bass".to_string(),
    };
    assert!(h.add_track(g).is_ok());
    let t = match TrackNode::new("t_sub", "超低音", TrackKind::Instrument, Some("g_bass")) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(h.add_track(t).is_ok());

    let snap = h.export_snapshot_text();
    let restored = match TrackColorHierarchy::import_snapshot_text(&snap) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(restored.tracks.len(), 2);
    let c1 = h.resolve_color("t_sub").ok().map(|r| r.color);
    let c2 = restored.resolve_color("t_sub").ok().map(|r| r.color);
    assert_eq!(c1, c2);

    let tampered = snap.replace("超低音", "篡改名");
    let err = TrackColorHierarchy::import_snapshot_text(&tampered);
    assert!(matches!(
        err,
        Err(PaletteInheritError::SnapshotChecksumMismatch { .. })
    ));
}

#[test]
fn propagate_group_and_audit_contrast() {
    let mut h = match TrackColorHierarchy::new(RgbColor::new(100, 100, 100), 8) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    let mut g = match TrackNode::new("g_gtr", "吉他组", TrackKind::Group, None) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    g.binding = ColorBinding::Explicit(RgbColor::new(230, 150, 40));
    assert!(h.add_track(g).is_ok());

    let mut t1 = match TrackNode::new("g_l", "吉他左", TrackKind::Audio, Some("g_gtr")) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    t1.binding = ColorBinding::Explicit(RgbColor::new(10, 10, 10));
    assert!(h.add_track(t1).is_ok());

    let t2 = match TrackNode::new("g_r", "吉他右", TrackKind::Audio, Some("g_gtr")) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(h.add_track(t2).is_ok());

    let count = match h.propagate_group_color("g_gtr", true, true) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(count, 1);

    let report = h.audit_hierarchy(1.5);
    assert_eq!(report.error_count, 0);
    assert!(report.warning_count >= 1);
}
