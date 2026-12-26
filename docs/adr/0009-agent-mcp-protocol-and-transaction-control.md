# 0009：零 GUI 依赖 MCP 控制面协议分层、结构化事务工具集与 cargo-hakari 工作区治理

**Status**: accepted

我们决定在工作区新增零 GUI、零音频驱动依赖的纯 Rust 包 `crates/unbound-daw-mcp`，将 `unbound-daw-core` 的单一强类型 `TransactionBus` 与 `unbound-daw-dsp` 的自描述节点注册表及离线渲染器暴露为 Agent-Native 一等公民控制协议，并在工作区达到 `>= 5` crate 时于 Wave 0 一次性完成 `cargo-hakari` 与 `mcp` 测试分区接入。具体确立五项不可变架构决策：

1. **严格单向零耦合依赖边界**：`crates/unbound-daw-mcp` 仅允许依赖 `unbound-daw-core`、`unbound-daw-dsp`、`serde`、`serde_json`、`thiserror`，**绝对零 `unbound-ui`、`unbound-app`、GPU/Vulkan、WebView、`cpal` 及重型异步运行时依赖**。在 CI 中以 `cargo tree -p unbound-daw-mcp` 作为硬门禁持续校验。
2. **传输无关三层协议架构**：
   - **`protocol` 层**：实现 JSON-RPC 2.0 帧编解码与 MCP（Model Context Protocol）能力协商（`initialize`、`notifications/initialized`、`ping`、`tools/list`、`tools/call`、`resources/list`、`resources/read`），所有工具输入输出均附带静态声明的 JSON Schema，反序列化边界强制 `#[serde(deny_unknown_fields)]` 实现 Fail-Fast。
   - **`service` 层**：以同步确定性的 `McpSessionHost` 持有 `TransactionBus`、`DspNodeRegistry`、活动 `PreviewSession` 槽位与最近一次 `AcousticReport` 缓存，提供无副作用参数校验、统一事务派发与错误码映射；不包含任何网络套接字或窗口句柄。
   - **`transport` 层**：包内仅内置零外部异步依赖的无头 `stdio`（行分隔 JSON-RPC）适配器供无头 CLI/CI/独立 Agent 进程直连；桌面端 HTTP 控制面（保持 `--ctl --ctl-http --ctl-no-auth` 启动约定）在 Wave 2 由专职 `Consolidator` 于 `crates/unbound-daw/src/control.rs` 复用同一 `McpSessionHost` 分发逻辑接入，彻底杜绝桌面与无头双协议分叉。
3. **一等公民 MCP Resources 与 Tools 清单**：
   - **只读 Resources（状态与能力自省）**：
     - `daw://project/snapshot`：当前不可变 `Project` JSON 快照、修订号 `ProjectRevision` 与工程元信息；
     - `daw://project/tracks`：全轨混音参数（名称、`mute`/`solo`、`gain_db`、`pan`、Clip 计数与 Patch 节点概览）；
     - `daw://project/history`：Undo/Redo 栈深度与只读历史条目摘要（`HistoryEntrySummary`）；
     - `daw://dsp/registry`：直接透传主线 `#6` 在 `DspNodeRegistry` 暴露的自描述节点与参数元数据（节点类型、端口签名、参数范围、默认值、步进、单位），MCP 层**严禁硬编码 DSP 内部算法或参数范围**；
     - `daw://preview/status`：当前活动 `PreviewSession` 的基线修订号、A/B 选中槽位与结构化 Diff 摘要；
     - `daw://telemetry/last_report`：最近一次无头渲染产出的结构化 `AcousticReport` 与门禁裁决结果。
   - **结构化 Tools（全部写操作经 `TransactionBus` + `Actor::Agent` 执行）**：
     - 工程与元数据查询：`daw_get_project_snapshot`、`daw_list_tracks`、`daw_get_track_detail`、`daw_list_dsp_nodes`、`daw_get_history`；
     - 通用原子批量事务：`daw_apply_transaction`（接收非空 `label`、`commands: Vec<Command>`、可选 `expected_revision` 乐观锁与执行模式 `mode: "commit" | "preview"`，任一步失败即整批零副作用回滚）；
     - 轨道 / Clip / MIDI 便捷读写：`daw_upsert_track`、`daw_remove_track`、`daw_set_track_mix`、`daw_upsert_midi_clip`、`daw_remove_midi_clip`、`daw_edit_midi_notes`（批量增/删/改音符并自动从 `IdAllocator` 分配缺失 ID）；
     - 白盒 Patch 与混音/FX 路由编辑：`daw_set_patch_param`、`daw_set_patch_bypass`、`daw_replace_track_patch`，并平滑承接 Wave 0 / 主线 `#6` 扩展的总线与 FX 链命令，所有参数统一经 `DspNodeRegistry` 校验；
     - 安全 Diff / A-B 试听 / 回滚与无头声学遥测工具：`daw_preview_begin`、`daw_preview_apply`、`daw_preview_switch_slot`、`daw_preview_diff`、`daw_preview_commit`、`daw_preview_discard`、`daw_history_undo`、`daw_history_redo`、`daw_history_rollback_to_revision`、`daw_render_telemetry`、`daw_compare_preview_acoustics`（详见 ADR-0010）。
