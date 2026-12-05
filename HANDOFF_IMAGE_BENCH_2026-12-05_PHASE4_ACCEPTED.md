# 会话交接 — Image Bench（Phase 4 + 宿主机 / 真实语料验收）

**日期：** 2026-12-05
**项目：** `D:\Projects\MicroToolsLab\image-bench`（Micro Tools Lab / 刃研社）
**规格：** `docs/SPEC_V0.1.md`（r2，已确认，唯一实现依据）
**审计：** `docs/PARSER_AUDIT.md`
**状态：** Phase 0–4 完成；宿主机验收除 `cargo-audit` 与 MSRV 1.80 外已完成；Phase 5（QA）与 Phase 6（发布）未开始；仓库仍未 git init、未建 GitHub、CI 未运行、未打 release。

> 这是会话交接，不是仓库长期文档。新会话先读仓库里的 `HANDOFF.md`、`docs/SPEC_V0.1.md`、`TESTING.md`、`docs/PARSER_AUDIT.md`，再读本文件。本文件取代 `HANDOFF_IMAGE_BENCH_2026-12-05_PHASE4.md`。

---

## 0. 30 秒状态

- `identify` / `meta` 已完整接线；`skills/image-bench/` 已按 SPEC §12 落盘。
- **测试：Windows x64 105 passed、Linux 沙箱 106 passed**。差 1 个是 `crates/cli/tests/cli.rs` 里标 `#[cfg(unix)]` 的 `symlinks_are_skipped_with_a_warning`，编译期排除，不是失败。
- 宿主机：cargo / rustc **1.100.1**；`--version` = `image-bench 0.1.0`；`Cargo.lock` 已刷新为 `serde_json 1.0.154`。
- 两条 manifest 警告（`workspace.package.authors` / `rust-version` 未被成员继承）已通过给两个成员补 `*.workspace = true` 修复，复跑后警告消失、仍 105 passed。修复前 MSRV 1.80 实际上未被 cargo 执行。
- 真实语料：356 张 JPEG。`identify` 355 项 + 1 个 OneDrive 瞬时 `IO_ERROR`（`partial`，exit 3）；随后 `meta` 356/356 成功（exit 0）。
- **仍未验证：** `cargo audit`、MSRV 1.80、fuzz / 属性测试、非 JPEG 真实样本、损坏样本、junction / 长路径、`FILE_CHANGED_DURING_READ` 自动测试。
- 未 git init / 未建 GitHub / CI 未运行 / 未打 release；Skill 未按真实 CLI 输出逐例执行，`verify-skill.ps1` 与 Skill ZIP 未做。

## 1. 本次会话做了什么

1. **Phase 4 — Agent Skill**：新增 `skills/image-bench/`：
   - `SKILL.md`：`--version` 先决检查、信封检查顺序、两个命令速查、五个工作流索引、硬性安全规则、能力边界。
   - `references/cli.md`：参数、遍历排序、输出流、退出码、错误 / 警告码、资源上限、确定性。
   - `references/json-schema.md`：信封、identify / meta item、metadata 六段、状态与警告对应、null 与省略规则。
   - `references/security.md`：只读、路径、GPS 默认策略、提示注入、残余风险。
   - `examples/`：`identify-batch`、`inspect-metadata`、`detect-mislabelled`、`audit-formats`、`audit-privacy`。
   - Skill 只指导调用 CLI 与解析 JSON，不含第二套解析逻辑；未写死安装路径，未包含下载指令。
2. **宿主机验收**：`cargo test --workspace` 105 passed；`RUSTFLAGS="-D warnings"` exit 0；`--version` exit 0；锁文件刷新。
3. **修复 manifest 警告**：`crates/bench-core/Cargo.toml` 与 `crates/cli/Cargo.toml` 补 `authors.workspace = true`、`rust-version.workspace = true`；复跑 105 passed、警告消失。
4. **真实语料验收**：356 张 JPEG，`identify` 1 个 OneDrive 瞬时错误、`meta` 全成；分布与产物哈希见 §4。
5. 更新 `TESTING.md`（§2.1 宿主机、§2.2 真实语料）、`HANDOFF.md`、`README.md`、本文件；同步记忆。

## 2. 已定决策（不要重开）

