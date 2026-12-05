# 会话交接 — Image Bench（Phase 5 收尾：fuzz 周 job、夹具/Skill 进 CI、真实并发用例）

**日期：** 2026-12-05
**项目：** `D:\Projects\MicroToolsLab\image-bench`（Micro Tools Lab / 刃研社）
**规格：** `docs/SPEC_V0.1.md`（r2，已确认，唯一实现依据）
**审计：** `docs/PARSER_AUDIT.md`
**状态：** Phase 0–4 完成；Phase 5（QA）本批收尾完成——fuzz 每周 CI 已提交，10 秒冒烟与默认 300 秒 dispatch 均已验证；夹具 / Skill 验证已接入 CI 并在 run #21 全绿；真实并发黑盒用例已由 Windows 宿主命中、由 Windows / Linux CI 计数复核。Phase 6（发布）未开始。
**功能提交：** `8267b5d`（新增 fuzz workflow）、`35aa5bb`（cargo-fuzz 改用 stable 构建）、`776cbb0`（结果文档）、`aa47330`（夹具 / Skill 进 CI 与真实并发用例）。
**文档状态：** 本文件与三份主文档随功能提交后做一次纯文档校准；长期状态仍以 `HANDOFF.md` 为准。
**取代：** `HANDOFF_IMAGE_BENCH_2026-12-05_PHASE5_PROPERTY_FUZZ.md`。长期状态仍以 `HANDOFF.md` 为准。

> 新会话先读 `HANDOFF.md`、`docs/SPEC_V0.1.md`、`TESTING.md`（§2.9–§2.10、§3、§5）、`docs/PARSER_AUDIT.md`（PA-12 / §9），再读本文件。

---

## 0. 30 秒状态

