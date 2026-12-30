mod acoustic_telemetry;
mod audio_to_patch;
mod capability_convergence;
mod concurrency_diff_overlay;
mod e4_audio_to_patch_session;
mod e5_automix_session;
mod e5_session_modular_parity;
mod e6_mcp_service_modular_parity;
mod e7_arrangement_mastering;
mod e7_optimizer_and_tempo;
mod e8_w1_mcp_freeze;
mod m13_w2_mcp_v2_e2e;
mod m4_perf_export;
mod m8_consolidation;
mod m8_music_theory;
mod m8_patch_synth_v2;
mod m8_ref_master_mix;
mod m8_semantic_timbre;
mod midi_expr;
mod preview_rollback;
mod protocol;
mod sampler_mastering;
mod transactions;

use unbound_daw_core::bus::{Actor, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::diff::compute_detailed_project_diff;
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, SampleRate, Tick, TickRange, TimeSignature, Timebase,
};
use unbound_daw_dsp::registry::DspNodeRegistry;
use unbound_daw_dsp::telemetry::{AcousticReport, analyze_stereo_slices};
use unbound_daw_mcp::{MCP_PROTOCOL_VERSION, SERVER_NAME, ServerInfo};

#[test]
fn mcp_shell_links_core_and_dsp_contracts() {
    let info = ServerInfo::current();
    assert_eq!(info.name, SERVER_NAME);
    assert_eq!(info.protocol_version, MCP_PROTOCOL_VERSION);

    let registry = DspNodeRegistry::new();
    let specs: Vec<_> = registry.iter_specs().collect();
    assert!(!specs.is_empty());

    let timebase = Timebase::new(
        BpmMilli::new(120_000).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    );
    let project = Project::new(NonEmptyString::new("Wave0 Shell").unwrap(), timebase);
    let mut bus = TransactionBus::new(project, HistoryConfig::new(16).unwrap(), &registry).unwrap();
    let before = bus.snapshot();

    let mut alloc = before.id_allocator.clone();
    let tx_id = alloc.allocate_transaction().unwrap();
    let tx = Transaction {
        id: tx_id,
        actor: Actor::Agent,
        label: NonEmptyString::new("Enable loop").unwrap(),
        commands: vec![Command::SetLoopRegion {
            enabled: true,
            range: Some(TickRange::new(Tick::new(0), Tick::new(3840)).unwrap()),
        }],
    };
    let session = bus.begin_preview(tx, &registry).unwrap();
    assert_eq!(session.step_count(), 1);
    assert!(!session.detailed_diff().is_empty());

    let outcome = bus.commit_preview(session, &registry).unwrap();
    assert_eq!(outcome.revision.get(), 1);
    let detailed = compute_detailed_project_diff(&before, &bus.snapshot());
    assert!(detailed.summary.project_metadata_changed);

    let report = analyze_stereo_slices(
        &[0.25, -0.25, 0.5, -0.5],
        &[0.25, -0.25, 0.5, -0.5],
        SampleRate::new(48_000).unwrap(),
    );
    let json = serde_json::to_string(&report).unwrap();
    let decoded: AcousticReport = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, report);
}
