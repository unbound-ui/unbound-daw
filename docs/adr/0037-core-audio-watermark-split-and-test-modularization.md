# 0037：Core/Audio 高水位拆分治理与集成测试模块化（< 600 LOC）

**Status**: accepted

我们决定在 Epoch 7 Track A（Milestone `#19`，Spec Issue `#146`，基线 `main` @ `16a52ba91aea19db2551137639524f91d5ebcaa2`）中，对 `crates/unbound-daw-audio` 的临界高水位源码文件 `src/bridge.rs`（`575` LOC）与 `crates/unbound-daw-core/tests/integration/` 下三个已突破 `600` LOC 水位的集成测试文件实施前置目录化拆分（`A7-1` Core/Audio 部分），在零公开 API 破坏、零实时堆分配回归、严格维持每 crate 单一 `tests/integration/main.rs` 入口与 `.pengj-templates/gate.toml` 5-crate 布局门禁的前提下，将全部目标源码子文件控制在 `< 450` LOC、全部测试子文件控制在 `< 600` LOC 以内。具体确立四项架构决策：

1. **`crates/unbound-daw-audio/src/bridge.rs`（`575` LOC）目录化拆解方案（目标单文件 `< 450` LOC）**：
   - **现状根因**：基线 `main` @ `16a52ba9` 中，`crates/unbound-daw-audio/src/bridge.rs` 达到 `575` LOC（距非 UI 源码 `600` LOC 硬红线仅剩 `25` LOC 余量），单文件同时承载桥接配置与工厂构造、控制线程无锁队列封装（`AudioEngineController`）、实时音频线程块处理与 `64` 帧平滑交叉淡化（`AudioRenderProcessor::process_block` / `try_swap_plan` / `try_apply_automation_patches`），以及实时三频分频与轨道/总线表头快照聚合（`publish_snapshot`）。任何后续音频线程遥测或桥接扩展都会直接击穿 `600` LOC 红线。
   - **目标目录结构（全部子文件严格 `< 450` LOC，公开符号 100% 兼容）**：
     - `crates/unbound-daw-audio/src/bridge/mod.rs`（目标 `<= 120` LOC）：
       - 声明内部子模块 `mod controller;`、`mod processor;`、`mod snapshot_publish;`；
       - 保留 100% 既有公开常量与重导出：`pub const PLAN_CROSSFADE_FRAMES: usize = 64;`、`pub struct BridgeConfig`（`new`、`standard`）、`pub use controller::AudioEngineController;`、`pub use processor::AudioRenderProcessor;` 及 `pub fn create_audio_bridge(sample_rate: SampleRate, config: BridgeConfig) -> (AudioEngineController, AudioRenderProcessor)`；
       - 共享模块内常量 `pub(super) const EVENT_SCRATCH_CAP: usize = 256;` 与 `const MIN_AUTOMATION_PATCH_QUEUE_CAPACITY: usize = 16;`；
       - `crates/unbound-daw-audio/src/lib.rs` 中既有 `pub use bridge::{AudioEngineController, AudioRenderProcessor, BridgeConfig, PLAN_CROSSFADE_FRAMES, create_audio_bridge};` 零改动通过。
     - `crates/unbound-daw-audio/src/bridge/controller.rs`（目标 `<= 120` LOC）：
       - 承载控制面结构体 `AudioEngineController` 及其全部非实时队列管理方法：`drain_retired_plans`、`push_plan`、`push_plan_without_drain`、`drain_retired_automation_patches`、`push_automation_patch`、`push_automation_patch_without_drain`、`send_command`、`latest_snapshot`；
       - 提供 `pub(super) fn new(...)` 供 `bridge/mod.rs::create_audio_bridge` 构造。
     - `crates/unbound-daw-audio/src/bridge/processor.rs`（目标 `<= 280` LOC）：
       - 承载实时渲染面结构体 `AudioRenderProcessor`（内部状态字段按 `pub(super)` 仅向同域 `snapshot_publish` 开放）；
       - 承载 `sample_rate`、`record_xrun`、`record_callback_metrics`、`process_block`（命令出队映射至 `event_scratch`、`RenderKernel::process_block`、`PLAN_CROSSFADE_FRAMES` 线性交叉淡化）及无锁退役/热切换辅助 `try_apply_automation_patches`、`try_retire_old_plan`、`try_swap_plan`。
     - `crates/unbound-daw-audio/src/bridge/snapshot_publish.rs`（目标 `<= 160` LOC）：
       - 以 `impl AudioRenderProcessor` 扩展块承载 `pub(super) fn publish_snapshot(&mut self, out: &BlockOutput)`，负责逐采样峰值/RMS/削波/NaN-Inf 统计、`ThreeBandCrossover` 三频段能量累加、轨道/总线 `ChannelMeterSnapshot` 固定数组填充（`MAX_METER_TRACKS` / `MAX_METER_BUSES`）与 `TripleBuffer` 写入。
   - **实时线程零分配不变量**：拆分仅调整模块组织，严禁在 `processor.rs` 或 `snapshot_publish.rs` 引入任何动态集合（`Vec` / `String` / `Box`）分配或锁原语；所有临时事件缓冲（`event_scratch: [KernelEvent; 256]`）、旧计划块缓冲（`old_block_scratch: BlockOutput`）与表头数组保持栈/预分配定长布局，继续通过 `crates/unbound-daw-audio/tests/integration/` 中 `assert_no_alloc` 1024 块实时零分配门禁。