前几轮决策继续有效：独立仓库、只做 `identify` + `meta`、自研 EXIF / TIFF IFD、不引入 `image` crate、不解码像素、不写文件、`redacted` 只在 CLI 层、重复输入保留、SVG 只识别、NEF/ARW/DNG 报 `tiff`、`schema_version = 1`。详见 `HANDOFF.md` §2。

本次新增：

1. **测试总数按平台记录**：Windows 105、Linux 106；不要写成单一「106」。
2. **成员依赖继承**：`authors` / `rust-version` 必须在成员 crate 继承，否则 MSRV 不被执行且 cargo 报警。
3. **Skill 字段说明以实现为准**：实现与 SPEC 措辞冲突时，文档写实现并在交接记录，不静默改 SPEC。
4. **GPS 默认只报存在性**：Skill 默认命令带 `--redact gps`；只有用户明确要坐标时才对单文件去脱敏。
5. **OneDrive `os error 389` 不等于文件损坏**：按需物化期间的瞬时读取失败，重跑通常成功；按文件级错误处理即可。

## 3. 目录与本次改动

```text
skills/image-bench/                 # 新增
├── SKILL.md
├── references/{cli,json-schema,security}.md
└── examples/{identify-batch,inspect-metadata,detect-mislabelled,audit-formats,audit-privacy}.md
crates/bench-core/Cargo.toml        # 补 authors.workspace / rust-version.workspace
crates/cli/Cargo.toml               # 同上
Cargo.lock                          # 宿主机刷新：serde_json 1.0.154
TESTING.md                          # §2.1 宿主机、§2.2 真实语料
HANDOFF.md / README.md              # 状态与缺口更新
HANDOFF_IMAGE_BENCH_2026-12-05_PHASE4_ACCEPTED.md   # 本文件
target/host-acceptance*.txt / identify.json / meta.json   # gitignored，验收产物
```

## 4. 验证记录

**测试**

- Linux 沙箱（Rust 1.75，临时副本）：106 passed / 0 failed（core 70、CLI 单元 11、CLI 黑盒 25）。
- Windows x64（cargo / rustc 1.100.1，仓库声明依赖）：105 passed / 0 failed（core 70、CLI 单元 11、CLI 黑盒 24）。
- 两轮 `RUSTFLAGS="-D warnings"` 均 exit 0，无 rustc warning；manifest 修复后无 manifest 警告。

**宿主机命令**

- `cargo run -p image-bench-cli -- --version` → `image-bench 0.1.0`，exit 0。
- `cargo-audit` 未安装，跳过。

**真实语料**（`C:/Users/xheih/OneDrive/Pictures/已保存的图片`，递归，356 个 JPEG）

- `identify`：`partial`，exit 3；355 项 + 1 个 `IO_ERROR`。失败文件 `WeChatImage635789455347106095.jpg`，`云操作不成功。 (os error 389)`，OneDrive 物化期间瞬时错误；同一文件随后在 `meta` 成功读出。
- `meta`：`success`，exit 0，356/356。
- 格式 / 扩展名：jpeg 356、`certain` 356；`extension_matches = false` 0；`damaged` 0；`consistent = false` 0；`truncated` false。
- 基础字段：`bit_depth 8` / `per_channel`；`has_alpha false`；`animated false`；`frame_count 1`（356 全部）。
- EXIF：parsed 169 / absent 187 / corrupt 0。GPS（`--redact gps`）：redacted 31 / absent 325，坐标键 0。
- 存在性：ICC 16、XMP 49、IPTC 31；`text absent` 356；`metadata.supported = false` 0。
- 产物：`target/identify.json` sha256 `f1a89205ad910ac024d7760eb1e258d6cb78026b83e24b4df43dece19fc63edd`；`target/meta.json` sha256 `26dbfb7ad023c1298f7502a25b8d606044ef0578067d3185a6ad01f3b1ff5f52`。

**未验证：** `cargo audit`、MSRV 1.80、fuzz / 属性测试、非 JPEG 真实样本、损坏 / 截断 / 扩展名造假真实样本、junction / 重解析点分支（真实语料 `LINK_SKIPPED = 0`）、长路径 / UNC、无权限输入、`FILE_CHANGED_DURING_READ` 自动化、`metadata::scan` 预算兜底、release 构建。

## 5. 已知问题 / 待决

