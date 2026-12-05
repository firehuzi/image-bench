# 会话交接 — Image Bench（Phase 5 收尾：无权限用例、Windows 路径清单、SPEC r3）

**日期：** 2026-12-05
**项目：** `D:\Projects\MicroToolsLab\image-bench`（Micro Tools Lab / 刃研社）
**规格：** `docs/SPEC_V0.1.md`（r3，已确认，唯一实现依据；r3 只改 §6.2 措辞）
**审计：** `docs/PARSER_AUDIT.md`
**状态：** Phase 0–4 完成；Phase 5（QA）接近收尾——fuzz 每周 job 与默认 300 秒 dispatch 已验证；夹具/Skill 验证已进 CI 并首跑通过；真实并发用例已在 Windows 命中；**新增的无权限用例已在 Windows 实际命中，Linux CI 待复核；Windows 路径实测清单已写好但尚未执行**；Phase 6（发布）未开始。
**已提交（本批）：** `623a028`（记录默认 300 秒 fuzz dispatch）、`f95f4ce`（SPEC r3 + limit 兜底注释）。
**本批新增：** 无权限半自动用例、`docs/WINDOWS_CHECKS.md`、HANDOFF / README / TESTING 状态同步与本交接文件；随本文件所在提交进入版本库。
**取代：** `HANDOFF_IMAGE_BENCH_2026-12-05_PHASE5_CI_CONCURRENCY.md`。长期状态仍以 `HANDOFF.md` 为准。

> 新会话先读 `HANDOFF.md`、`docs/SPEC_V0.1.md`（r3）、`TESTING.md`（§2.5、§2.9、§2.10、§3、§5）、`docs/WINDOWS_CHECKS.md`、`docs/PARSER_AUDIT.md`（PA-12 / §9），再读本文件。

---

## 0. 30 秒状态

