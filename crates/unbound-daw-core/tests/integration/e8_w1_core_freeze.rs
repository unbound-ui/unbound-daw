use std::collections::BTreeMap;
use std::fs;

use serde_json::json;
use unbound_daw_core::bundle::{
    BUNDLE_ASSETS_DIR, BUNDLE_MANIFEST_FILE, BundleError, load_project_bundle,
    load_project_bundle_lenient, save_project_bundle, sha256_hex,
};
use unbound_daw_core::{
    Actor, AudioAssetId, AudioAssetRef, AudioClip, AudioClipId, AudioFadeCurve, AudioStretchMode,
    AutomationLane, AutomationLaneId, AutomationTarget, BeatUnit, BounceInPlaceOptions,
    BounceTargetMode, BpmMilli, BusError, BusEvent, BusTarget, ClipId, Command, CommitOutcome,
    FiniteF64, FreezeAssetMeta, GainDb, HistoryConfig, NodeKindId, NodeSpec, NonEmptyString,
    NoteId, PPQ, Pan, ParamKey, ParamSpec, ParamValue, PatchGraph, PatchNode, PatchNodeId, Project,
    StaticNodeRegistry, StretchRatioMilli, Tick, TickDuration, TimeSignature, Timebase, Track,
    TrackFreezeState, TrackId, TrackRecordArm, Transaction, TransactionBus, TransactionId,
};

struct Ctx {
    reg: StaticNodeRegistry,
    bus: TransactionBus,
    patch: PatchGraph,
    meta: FreezeAssetMeta,
}

impl Ctx {
    fn exec(&mut self, id: u64, c: Command) -> Result<CommitOutcome, BusError> {
        self.bus.dispatch(tx(id, vec![c]), &self.reg)
    }
}

fn ne(s: &str) -> NonEmptyString {
    NonEmptyString::new(s).unwrap()
}

fn tx(id: u64, commands: Vec<Command>) -> Transaction {
    Transaction {
        id: TransactionId::new(id),
        actor: Actor::Human,
        label: ne("op"),
        commands,
    }
}

fn reg_patch(id: PatchNodeId) -> (StaticNodeRegistry, PatchGraph) {
    let mut reg = StaticNodeRegistry::new();
    let (kind, k) = (
        NodeKindId::new("synth.basic").unwrap(),
        ParamKey::new("cutoff").unwrap(),
    );
    let spec = ParamSpec::Float {
        min: FiniteF64::ZERO,
        max: FiniteF64::new(1.0).unwrap(),
        required: false,
    };
    let params = BTreeMap::from([(k.clone(), spec)]);
    reg.register(NodeSpec {
        kind: kind.clone(),
        ports: vec![],
        params,
    });
    let vals = BTreeMap::from([(k, ParamValue::Float(FiniteF64::ZERO))]);
    let node = PatchNode {
        id,
        kind,
        bypass: false,
        params: vals,
        extra_fields: BTreeMap::new(),
    };
    (reg, PatchGraph::new(node))
}

fn aclip(id: AudioClipId, asset_id: AudioAssetId) -> AudioClip {
    AudioClip {
        id,
        asset_id,
        name: ne("A"),
        start: Tick::ZERO,
        duration: TickDuration::new(PPQ * 4).unwrap(),
        source_offset_frames: 0,
        gain_db: GainDb::new(0.0).unwrap(),
        fade_in_ticks: 0,
        fade_out_ticks: 0,
        fade_curve: AudioFadeCurve::Linear,
        muted: false,
        stretch_mode: AudioStretchMode::Off,
        stretch_ratio_milli: StretchRatioMilli::UNITY,
        source_bpm_milli: None,
        extra_fields: BTreeMap::new(),
    }
}

fn lane_cmd(id: AutomationLaneId, target: AutomationTarget) -> Command {
    let lane = AutomationLane {
        id,
        target,
        enabled: true,
        points: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    };
    Command::UpsertAutomationLane { lane }
}

fn freeze(track_id: TrackId, asset_meta: FreezeAssetMeta) -> Command {
    Command::FreezeTrack {
        track_id,
        asset_meta,
    }
}

