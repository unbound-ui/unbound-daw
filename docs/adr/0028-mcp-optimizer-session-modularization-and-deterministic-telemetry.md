# 0028：MCP 寻优会话前瞻模块化拆分方案与确定性声学遥测约束

**Status**: accepted

我们决定在 Epoch 5 Wave 1B 落地 Auto-Mix（ADR-0027）的同时，对 `crates/unbound-daw-mcp` 实施前瞻性模块化拆分与确定性声学遥测治理：将已达 `949 LOC` 的 `crates/unbound-daw-mcp/src/optimizer/session.rs` 拆分为高内聚目录模块 `optimizer/session/`，将新增 Auto-Mix 引擎、工具与宿主编排独立拆分至专属子模块以防 `service/mod.rs`（`1,268 LOC`）与 `protocol/schema.rs`（`607 LOC`）继续膨胀，并确立跨 Linux / Windows 双平台的离线声学遥测与寻优确定性硬约束。具体确立四项架构决策：

1. **`crates/unbound-daw-mcp/src/optimizer/session.rs`（949 LOC）前瞻目录拆分方案**：
   - **现状根因**：当前 `optimizer/session.rs` 单文件承载 949 LOC（`34,601 B`），将配置与状态数据定义（L1–L358）、候选命令与幽灵态叠加构建（L359–L456）、四阶段有界分步搜索调度（L457–L772）、候选评估与 Top-K 排序（L773–L890）以及终态收口与快照投影（L891–L949）耦合在一起，超出单文件 `< 450` LOC 的健康维护阈值。
   - **目标目录结构（全部子模块职责单一、严格 `< 450` LOC、零公开 API 破坏）**：
     - `crates/unbound-daw-mcp/src/optimizer/session/mod.rs`（目标 `<= 120` LOC）：声明子模块并保持 100% 既有公开重导出（`AudioToPatchSession`、`AudioToPatchSessionConfig`、`AudioToPatchInputSource`、`MAX_SESSION_CANDIDATES`、`DEFAULT_STEP_BATCH_SIZE`、`MAX_STEP_BATCH_SIZE`、`compute_candidate_confidence`）；
     - `crates/unbound-daw-mcp/src/optimizer/session/state.rs`（目标 `<= 280` LOC）：定义 `AudioToPatchInputSource`、`AudioToPatchSessionConfig`、`SearchPhase` 与 `AudioToPatchSession` 结构体字段、`start()` 输入/预算校验与初始化、`failed()` 构造器、全部只读 accessor 及阶段跃迁方法（`sync_review_overlay`、`set_preview_state`、`mark_applied`、`mark_rolled_back`）；
     - `crates/unbound-daw-mcp/src/optimizer/session/runner.rs`（目标 `<= 360` LOC）：承载确定性有界搜索步进循环——`step_batch()`、`run_to_completion()`、`has_budget()`、`step_once()`（`Baseline`、`WarmStart`、`CoordinateSearch`、`RandomPerturbation` 四阶段推进）与 `evaluate_candidate()`；
     - `crates/unbound-daw-mcp/src/optimizer/session/preview.rs`（目标 `<= 180` LOC）：承载 `candidate_commands()`、`build_candidate_diff_overlay()`、`record_feasible_candidate()`（Top-K 去重、确定性排序）与 `compute_candidate_confidence()`；
     - `crates/unbound-daw-mcp/src/optimizer/session/snapshot.rs`（目标 `<= 120` LOC）：承载 `finish_search()` 收尾状态裁决、`snapshot()` 不可变投影构造与 `stop_reason_str()` 映射。
   - **零回归契约**：外部模块（`optimizer/mod.rs`、`service/mod.rs`、`tools/optimize.rs` 与全部集成测试）的导入路径与方法签名保持 100% 原样兼容，拆分后既有 `audio_to_patch` 与 `e4_audio_to_patch_session` 测试零改动全绿。