- **上一验证基线：** `f95f4ce`；CI run #24 三 job 全绿（`rust`/Windows 122、`msrv`/Linux 123、`versions`）。SPEC 已升 r3；CLI 的 limit 兜底保留为防御并注明（决策 21/22）。
- **本批无权限用例：** Windows 宿主 `cargo test --workspace` 为 **123 passed**，`RUSTFLAGS="-D warnings"` 通过；定向 `--nocapture unreadable` 没有打印跳过提示，说明 ACL 拒绝分支实际命中。Linux CI 预期 124，待复核。
- **Windows 路径实测清单** `docs/WINDOWS_CHECKS.md` 已写：符号链接 / junction（直接输入 + 递归）/ 长路径 ≤260 与 >260（含 `\\?\`）/ UNC / ACL 手工对照；**全部尚未执行**，不是结果。
- **fuzz：** 手动 10 秒 run #2 与默认 300 秒 run #3 均通过；每周一 `03:37 UTC` 的 schedule 首跑**尚未发生**，下一次 2026-12-07 11:37（北京时间），仍待验证 `github.event.inputs` 缺失时 `|| '300'` 的兜底。
- 仍未验证：Linux 非 root 下的无权限用例（待 CI）、Windows 重解析点 / junction / 长路径 / UNC、真实非 JPEG / RAW 语料、性能实测、release 构建、Skill ZIP / 真实 Agent 调用。

## 1. 本会话做了什么

1. **默认 300 秒 fuzz dispatch 验证（已提交）。** Fuzz run #3（47501701428）不填输入，`MAX_TOTAL_TIME=300`；`detect_header` 16,753,845 runs in 301 s、`metadata` 12,185,142 runs in 301 s；job 10m31s、artifacts 0；rustc `1.102.0-nightly`、cargo-fuzz `0.12.0`。记录写入 TESTING §2.9，明确区分「dispatch 默认值」与「定时事件无 inputs 的兜底」。
2. **两个待决项收口（已提交 `f95f4ce`）。**
   - limit 兜底：`bench-core` 把限流转成段状态返回 `Ok`，CLI 的 `Err(METADATA_LIMIT_REACHED)` 分支从 core 不可达；决定**保留为防御**，在 `commands.rs` 分支上注明，并在 `metadata::scan` 文档写明「永不返回 METADATA_LIMIT_REACHED」。单测保留。
   - SPEC §6.2：改为 `heuristic` 仅 SVG；CR2 / ORF / RW2 由 `IIRO` / `IIU\0` 或 TIFF 头偏移 8 的 `CR` 确定，属 `certain`；NEF / ARW / DNG 一律报 `tiff`。SPEC 升 r3，§0 增加 r2→r3 修订记录。**有意不写 `MMOR`**：实现接受但无测试，避免抬高未验证能力。
3. **无权限黑盒用例。** `crates/cli/tests/cli.rs` 新增 `unreadable_input_reports_permission_denied_or_skips`：Unix `chmod 000`，Windows `icacls /deny "<USERDOMAIN\USERNAME>:(R)"`，清理 `/remove:d`。若仍可读或设置失败则打印 note 跳过；否则断言 exit 2、`status = error`、`data = null`、`errors[]` 含 `PERMISSION_DENIED`、无 warnings。Windows 已实际命中；Linux 待 CI。
4. **Windows 路径实测清单（新增文档，未执行）。** `docs/WINDOWS_CHECKS.md`：给定 PowerShell 命令、预期 JSON 字段/退出码、记录模板与清理警告（junction 不要 `Remove-Item -Recurse`；家庭版没有 `New-SmbShare`）。
5. **文档同步。** TESTING §3（新用例与预期计数）、§5（无权限与 Windows 清单状态）；HANDOFF 目录树、§6、§7；本交接文件。

## 2. 已定决策（不要重开）

前几轮继续有效：独立仓库、只做 `identify` + `meta`、自研 EXIF/TIFF、不引入 `image` crate、不解码像素、不写文件、MSRV 1.85、`schema_version = 1`、PA-12 改实现不改 SPEC、夹具放 `target/fixtures`、fuzz 每周限时 CI job、夹具/Skill 验证并入 `rust` job、并发用例半自动可跳过。详见 `HANDOFF.md` §2（决策 1–22）。

本批新增：

21. **CLI 的 limit 兜底保留为防御**：core 当前不可达，保留并在代码注明；单测继续固定行为。
22. **SPEC 升 r3 修正 §6.2**：只改措辞与修订记录，不改实现与输出契约。

## 3. 文件与工作区状态

**已提交（本批）**

```text
623a028  Record default 300-second fuzz dispatch
f95f4ce  Clarify RAW confidence in SPEC r3 and annotate limit fallback
```

**本批文件（随本文件所在提交进入版本库）**

```text
HANDOFF.md / README.md / TESTING.md
crates/cli/tests/cli.rs
docs/WINDOWS_CHECKS.md
HANDOFF_IMAGE_BENCH_2026-12-05_PHASE5_PERMISSION_WINDOWS.md
```

其中 `cli.rs` 只新增了测试与 `#[cfg]` 辅助函数，没有改动库代码；其余为文档和状态记录。

## 4. 验证记录（截至本文件）

**已提交基线（`f95f4ce`）**

```text
宿主 Windows：cargo test --workspace → 122 passed（并发用例命中）
CI run #24（47505641098）：rust 122 / msrv 123 / versions 全绿
CI run #21（47500570629）：rust 122 / msrv 123；夹具 210/210、Skill 174/174，0 fail / 0 skip
Fuzz run #3（47501701428）：300 s × 2 targets，16,753,845 / 12,185,142 runs，10m31s，artifacts 0
Fuzz run #2（47494691790）：10 s × 2，733,224 / 607,540 runs
```

**本批**

```text
Windows 无权限用例：实际命中 ACL 拒绝分支，全量 123 passed；-D warnings 通过。
Linux 无权限用例：预期 124，待 CI。
Windows 路径清单：未执行。
schedule fuzz：未发生；下一次 2026-12-07 03:37 UTC（11:37 UTC+8）。
```

## 5. 已知问题 / 待决

