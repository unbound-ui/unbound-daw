use super::{
    ArenaError, ArenaPolicy, HealthVerdict, RtSlabArena, SizeClassConfig, WatermarkLevel,
    default_daw_audio_arena_policy,
};

fn build_compact_policy(allow_fallback: bool) -> ArenaPolicy {
    ArenaPolicy {
        size_classes: vec![
            SizeClassConfig {
                class_id: 10,
                block_size_bytes: 64,
                block_capacity: 2,
                alignment_bytes: 64,
                high_watermark_bps: 5000,
                critical_watermark_bps: 9000,
                wcet_alloc_budget_ns: 200,
                wcet_free_budget_ns: 150,
                leak_age_cycles: 10,
            },
            SizeClassConfig {
                class_id: 20,
                block_size_bytes: 256,
                block_capacity: 2,
                alignment_bytes: 64,
                high_watermark_bps: 5000,
                critical_watermark_bps: 9000,
                wcet_alloc_budget_ns: 200,
                wcet_free_budget_ns: 150,
                leak_age_cycles: 10,
            },
        ],
        deferred_queue_capacity: 3,
        max_deferred_drain_per_cycle: 2,
        max_fragmentation_bps: 4000,
        total_wcet_budget_ns: 1000,
        allow_oversize_class_fallback: allow_fallback,
        max_generation_before_wrap: 5,
    }
}

#[test]
fn test_policy_validation_and_invalid_configs() {
    let default_policy = default_daw_audio_arena_policy();
    assert!(
        default_policy.validate().is_ok(),
        "默认音频实时内存池策略应当通过校验"
    );

    let mut empty_policy = default_policy.clone();
    empty_policy.size_classes.clear();
    assert_eq!(
        empty_policy.validate(),
        Err(ArenaError::EmptySizeClasses),
        "空尺寸档位策略必须被拒绝"
    );

    let mut bad_align = default_policy.clone();
    bad_align.size_classes[0].alignment_bytes = 24;
    assert!(
        matches!(
            bad_align.validate(),
            Err(ArenaError::InvalidAlignment { .. })
        ),
        "非 2 的幂对齐值必须被拒绝"
    );

    let mut non_monotonic = default_policy.clone();
    non_monotonic.size_classes[1].block_size_bytes = 64;
    assert!(
        matches!(
            non_monotonic.validate(),
            Err(ArenaError::NonMonotonicBlockSize { .. })
        ),
        "未严格递增的尺寸档位必须被拒绝"
    );

    let mut bad_watermark = default_policy;
    bad_watermark.size_classes[0].high_watermark_bps = 9500;
    bad_watermark.size_classes[0].critical_watermark_bps = 8000;
    assert!(
        matches!(
            bad_watermark.validate(),
            Err(ArenaError::InvalidWatermarkThresholds { .. })
        ),
        "高水位大于临界水位的倒挂配置必须被拒绝"
    );
}

#[test]
fn test_rt_allocate_and_deallocate_o1_lifecycle() {
    let mut arena = match RtSlabArena::new(default_daw_audio_arena_policy()) {
        Ok(instance) => instance,
        Err(err) => {
            assert!(false, "初始化默认内存池不应失败：{}", err);
            return;
        }
    };

    let r1 = match arena.allocate_rt(48, 1001) {
        Ok(receipt) => receipt,
        Err(err) => {
            assert!(false, "小块分配不应失败：{}", err);
            return;
        }
    };
    assert_eq!(r1.assigned_class_id, 0, "48 字节应命中 64 字节档位");
    assert_eq!(r1.internal_waste_bytes, 16, "内部碎片浪费字节应精确为 16");
    assert!(!r1.used_fallback_class, "正常命中主档位不应触发回退");

    let r2 = match arena.allocate_rt(200, 1002) {
        Ok(receipt) => receipt,
        Err(err) => {
            assert!(false, "中块分配不应失败：{}", err);
            return;
        }
    };
    assert_eq!(r2.assigned_class_id, 1, "200 字节应命中 256 字节档位");

    let d1 = match arena.deallocate_rt(r1.handle) {
        Ok(receipt) => receipt,
        Err(err) => {
            assert!(false, "释放合法句柄不应失败：{}", err);
            return;
        }
    };
    assert_eq!(d1.next_generation, 2, "释放后槽位代际号应递增为 2");

    let r3 = match arena.allocate_rt(32, 1003) {
        Ok(receipt) => receipt,
        Err(err) => {
            assert!(false, "复用刚释放槽位不应失败：{}", err);
            return;
        }
    };
    assert_eq!(
        r3.handle.slot_index, r1.handle.slot_index,
        "空闲链表 LIFO 头插应 O(1) 复用刚归还槽位"
    );
    assert_eq!(r3.handle.generation, 2, "复用槽位必须携带新代际号 2");

    let integrity = match arena.verify_integrity() {
        Ok(report) => report,
        Err(err) => {
            assert!(false, "完整性校验不应失败：{}", err);
            return;
        }
    };
    assert_eq!(integrity.total_in_use_slots, 2, "当前应有 2 个活跃占用槽位");
}

