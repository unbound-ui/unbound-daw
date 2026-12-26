# 0006：实况视觉验收管线与确定性双层测试契约

**Status**: accepted

我们决定为 `unbound-daw` 建立“确定性无头冒烟 + 跨平台实况桌面采图”双层视觉验收契约，并以 `.github/visual-manifest.toml`（Schema v2，`platforms = ["windows", "linux"]`）作为唯一真源。第一层（PR 必过，秒级无 GPU 依赖）基于 `unbound-app` 的 `offscreen-test` 特性，收敛于 `crates/unbound-daw/tests/` 单一集成测试入口，验证桌面壳挂载、键盘焦点可达性、走带/电平 `EngineSnapshot` 推进、白盒参数事务提交与 `--export-dir` 确定性 WAV 导出落盘（`> 44` 字节）。第二层（按 `ui_paths` 触发并在主分支/里程碑必跑）基于 `.github/workflows/live-desktop.yml`（Linux Lavapipe `x11grab` + Windows VDD `gdigrab`）与 `capture-unbound-app.mjs` 产出真实静态帧与交互录屏：全状态与全流程以 `dark` 为主基线，仅 `idle` 稳态加采 `light` 对照帧（通过 `--themes dark,light` 向宿主逐次注入单值 `UNBOUND_THEME`）；清单声明 `epoch1-shell` 看板与 `daw-shell` 工作面，包含 3 个最小完备稳态（`idle`、`playing_snapshot`、`export_done`，WebP `q=82-85`，目标 `< 300 KB`、硬上限 `1 MiB`）与 2 个动态流程（`transport_meter_live`、`wav_export_e2e`，H.264 `yuv420p`、`crf 28`、`18fps`、`<= 20s`，目标 `< 1.5 MiB`、硬上限 `4 MiB`），且每个条目均须绑定非空可执行 `script`。实况采集默认启用 `--control-mode unbound-agent` 与 `--strict-actions`，严禁静默跳过交互或断言；一旦 `driver-health.json` 记录失败/跳过/降级即非零退出；保留 Linux `< 15000` 字节首帧黑屏重试机制（最多 10 次 × 3s）。同时通过 `[capture].coverage_check_cmd` 执行机器可判定门禁：校验清单全覆盖、产物规格与硬上限、驱动健康无异常、`app.control.inspect` 记录的 `idle` vs `playing_snapshot` 真实快照摘要差异与非静止帧校验，以及桌面触发导出生成的 WAV 文件真实存在且 `> 44` 字节。

## Considered Options

- **全矩阵深浅双主题（所有状态与流程 × 2）**：覆盖最全，但 Linux Lavapipe 软件渲染下会令录屏耗时与产物包体积翻倍，增加 CI 超时与配额风险。
- **仅采暗色单主题（完全省略 `light`）**：最省时，但无法在 Epoch 1 暴露硬编码深色 RGB 或语义 Token 误用导致的浅色模式对比度回归。
- **通过 GUI 自动化操作原生 OS 文件保存对话框完成 WAV 导出**：覆盖系统对话框本身，但跨 Windows/Linux 极易受焦点丢失、输入法与路径格式差异影响而产生高误报 flaky 失败。
- **仅人工肉眼审阅录屏而不做 `app.control.inspect` 快照断言与 `--strict-actions`**：接入最轻，但无法防止控制后端缺失时静默跳过操作拍出空壳假绿帧。

## Consequences

- PR 层保持秒级反馈，触及 `ui_paths` 时自动衔接双平台 Lavapipe/WinVDD 实况采图，兼顾开发吞吐与“真渲染、真快照驱动、真 WAV 导出”硬验收。
- 与 ADR-0005 形成清晰接口边界：宿主暴露 `app.control.inspect` / `app.control.action`、单值 `UNBOUND_THEME` 解析与 `--export-dir` 确定性注入，视觉层仅通过控制面与声明式场景驱动，零坐标硬编码。
- 原生 OS 文件选择器 GUI 自动化、跨平台逐像素 Golden Diff、高 DPI/超宽屏视口矩阵、全流程浅色录屏、真实读屏软件端到端验收与 `> 20s` 长时间性能/xrun 压测显式剪枝并沉淀至 Goal Issue `#1` `Living Fog of War`。