- **fuzz 周 job 已提交并验证：** `.github/workflows/fuzz.yml`，周一 `03:37 UTC` + `workflow_dispatch`，`ubuntu-latest` + nightly 跑 target、**cargo-fuzz 本体用 stable 安装**；[Fuzz run #2](https://github.com/firehuzi/image-bench/actions/runs/47494691790) 的 10 秒冒烟和 [run #3](https://github.com/firehuzi/image-bench/actions/runs/47501701428) 的默认 300 秒 dispatch 均成功。run #3 中 `detect_header` 16,753,845 runs、`metadata` 12,185,142 runs，各 301 秒，无 artifacts。定时事件无 `inputs` 时的 `|| '300'` 兜底**尚未发生**。
- **夹具 / Skill 验证已接入 CI：** 并入 `ci.yml` 的 windows `rust` job，装 `jsonschema>=4`，跑 `make-fixtures` / `verify-fixtures` / `verify-skill`，并要求日志含 `Skips: 0`。[CI run #21](https://github.com/firehuzi/image-bench/actions/runs/47500570629) 中 `rust`、`msrv`、`versions` 全绿；夹具 **210/210**、Skill **174/174**，均 0 failure、0 skip。
- **真实并发黑盒用例已通过 Windows 宿主：** `concurrent_modification_reports_inconsistent_with_warning`；`--nocapture` 实际打印 `observed consistent=false with FILE_CHANGED_DURING_READ`。
- **测试计数：** run #21 中 Windows **122 passed**、Linux MSRV **123 passed**（黑盒 Windows 25 / Linux 26）。Linux 普通日志只证明总计数通过，未展示并发用例是否实际命中。
- **版本库状态：** 功能提交 `aa47330` 已推送；本文件所在的纯文档校准提交随后同步，完成后工作区应为干净且 `main == origin/main`。
- 仍未验证：真实无权限输入、Windows 重解析点 / junction / 长路径 / UNC 实测、真实非 JPEG / RAW 语料、Skill ZIP / 真实 Agent 调用、release 构建。

## 1. 本会话做了什么

1. **fuzz 常态运行定案并落地。** 选「每周限时 CI job」（不选仅本地脚本、不选两者都要）。
   - 新增 `.github/workflows/fuzz.yml`：`schedule` 周一 `03:37 UTC` + `workflow_dispatch`（输入 `max_total_time`，默认 300）。
   - 首次手动 dispatch **失败在安装阶段**：nightly 无法编译 `cargo-fuzz 0.12.0` 的旧依赖 `rustix 0.36.5`。改为 **`cargo +stable install cargo-fuzz --version 0.12.0 --locked`**（工具用 stable 构建，target 仍用 `cargo +nightly fuzz run`）。
   - 修复后 run #2 的 10 秒冒烟成功；随后 run #3 用 dispatch 默认值跑满 300 秒成功，两个 target 各 301 秒、无 artifacts。失败时上传 `fuzz/artifacts`，不阻塞 push/PR。
   - 提交 `8267b5d` / `35aa5bb` / `776cbb0`；常规 CI run #19 / #20 三 job 全绿。
2. **夹具 / Skill 验证接入 CI。** 选「并入现有 rust job」，不另开 job（省一次 Windows 构建）。
   - 在 `.github/workflows/ci.yml` 的 `rust` job 追加：`actions/setup-python@v5` + `python -m pip install "jsonschema>=4"`、`cargo build --workspace`、`scripts/make-fixtures.ps1`、`scripts/verify-fixtures.ps1`、`scripts/verify-skill.ps1`。
   - 两份 verify 用 `shell: powershell`（宿主验证过的 5.1），嵌套 `powershell -NoProfile -File ... *> target/verify-*.log` 捕获退出码与日志；退出码非 0 **或**日志缺 `Skips: 0` 均判失败；失败上传 `verification-logs`。
3. **真实并发黑盒用例。** 在 `crates/cli/tests/cli.rs` 新增 `concurrent_modification_reports_inconsistent_with_warning`：
   - 8 KiB 合法 JPEG（`jpeg_with_make` 后 `resize(8192, 0)`，把末尾拉到 4 KiB 检测前缀之后，切换末尾字节不会让解析器读到半截）。
   - 后台线程在 `meta` 读取期间把文件大小在 `S` / `S+1` 间高速切换（`File::set_len`）。
   - 逐次断言 `consistent` 与 `FILE_CHANGED_DURING_READ` 必须互斥（`consistent == !warned`）。
   - 12 次未观察到竞态（文件不可写、或 mtime 粒度太粗）就打印 `note: concurrent modification not observed ...` 后跳过，**不判失败**；Windows 共享冲突时也会自然跳过。
   - 另外修复了审查发现的漏洞：子进程 panic（例如 exit 101）或任何非 JSON 输出现在直接判失败，不会再被 `continue` 吞成“未观察到”。
4. **文档同步。** `TESTING.md`（§2.9 常态运行、§2.10 CI 接入、§3 并发用例、§5 缺口）、`HANDOFF.md`（状态、CI 结果、§6/§7）、`README.md`（状态行、开发命令），以及本交接文件。

## 2. 已定决策（不要重开）

前几轮决策继续有效：独立仓库、只做 `identify` + `meta`、自研 EXIF/TIFF、不引入 `image` crate、不解码像素、不写文件、MSRV 1.85、`schema_version = 1`、PA-12 改实现不改 SPEC、夹具放 `target/fixtures`（不提交二进制）。详见 `HANDOFF.md` §2 与上一份交接。

本次新增：

1. **fuzz 常态运行 = 每周限时 CI job**（`.github/workflows/fuzz.yml`）。不阻塞 push/PR，不做持续 fuzz，不做每次 PR 闸门，不在 Windows 上跑（MSVC 无 ASan）。
2. **cargo-fuzz 本体用 stable 构建，fuzz target 用 nightly 跑。** 原因：nightly 编译不动 `cargo-fuzz 0.12.0` 的旧依赖 `rustix 0.36.5`。
3. **夹具 / Skill 验证并入 `ci.yml` 的 `rust` job**，不另开 job；CI 装 `jsonschema>=4`，日志缺 `Skips: 0` 即判失败（防止 schema 静默跳过）；push / PR 阻塞。schema 校验仍内嵌在 PowerShell 脚本里，不是独立步骤。
4. **真实并发用例是半自动的**：只在真正观察到 `consistent=false` 时才算命中；未观察到就跳过，不把「跑过」写成「已验证」。

## 3. 文件与工作区状态

**已提交**

```text
8267b5d  Add weekly bounded fuzz workflow
35aa5bb  Build cargo-fuzz with stable in fuzz workflow
776cbb0  Record fuzz workflow verification
aa47330  Run fixture and Skill verification in CI and add concurrency test
```

`aa47330` 包含：

```text
.github/workflows/ci.yml      # rust job 追加 setup-python / jsonschema / build / 两份 verify / 日志上传
crates/cli/tests/cli.rs       # 新增并发用例与非 JSON 失败断言
HANDOFF.md / README.md / TESTING.md
本交接文件
```

功能提交之后的文档校准只同步 CI run #21 的实际数字与证据边界，不改变代码或 CI 行为。

## 4. 验证记录（截至本文件）

**fuzz（已提交、已验证）**

```text
Fuzz run #2（手动，max_total_time=10）:
  detect_header  733,224 runs / ~11 s / 无 crash
  metadata       607,540 runs / ~11 s / 无 crash
Fuzz run #3（workflow_dispatch 默认值，max_total_time=300）:
  rustc 1.102.0-nightly (61893d563 2026-12-04) / cargo-fuzz 0.12.0
  detect_header  16,753,845 runs / 301 s / 无 crash
  metadata       12,185,142 runs / 301 s / 无 crash
  job 10m31s / success / artifacts 0
首次 dispatch（run #1）失败：nightly 编译 cargo-fuzz 0.12.0 的 rustix 0.36.5 失败。
修复：cargo +stable install cargo-fuzz --version 0.12.0 --locked
常规 CI run #19（rust / msrv / versions）与文档后的 run #20 全绿。
dispatch 默认 300 秒已由 run #3 验证；定时事件的 `|| '300'` 兜底仍待周一实测。
```

**夹具 / Skill（宿主与 CI 均已验证）**

```text
宿主 Windows PowerShell 5.1: verify-fixtures 210 checks / 0 fail / 0 skip；verify-skill 174 / 0 / 0。
CI run #21（rust job）: verify-fixtures 210 / 0 / 0；verify-skill 174 / 0 / 0。
安装 jsonschema 后未走跳过分支；细节见 TESTING §2.6 / §2.7 / §2.10。
```

**测试计数（CI run #21）**

```text
Windows stable: 122 passed（CLI 单元 18 + 黑盒 25 + core 73 + 属性 6）。
Linux MSRV 1.85 + --locked: 123 passed（CLI 单元 18 + 黑盒 26 + core 73 + 属性 6）。
versions: OK: 2 declarations agree on 0.1.0.
```

**并发用例**

```text
Windows 宿主 cargo test --workspace -- --nocapture concurrent_modification:
  note: observed consistent=false with FILE_CHANGED_DURING_READ
Windows 与 Linux CI 的总计数均包含该用例并通过；Linux 普通日志未展示是否命中。
```

## 5. 已知问题 / 待决

- **并发用例已在 Windows 命中。** `--nocapture` 输出 `note: observed consistent=false with FILE_CHANGED_DURING_READ`；Linux CI 总计数为 123，但普通日志未证明命中。
- **fuzz 仍是每周限时短跑**，从空 corpus 开始；dispatch 默认 300 秒已验证，但定时事件兜底尚未发生。不是持续 fuzz，不能写成「已证明不 panic」。
- **CLI 的 limit 兜底从 core 不可达**（防御性代码），去留未定。
- **SPEC §6.2 与实现差异：** SPEC 说 TIFF-based RAW 分流是 `heuristic`；实现只对 SVG 返回 `heuristic`，CR2 / ORF / RW2 报 `certain`。待决定改 SPEC 措辞还是改实现。
- **真实语料只有 356 张 JPEG**；PNG / GIF / WebP / TIFF / BMP / ICO / AVIF / HEIC / PSD / SVG / RAW 仍无真实样本；ORF/RW2 只有合成最小样本。
- **未验证：** 无权限输入、Windows 重解析点 / junction / 长路径 / UNC 实测、`FILE_CHANGED_DURING_READ` 真实语料并发、性能实测、release 构建、Skill ZIP / 真实 Agent 调用。

## 6. 下一步（按顺序）

1. **观察定时事件兜底**：等周一 `03:37 UTC` 的 schedule 运行，确认没有 `inputs` 时仍取 300；不要再重复已经通过的 dispatch 默认值验证。
2. **无权限输入用例**（半自动、允许跳过），以及 Windows 重解析点 / junction / 长路径 / UNC 实测。
3. **补充真实语料**：至少 PNG / TIFF / WebP / GIF 与损坏样本；真机 ORF/RW2。
4. **决策收口：** limit 防御分支去留；SPEC §6.2 `heuristic` / `certain` 措辞（改 SPEC 要写修订记录）。
5. **Phase 6 发布：** 0.1.0、静态 CRT、`dumpbin`、SHA256SUMS、Skill ZIP、Release、干净环境冒烟。

## 7. 环境与坑

- **fuzz：** cargo-fuzz **用 stable 安装**（`cargo +stable install cargo-fuzz --version 0.12.0 --locked`），target 用 `cargo +nightly fuzz run <target> -- -max_total_time=N`；失败时 `fuzz/artifacts` 是崩溃样本。Windows MSVC 不支持 `-Zsanitizer=address`。
- **沙箱磁盘（本次新坑）：** `/tmp` 里可能有 `nobody` 所有的旧副本（`fx-*`、`rustroot`、`cargo-home*`、`rustpkg`），非 root 删不掉；本次只剩 ~159 MB，`cargo check` 链接 `clap_derive` 时 `No space left on device`。复制 Rust 仓库到 `/tmp` **必须排除 `target/` 与 `.git`**（`tar --exclude=./target --exclude=./.git`），否则 host 的 `target/`（含 .pdb / rlib，几百 MB）瞬间填满；先 `df -h /tmp`。
- **沙箱 Rust：** `/tmp/rustroot` 是 1.75；跑仓库需把 `serde` / `serde_json` / `thiserror` / `clap` 钉到旧版本、`rust-version` 改 1.75，并用 `/tmp/cargo-home3`（`--offline`）。配方见 `HANDOFF.md` §5。
- **PowerShell 5.1 坑：** `Join-Path` 不认绝对子路径；`$ErrorActionPreference="Stop"` 下原生命令 stderr 抛 `NativeCommandError`；脚本含非 ASCII 用 UTF-8 BOM；`BinaryWriter.Write` 要显式 `[byte]` / `byte[]`。
- **FUSE 上 git 读写：** 只读 `git status` 也可能留下 `.git/index.lock`；`rm` 报 `Operation not permitted` 时先调 `mcp__cowork__allow_cowork_file_delete`（传 VM 路径），再 `rm -f`。**git 写操作仍交给宿主。**
- **OneDrive 按需物化：** 首次读取可能 `os error 389`，瞬时错误，不要判损坏。
- 提交前用 `git status --short` 核对；不要用沙箱的 git 写操作。

## 8. 边界

- 不改 `image-viewer`。
- 不引入 `image` crate；不解码像素；不写文件。
- 不与 Image Viewer 共享代码，只共享契约。
- 不改已确认的 SPEC 语义；要改先改 SPEC 并写修订记录，再改代码。
- 不把「短时 fuzz 无 crash」写成「已证明不 panic」；不把「有代码 / 跑过一次 / 没运行」写成「已验证」。

## 9. 新会话第一步

1. 读 `HANDOFF.md`、`docs/SPEC_V0.1.md`、`TESTING.md`（§2.9–§2.10、§3、§5）、`docs/PARSER_AUDIT.md`（PA-12 / §9）、本文件。
2. 宿主 `git status --short` 应为干净；`git log` 应包含 `aa47330` 及其后的纯文档校准提交，`main == origin/main`。
3. [CI run #21](https://github.com/firehuzi/image-bench/actions/runs/47500570629) 已确认 Windows 122、Linux 123、夹具 210/210、Skill 174/174；不要重做本批 CI 接入。
4. dispatch 默认 300 秒已由 Fuzz run #3 验证；从 §6 第 1 步继续（周一 schedule 兜底 / 无权限与重解析点实测）。
