# 0002：不可变快照事务总线、纯数据 Patch IR 与未知字段双策略

**Status**: accepted

我们决定在 `unbound-daw-core` 中采用不可变 `Arc<Project>` 快照与单一强类型事务总线作为人类 UI 与 Agent/MCP 的唯一变更入口：每次 `Transaction { id, actor, label, commands }` 在工作副本上顺序执行并做全图不变量校验（无悬空 ID、同轨 `MidiClip` 不重叠、`MidiNote` 不越界且 `velocity ∈ 1..=127`、`PatchGraph` 具备显式 `output_node` 且经外部 `NodeRegistry` 校验为端口匹配的无环 DAG），全部通过才原子提交、递增 `ProjectRevision(u64)` 并输出强类型实体级 `ProjectDiff`，任意一步失败即丢弃副本零副作用回滚；A/B 试听通过隔离的 `PreviewSession`（携带 `base_revision` 乐观锁）实现，确认提交前不污染 Undo 栈与主 `IdAllocator`。在序列化边界上采用双策略：命令与事务输入标注 `#[serde(deny_unknown_fields)]` 实现 Fail-Fast，而 Schema v1 工程持久化信封与可扩展领域结构通过 `#[serde(flatten)]` + `BTreeMap<String, serde_json::Value>` 无损保留未知字段，并由 `LoadOutcome { project, warnings }` 按确定性路径上报 `LoadWarning::UnknownField`，磁盘写入统一走同目录临时文件 + `sync_all` + 原子 `rename` 且失败即清理、严禁静默降级覆写。

## Considered Options

- **手写逆命令（Inverse Command）Undo/回滚栈**：内存占用略低，但在复合事务中途失败或后续模型新增字段时极易出现逆操作漏写与状态静默分叉，违背防呆设计红线。
- **在 `unbound-daw-core` 内硬编码 `NodeKind` 巨型枚举**：编译期封闭，但 `unbound-daw-dsp` 每次新增音源或效果器模块都会迫使 `core` 变更重编，破坏 4-crate 零耦合 DAG。
- **工程持久化一刀切使用 `#[serde(deny_unknown_fields)]`**：虽能拦截拼写错误，但会阻断未来版本工程字段的无损往返保留，违背“严禁静默丢弃未知字段且支持 Schema v1 未知字段保留”的工程持久化契约。
- **使用 UUIDv4 作为实体 ID**：牺牲测试与结构化 JSON Diff 的确定性，而 Epoch 1 无多端离线合并需求。

## Consequences

- `E1-audio-dsp-engine` 仅需读取不可变 `Arc<Project>` 快照与 `ProjectRevision`，实时音频线程无需加锁也无需重复判环。
- Agent/MCP 与人类 UI 共用同一命令校验、事务回滚、结构化 Diff 与 A/B 试听机制，彻底杜绝旁路状态修改。
- 工程内 `IdAllocator` 随 Schema v1 持久化，保证往返加载后的 ID 确定性与单调不碰撞；若未来超大工程出现高频自动化拷贝压力，再在后续 Epoch 评估结构共享优化。