2. **Auto-Mix 高内聚模块布局与 `service/` / `protocol/` 防膨胀约束**：
   - **独立 `crates/unbound-daw-mcp/src/automix/` 目录模块（全员 `< 450` LOC）**：不将多轨混音逻辑混入单轨 `optimizer/session/`，而是建立平行目录模块并复用 `optimizer::search::SplitMix64` 与 `telemetry_gate` 原语：
     - `automix/mod.rs`（`<= 120` LOC）：模块导出、预算常量与默认目标/权重构造；
     - `automix/masking.rs`（`<= 280` LOC）：单轨 Stem 隔离快照构造、6 频段频谱掩蔽度计算、角色权重矩阵与 `AutoMixMaskingFinding` 确定性排序；
     - `automix/space.rs`（`<= 320` LOC）：跨轨混音台（`gain_db`/`pan`）、既有 `fx.parametric_eq`、既有 `BusSend` 与既有 `master_fx`/`bus_fx` 限幅器的白盒参数空间提取、候选投影与 `Vec<Command>` 生成；
     - `automix/objective.rs`（`<= 240` LOC）：目标 LUFS / True Peak / 动态范围 / 频谱掩蔽度复合目标函数、统一 `AcousticGatePolicy` 合并校验与置信度投影；
     - `automix/session.rs`（`<= 380` LOC）：8 态 `AutoMixSession` 状态机、三阶段有界分步推进、增量 Stem 缓存、Top-3 候选表、可解释 `AutoMixTrackAdjustment` 清单与 `DiffOverlaySnapshot` 导出。
   - **宿主与协议层增量拆分（防大文件继续膨胀）**：
     - 工具分发新增 `crates/unbound-daw-mcp/src/tools/automix.rs`（`<= 320` LOC），在 `tools/mod.rs` 注册 6 个 `daw_automix_*` 路由；
     - `McpSessionHost` 现有 `service/mod.rs` 已达 `1,268 LOC`，Wave 1B 将 Auto-Mix 宿主编排（全局互斥校验、`PreviewSession` 挂载、双重乐观锁 `apply`/`rollback`）独立落于 `crates/unbound-daw-mcp/src/service/automix.rs`（`<= 360` LOC），不向 `service/mod.rs` 追加巨量实现体；
     - 协议 Schema 将新增的 `daw_automix_*`（及顺带补齐的 `daw_audio_to_patch_*`）工具与资源描述符抽离至 `crates/unbound-daw-mcp/src/protocol/session_schema.rs`（`<= 350` LOC），由 `protocol/schema.rs` 聚合返回，确保所有新增/改动文件均 `< 450` LOC。

3. **确定性声学遥测与跨平台一致性硬约束（Linux & Windows）**：
   - **彻底杜绝非确定性输入与集合遍历**：
     - 参数空间提取、轨道遍历、Stem 渲染与命令构建一律基于 `BTreeMap` / `BTreeSet` 或按 `(TrackId, PatchNodeId, ParamKey)` 显式升序排列，**严禁依赖 `HashMap` / `HashSet` 的随机哈希迭代顺序**；
     - 随机数流严格限定于按输入 `optimizer_seed` 显式构造的 `SplitMix64` 与按 `render_seed` 派生的 `RenderSeed`，**严禁调用 `std::time::{SystemTime, Instant}`、线程 ID 或操作系统熵源**参与寻优分支或预算截停；
     - 预算核算仅以确定性整型 `completed_iterations` 与音频帧数折算的 `elapsed_render_secs = (rendered_frames as f64) / f64::from(sample_rate.get())` 度量，不受宿主机 CPU 快慢或负载抖动影响。
   - **浮点排序与非有限值防呆**：
     - 所有候选列表、掩蔽冲突列表与参数探针排序强制使用 `f64::total_cmp` 并配以确定性次级键（`iteration`、`track_id`、`band`），严禁使用 `partial_cmp().unwrap_or(Ordering::Equal)`；
     - 任何离线渲染结果或指标若出现 `NaN` / `±Inf`（`!val.is_finite()` 或 `core.nan_inf_count > 0`），立即判定 `feasible = false` 并触发门禁拒绝，永不进入 Top-K 候选表或 `DiffOverlaySnapshot`。
   - **跨平台一致性校验基线**：
     - 离线渲染固定 `BLOCK_FRAMES = 128` 分块与纯 Rust DSP 路径（0 `unsafe`、无平台分支差异），保障 Linux（`x86_64-unknown-linux-gnu`）与 Windows（`x86_64-pc-windows-msvc`）在相同工程快照、相同 `render_seed` 与 `optimizer_seed` 下产出一致的候选参数变更序列、门禁裁决与导出 WAV；
     - 同环境连续重复运行（及 `optimizer/session/` 拆分前后回归对比）要求序列化快照（`serde_json::to_vec`）与渲染音频缓冲（`left`/`right` 样本字节）**100% 逐字节一致**。

