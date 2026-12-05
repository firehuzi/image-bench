# 会话交接 — Image Bench（Phase 5 收尾：fuzz 周 job、夹具/Skill 进 CI、真实并发用例）

**日期：** 2026-12-05
**项目：** `D:\Projects\MicroToolsLab\image-bench`（Micro Tools Lab / 刃研社）
**规格：** `docs/SPEC_V0.1.md`（r2，已确认，唯一实现依据）
**审计：** `docs/PARSER_AUDIT.md`
**状态：** Phase 0–4 完成；Phase 5（QA）收尾中——fuzz 每周 CI 已提交并手动验证；夹具 / Skill 验证接入 CI、真实并发黑盒用例已通过 Windows 宿主验证，待提交与 CI 复核；Phase 6（发布）未开始。
**功能提交（本会话）：** `8267b5d`（新增 fuzz workflow）、`35aa5bb`（cargo-fuzz 改用 stable 构建）、`776cbb0`（结果文档）。
**未提交：** 见 §3，5 个文件。
**取代：** `HANDOFF_IMAGE_BENCH_2026-12-05_PHASE5_PROPERTY_FUZZ.md`。长期状态仍以 `HANDOFF.md` 为准。

> 新会话先读 `HANDOFF.md`、`docs/SPEC_V0.1.md`、`TESTING.md`（§2.9–§2.10、§3、§5）、`docs/PARSER_AUDIT.md`（PA-12 / §9），再读本文件。

---

## 0. 30 秒状态

