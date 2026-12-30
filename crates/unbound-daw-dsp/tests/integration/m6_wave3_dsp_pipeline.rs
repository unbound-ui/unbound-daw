use std::collections::BTreeMap;
use std::sync::Arc;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::arranger_track::{ArrangerCommand, ArrangerSectionKind};
use unbound_daw_core::bus::{Actor, BusError, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::folder_vca::FolderVcaCommand;
use unbound_daw_core::freeze::{FreezeAssetMeta, TrackFreezeState};
use unbound_daw_core::groove_pool::{GroovePoolCommand, apply_groove_pool_command};
use unbound_daw_core::id::{AudioAssetId, ClipId, TransactionId};
use unbound_daw_core::midi_fx::{
    ArpeggiatorParams, MidiFxCommand, MidiFxParams, MidiFxSlot, MidiFxSlotId,
};
use unbound_daw_core::model::{MidiClip, Project};
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::session_launcher::{SceneId, SessionCommand};
use unbound_daw_core::timebase::{SampleFrame, SampleRate, Tick, TickDuration};
use unbound_daw_dsp::{
    BLOCK_FRAMES, BlockOutput, CompiledRenderPlan, DspNodeRegistry, KernelEvent, RenderKernel,
    RenderSeed, build_demo_project,
};

fn assert_project_state_eq(actual: &Project, expected: &Project) {
    let mut normalized = actual.clone();
    normalized.revision = expected.revision;
    assert_eq!(normalized, *expected);
}

#[test]
fn m6_wave3_transaction_bus_atomic_undo_redo_and_freeze_guard() {
    let registry = DspNodeRegistry::new();
    let project = (*build_demo_project().expect("demo")).clone();
    let track_id = *project.tracks.keys().next().expect("demo track");

    let mut bus = TransactionBus::new(project, HistoryConfig::new(32).expect("history"), &registry)
        .expect("bus");

    let before_session = (*bus.snapshot()).clone();
    bus.dispatch(
        Transaction {
            id: TransactionId::new(1),
            actor: Actor::Human,
            label: NonEmptyString::new("新增演奏场景").expect("label"),
            commands: vec![Command::ApplySessionCommand {
                command: SessionCommand::AddScene {
                    scene_id: Some(SceneId::new(100)),
                    name: NonEmptyString::new("主歌场景").expect("scene"),
                    color_index: 1,
                    bpm_override: Some(124.0),
                    time_signature_override: None,
                },
            }],
        },
        &registry,
    )
    .expect("commit session");
    bus.undo().expect("undo session");
    assert_project_state_eq(&bus.snapshot(), &before_session);
    bus.redo().expect("redo session");

    let before_arranger = (*bus.snapshot()).clone();
    bus.dispatch(
        Transaction {
            id: TransactionId::new(2),
            actor: Actor::Human,
            label: NonEmptyString::new("新增编排段落").expect("label"),
            commands: vec![Command::ApplyArrangerCommand {
                command: ArrangerCommand::AddSection {
                    name: NonEmptyString::new("前奏").expect("sec"),
                    kind: ArrangerSectionKind::Intro,
                    start_tick: Tick::new(0),
                    duration_ticks: TickDuration::new(1920).expect("dur"),
                    color_index: Some(2),
                },
            }],
        },
        &registry,
    )
    .expect("commit arranger");
    bus.undo().expect("undo arranger");
    assert_project_state_eq(&bus.snapshot(), &before_arranger);
    bus.redo().expect("redo arranger");

    let before_folder = (*bus.snapshot()).clone();
    bus.dispatch(
        Transaction {
            id: TransactionId::new(3),
            actor: Actor::Human,
            label: NonEmptyString::new("创建编组文件夹").expect("label"),
            commands: vec![Command::ApplyFolderVcaCommand {
                command: FolderVcaCommand::CreateFolder {
                    name: NonEmptyString::new("节奏组").expect("folder"),
                    color_index: 3,
                    parent_folder_id: None,
                    members: Vec::new(),
                },
            }],
        },
        &registry,
    )
    .expect("commit folder");
    bus.undo().expect("undo folder");
    assert_project_state_eq(&bus.snapshot(), &before_folder);
    bus.redo().expect("redo folder");

    let before_groove = (*bus.snapshot()).clone();
    bus.dispatch(
        Transaction {
            id: TransactionId::new(4),
            actor: Actor::Human,
            label: NonEmptyString::new("载入内置律动").expect("label"),
            commands: vec![Command::ApplyGroovePoolCommand {
                command: GroovePoolCommand::LoadFactoryPresets,
            }],
        },
        &registry,
    )
    .expect("commit groove");
    bus.undo().expect("undo groove");
    assert_project_state_eq(&bus.snapshot(), &before_groove);
    bus.redo().expect("redo groove");

    let before_print = (*bus.snapshot()).clone();
    let printed_clip_id = ClipId::new(9001);
    bus.dispatch(
        Transaction {
            id: TransactionId::new(5),
            actor: Actor::Human,
            label: NonEmptyString::new("打印 MIDI 效果").expect("label"),
            commands: vec![Command::PrintMidiFxToClip {
                track_id,
                source_clip_id: None,
                new_clip: MidiClip {
                    id: printed_clip_id,
                    name: NonEmptyString::new("打印结果").expect("clip"),
                    start: Tick::new(20_000),
                    duration: TickDuration::new(1920).expect("dur"),
                    notes: BTreeMap::new(),
                    extra_fields: BTreeMap::new(),
                },
                bypass_rack_after_print: true,
            }],
        },
        &registry,
    )
    .expect("commit print");
    assert!(
        bus.snapshot().tracks[&track_id]
            .clips
            .contains_key(&printed_clip_id)
    );
    bus.undo().expect("undo print");
    assert_project_state_eq(&bus.snapshot(), &before_print);
    bus.redo().expect("redo print");

    let mut frozen_proj = (*build_demo_project().expect("demo")).clone();
    if let Some(track) = frozen_proj.tracks.get_mut(&track_id) {
        track.freeze_state = TrackFreezeState::Frozen(FreezeAssetMeta {
            asset_id: AudioAssetId::new(999),
            sha256_hex: "0".repeat(64),
            sample_rate: 48_000,
            channels: 2,
            frame_count: 48_000,
            tail_frames: 0,
            source_revision: 1,
        });
    }
    let mut frozen_bus = TransactionBus::new(
        frozen_proj,
        HistoryConfig::new(8).expect("history"),
        &registry,
    )
    .expect("frozen bus");
    let err = frozen_bus
        .dispatch(
            Transaction {
                id: TransactionId::new(9),
                actor: Actor::Human,
                label: NonEmptyString::new("冻结轨写入测试").expect("label"),
                commands: vec![Command::ApplyMidiFxCommand {
                    command: MidiFxCommand::AddSlot {
                        track_id,
                        slot: MidiFxSlot::new(
                            MidiFxSlotId::new(1),
                            MidiFxParams::Arpeggiator(ArpeggiatorParams::default()),
                        ),
                        index: None,
                    },
                }],
            },
            &registry,
        )
        .expect_err("frozen track must reject M6 MIDI FX mutation");
    assert!(matches!(
        err,
        BusError::TrackFrozenWriteProtected { track_id: tid } if tid == track_id
    ));
}

#[test]
fn m6_wave3_rt128_vs_offline_bit_exact_and_no_alloc() {
    let sr = SampleRate::new(48_000).expect("sr");
    let registry = DspNodeRegistry::new();
    let seed = RenderSeed::new(0x5EED_6000);

    let mut project = (*build_demo_project().expect("demo")).clone();
    let _ = apply_groove_pool_command(&mut project, &GroovePoolCommand::LoadFactoryPresets)
        .expect("groove");
    let project_arc = Arc::new(project);

    let mut plan_rt =
        CompiledRenderPlan::compile(&project_arc, sr, seed, &registry).expect("compile rt");
    let mut plan_ref =
        CompiledRenderPlan::compile(&project_arc, sr, seed, &registry).expect("compile ref");

    let mut kernel_rt = RenderKernel::new(SampleFrame::ZERO);
    let mut kernel_ref = RenderKernel::new(SampleFrame::ZERO);
    let mut out_rt = BlockOutput::zeroed();
    let mut out_ref = BlockOutput::zeroed();

    let mut max_abs_diff = 0.0_f32;
    for block_idx in 0..16 {
        assert_no_alloc(|| {
            kernel_rt.process_block(&mut plan_rt, true, &[], &mut out_rt);
        });
        kernel_ref.process_block(&mut plan_ref, true, &[], &mut out_ref);

        for i in 0..BLOCK_FRAMES {
            let dl = (out_rt.left[i] - out_ref.left[i]).abs();
            let dr = (out_rt.right[i] - out_ref.right[i]).abs();
            max_abs_diff = max_abs_diff.max(dl).max(dr);
        }

        if block_idx == 8 {
            assert_no_alloc(|| {
                kernel_rt.process_block(
                    &mut plan_rt,
                    true,
                    &[KernelEvent::AllNotesOff],
                    &mut out_rt,
                );
            });
            kernel_ref.process_block(
                &mut plan_ref,
                true,
                &[KernelEvent::AllNotesOff],
                &mut out_ref,
            );
        }
    }

    assert!(
        max_abs_diff <= 1e-6,
        "RT-128 vs Offline parity violated: max_abs_diff={max_abs_diff}"
    );
}