4. **依赖边界、代码风格与单一集成测试入口门禁**：
   - `cargo tree -p unbound-daw-mcp` 严格维持 **绝对零 `unbound-ui` / `unbound-app` / Vulkan / GPU / WebView / `cpal` / `tokio` / `midir` / `rfd`** 依赖；
   - 全仓严守 `0 unsafe`、`0 extern`、`0` 解释性源码注释（`gate check-comments` 全绿）及 `clippy::all -D warnings` 零告警；
   - 严格遵守单一集成测试入口 `crates/unbound-daw-mcp/tests/integration/main.rs`（严禁在 `crates/unbound-daw-mcp/tests/` 根目录新增散落 `.rs` 测试二进制），新增测试统一以子模块并入：
     - `mod e5_session_modular_parity;`（验证 `optimizer/session/` 拆分后全部公开 API、A/B/R 试听、并发冲突与确定性快照与基线 100% 等价）；
     - `mod e5_automix_session;`（验证 Auto-Mix 同种子逐字节复现、目标 LUFS/True Peak 收敛、跨轨频谱掩蔽分单调下降、超预算安全回滚、三类会话全局互斥 `-32004`、并发版本冲突 `-32001`、原子 `apply`/`rollback` 与 `protocol/schema` 双向注册完整性）。

## Considered Options

- **继续在 `optimizer/session.rs` 内通过新增 `enum SessionKind { AudioToPatch, AutoMix }` 复用同一文件**：会将单文件推高至 1,600+ LOC，使单轨音色特征匹配与多轨混音/频谱掩蔽逻辑高度纠缠，破坏职责单一性并显著增加回归风险；拆分为 `optimizer/session/*` + 独立 `automix/*` 在复用共享原语的同时保持每个文件 `< 450` LOC。
- **在 Wave 1B 顺带重构 `service/mod.rs` 的全部 1,268 LOC（拆分 `preview`/`telemetry`/`transaction`/`audio_to_patch`）**：改动面过大，可能干扰既有调用路径并增加非必要的评审噪音；本次聚焦拆分已列项的 `optimizer/session.rs`（949 LOC），并将新增 Auto-Mix 宿主编排直接落于 `service/automix.rs` 止住膨胀，其余 `service/mod.rs` 存量拆分留待后续独立重构单处理。
- **允许 Auto-Mix 寻优按墙钟时间（`Instant::now().elapsed() < 5s`）动态截停以提升交互响应**：会导致相同种子在不同算力机器（如 CI 虚拟机 vs 本地高配桌面）上迭代次数与最终混音结果漂移，彻底破坏 Agent-Native DAW 的确定性可复现根基；改由确定性 `max_iterations` + 音频帧折算 `max_total_render_secs` + 桌面端分批调用 `step_batch` 兼顾流畅度与逐字节确定性。

## Consequences

- `crates/unbound-daw-mcp/src/optimizer/session/` 与 `crates/unbound-daw-mcp/src/automix/` 全部子模块严格控制在 `< 450` LOC，职责边界清晰，AI 与人类开发者均可快速定位与维护。
- 彻底消除哈希顺序、墙钟时间与非确定浮点排序三类隐蔽漂移源，确保 Auto-Mix 与 Audio-to-Patch 在 Linux/Windows 双平台及 CI 回归中稳定可复现。
- `protocol/schema.rs` 工具/资源注册与分发路由建立双向集成测试防线，避免后续新增工具遗漏 Schema 暴露。
