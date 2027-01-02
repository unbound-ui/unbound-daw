use super::{
    BankSelectLatch, LivePatchBankSpec, PatchAddress, PatchDescriptor, PatchPreloadError,
    PreloadBudgetConfig, PreloadPriority, ResidentState, TailState,
};

fn make_patch(
    msb: u8,
    lsb: u8,
    program: u8,
    name: &str,
    bytes: u64,
    idle_ms: u64,
    hard_ms: u64,
) -> PatchDescriptor {
    let addr = match PatchAddress::new(msb, lsb, program) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "创建测试音色地址失败：{err}");
            loop {}
        }
    };
    match PatchDescriptor::new(
        addr,
        name.to_owned(),
        bytes,
        64,
        idle_ms,
        hard_ms,
        PreloadPriority::Lookahead,
    ) {
        Ok(desc) => desc,
        Err(err) => {
            assert!(false, "创建测试音色描述失败：{err}");
            loop {}
        }
    }
}

fn make_budget(
    max_bytes: u64,
    max_patches: usize,
    max_loads: usize,
    max_tails: usize,
) -> PreloadBudgetConfig {
    match PreloadBudgetConfig::new(max_bytes, max_patches, max_loads, max_tails) {
        Ok(cfg) => cfg,
        Err(err) => {
            assert!(false, "创建测试预算配置失败：{err}");
            loop {}
        }
    }
}

#[test]
fn patch_address_and_bank_latch_mapping() {
    let mut latch = BankSelectLatch::default();
    assert_eq!(latch.set_msb(2), Ok(()));
    assert_eq!(latch.set_lsb(5), Ok(()));
    let addr = latch.commit_program(17);
    assert!(addr.is_ok());
    if let Ok(resolved) = addr {
        assert_eq!(resolved.bank_msb(), 2);
        assert_eq!(resolved.bank_lsb(), 5);
        assert_eq!(resolved.program(), 17);
        assert_eq!(resolved.combined_bank(), (2 << 7) | 5);
        assert_eq!(resolved.linear_index(), ((2 << 7 | 5) << 7) | 17);
    }

    assert_eq!(
        latch.set_msb(128),
        Err(PatchPreloadError::InvalidBankMsb { value: 128 })
    );
    assert_eq!(
        latch.set_lsb(200),
        Err(PatchPreloadError::InvalidBankLsb { value: 200 })
    );
    assert_eq!(
        latch.commit_program(128),
        Err(PatchPreloadError::InvalidProgram { value: 128 })
    );
}

#[test]
fn preload_queue_respects_priority_and_budget_eviction() {
    let mut spec = LivePatchBankSpec::new(make_budget(200, 3, 2, 4));
    let p1 = make_patch(0, 0, 1, "钢琴", 100, 500, 5000);
    let p2 = make_patch(0, 0, 2, "电钢", 100, 500, 5000);
    let p3 = make_patch(0, 0, 3, "弦乐", 100, 500, 5000);
    let a1 = p1.address();
    let a2 = p2.address();
    let a3 = p3.address();

    assert_eq!(spec.register_patch(p1), Ok(()));
    assert_eq!(spec.register_patch(p2), Ok(()));
    assert_eq!(spec.register_patch(p3), Ok(()));

    assert_eq!(
        spec.enqueue_preload(a1, PreloadPriority::Background),
        Ok(true)
    );
    assert_eq!(
        spec.enqueue_preload(a2, PreloadPriority::Lookahead),
        Ok(true)
    );
    assert_eq!(
        spec.enqueue_preload(a3, PreloadPriority::Immediate),
        Ok(true)
    );
    assert_eq!(
        spec.enqueue_preload(a1, PreloadPriority::NextCue),
        Ok(false)
    );

    assert_eq!(spec.begin_next_load(), Ok(Some(a3)));
    assert_eq!(spec.begin_next_load(), Ok(Some(a1)));
    assert_eq!(spec.begin_next_load(), Ok(None));

    assert_eq!(spec.complete_load(a3), Ok(()));
    assert_eq!(spec.complete_load(a1), Ok(()));
    assert_eq!(spec.used_memory_bytes(), 200);
    assert_eq!(spec.resident_count(), 2);

    assert_eq!(spec.begin_next_load(), Ok(Some(a2)));
    assert_eq!(spec.complete_load(a2), Ok(()));
    assert_eq!(spec.resident_state(a3), ResidentState::Unloaded);
    assert_eq!(spec.resident_state(a1), ResidentState::Resident);
    assert_eq!(spec.resident_state(a2), ResidentState::Resident);
    assert_eq!(spec.used_memory_bytes(), 200);
}

#[test]
fn patch_oversize_and_load_failure_return_chinese_errors() {
    let mut spec = LivePatchBankSpec::new(make_budget(100, 2, 1, 2));
    let huge = make_patch(0, 1, 1, "巨型交响", 150, 500, 5000);
    let err = spec.register_patch(huge);
    assert!(matches!(
        err,
        Err(PatchPreloadError::PatchExceedsBudget { .. })
    ));
    if let Err(reason) = err {
        assert!(reason.to_string().contains("超出总内存预算"));
    }

    let ok_patch = make_patch(0, 1, 2, "合成垫音", 80, 500, 5000);
    let addr = ok_patch.address();
    assert_eq!(spec.register_patch(ok_patch), Ok(()));
    assert_eq!(
        spec.enqueue_preload(addr, PreloadPriority::NextCue),
        Ok(true)
    );
    assert_eq!(spec.begin_next_load(), Ok(Some(addr)));
    assert_eq!(spec.fail_load(addr), Ok(()));
    assert_eq!(spec.resident_state(addr), ResidentState::Failed);
    assert_eq!(spec.used_memory_bytes(), 0);
}