2. **`crates/unbound-daw-core/tests/integration/` 超 `600` LOC 测试文件目录化拆解方案**：
   - **现状根因**：当前 `crates/unbound-daw-core/tests/integration/` 中已有三个测试文件超过 `600` LOC 治理水位：`e4_smf_autosave.rs`（`23,302` B）、`e5_wave0_contracts.rs`（`33,078` B）与 `e6_wave0_contracts.rs`（`21,671` B）。单文件混合多个领域断言与测试夹具，既推高增量阅读与审阅成本，也违反单文件 `< 600` LOC 的可持续水位约束。
   - **单入口与 5-Crate 门禁硬约束**：
     - `.pengj-templates/gate.toml` 已锁定全部 5 个 crate 的 `test_layout.forbid_scattered_dirs = ["crates/unbound-daw-core/tests", "crates/unbound-daw-dsp/tests", "crates/unbound-daw-audio/tests", "crates/unbound-daw-mcp/tests", "crates/unbound-daw/tests"]`，且 CI 工作流 `.github/workflows/gate.yml` 的「校验集成测试合并布局」禁止在 `tests/` 根目录散落任何独立 `.rs` 测试文件；
     - 因此，三个超限文件全部在 `crates/unbound-daw-core/tests/integration/` 目录内部重构为 Rust 同名目录模块（`<suite>/mod.rs` + 语义子模块），`crates/unbound-daw-core/tests/integration/main.rs` 继续作为唯一集成测试二进制入口，既有 `mod e4_smf_autosave;`、`mod e5_wave0_contracts;`、`mod e6_wave0_contracts;` 声明保持 100% 稳定，不新增任何独立测试二进制。
   - **三组测试目录拆分边界（全部子文件严格 `< 600` LOC，测试函数名与断言 100% 等价保留）**：
     - `crates/unbound-daw-core/tests/integration/e4_smf_autosave/`（替代原 `e4_smf_autosave.rs`）：
       - `mod.rs`（目标 `<= 160` LOC）：声明 `mod autosave_recovery;`、`mod smf_roundtrip;`、`mod smf_validation;`，提供 `pub(super)` 共享夹具（`build_registry`、`unique_temp_dir`、`build_two_track_project`、`collect_track_notes`、`make_smf`、`NoteSpec`、`TrackNotes`）；
       - `smf_roundtrip.rs`（目标 `<= 180` LOC）：承载 `smf_format1_and_format0_lossless_roundtrip`、`smf_running_status_note_on_vel_zero_and_non_960_ppq_mapping`；
       - `smf_validation.rs`（目标 `<= 280` LOC）：承载 `smf_warnings_and_unclosed_note_policies`、`smf_rejects_malformed_and_out_of_budget_inputs`；
       - `autosave_recovery.rs`（目标 `<= 160` LOC）：承载 `autosave_rotation_corrupt_slot_fallback_and_recovery_actions`。
     - `crates/unbound-daw-core/tests/integration/e5_wave0_contracts/`（替代原 `e5_wave0_contracts.rs`）：
       - `mod.rs`（目标 `<= 160` LOC）：声明 `mod automix_and_patch;`、`mod commands_and_diff;`、`mod midi_and_audio_clip;`，提供 `pub(super)` 共享夹具（`test_registry`、`minimal_output_patch`、`sample_detailed_report`）；
       - `midi_and_audio_clip.rs`（目标 `<= 240` LOC）：承载 `id_allocator_supports_e5_identifiers`、`midi_record_contracts_quantize_and_roundtrip`、`audio_clip_waveform_peaks_and_validation`；
       - `automix_and_patch.rs`（目标 `<= 220` LOC）：承载 `automix_contracts_validate_and_roundtrip`、`audio_to_patch_candidate_view_backward_compatible_json`；
       - `commands_and_diff.rs`（目标 `<= 420` LOC）：承载 `e5_commands_undo_redo_schema_v1_compat_and_extra_fields`、`diff_overlay_snapshot_covers_multitrack_automix_changes`。
     - `crates/unbound-daw-core/tests/integration/e6_wave0_contracts/`（替代原 `e6_wave0_contracts.rs`）：
       - `mod.rs`（目标 `<= 120` LOC）：声明 `mod bundle_and_record;`、`mod tempo_map_and_acoustic;`，提供 `pub(super)` 共享夹具（`unique_temp_dir`、`sample_project_with_assets`、`sample_detailed_report`）；
       - `bundle_and_record.rs`（目标 `<= 280` LOC）：承载 `bundle_sha256_vectors_save_dedup_and_load_modes`、`audio_record_state_machine_validation_and_hotplug_roundtrip`；
       - `tempo_map_and_acoustic.rs`（目标 `<= 280` LOC）：承载 `tempo_map_validation_bar_beat_and_tick_seconds_sample_conversions`、`export_acoustic_summary_and_schema_v1_compat`。