fn bounce(t: TrackId, mode: BounceTargetMode, clip: AudioClip, created: Option<Track>) -> Command {
    let options = BounceInPlaceOptions {
        track_id: t,
        range_ticks: None,
        tail_seconds: 1.0,
        target_mode: mode,
        normalize_peak_dbfs: None,
    };
    Command::BounceTrackInPlace {
        options,
        rendered_clip: clip,
        created_track: created,
    }
}

fn setup(wav: &[u8]) -> Ctx {
    let (nd, t, c, a) = (
        PatchNodeId::new(100),
        TrackId::new(1),
        ClipId::new(2),
        AudioAssetId::new(4),
    );
    let (reg, patch) = reg_patch(nd);
    let tb = Timebase::new(
        BpmMilli::new(120_000).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    );
    let mut bus = TransactionBus::new(
        Project::new(ne("E8"), tb),
        HistoryConfig::new(32).unwrap(),
        &reg,
    )
    .unwrap();
    let h = sha256_hex(wav);
    let asset = AudioAssetRef {
        id: a,
        name: ne("stem.wav"),
        relative_path: format!("{BUNDLE_ASSETS_DIR}/{h}.wav"),
        sample_rate_hz: 48_000,
        channels: 2,
        frame_count: 48_000,
        content_fnv1a_64: 0,
        extra_fields: BTreeMap::from([("sha256_hex".to_string(), json!(h))]),
    };
    let tgt = AutomationTarget::TrackNodeParam {
        track_id: t,
        node_id: nd,
        param_key: ParamKey::new("cutoff").unwrap(),
    };
    let cmds = vec![
        Command::AddTrack {
            track_id: t,
            name: ne("Lead"),
            gain_db: GainDb::new(0.0).unwrap(),
            pan: Pan::new(0.0).unwrap(),
            patch: patch.clone(),
        },
        Command::AddMidiClip {
            track_id: t,
            clip_id: c,
            name: ne("C"),
            start: Tick::ZERO,
            duration: TickDuration::new(PPQ * 4).unwrap(),
        },
        Command::RegisterAudioAsset { asset },
        lane_cmd(AutomationLaneId::new(6), tgt),
    ];
    bus.dispatch(tx(1, cmds), &reg).unwrap();
    let meta = FreezeAssetMeta {
        asset_id: a,
        sha256_hex: h,
        sample_rate: 48_000,
        channels: 2,
        frame_count: 48_000,
        tail_frames: 4_800,
        source_revision: 1,
    };
    Ctx {
        reg,
        bus,
        patch,
        meta,
    }
}

#[test]
fn frozen_track_write_protection_rejects_pre_fader_and_allows_post_fader() {
    let mut ctx = setup(b"RIFF_FROZEN_AUDIO_V1");
    let (t, c, n) = (TrackId::new(1), ClipId::new(2), NoteId::new(3));
    let (a, nd) = (AudioAssetId::new(4), PatchNodeId::new(100));

    let mut bad = ctx.meta.clone();
    bad.sha256_hex = "bad".to_string();
    assert!(matches!(
        ctx.exec(2, freeze(t, bad)),
        Err(BusError::Model(_))
    ));
    let meta = ctx.meta.clone();
    ctx.exec(3, freeze(t, meta)).unwrap();

    let arm = TrackRecordArm {
        armed: true,
        ..TrackRecordArm::default()
    };
    let blocked = vec![
        Command::ReplaceTrackPatch {
            track_id: t,
            patch: ctx.patch.clone(),
        },
        Command::SetPatchNodeParam {
            track_id: t,
            node_id: nd,
            key: ParamKey::new("cutoff").unwrap(),
            value: ParamValue::Float(FiniteF64::new(1.0).unwrap()),
        },
        Command::SetPatchNodeBypass {
            track_id: t,
            node_id: nd,
            bypass: true,
        },
        Command::RemoveMidiClip {
            track_id: t,
            clip_id: c,
        },
        Command::RemoveMidiNote {
            track_id: t,
            clip_id: c,
            note_id: n,
        },
        Command::SetTrackRecordArm {
            track_id: t,
            record_arm: arm,
        },
        Command::RemoveAudioClip {
            track_id: t,
            clip_id: AudioClipId::new(5),
        },
        Command::RemoveAudioAsset { asset_id: a },
        Command::RemoveAutomationLane {
            lane_id: AutomationLaneId::new(6),
        },
        bounce(
            t,
            BounceTargetMode::ReplaceClipsInPlace,
            aclip(AudioClipId::new(23), a),
            None,
        ),
    ];
    for (i, cmd) in blocked.into_iter().enumerate() {
        assert_eq!(
            ctx.exec(30 + i as u64, cmd).unwrap_err(),
            BusError::TrackFrozenWriteProtected { track_id: t }
        );
    }

    let allowed = vec![
        Command::SetTrackParams {
            track_id: t,
            name: Some(ne("F")),
            mute: Some(true),
            solo: Some(true),
            gain_db: Some(GainDb::new(-3.0).unwrap()),
            pan: Some(Pan::new(0.2).unwrap()),
        },
        Command::SetTrackColor {
            track_id: t,
            color_index: 5,
        },
        Command::SetTrackOutput {
            track_id: t,
            output_target: BusTarget::Master,
        },
        lane_cmd(
            AutomationLaneId::new(40),
            AutomationTarget::TrackGainDb { track_id: t },
        ),
    ];
    ctx.bus.dispatch(tx(99, allowed), &ctx.reg).unwrap();
}

