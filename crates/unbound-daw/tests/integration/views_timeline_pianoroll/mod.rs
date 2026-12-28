mod meters_and_layout;
mod piano_roll;
mod timeline;
mod workspace_shell;

use unbound_daw::views::viewmodel::{WorkspaceAction, compile_workspace_action};
use unbound_daw_core::bus::{Actor, HistoryConfig, TransactionBus};
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_dsp::DspNodeRegistry;

fn new_test_bus() -> TransactionBus {
    let timebase = Timebase::new(
        BpmMilli::new(120_000).expect("valid bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("valid sig"),
    );
    let project = Project::new(NonEmptyString::new("测试工程").expect("name"), timebase);
    let registry = DspNodeRegistry::new();
    TransactionBus::new(project, HistoryConfig::new(64).expect("history"), &registry)
        .expect("init bus")
}

fn commit_action(bus: &mut TransactionBus, action: &WorkspaceAction) {
    let snap = bus.snapshot();
    let tx = compile_workspace_action(&snap, action, Actor::Human)
        .expect("compile action")
        .expect("expected transaction");
    let registry = DspNodeRegistry::new();
    let _ = bus.dispatch(tx, &registry).expect("dispatch transaction");
}