3. **Wave 0 冻结边界与 Wave 1A 严格文件围栏**：
   - **Wave 0（串行共享契约冻结）**对测试入口的唯一改动：
     - 在 `crates/unbound-daw-core/tests/integration/main.rs` 注册 `mod e7_wave0_contracts;` 与 `mod e7_track_a;`（同时提交 `e7_wave0_contracts.rs` 契约测试与空桩文件 `e7_track_a.rs` 保证 Wave 0 `cargo test --workspace` 全绿）；
     - 既有 `mod e4_smf_autosave;`、`mod e5_wave0_contracts;`、`mod e6_wave0_contracts;` 声明由 Wave 0 维持原样，Wave 1A 在目录内完成单文件→目录模块替换时无需触碰 `main.rs`，彻底消除与 Track B/C 的并行合并冲突。
   - **Wave 1A（Track A 严格独占围栏）**：
     - 允许修改/新增：`crates/unbound-daw-audio/src/bridge.rs`（替换为 `crates/unbound-daw-audio/src/bridge/{mod.rs,controller.rs,processor.rs,snapshot_publish.rs}`）、`crates/unbound-daw-core/tests/integration/e4_smf_autosave*`、`e5_wave0_contracts*`、`e6_wave0_contracts*`、`e7_track_a*`、`crates/unbound-daw-audio/tests/integration/**`（在 `crates/unbound-daw-audio/tests/integration/main.rs` 挂载 `mod e7_bridge_modular_parity;`）；
     - 严禁触碰：`crates/unbound-daw-core/tests/integration/main.rs`、`crates/unbound-daw-mcp/**`、`crates/unbound-daw/**`、`.github/**`、`Cargo.toml`、`Cargo.lock`。

4. **安全、依赖与验收门禁红线**：
   - 全仓严格维持 **0 `unsafe`**、**0 `extern`**、**0 解释性源码注释**（严禁 `.rs` 中出现 `//`、`///`、`//!`、`/* */`）；
   - `crates/unbound-daw-audio` 维持零 `unbound-ui` / GPU / WebView 依赖；`crates/unbound-daw-core` 维持零 `cpal` / `tokio` / `midir` / `rfd` / UI 依赖；
   - 新增拆解等价性回归测试 `crates/unbound-daw-audio/tests/integration/e7_bridge_modular_parity.rs`（挂载至 `audio/tests/integration/main.rs`），验证 `BridgeConfig::standard()`、`AudioEngineController` 计划/自动化补丁退役、`PLAN_CROSSFADE_FRAMES` 64 帧交叉淡化逐采样一致、`record_callback_metrics` 与 `1024` 块连续 `process_block` 的 `assert_no_alloc` 零堆分配断言；
   - 全仓静态水位校验：`crates/unbound-daw-audio/src/bridge/*.rs` 全部 `< 450` LOC；`crates/unbound-daw-core/tests/integration/**/*.rs` 全部 `< 600` LOC；`cargo test --workspace` 全绿且测试总数不低于拆分前基线。

## Considered Options

- **将 `e4_smf_autosave.rs` 等拆分为 `tests/` 根目录下的独立集成测试二进制**：直接触发 `.pengj-templates/gate.toml` 的 `forbid_scattered_dirs` 与 CI 布局门禁失败，且每个独立测试文件都会额外链接一份测试二进制，显著拉长双平台编译时间；在 `tests/integration/` 下采用目录模块既保留单一测试二进制，又使每个子文件保持高内聚与 `< 600` LOC。
- **在 Wave 0 顺带把三个测试文件拆成平铺模块并在 `main.rs` 新增 8 条 `mod` 声明**：会放大 Wave 0 串行窗口与评审面；利用 Rust 同名目录模块（`foo.rs` → `foo/mod.rs`）特性，Wave 0 只需注册 `e7_wave0_contracts` 与 `e7_track_a`，测试重构完全由 Wave 1A 并行吞吐，零冲突。
- **将 `crates/unbound-daw-audio/src/bridge.rs` 按行号机械切分为 `bridge_part1.rs` / `bridge_part2.rs`**：丧失控制面、实时渲染面与表头快照聚合的架构边界，后续排查无锁队列或实时零分配问题仍需跨文件跳转；按 `mod.rs` / `controller.rs` / `processor.rs` / `snapshot_publish.rs` 职责域拆分后，实时热路径完全收敛于 `processor.rs` 与 `snapshot_publish.rs`，静态审计边界清晰。

## Consequences

- `crates/unbound-daw-audio/src/bridge/**` 彻底脱离 `575` LOC 临界水位，单文件 `< 450` LOC，实时热路径与控制面队列职责边界清晰隔离。
- `crates/unbound-daw-core/tests/integration/` 全部测试子文件回落至 `< 600` LOC 以下，同时 100% 维持单一 `tests/integration/main.rs` 入口与 5-crate `forbid_scattered_dirs` 门禁。
- 公开符号、重导出路径与既有测试覆盖率 100% 向后兼容，为 Epoch 7 Track A/B/C 的并行推进与后续音频扩展提供稳定的代码水位基座。