- **fuzz 周 job 已提交并验证：** `.github/workflows/fuzz.yml`，周一 `03:37 UTC` + `workflow_dispatch`，`ubuntu-latest` + nightly 跑 target、**cargo-fuzz 本体用 stable 安装**；[Fuzz run #2](https://github.com/firehuzi/image-bench/actions/runs/47494691790) 成功（两 target 各 10 秒，`detect_header` 733,224 runs、`metadata` 607,540 runs，无 crash）。每周默认 300 秒的计划运行**尚未发生**。
- **夹具 / Skill 验证已接入 CI（未提交）：** 并入 `ci.yml` 的 windows `rust` job，装 `jsonschema>=4`，跑 `make-fixtures` / `verify-fixtures` / `verify-skill`，并要求日志含 `Skips: 0`。**CI 尚未跑过这一版。**
- **真实并发黑盒用例已通过 Windows 宿主：** `concurrent_modification_reports_inconsistent_with_warning`；`--nocapture` 实际打印 `observed consistent=false with FILE_CHANGED_DURING_READ`。
- **测试计数：** Windows 122 passed；Linux MSRV 预期 123（黑盒 Windows 25 / Linux 26），待 CI 复核。
- **工作区有 5 个未提交文件**（见 §3）。`main` 与 `origin/main` 目前一致（提交在本会话前是干净的；本批改动都还没提交）。
- 仍未验证：真实无权限输入、Windows 重解析点 / junction / 长路径 / UNC 实测、真实非 JPEG / RAW 语料、Skill ZIP / 真实 Agent 调用、release 构建。

## 1. 本会话做了什么

1. **fuzz 常态运行定案并落地。** 选「每周限时 CI job」（不选仅本地脚本、不选两者都要）。
   - 新增 `.github/workflows/fuzz.yml`：`schedule` 周一 `03:37 UTC` + `workflow_dispatch`（输入 `max_total_time`，默认 300）。
   - 首次手动 dispatch **失败在安装阶段**：nightly 无法编译 `cargo-fuzz 0.12.0` 的旧依赖 `rustix 0.36.5`。改为 **`cargo +stable install cargo-fuzz --version 0.12.0 --locked`**（工具用 stable 构建，target 仍用 `cargo +nightly fuzz run`）。
   - 修复后 run #2 成功；失败时上传 `fuzz/artifacts`，不阻塞 push/PR。
   - 提交 `8267b5d` / `35aa5bb` / `776cbb0`；常规 CI run #19 / #20 三 job 全绿。
2. **夹具 / Skill 验证接入 CI（未提交）。** 选「并入现有 rust job」，不另开 job（省一次 Windows 构建）。
   - 在 `.github/workflows/ci.yml` 的 `rust` job 追加：`actions/setup-python@v5` + `python -m pip install "jsonschema>=4"`、`cargo build --workspace`、`scripts/make-fixtures.ps1`、`scripts/verify-fixtures.ps1`、`scripts/verify-skill.ps1`。
   - 两份 verify 用 `shell: powershell`（宿主验证过的 5.1），嵌套 `powershell -NoProfile -File ... *> target/verify-*.log` 捕获退出码与日志；退出码非 0 **或**日志缺 `Skips: 0` 均判失败；失败上传 `verification-logs`。
3. **真实并发黑盒用例（已通过 Windows 宿主，待提交 / CI）。** 在 `crates/cli/tests/cli.rs` 新增 `concurrent_modification_reports_inconsistent_with_warning`：
   - 8 KiB 合法 JPEG（`jpeg_with_make` 后 `resize(8192, 0)`，把末尾拉到 4 KiB 检测前缀之后，切换末尾字节不会让解析器读到半截）。
   - 后台线程在 `meta` 读取期间把文件大小在 `S` / `S+1` 间高速切换（`File::set_len`）。
   - 逐次断言 `consistent` 与 `FILE_CHANGED_DURING_READ` 必须互斥（`consistent == !warned`）。
   - 12 次未观察到竞态（文件不可写、或 mtime 粒度太粗）就打印 `note: concurrent modification not observed ...` 后跳过，**不判失败**；Windows 共享冲突时也会自然跳过。
4. **文档同步。** `TESTING.md`（§2.9 常态运行、§2.10 新增 CI 接入、§3 新增并发用例、§5 缺口）、`HANDOFF.md`（状态、§0、§2 决策 19/20、目录树、§6、§7）、`README.md`（状态行、开发命令）。

## 2. 已定决策（不要重开）

前几轮决策继续有效：独立仓库、只做 `identify` + `meta`、自研 EXIF/TIFF、不引入 `image` crate、不解码像素、不写文件、MSRV 1.85、`schema_version = 1`、PA-12 改实现不改 SPEC、夹具放 `target/fixtures`（不提交二进制）。详见 `HANDOFF.md` §2 与上一份交接。

本次新增：

1. **fuzz 常态运行 = 每周限时 CI job**（`.github/workflows/fuzz.yml`）。不阻塞 push/PR，不做持续 fuzz，不做每次 PR 闸门，不在 Windows 上跑（MSVC 无 ASan）。
2. **cargo-fuzz 本体用 stable 构建，fuzz target 用 nightly 跑。** 原因：nightly 编译不动 `cargo-fuzz 0.12.0` 的旧依赖 `rustix 0.36.5`。
3. **夹具 / Skill 验证并入 `ci.yml` 的 `rust` job**，不另开 job；CI 装 `jsonschema>=4`，日志缺 `Skips: 0` 即判失败（防止 schema 静默跳过）；push / PR 阻塞。schema 校验仍内嵌在 PowerShell 脚本里，不是独立步骤。
4. **真实并发用例是半自动的**：只在真正观察到 `consistent=false` 时才算命中；未观察到就跳过，不把「跑过」写成「已验证」。

## 3. 文件与工作区状态

**已提交（本会话）**

```text
8267b5d  Add weekly bounded fuzz workflow
35aa5bb  Build cargo-fuzz with stable in fuzz workflow
776cbb0  Record fuzz workflow verification
```

**未提交（本批，工作区 `git status` 应显示这 5 个）**

```text
 M .github/workflows/ci.yml      # rust job 追加 setup-python / jsonschema / build / 两份 verify / 日志上传
 M HANDOFF.md                    # 状态、决策、目录树、§6、§7
 M README.md                     # 状态行、开发命令
 M TESTING.md                    # §2.9 常态运行、§2.10 CI 接入、§3 并发用例、§5 缺口
 M crates/cli/tests/cli.rs       # 新增并发用例（+ 两个 import：AtomicBool / Arc / thread）
```

本批改动合计约 +170 / −17 行。**新会话不要假设这些已经进版本库。**

## 4. 验证记录（截至本文件）

**fuzz（已提交、已验证）**

```text
Fuzz run #2（手动，max_total_time=10）:
  detect_header  733,224 runs / ~11 s / 无 crash
  metadata       607,540 runs / ~11 s / 无 crash
首次 dispatch（run #1）失败：nightly 编译 cargo-fuzz 0.12.0 的 rustix 0.36.5 失败。
修复：cargo +stable install cargo-fuzz --version 0.12.0 --locked
常规 CI run #19（rust / msrv / versions）与文档后的 run #20 全绿。
每周一 03:37 UTC 的 300 秒计划运行尚未发生。
```

**夹具 / Skill（宿主已验证，CI 未运行）**

```text
宿主 Windows PowerShell 5.1: verify-fixtures 210 checks / 0 fail / 0 skip；verify-skill 174 / 0 / 0。
CI 接入（rust job）尚未跑过；junit 细节见 TESTING §2.6 / §2.7 / §2.10。
```

**测试计数**

```text
最后一次已验证：Windows 121 / Linux 122（core 73 + 属性 6、CLI 单元 18、黑盒 Windows 24 / Linux 25）。
加入并发用例后：Windows 122 passed（黑盒 25）；Linux 预期 123（黑盒 26），待 CI。
```

**并发用例**

```text
未编译、未运行。沙箱根分区只剩 ~159 MB（/tmp 里 nobody 所有的旧 fx-*/rustroot/cargo-home* 删不掉），
cargo check 在链接 clap_derive 时 No space left on device。已删除自己建的 /tmp/ibcheck-*。
```

## 5. 已知问题 / 待决

- **本批 5 个文件未提交、CI 未跑。** 下一次 push 会首次执行夹具 / Skill 步骤；要留意 Windows Server 镜像上的 PowerShell 5.1 行为、`py` / `python` 探测能否找到装了 jsonschema 的解释器、`Skips: 0` 守卫。
- **并发用例已在 Windows 命中。** `--nocapture` 输出 `note: observed consistent=false with FILE_CHANGED_DURING_READ`；Linux CI 结果待复核。
- **fuzz 仍是每周限时短跑**，从空 corpus 开始；不是持续 fuzz，不能写成「已证明不 panic」。
- **CLI 的 limit 兜底从 core 不可达**（防御性代码），去留未定。
- **SPEC §6.2 与实现差异：** SPEC 说 TIFF-based RAW 分流是 `heuristic`；实现只对 SVG 返回 `heuristic`，CR2 / ORF / RW2 报 `certain`。待决定改 SPEC 措辞还是改实现。
- **真实语料只有 356 张 JPEG**；PNG / GIF / WebP / TIFF / BMP / ICO / AVIF / HEIC / PSD / SVG / RAW 仍无真实样本；ORF/RW2 只有合成最小样本。
- **未验证：** 无权限输入、Windows 重解析点 / junction / 长路径 / UNC 实测、`FILE_CHANGED_DURING_READ` 真实语料并发、性能实测、release 构建、Skill ZIP / 真实 Agent 调用。

## 6. 下一步（按顺序）

1. **宿主复跑测试。** 已完成：Windows `cargo test --workspace` 与 `RUSTFLAGS="-D warnings"` 均为 122 passed；并发用例实际命中。Linux 预期 123，待 CI。
2. **提交本批 5 个文件并 push**，确认 CI 首次执行夹具 / Skill 步骤变绿、日志有 `Checks: 210 ... Skips: 0` 与 `Checks: 174 ... Skips: 0`。建议提交信息：`Run fixture and Skill verification in CI` + `Add real concurrent-modification black-box test`（可拆两个提交）。
3. **fuzz 第一次 300 秒计划运行**：手动 dispatch 一次默认时长，或等周一 `03:37 UTC`；确认默认路径和 artifact 配置正常。
4. **无权限输入用例**（半自动、允许跳过），以及 Windows 重解析点 / junction / 长路径 / UNC 实测。
5. **补充真实语料**：至少 PNG / TIFF / WebP / GIF 与损坏样本；真机 ORF/RW2。
6. **决策收口：** limit 防御分支去留；SPEC §6.2 `heuristic` / `certain` 措辞（改 SPEC 要写修订记录）。
7. **Phase 6 发布：** 0.1.0、静态 CRT、`dumpbin`、SHA256SUMS、Skill ZIP、Release、干净环境冒烟。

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
2. 宿主 `git status --short`：
   - 若显示 §3 的 5 个文件 → 本批还未提交，先按 §6 第 1–2 步复跑并提交。
   - 若工作区干净 → 说明已提交（git log 应有 `Run fixture and Skill verification in CI` 等提交），直接看 CI 结果与 §6 第 3 步。
3. `cargo test --workspace` 在 Windows 已实测 **122 passed**，并已确认并发用例命中竞态。
4. 从 §6 第 3 步继续（fuzz 300 秒计划运行 / 无权限与重解析点实测），不要重做已提交的 fuzz workflow。