4. **确定性错误码契约**：所有领域与协议错误统一映射为结构化 JSON-RPC Error（`-32602` Schema/未知字段/范围非法、`-32001` `BaseRevisionConflict` 乐观锁冲突、`-32002` 实体不存在或 ID 重复、`-32003` 模型或 `PatchGraph` 不变量违例、`-32004` Preview 会话缺失或重入冲突、`-32005` 离线渲染区间或参数错误），携带机器可读 `data.code` 与具体字段路径，且错误路径严格保证 `ProjectRevision` 与 `IdAllocator` 零变更。
5. **Wave 0 `cargo-hakari` 与 `mcp` 测试分区一次性治理**：
   - 新增 `.config/hakari.toml` 与 `crates/workspace-hack/`，统一多 crate 共享传递依赖特性（如 `serde`、`serde_json`、`thiserror` 等），并在根 `Cargo.toml` 保留 `[workspace.lints.cargo] unused_dependencies = "allow"`；通过 `just hakari` / `just hakari-check` 在 CI 校验无漂移。
   - **零耦合防泄漏护栏**：`workspace-hack` 绝不允许将仅由桌面壳或音频后端使用的 `unbound-ui`、`unbound-app`、`cpal` 等重型/GUI/硬件依赖引入 `unbound-daw-mcp`、`unbound-daw-core` 或 `unbound-daw-dsp`；Wave 0 与 CI 必须同步执行 `cargo tree -p unbound-daw-mcp` 与 `cargo tree -p unbound-daw-core -p unbound-daw-dsp` 负向依赖断言。
   - 在 `.pengj-templates/test-partitions.toml` 中将 `"workspace-hack"` 加入 `exclude_from_tests`，将 `".config/hakari.toml"` 加入 `full_run_paths`，并新增 `[[partition]] name = "mcp"`（`packages = ["unbound-daw-mcp"]`）；在 `.pengj-templates/gate.toml` 的 `test_layout.forbid_scattered_dirs` 中登记 `"crates/unbound-daw-mcp/tests"`，集成测试统一收敛于 `crates/unbound-daw-mcp/tests/integration/main.rs`。

## Considered Options

- **直接引入外部异步 MCP SDK（绑定 `tokio` + `axum` / `rmcp`）**：可省去少量 JSON-RPC 样板代码，但会把完整异步运行时与 HTTP 栈拉入底层无头协议包，显著膨胀编译耗时并增加桌面端同步桥接的线程同步复杂度。
- **在桌面壳 `crates/unbound-daw/src/control.rs` 内直接实现 MCP 协议**：避免新建 crate，但会导致 MCP 控制面强绑定 `unbound-ui` / Vulkan 依赖树，直接违背单仓零耦合红线且无法在无头 CI 或后续 Audio-to-Patch 迭代中独立秒级编译测试。
- **使用 `schemars` 过程宏自动派生全套 JSON Schema**：减少手写 Schema 工作量，但会向 `unbound-daw-core` 侵入额外派生宏依赖（打破 `core` 仅 3 个依赖的极简白名单）；在 `unbound-daw-mcp` 边界维护显式静态 Schema 描述与集成测试互验更干净且零侵入。
- **绕过 `TransactionBus` 为 Agent 单独实现一套“快捷状态修改器”**：短期看似灵活，但会造成人类 UI 与 Agent 状态语义分叉、破坏 Undo/Redo 历史与并发乐观锁一致性，直接违背 Agent-Native 一等公民宪法。

## Consequences

- `unbound-daw-mcp` 可在纯 CPU 无头环境下秒级编译与运行全套协议、事务回滚与声学自验证测试，为 Epoch 3 的 Audio-to-Patch 自动化优化闭环奠定直接可复用的无头底座。
- 桌面壳在 Wave 2 仅需薄适配层即可将 `--ctl --ctl-http --ctl-no-auth` 桥接到同一 `McpSessionHost`，保证人类 UI 操作、桌面外部控制面与无头 MCP 会话共享完全一致的事务语义与修订号序列。
- `cargo-hakari` 一次性在 Wave 0 落地后，后续 Wave 1 三条并行主线（`#4` / `#5` / `#6`）无需各自触碰根 `Cargo.lock` 与 `workspace-hack`，大幅降低跨轨合并冲突。