#[test]
fn test_generation_handle_blocks_aba_and_double_free() {
    let mut arena = match RtSlabArena::new(build_compact_policy(false)) {
        Ok(instance) => instance,
        Err(err) => {
            assert!(false, "初始化紧凑策略内存池不应失败：{}", err);
            return;
        }
    };

    let first = match arena.allocate_rt(60, 77) {
        Ok(receipt) => receipt,
        Err(err) => {
            assert!(false, "首次分配不应失败：{}", err);
            return;
        }
    };

    assert!(
        arena.deallocate_rt(first.handle).is_ok(),
        "首次归还合法句柄应当成功"
    );

    let replay_err = arena.deallocate_rt(first.handle);
    assert!(
        matches!(replay_err, Err(ArenaError::GenerationMismatch { .. })),
        "陈旧句柄重放必须触发代际校验失败"
    );

    let second = match arena.allocate_rt(60, 88) {
        Ok(receipt) => receipt,
        Err(err) => {
            assert!(false, "二次分配复用槽位不应失败：{}", err);
            return;
        }
    };
    assert_eq!(
        second.handle.slot_index, first.handle.slot_index,
        "应复用同一槽位"
    );
    assert_eq!(second.handle.generation, 2, "新分配应使用递增后的代际号");

    let aba_err = arena.deallocate_rt(first.handle);
    assert!(
        matches!(aba_err, Err(ArenaError::GenerationMismatch { .. })),
        "槽位被复用后使用旧代际句柄释放必须被 ABA 防护拦截"
    );

    let mut wrong_owner = second.handle;
    wrong_owner.owner_tag = 999;
    let owner_err = arena.deallocate_rt(wrong_owner);
    assert!(
        matches!(owner_err, Err(ArenaError::OwnerTagMismatch { .. })),
        "错误归属标签必须被拦截"
    );
}

#[test]
fn test_class_exhaustion_and_oversize_fallback() {
    let mut strict_arena = match RtSlabArena::new(build_compact_policy(false)) {
        Ok(instance) => instance,
        Err(err) => {
            assert!(false, "初始化严格模式内存池不应失败：{}", err);
            return;
        }
    };

    assert!(strict_arena.allocate_rt(32, 1).is_ok(), "第 1 块分配应成功");
    assert!(strict_arena.allocate_rt(32, 1).is_ok(), "第 2 块分配应成功");
    let overflow = strict_arena.allocate_rt(32, 1);
    assert!(
        matches!(
            overflow,
            Err(ArenaError::ClassExhausted { class_id: 10, .. })
        ),
        "禁用回退时档位耗尽必须返回满池溢出错误"
    );

    let mut fallback_arena = match RtSlabArena::new(build_compact_policy(true)) {
        Ok(instance) => instance,
        Err(err) => {
            assert!(false, "初始化回退模式内存池不应失败：{}", err);
            return;
        }
    };

    assert!(
        fallback_arena.allocate_rt(32, 1).is_ok(),
        "主档位第 1 块应成功"
    );
    assert!(
        fallback_arena.allocate_rt(32, 1).is_ok(),
        "主档位第 2 块应成功"
    );
    let promoted = match fallback_arena.allocate_rt(32, 1) {
        Ok(receipt) => receipt,
        Err(err) => {
            assert!(false, "启用回退时应升级到 256 字节档位：{}", err);
            return;
        }
    };
    assert_eq!(promoted.assigned_class_id, 20, "应回退分配到档位 20");
    assert!(promoted.used_fallback_class, "回退标记必须为真");
    assert_eq!(
        promoted.internal_waste_bytes, 224,
        "升级档位后内部浪费应为 224 字节"
    );

    let health = fallback_arena.evaluate_health_and_wcet();
    assert_eq!(
        health.fallback_alloc_count, 1,
        "健康报告应记录 1 次档位回退"
    );
}