#[test]
fn freeze_unfreeze_undo_redo_and_events_are_deterministic() {
    let mut ctx = setup(b"RIFF_UNDO_REDO");
    let (t, a, meta) = (TrackId::new(1), AudioAssetId::new(4), ctx.meta.clone());
    let pre = ctx.bus.snapshot().tracks.clone();
    let f_ev = vec![BusEvent::TrackFrozen {
        track_id: t,
        asset_id: a,
        sha256_hex: meta.sha256_hex.clone(),
    }];
    let u_ev = vec![BusEvent::TrackUnfrozen { track_id: t }];

    assert_eq!(ctx.exec(2, freeze(t, meta.clone())).unwrap().events, f_ev);
    let uo = ctx.bus.undo().unwrap();
    assert_eq!(uo.events, u_ev);
    assert_eq!(ctx.bus.snapshot().tracks, pre);
    assert_eq!(ctx.bus.redo().unwrap().events, f_ev);
    assert_eq!(
        ctx.bus
            .rollback_to_revision(uo.revision, Actor::Agent, ne("RB"))
            .unwrap()
            .events,
        u_ev
    );

    let pv = ctx
        .bus
        .begin_preview(tx(3, vec![freeze(t, meta)]), &ctx.reg)
        .unwrap();
    assert_eq!(ctx.bus.commit_preview(pv, &ctx.reg).unwrap().events, f_ev);
    assert_eq!(
        ctx.exec(4, Command::UnfreezeTrack { track_id: t })
            .unwrap()
            .events,
        u_ev
    );
    assert_eq!(ctx.bus.undo().unwrap().events, f_ev);
    assert_eq!(ctx.bus.redo().unwrap().events, u_ev);
}

#[test]
fn bounce_in_place_both_modes_events_and_undo_redo() {
    let wav = b"RIFF_BOUNCE_STEM";
    let mut ctx = setup(wav);
    let (_, bp) = reg_patch(PatchNodeId::new(101));
    let (src, dst, a) = (TrackId::new(1), TrackId::new(2), AudioAssetId::new(4));
    let (c1, c2, h) = (AudioClipId::new(15), AudioClipId::new(16), sha256_hex(wav));
    let before = ctx.bus.snapshot().tracks.clone();
    let bev = |d, c| {
        vec![BusEvent::TrackBouncedInPlace {
            source_track_id: src,
            target_track_id: d,
            clip_id: c,
            sha256_hex: h.clone(),
        }]
    };

    let b1 = bounce(
        src,
        BounceTargetMode::ReplaceClipsInPlace,
        aclip(c1, a),
        None,
    );
    assert_eq!(ctx.exec(2, b1).unwrap().events, bev(src, c1));
    assert!(ctx.bus.snapshot().tracks[&src].clips.is_empty());
    ctx.bus.undo().unwrap();
    assert_eq!(ctx.bus.snapshot().tracks, before);
    ctx.bus.redo().unwrap();

    let meta = ctx.meta.clone();
    ctx.exec(3, freeze(src, meta)).unwrap();
    let mut nt = ctx.bus.snapshot().tracks[&src].clone();
    (nt.id, nt.name, nt.patch, nt.freeze_state) = (dst, ne("B"), bp, TrackFreezeState::Unfrozen);
    nt.audio_clips.clear();
    let b2 = bounce(
        src,
        BounceTargetMode::NewAudioTrackMuteSource,
        aclip(c2, a),
        Some(nt),
    );
    assert_eq!(ctx.exec(4, b2).unwrap().events, bev(dst, c2));
    assert!(
        ctx.bus.snapshot().tracks[&src].mute
            && ctx.bus.snapshot().tracks[&dst]
                .audio_clips
                .contains_key(&c2)
    );
    ctx.bus.undo().unwrap();
    assert!(!ctx.bus.snapshot().tracks[&src].mute && !ctx.bus.snapshot().tracks.contains_key(&dst));
    ctx.bus.redo().unwrap();
    assert!(ctx.bus.snapshot().tracks[&src].mute && ctx.bus.snapshot().tracks.contains_key(&dst));
}