- **SPEC §6.2 与实现差异**：SPEC 说 TIFF-based RAW 分流是 `heuristic`；实现只对 SVG 返回 `heuristic`，CR2 / ORF / RW2 有独立签名、报 `certain`。Skill 文档按实现写。待决定：改 SPEC 措辞，或改实现（后者会改变 `identify` 输出，需先改 SPEC 并写修订记录）。
- PA-11（TIFF 头部超限时在 `cap*12` 读 `next`）未修；PA-3（`max_bmff_depth` 未使用）未清。
- `schema/` 只有信封 schema；item schema 缺。
- `FILE_CHANGED_DURING_READ` 与元数据预算兜底路径无自动测试。
- Skill 未按真实 CLI 输出逐例执行；`verify-skill.ps1`、Skill ZIP 未做。
- 真实语料只有 JPEG；其它格式、损坏样本、并发修改均无真实覆盖。
- `cargo audit` 未跑；未 git init / 未建 GitHub / CI 未运行 / 未打 release。

## 6. 下一步（按顺序）

1. **`cargo audit`**：宿主机装 `cargo-audit`（`cargo install cargo-audit`）后跑一次，记录 `serde_json 1.0.154` 等依赖的审计结果；把输出摘要写入 `TESTING.md`。
2. **git init / 首次提交 / GitHub / CI**：
   ```powershell
   cd D:\Projects\MicroToolsLab\image-bench
   git init -b main
   git add .
   git commit -m "Phase 0-4: core, CLI, skill, host acceptance"
   ```
   然后建 `firehuzi/image-bench`（可先私有），push，确认 CI 两个 job（rust + versions）通过。
3. **MSRV 1.80（可选但建议）**：`rustup toolchain install 1.80` 后在该工具链跑 `cargo test --workspace`；通过后把 TESTING 的「MSRV 未验证」改为确认。
4. **Phase 5 — QA**：`scripts/make-fixtures`、只读哈希证明、确定性、遍历、并发、属性测试、两个 fuzz target、item schema、PA-11 / PA-3、`FILE_CHANGED_DURING_READ` 与元数据预算兜底路径；补非 JPEG 与损坏样本。
5. **Phase 6 — 发布**：0.1.0 构建、静态 CRT、`dumpbin`、SHA256SUMS、Skill ZIP、Release、干净环境冒烟。

## 7. 环境与坑

- 本会话的 shell 是纯 Linux 沙箱：没有 `cmd.exe` / `powershell.exe`，也没有 cargo；宿主机命令由用户在 Windows PowerShell 5.1 执行，产物写进 `target/` 后由代理读取。
- **OneDrive 按需物化**：首次读取可能报 `os error 389`（云操作不成功），进程会把它记成文件级 `IO_ERROR`；同一文件稍后通常可读。不要据此判损坏，也不要因此改成「重试直到成功」而不记录。
- PowerShell 5.1：`$ErrorActionPreference="Stop"` 下原生命令 stderr 会抛 `NativeCommandError`；`Join-Path` 不认绝对子路径；写 JSON 用 `[IO.File]::WriteAllText` + 无 BOM UTF-8，避免 `Out-File` 的 BOM。
- 验收日志与 JSON 都在 `target/`（gitignored）；原 `Cargo.lock` 备份在 `%TEMP%\image-bench-Cargo.lock-20261205-095609.bak`。
- 不要在沙箱里对 FUSE 挂载跑 `git init` / `git status`；交给宿主机。
- 沙箱跑 Rust 仍用 apt 解包 1.75 + 临时副本钉旧依赖；仓库声明保持 serde 1 / serde_json 1 / thiserror 2 / clap 4。

## 8. 边界

- 不改 `image-viewer`。
- 不引入 `image` crate；不解码像素；不写文件。
- 不与 Image Viewer 共享代码，只共享契约。
- 不改已确认的 SPEC 语义；要改先改 SPEC 并写修订记录，再改代码。
- 不把「有代码 / 有骨架 / 跑过一次」写成「已验证」；未测试项明确标未测试。

## 9. 新会话第一步

1. 读 `HANDOFF.md`、`docs/SPEC_V0.1.md`、`TESTING.md`、`docs/PARSER_AUDIT.md`、本文件。
2. 宿主机 `cargo test --workspace` 确认仍为 105 passed（Linux 106）；`--version` 仍为 `image-bench 0.1.0`。
3. 从 §6 的第 1 步（`cargo audit`）或第 2 步（git init）继续，不要重做 Phase 4 或验收。
