use assert_no_alloc::assert_no_alloc;
use unbound_daw_audio::{BridgeConfig, EngineCommand, create_audio_bridge};
use unbound_daw_core::comping::{TakeLaneGroupId, TakeLaneId};
use unbound_daw_core::folder_vca::VcaGroupId;
use unbound_daw_core::id::TrackId;
use unbound_daw_core::session_launcher::SceneId;
use unbound_daw_core::timebase::SampleRate;
use unbound_daw_dsp::{
    BlockOutput, CompiledRenderPlan, DspNodeRegistry, RenderSeed, build_demo_project,
};

#[test]
fn m6_wave3_audio_rt_all_8_commands_zero_alloc_and_telemetry() {
    let sr = SampleRate::new(48_000).expect("sr");
    let project = build_demo_project().expect("demo project");
    let registry = DspNodeRegistry::new();
    let plan = CompiledRenderPlan::compile(&project, sr, RenderSeed::new(77), &registry)
        .expect("compile plan");

    let (mut control, mut processor) = create_audio_bridge(sr, BridgeConfig::standard());
    control.push_plan(Box::new(plan)).expect("push plan");

    let track_id = TrackId::new(1);
    let scene_id = SceneId::new(1);
    let vca_id = VcaGroupId::new(1);
    let group_id = TakeLaneGroupId::new(1);
    let take_id = TakeLaneId::new(1);

    let commands = [
        EngineCommand::Play,
        EngineCommand::SetWorkspacePlaybackMode { is_session: true },
        EngineCommand::SessionLaunchSlot { track_id, scene_id },
        EngineCommand::SessionTriggerScene { scene_id },
        EngineCommand::SessionStopTrack { track_id },
        EngineCommand::SessionStopAll,
        EngineCommand::SetMidiFxBypass {
            track_id,
            bypass: true,
        },
        EngineCommand::SetVcaGroupGain {
            group_id: vca_id,
            gain_db: -3.0,
        },
        EngineCommand::SetCompingAuditionTake {
            group_id,
            take_id: Some(take_id),
        },
        EngineCommand::SetWorkspacePlaybackMode { is_session: false },
    ];
    for cmd in commands {
        control.send_command(cmd).expect("send command");
    }

    let mut out = BlockOutput::zeroed();
    processor.process_block(&mut out);

    assert_no_alloc(|| {
        for _ in 0..8 {
            processor.process_block(&mut out);
        }
    });

    let snap = control.latest_snapshot();
    assert!(!snap.m6.workspace_is_session);
    assert_eq!(snap.nan_inf_count, 0);
}