#[test]
fn udaw_bundle_freeze_sha256_validation_and_lenient_recovery() {
    let wav = b"RIFF_FROZEN_BUNDLE_48K".to_vec();
    let mut ctx = setup(&wav);
    let (t, c, a) = (TrackId::new(1), ClipId::new(2), AudioAssetId::new(4));
    let meta = ctx.meta.clone();
    ctx.exec(2, freeze(t, meta.clone())).unwrap();
    let project = (*ctx.bus.snapshot()).clone();
    let root = std::env::temp_dir().join(format!("e8_w1_bundle_{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let dir = root.join("session.udaw");
    let map = |b: Vec<u8>| BTreeMap::from([(a, b)]);
    let is_mm = |e: BundleError| matches!(e, BundleError::AssetChecksumMismatch { asset_id, .. } if asset_id == a);
    let check_lenient = || {
        let l = load_project_bundle_lenient(&dir, &ctx.reg).unwrap();
        assert_eq!(
            l.outcome.project.tracks[&t].freeze_state,
            TrackFreezeState::Unfrozen
        );
        assert!(l.outcome.project.tracks[&t].clips.contains_key(&c) && l.missing_assets.len() == 1);
    };

    assert!(is_mm(
        save_project_bundle(&dir, &project, &map(b"BAD".to_vec())).unwrap_err()
    ));
    let mut manifest = save_project_bundle(&dir, &project, &map(wav.clone())).unwrap();
    let ok = load_project_bundle(&dir, &ctx.reg).unwrap();
    assert!(
        ok.outcome.project.tracks[&t].freeze_state == TrackFreezeState::Frozen(meta)
            && ok.assets[&a] == wav
    );

    let disk = dir.join(&manifest.assets[&a].bundle_rel_path);
    let mut corrupt = wav.clone();
    corrupt[0] ^= 0xff;
    fs::write(&disk, &corrupt).unwrap();
    assert!(is_mm(load_project_bundle(&dir, &ctx.reg).unwrap_err()));
    check_lenient();

    fs::remove_file(&disk).unwrap();
    assert!(
        matches!(load_project_bundle(&dir, &ctx.reg), Err(BundleError::MissingAsset { asset_id, .. }) if asset_id == a)
    );
    check_lenient();

    let alt = b"RIFF_ALT_MANIFEST_ONLY".to_vec();
    let ah = sha256_hex(&alt);
    let arel = format!("{BUNDLE_ASSETS_DIR}/{ah}.wav");
    fs::write(dir.join(&arel), &alt).unwrap();
    let e = manifest.assets.get_mut(&a).unwrap();
    e.bundle_rel_path = arel;
    e.sha256_hex = ah;
    e.byte_len = alt.len() as u64;
    e.content_fnv1a_64 = unbound_daw_core::autosave::fnv1a_64(&alt);
    let json_str = serde_json::to_string(&manifest).unwrap();
    fs::write(dir.join(BUNDLE_MANIFEST_FILE), json_str).unwrap();
    assert!(is_mm(load_project_bundle(&dir, &ctx.reg).unwrap_err()));
    check_lenient();
    let _ = fs::remove_dir_all(&root);
}