#[test]
fn test_cross_thread_deferred_reclamation_and_bounded_drain() {
    let mut arena = match RtSlabArena::new(build_compact_policy(true)) {
        Ok(instance) => instance,
        Err(err) => {
            assert!(false, "初始化延迟回收测试内存池不应失败：{}", err);
            return;
        }
    };

    let h1 = match arena.allocate_rt(40, 10) {
        Ok(r) => r.handle,
        Err(err) => {
            assert!(false, "分配 h1 不应失败：{}", err);
            return;
        }
    };
    let h2 = match arena.allocate_rt(40, 10) {
        Ok(r) => r.handle,
        Err(err) => {
            assert!(false, "分配 h2 不应失败：{}", err);
            return;
        }
    };
    let h3 = match arena.allocate_rt(120, 20) {
        Ok(r) => r.handle,
        Err(err) => {
            assert!(false, "分配 h3 不应失败：{}", err);
            return;
        }
    };
    let h4 = match arena.allocate_rt(120, 20) {
        Ok(r) => r.handle,
        Err(err) => {
            assert!(false, "分配 h4 不应失败：{}", err);
            return;
        }
    };

    assert_eq!(
        arena.enqueue_deferred_reclaim(h1, 2),
        Ok(1),
        "首个跨线程延迟回收应入队成功"
    );
    assert!(
        matches!(
            arena.enqueue_deferred_reclaim(h1, 2),
            Err(ArenaError::DuplicateDeferredReclaim { .. })
        ),
        "同一句柄重复提交延迟回收必须被拦截"
    );
    assert!(
        matches!(
            arena.deallocate_rt(h1),
            Err(ArenaError::DuplicateDeferredReclaim { .. })
        ),
        "已在延迟回收队列中的槽位禁止再次在实时线程直接释放"
    );

    assert_eq!(
        arena.enqueue_deferred_reclaim(h2, 3),
        Ok(2),
        "第 2 条延迟回收应入队"
    );
    assert_eq!(
        arena.enqueue_deferred_reclaim(h3, 4),
        Ok(3),
        "第 3 条延迟回收应入队"
    );
    assert!(
        matches!(
            arena.enqueue_deferred_reclaim(h4, 5),
            Err(ArenaError::DeferredQueueFull { capacity: 3 })
        ),
        "延迟回收队列满时必须返回队列已满错误"
    );

    let first_drain = match arena.drain_deferred_reclamations(None) {
        Ok(report) => report,
        Err(err) => {
            assert!(false, "首次有界回收不应失败：{}", err);
            return;
        }
    };
    assert_eq!(
        first_drain.reclaimed_count, 2,
        "受单周期上限 2 约束，本轮应回收 2 项"
    );
    assert_eq!(
        first_drain.remaining_pending_count, 1,
        "队列中应剩余 1 项待下周期回收"
    );
    assert!(
        first_drain.truncated_by_cycle_budget,
        "达到周期预算上限时应标记截断"
    );

    let second_drain = match arena.drain_deferred_reclamations(None) {
        Ok(report) => report,
        Err(err) => {
            assert!(false, "二次回收不应失败：{}", err);
            return;
        }
    };
    assert_eq!(second_drain.reclaimed_count, 1, "第二周期应清空剩余 1 项");
    assert_eq!(second_drain.remaining_pending_count, 0, "清空后队列应为空");
    assert!(
        arena.verify_integrity().is_ok(),
        "延迟回收后完整性校验必须通过"
    );
}

#[test]
fn test_high_watermark_and_leak_audit_snapshot() {
    let mut arena = match RtSlabArena::new(build_compact_policy(false)) {
        Ok(instance) => instance,
        Err(err) => {
            assert!(false, "初始化泄漏审计测试内存池不应失败：{}", err);
            return;
        }
    };

    let leak_receipt = match arena.allocate_rt(50, 501) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "分配测试块不应失败：{}", err);
            return;
        }
    };
    assert_eq!(
        leak_receipt.watermark_level,
        WatermarkLevel::High,
        "占用 1/2 达到 5000 万分比应触发高水位预警"
    );

    arena.advance_audio_cycle(12);
    let fresh_receipt = match arena.allocate_rt(200, 502) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "分配新块不应失败：{}", err);
            return;
        }
    };
    assert_eq!(fresh_receipt.handle.owner_tag, 502, "归属标签应正确记录");

    let snapshot = arena.audit_leaks(None);
    assert_eq!(snapshot.audit_cycle, 12, "审计周期应为 12");
    assert_eq!(snapshot.total_active_blocks, 2, "活跃块总数应为 2");
    assert_eq!(snapshot.suspect_count, 1, "仅有存活 12 周期的块超过阈值 10");
    assert_eq!(snapshot.suspect_block_bytes, 64, "可疑泄漏字节应为 64");
    assert_eq!(
        snapshot.suspects[0].handle, leak_receipt.handle,
        "泄漏审计必须精准命中超时句柄"
    );

    let owner_501 = snapshot.owner_summaries.get(&501);
    assert!(owner_501.is_some(), "归属汇总表必须包含标签 501");
    if let Some(summary) = owner_501 {
        assert_eq!(
            summary.suspect_block_count, 1,
            "标签 501 应有 1 个泄漏嫌疑块"
        );
        assert_eq!(
            summary.oldest_age_cycles, 12,
            "标签 501 最老块存活周期应为 12"
        );
    }
}

