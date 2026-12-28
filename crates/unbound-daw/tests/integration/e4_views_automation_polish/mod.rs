mod automation;
mod layout_and_copy;
mod sound_match_and_recovery;

use unbound_daw_core::bus::{HistoryConfig, TransactionBus};
use unbound_daw_dsp::{DspNodeRegistry, build_demo_project};

fn new_demo_bus() -> TransactionBus {
    let project = (*build_demo_project().expect("demo project")).clone();
    let registry = DspNodeRegistry::new();
    TransactionBus::new(project, HistoryConfig::new(64).expect("history"), &registry)
        .expect("init bus")
}