#[test]
fn patch_remain_preserves_sustained_tail_and_blocks_eviction() {
    let mut spec = LivePatchBankSpec::new(make_budget(200, 3, 2, 2));
    let p1 = make_patch(1, 0, 1, "主钢琴", 100, 400, 2000);
    let p2 = make_patch(1, 0, 2, "弦乐群", 100, 400, 2000);
    let p3 = make_patch(1, 0, 3, "铜管组", 100, 400, 2000);
    let a1 = p1.address();
    let a2 = p2.address();
    let a3 = p3.address();

    assert_eq!(spec.register_patch(p1), Ok(()));
    assert_eq!(spec.register_patch(p2), Ok(()));
    assert_eq!(spec.register_patch(p3), Ok(()));

    assert_eq!(spec.preload_immediately(a1), Ok(()));
    assert_eq!(spec.preload_immediately(a2), Ok(()));

    assert_eq!(spec.set_bank_msb(0, 1), Ok(()));
    assert_eq!(spec.set_bank_lsb(0, 0), Ok(()));
    let first = spec.program_change(0, 1);
    assert!(first.is_ok());
    assert_eq!(spec.resident_state(a1), ResidentState::Pinned);

    assert_eq!(spec.set_sustain_pedal(0, true), Ok(()));
    assert_eq!(spec.note_on(0, 60), Ok(()));
    assert_eq!(spec.note_off(0, 60), Ok(()));

    let switched = spec.program_change(0, 2);
    assert!(switched.is_ok());
    let tail_id = match switched {
        Ok(outcome) => {
            assert_eq!(outcome.previous_patch, Some(a1));
            assert_eq!(outcome.new_patch, a2);
            outcome.retained_tail_id
        }
        Err(_) => None,
    };
    assert!(tail_id.is_some());
    assert_eq!(spec.resident_state(a1), ResidentState::Pinned);
    assert_eq!(spec.resident_state(a2), ResidentState::Pinned);

    let blocked = spec.preload_immediately(a3);
    assert!(matches!(
        blocked,
        Err(PatchPreloadError::InsufficientEvictableMemory { .. })
    ));

    if let Some(id) = tail_id {
        assert_eq!(spec.release_tail_pedal(id), Ok(()));
        assert_eq!(
            spec.tail_entry(id).map(|entry| entry.state()),
            Some(TailState::Releasing)
        );
        assert_eq!(spec.advance_clock(399), Ok(Vec::new()));
        assert_eq!(spec.advance_clock(400), Ok(vec![id]));
    }

    assert_eq!(spec.resident_state(a1), ResidentState::Resident);
    assert_eq!(spec.active_tail_count(), 0);
    assert_eq!(spec.preload_immediately(a3), Ok(()));
    assert_eq!(spec.resident_state(a1), ResidentState::Unloaded);
    assert_eq!(spec.resident_state(a3), ResidentState::Resident);
}

#[test]
fn dangling_tail_reclaimed_by_hard_timeout() {
    let mut spec = LivePatchBankSpec::new(make_budget(200, 2, 2, 1));
    let p1 = make_patch(0, 0, 10, "风琴", 100, 300, 1000);
    let p2 = make_patch(0, 0, 11, "吉他", 100, 300, 1000);
    let a1 = p1.address();
    let a2 = p2.address();

    assert_eq!(spec.register_patch(p1), Ok(()));
    assert_eq!(spec.register_patch(p2), Ok(()));
    assert_eq!(spec.preload_immediately(a1), Ok(()));
    assert_eq!(spec.preload_immediately(a2), Ok(()));

    assert_eq!(spec.set_bank_msb(3, 0), Ok(()));
    assert_eq!(spec.set_bank_lsb(3, 0), Ok(()));
    assert!(spec.program_change(3, 10).is_ok());
    assert_eq!(spec.note_on(3, 64), Ok(()));

    let switched = spec.program_change(3, 11);
    let tail_id = match switched {
        Ok(outcome) => outcome.retained_tail_id,
        Err(_) => None,
    };
    assert!(tail_id.is_some());

    assert_eq!(spec.advance_clock(999), Ok(Vec::new()));
    assert_eq!(spec.active_tail_count(), 1);
    let reclaimed = spec.advance_clock(1000);
    assert_eq!(reclaimed, Ok(tail_id.into_iter().collect()));
    assert_eq!(spec.active_tail_count(), 0);
    assert_eq!(spec.resident_state(a1), ResidentState::Resident);
}

#[test]
fn cancel_preload_and_clock_regression_guard() {
    let mut spec = LivePatchBankSpec::new(make_budget(200, 2, 1, 2));
    let p1 = make_patch(0, 2, 4, "贝斯", 100, 300, 1000);
    let a1 = p1.address();

    assert_eq!(spec.register_patch(p1), Ok(()));
    assert_eq!(
        spec.enqueue_preload(a1, PreloadPriority::Background),
        Ok(true)
    );
    assert_eq!(spec.queued_len(), 1);
    assert!(spec.cancel_preload(a1));
    assert_eq!(spec.queued_len(), 0);
    assert_eq!(spec.resident_state(a1), ResidentState::Unloaded);

    assert_eq!(spec.advance_clock(500), Ok(Vec::new()));
    assert_eq!(
        spec.advance_clock(499),
        Err(PatchPreloadError::ClockRegression {
            current_ms: 500,
            provided_ms: 499,
        })
    );
}