#[test]
fn test_fragmentation_and_wcet_budget_evaluation() {
    let mut policy = build_compact_policy(true);
    policy.max_fragmentation_bps = 2000;
    policy.total_wcet_budget_ns = 100;

    let mut arena = match RtSlabArena::new(policy) {
        Ok(instance) => instance,
        Err(err) => {
            assert!(false, "初始化健康评估内存池不应失败：{}", err);
            return;
        }
    };

    let r = match arena.allocate_rt(8, 300) {
        Ok(receipt) => receipt,
        Err(err) => {
            assert!(false, "小请求分配不应失败：{}", err);
            return;
        }
    };
    let _ = arena.deallocate_rt(r.handle);
    let _ = arena.allocate_rt(8, 300);

    let report = arena.evaluate_health_and_wcet();
    assert!(
        report.overall_fragmentation_bps > 8000,
        "8 字节占用 64 字节块时内部碎片率应高于 8000 万分比"
    );
    assert!(
        report.wcet_budget_exceeded,
        "总耗时预算 100 纳秒应判定为超支"
    );
    assert_eq!(
        report.verdict,
        HealthVerdict::Critical,
        "触发总耗时预算超支时健康评级必须为严重告警"
    );
}

#[test]
fn test_deterministic_reset_invalidates_stale_handles_and_restores_integrity() {
    let mut arena = match RtSlabArena::new(build_compact_policy(false)) {
        Ok(instance) => instance,
        Err(err) => {
            assert!(false, "初始化重置测试内存池不应失败：{}", err);
            return;
        }
    };

    let h1 = match arena.allocate_rt(48, 900) {
        Ok(r) => r.handle,
        Err(err) => {
            assert!(false, "分配 h1 不应失败：{}", err);
            return;
        }
    };
    let h2 = match arena.allocate_rt(48, 900) {
        Ok(r) => r.handle,
        Err(err) => {
            assert!(false, "分配 h2 不应失败：{}", err);
            return;
        }
    };
    assert!(
        arena.enqueue_deferred_reclaim(h2, 9).is_ok(),
        "入队待回收块应当成功"
    );

    arena.deterministic_reset();
    assert_eq!(arena.reset_epoch(), 1, "确定性重置后纪元计数应递增为 1");
    assert_eq!(
        arena.deferred_pending_len(),
        0,
        "重置后延迟回收队列必须清空"
    );

    let stale_res = arena.deallocate_rt(h1);
    assert!(
        matches!(stale_res, Err(ArenaError::GenerationMismatch { .. })),
        "确定性重置前的旧句柄在重置后必须失效"
    );

    let after_reset = match arena.allocate_rt(48, 901) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "重置后应能从头按序分配：{}", err);
            return;
        }
    };
    assert_eq!(
        after_reset.handle.slot_index, 0,
        "重置后首个分配槽位应确定性回归 0"
    );
    assert_eq!(
        after_reset.handle.generation, 2,
        "重置后槽位代际号应递增为 2"
    );

    let integrity = arena.verify_integrity();
    assert!(integrity.is_ok(), "确定性重置并分配后完整性校验必须通过");
}

#[test]
fn test_generation_wraparound_and_zero_byte_request_boundary() {
    let mut arena = match RtSlabArena::new(build_compact_policy(false)) {
        Ok(instance) => instance,
        Err(err) => {
            assert!(false, "初始化边界测试内存池不应失败：{}", err);
            return;
        }
    };

    assert_eq!(
        arena.allocate_rt(0, 1),
        Err(ArenaError::ZeroAllocationRequest),
        "零字节分配请求必须返回明确错误"
    );
    assert!(
        matches!(
            arena.allocate_rt(1024, 1),
            Err(ArenaError::RequestExceedsLargestClass { .. })
        ),
        "超过最大档位字节数的请求必须被拒绝"
    );

    let mut observed_wrap_to_one = false;
    for _ in 0..6 {
        let receipt = match arena.allocate_rt(64, 42) {
            Ok(r) => r,
            Err(err) => {
                assert!(false, "循环分配不应失败：{}", err);
                return;
            }
        };
        let released = match arena.deallocate_rt(receipt.handle) {
            Ok(d) => d,
            Err(err) => {
                assert!(false, "循环释放不应失败：{}", err);
                return;
            }
        };
        if released.next_generation == 1 {
            observed_wrap_to_one = true;
        }
    }

    assert!(
        observed_wrap_to_one,
        "达到代际上限后必须安全回绕到非零起始值 1"
    );
    let report = arena.evaluate_health_and_wcet();
    assert!(
        report.generation_wrap_count >= 1,
        "健康报告应记录代际回绕次数"
    );
}
