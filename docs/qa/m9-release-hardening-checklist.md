# M9 商业发布级工程加固检查表

> 适用范围：`unbound-daw` M9 里程碑发布前总验收（关联 Design-RFC `#352` / 工单 `#396`）
> 工程红线：100% 纯 Rust、核心/音频 crate 零 UI/GPU 依赖、0 `unsafe` / 0 `extern`、源码零解释性注释、`clippy::all -D warnings` 全绿。

## 1. 实时音频长时 Soak 压测门禁

- [ ] **变长回调混合压测**：`SoakRunner` 在 `[64, 128, 192, 256, 512]` 混合帧长下完成等效 ≥ 20 秒连续渲染（发布前长时基线跑满等效 10 分钟），`observed_min_frames == 64` 且 `observed_max_frames == 512`。
- [ ] **零 XRun 与零非有限采样**：`xrun_count == 0`、`nan_inf_count == 0`、`max_true_peak_dbtp.is_finite()`。
- [ ] **并发计划热切换与无持续背压**：压测期间并发推送多轮 `CompiledRenderPlan` 热切换并持续回收 `retired_rx`，验证 `plan_swaps_rejected_queue_full == 0`、`sustained_backpressure == false`（连续趋势窗 `swap_deferred_delta` 无单调持续堆积）。
- [ ] **并发快照落盘一致性**：并发线程周期读取 `EngineSnapshot` 与 `RealtimePerfSnapshot` 并序列化落盘，产出文件均可无损反序列化且无撕裂数据。
- [ ] **P50/P95/P99 耗时预算门槛**：`p50_us <= p95_us <= p99_us <= max_us`；Release 档标称负载下 `p99_budget_ratio < 0.60`。
- [ ] **复现命令**：
  - 定向 Soak 与零分配门禁：`cargo nextest run --no-tests=fail -p unbound-daw-audio -E 'test(m9_rt_soak_and_alloc)'`
  - 全量音频 crate 门禁：`cargo nextest run --no-tests=fail -p unbound-daw-audio`

## 2. RT 回调零堆分配自动化门禁

- [ ] **全局分配拦截生效**：`crates/unbound-daw-audio/tests/integration/main.rs` 启用 `assert_no_alloc::AllocDisabler` 作为 `#[global_allocator]`。
- [ ] **常规渲染与变长适配零分配**：`SoakRunner::run_rt_step`（覆盖 `VariableBlockAdapter::fill_interleaved`、`AudioRenderProcessor::process_block_unmeasured`、`TruePeakMeter`、`RealtimeBudgetMonitor` 与 `TelemetryPublisher`）在 `assert_no_alloc` 闭包内 0 次堆分配。
- [ ] **计划热切换交叉淡变期零分配**：连续推送新计划触发 `PLAN_CROSSFADE_FRAMES` 交叉淡变期间，RT 线程零分配、零加锁，旧计划全部经无锁队列交由控制线程 `drain_retired_plans()` 释放。
- [ ] **生产代码零污染**：零分配断言仅存在于集成测试与 dev-dependencies，不向生产库引入 `unsafe` 或运行时全局分配器钩子。

## 3. 自动保存、抗锁原子写与崩溃恢复（M9-1 / M9-4 联调项）

- [ ] **Windows 瞬时锁重试**：模拟杀软/索引器瞬时 `PermissionDenied` / `WouldBlock` 锁句柄，确定性指数退避后原子保存成功，无残留 `.tmp`/`.bak` 孤儿文件。
- [ ] **会话租约锁与崩溃判定**：`session.lock.json` 准确区分正常退出、异常强杀崩溃与另一存活实例并发打开。
- [ ] **Manifest 损坏自愈**：`snapshot_manifest.json` 损坏或最新 Delta 帧截断时，可从磁盘健康帧自动重建清单并无损回退至最高健康检查点。
- [ ] **恢复对话框闭环**：启动命中崩溃恢复候选时正确引导用户选择“恢复 / 备份 / 丢弃”，且文案通过 `[ui_copy]` 门禁。

## 4. 异常工程诊断与原件隔离修复（M9-2 / M9-4 联调项）

- [ ] **原件隔离优先**：任何修复写盘前均先落盘 `.quarantine/<name>.<unix_ms>.corrupt.json` 并校验 SHA-256 与损坏原件逐字节一致。
- [ ] **L1/L2/L3 故障夹具全覆盖**：BOM/尾部截断、缺失 `schema_version`、悬空 `audio_asset_id`/`group_bus_id`、NaN 参数、越界 `id_allocator` 均能产出结构化 `ProjectRepairReport` 且修复后通过 `decode_json` + `validate`。

## 5. 跨平台音频/MIDI 热插拔与录音保护（M9-3 联调项）

- [ ] **处理器无损回收**：流停止或设备热拔出后可完整回收 `AudioRenderProcessor` 并切换至 `NullClock` 或新硬件流，零卡音（自动触发 `AllNotesOff`）。
- [ ] **采样率自适应重协商**：48kHz 设备拔出切回 44.1kHz 默认设备时不崩溃停机，正常触发采样率变更事件与计划重编译。
- [ ] **录音残片安全封存**：录音期间输入流断连立即封存已录入环形缓冲音频帧，生成可恢复 Partial Take。

## 6. 无障碍、视觉闭环与发版流水线自检

- [ ] **真机无障碍矩阵**：完成 `docs/qa/accessibility-verification-matrix.md` 中 NVDA（Windows）/ VoiceOver（macOS）/ Orca（Linux）五大核心路径实机核验与签收。
- [ ] **静态门禁全绿**：
  - `cargo fmt --all -- --check`
  - `cargo clippy --workspace --all-targets -- -D warnings`
  - `cargo nextest run --workspace`
  - 注释门禁与 `[ui_copy]` 门禁全绿，禁止任何跳视觉门禁豁免标记。
- [ ] **视觉覆盖闭环**：`node .github/visual-scenarios/check-visual-coverage.mjs --self-test` 与 `verify-visual-upload.mjs --self-test` 全绿；桌面 UI 变更完成双主题（Dark + Light）与 1.5× HiDPI 实拍并上传校验 HTTP 200。
- [ ] **发版流水线演练**：`.github/workflows/release.yml` `dry_run = true` 在 Windows + Linux 双平台全绿，包含 `smoke_cmd` 无头自检与独立调试符号归档校验。

## 7. 发布签收结论

| 检查维度 | 负责人 / 自动化来源 | 状态 | 证据链接（CI Run / PR / Discussion） |
| --- | --- | --- | --- |
| RT Soak 与零分配门禁 | CI `gate` / `m9_rt_soak_and_alloc` | [ ] 待签收 | — |
| 自动保存与崩溃恢复 | M9-1 / M9-4 | [ ] 待签收 | — |
| 异常工程诊断与修复 | M9-2 / M9-4 | [ ] 待签收 | — |
| 音频/MIDI 热插拔加固 | M9-3 | [ ] 待签收 | — |
| 真机无障碍验收矩阵 | QA 真机核验 | [ ] 待签收 | — |
| 发版流水线 Dry-Run | M9-6 / `release.yml` | [ ] 待签收 | — |