- **Linux 无权限分支待 CI。** 预期 `rust` = 123、`msrv` = 124；计数不符时先看 Linux 是否仍无法制造 EACCES。
- **Windows 已实际命中，不是跳过。** 定向 `--nocapture unreadable` 没有打印 `note: ... skipped permission check`。
- **Windows 路径清单是步骤不是结果**：执行后回填 TESTING §5，注明 Windows build、是否管理员、`LongPathsEnabled`；未执行项保持“未测”。
- **SPEC §6.1 仍只列 ORF 的 `IIRO`**，实现还接受 `MMOR`；本次有意不写进 SPEC（无测试），若将来要写入需补测试并再升修订。
- **fuzz 仍是每周限时短跑、空 corpus**；300 秒 dispatch 通过不等于 schedule 事件通过，也不等于持续 fuzz。
- 真实语料只有 356 张 JPEG；PNG / GIF / WebP / TIFF / BMP / ICO / AVIF / HEIC / PSD / SVG / RAW 无真实样本；ORF/RW2 只有合成最小样本。
- 性能实测、release 构建、Skill ZIP、真实 Agent 调用均未做。

## 6. 下一步（按顺序）

1. **确认 Linux CI**：`rust` 应为 123、`msrv` 应为 124，三个 job 全绿。
2. **周一 2026-12-07 03:37 UTC 之后核对 schedule fuzz**：日志应出现 `-max_total_time=300` 与约 301 秒完成行；这条才验证 `|| '300'` 兜底。GitHub 定时可能有几分钟延迟。
3. **执行 `docs/WINDOWS_CHECKS.md`**：符号链接、junction、长路径、UNC、ACL；结果回填 TESTING §5。
4. **补真实语料**：至少 PNG / TIFF / WebP / GIF 与损坏样本；真机 ORF/RW2。
5. **性能实测**：至少 1 万文件目录与 300 MiB 上限附近的行为（SPEC §13）。
6. **Phase 6 发布**：0.1.0、静态 CRT、`dumpbin`、SHA256SUMS、Skill ZIP、Release、干净环境冒烟。

## 7. 环境与坑

- **沙箱磁盘：** 根分区只剩约 159 MB，`/tmp` 里 `nobody` 所有的旧副本删不掉；**不要**在沙箱里 `cargo check`/`cargo test`。复制仓库必须排除 `target/` 与 `.git`。
- **沙箱工具链：** 没有 cargo/rustc 在 PATH；历史配方见 `HANDOFF.md` §5（1.75 临时副本需钉旧依赖）。本次未尝试。
- **git 写操作交给宿主。** 沙箱只读 `git status` 也可能留下 `.git/index.lock`；遇到 `Operation not permitted`，先调 `mcp__cowork__allow_cowork_file_delete`，再 `rm -f .git/index.lock`。
- **PowerShell 5.1：** `Join-Path` 不认绝对子路径；`$ErrorActionPreference="Stop"` 下原生命令 stderr 抛 `NativeCommandError`；脚本含非 ASCII 用 UTF-8 BOM。
- **Windows 路径测试：** 文件符号链接需开发者模式或管理员；junction 不需要；家庭版没有 `New-SmbShare`；`\\?\` 路径创建失败可改用 `[IO.Directory]::CreateDirectory` 或 `cmd /c mkdir`；删除 junction 只用 `cmd /c rmdir`，不要 `Remove-Item -Recurse`。
- **ACL：** `icacls /deny "$($me):(R)"` 中 `(R)` 必须紧跟用户名且无空格；清理用 `/remove:d`。
- **OneDrive：** 首次读取可能 `os error 389`，瞬时错误，不要判损坏。
- **GitHub：** 宿主机 `gh` 目前未登录；沙箱没有 GitHub 凭据，无法 dispatch 或读取私有仓库的 Actions。

## 8. 边界

- 不改 `image-viewer`。
- 不引入 `image` crate；不解码像素；不写文件。
- 不与 Image Viewer 共享代码，只共享契约。
- 不改已确认的 SPEC 语义；要改先改 SPEC 并写修订记录，再改代码。
- 不把「短时 fuzz 无 crash」写成「已证明不 panic」；不把「有代码 / 跑过一次 / 没运行」写成「已验证」。

## 9. 新会话第一步

1. 读 `HANDOFF.md`、`docs/SPEC_V0.1.md`（r3）、`TESTING.md`（§2.5 / §2.9 / §2.10 / §3 / §5）、`docs/WINDOWS_CHECKS.md`、本文件。
2. 宿主 `git status --short` 应为干净；Windows 已确认无权限用例命中，Linux CI 结果以 §6 第 1 步为准。
3. 不要重做已提交的 fuzz workflow、CI 夹具接入、SPEC r3 或 Windows 无权限验证；从 §6 第 2 步继续。
