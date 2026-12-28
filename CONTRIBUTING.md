<!-- PENGJ_TEMPLATE_START -->
# unbound-daw 贡献指南

## 1. 克隆仓库

```sh
git clone https://github.com/unbound-ui/unbound-daw.git
```

## 2. 环境准备与自检

- 个人开发机（默认只读体检，不自动下载或修改工具）：
  ```sh
  # Linux / macOS
  sh .pengj-templates/scripts/doctor.sh
  # Windows
  .pengj-templates\scripts\doctor.cmd
  ```
- 新虚拟机 / CI / 自动化环境（一键装齐依赖并初始化，可先加 `--dry-run` 预览）：
  ```sh
  # Linux / macOS
  sh .pengj-templates/scripts/setup.sh
  # Windows
  .pengj-templates\scripts\setup.cmd
  ```
<!-- PENGJ_TEMPLATE_END -->

<!-- 项目专属贡献说明写在下方（块外，模板更新时 100% 保留）。 -->

## 3. 视觉交付证据、上传抽检与提交治理规范

本仓库对视觉交付与里程碑收口实行强制闭环门禁（详见 `docs/adr/0046-live-github-closure-gate-upload-http200-and-commit-policy.md`）：

1. **禁止跳过视觉门禁标记（零豁免）**：严禁在任何提交信息（commit message）、PR 标题、PR 正文或评论中字面写入跳过视觉门禁的方括号豁免标记。`.github/workflows/gate.yml` 会无条件扫描全部提交与 PR 元数据，命中即直接阻断；脚本或测试如需构造检测规则，必须使用分段拼接正则表达式，禁止源码本身出现字面标记。
2. **视觉附件上传后 HTTP 200 抽检**：通过 `gh >= v2.107.0 --attach` 上传 WebP 截图或 MP4 短视频后，提交 PR 或更新常驻视觉看板前必须执行实态可用性抽检，确认返回 HTTP `200`、合法媒体 `Content-Type` 且 `Content-Length > 0`（任何 `404` / `500` / HTML 错误页 / 空字节均会 fail-fast）：
   ```sh
   node .github/visual-scenarios/verify-visual-upload.mjs --url <附件URL>
   node .github/visual-scenarios/verify-visual-upload.mjs --repo unbound-ui/unbound-daw --issue <看板Issue编号>
   ```
3. **常驻视觉看板与 Spec 实态闭环核验**：里程碑收口或手动发版前，需通过 GitHub API 实态核验总目标 `#1`、视觉看板总索引 `#29`、当期与历史常驻 `visual-board`、必需 Spec Issue 及 Milestone 状态一致：
   ```sh
   node .github/visual-scenarios/check-visual-coverage.mjs --live-github --closure-mode enforce --board-id <看板ID> --required-specs <Spec编号列表> --required-milestones <Milestone编号列表> --verify-uploads
   ```
   本地修改 `.github/visual-scenarios/` 下脚本后，请一并运行离线自检单测：
   ```sh
   node .github/visual-scenarios/verify-visual-upload.mjs --self-test
   node .github/visual-scenarios/check-visual-coverage.mjs --self-test
   ```

