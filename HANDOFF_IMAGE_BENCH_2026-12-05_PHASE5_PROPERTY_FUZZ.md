# 会话交接 — Image Bench（Phase 5：属性测试 + fuzz，待提交）

**日期：** 2026-12-05
**项目：** `D:\Projects\MicroToolsLab\image-bench`（Micro Tools Lab / 刃研社）
**规格：** `docs/SPEC_V0.1.md`（r2，已确认，唯一实现依据）
**审计：** `docs/PARSER_AUDIT.md`
**状态：** Phase 0–4 完成；Phase 5 进行中（已关闭 PA-11 / PA-3 / PA-12、item schema、一致性+兜底单测、夹具与 Skill 验证脚本、cargo audit；属性测试与两个 fuzz target 已在沙箱跑通，**尚未提交、尚未上 CI**）；Phase 6（发布）未开始。
**HEAD：** `02f36e0`（`Record cargo audit CI verification`）
**取代：** `HANDOFF_IMAGE_BENCH_2026-12-05_PHASE5_FIXTURES.md`。长期状态仍以 `HANDOFF.md` 为准。

> 新会话先读 `HANDOFF.md`、`docs/SPEC_V0.1.md`、`TESTING.md`（§2.6–§2.9）、`docs/PARSER_AUDIT.md`（PA-12 / §9），再读本文件。

---

## 0. 30 秒状态

- **工作区是脏的。** 已提交到 `02f36e0`；未提交的改动是：
  - 新增 `crates/bench-core/tests/properties.rs`（6 个属性测试）；
  - 新增 `fuzz/`（独立 crate：`Cargo.toml`、`Cargo.lock`、两个 target）；
  - `HANDOFF.md`、`TESTING.md`、`README.md` 中关于属性测试 / fuzz 的状态更新。
- **测试：Linux 1.85 / 1.75 沙箱均 122 passed**（core 单元 73 + 属性 6、CLI 单元 18、黑盒 25）；Windows 预期 121，**未复跑**。已提交基线是 Windows 115 / Linux 116（CI run #9）。
- **Phase 5 已关闭：** PA-11、PA-3、PA-12（ORF/RW2 magic）、item schema、`FILE_CHANGED_DURING_READ` 与元数据兜底单测、夹具脚本、Skill 验证脚本、cargo audit。
- **夹具（宿主机）：** `make-fixtures.ps1` 生成 52 个文件 / 3,911 B / manifest；`verify-fixtures.ps1` **210 checks / 0 failures / 0 skips**，含 envelope + item schema、两次运行逐字节相等、只读 SHA-256 / 大小 / mtime 证明。
- **Skill（宿主机）：** `verify-skill.ps1` **174 checks / 0 failures / 0 skips**；Skill ZIP 未打，真实 Agent 调用未做。
- **cargo audit：** 0.23.0，32 依赖，1,617 条公告，**0 vulnerabilities / 0 warnings**；`-D warnings` 也通过；已配每周一 `02:23 UTC` 的独立 workflow（`workflow_dispatch` 可手动），手动 run #1 成功。
- **fuzz（沙箱）：** `cargo-fuzz 0.12.0`，稳定版 1.85 + `RUSTC_BOOTSTRAP=1` + ASan；`detect_header` 200,000 runs / cov 1158、`metadata` 200,000 runs / cov 1592，均无 crash。短时定向，不是持续 fuzz；Windows MSVC 不支持 ASan，宿主需 WSL 或 CI。
- 仍未验证：真实并发修改、无权限输入、junction / 长路径 / UNC 实测、真实非 JPEG 语料、release 构建、Skill ZIP / 真实 Agent 调用、属性与 fuzz 的宿主 / CI 复核。

## 1. 本会话（自 FIXTURES 交接之后）做了什么

1. **PA-12 已在上一轮修复**（ORF `IIRO` / RW2 `IIU\0` 的 TIFF magic 不是 42）：两处解析器接受 `0x4F52` / `0x0055`，新增 2 个 core 单测；夹具验证据此按 SPEC 写期望值。
2. **夹具脚本已由宿主执行**：52 个最小样本 + manifest；`verify-fixtures.ps1` 210 项全过；CI run #9 复核 Windows 115 / Linux 116。
3. **Skill 实测**：新增 `scripts/verify-skill.ps1`，按五个示例工作流在真实 CLI 输出上断言（含 schema、`--redact gps`、确定性、只读），宿主 **174/174**；CI run #11 只有常规三 job，PowerShell 检查未进 CI。
4. **cargo audit**：宿主安装 `cargo-audit 0.23.0` 并跑通（0/0）；新增 `.github/workflows/audit.yml`（每周 + 手动），手动 run #1 成功，CI run #13 常规三 job 全绿。
5. **属性测试**：`crates/bench-core/tests/properties.rs`，不引入依赖，SplitMix64 + 固定种子，6 个测试各 2048 例。
6. **fuzz target**：`fuzz/` 独立 crate（根 workspace `exclude = ["fuzz"]`），`detect_header` 与 `metadata`，种子语料用 `target/fixtures`。
7. **文档**：`TESTING.md` §2.9 记录属性测试与 fuzz；HANDOFF / README 同步状态。

## 2. 已定决策（不要重开）

前几轮决策继续有效：独立仓库、只做 `identify` + `meta`、自研 EXIF/TIFF、不引入 `image` crate、不解码像素、不写文件、MSRV 1.85、`schema_version = 1`、PA-12 改实现不改 SPEC、夹具放 `target/fixtures`（不提交二进制）。详见 `HANDOFF.md` §2 与上一份交接。

本次新增：

1. **属性测试不引入新依赖。** 用自写的 SplitMix64 变异 + 固定种子，失败信息带 case 序号与十六进制前缀；6 个测试各 2048 例，可重复。
2. **fuzz 作为独立 crate，根 workspace `exclude`。** `fuzz/Cargo.lock` 需要提交；种子语料来自 `target/fixtures`。
3. **fuzz 用稳定版 + `RUSTC_BOOTSTRAP=1` 跑 ASan 是沙箱权宜**；标准路径仍是 `cargo +nightly fuzz run <target>`。Windows MSVC 目标不能用 `-Zsanitizer=address`。
4. **属性 / fuzz 不阻塞常规 CI。** 常规三 job 保持 `cargo test --workspace`；fuzz 的持续运行 / 定时 job 尚未定。
5. **审计独立成周 workflow**，不放在每次 push；失败通过 issue 报告（`permissions: issues: write`）。
6. **`FILE_CHANGED_DURING_READ` 同秒同大小改写检测不到**，设计接受；不改成读取前后哈希。
7. **CLI 的 limit 兜底是防御性分支**：`bench-core` 不会把 `METADATA_LIMIT_REACHED` 作为 `Err` 返回；已有单测固定行为，是否收敛未定。
8. **schema 校验目前在 PowerShell 验证脚本内**（`verify-fixtures.ps1` / `verify-skill.ps1`），尚未成为独立 CI 步骤。

## 3. 文件与工作区状态

**已提交（HEAD `02f36e0`）**

```text
0eacefe  Phase 5: fix ORF/RW2 headers and add fixture verification
a77772d  Record fixture and ORF/RW2 CI results
b91efa6  Add Skill workflow verification
03b8c9c  Record Skill verification CI
0f143b7  Record cargo audit and add weekly audit workflow
02f36e0  Record cargo audit CI verification
```

**未提交（工作区，需先确认再提交）**

```text
crates/bench-core/tests/properties.rs   # 新增，6 个属性测试
fuzz/Cargo.toml                          # 新增
fuzz/Cargo.lock                          # 新增（应一并提交）
fuzz/fuzz_targets/detect_header.rs       # 新增
fuzz/fuzz_targets/metadata.rs            # 新增
HANDOFF.md / TESTING.md / README.md      # 属性测试与 fuzz 的状态更新
```

**已提交的 Phase 5 资产**

```text
scripts/make-fixtures.ps1 / verify-fixtures.ps1 / verify-skill.ps1
schema/identify-v1.json / schema/meta-v1.json
.github/workflows/audit.yml
```

## 4. 验证记录（2026-12-05）

**测试**

```text
Linux 沙箱（Rust 1.85，cargo test --workspace --locked）: 122 passed
Linux 沙箱（Rust 1.75 临时副本，钉旧依赖）: 122 passed，-D warnings 干净
Windows x64（Rust stable）: 未跑；预期 121（少 1 个 #[cfg(unix)] 黑盒）
已提交基线（run #9）: Windows 115 / Linux MSRV 116
```

分布：core 单元 73 + 属性 6、CLI 单元 18、黑盒 25（Windows 24）。

**属性测试（6 × 2048 例）**

- detection 自洽；已知签名追加任意后缀不改变格式；`read_at` 不越界且不超预算；header / metadata 解析不 panic 且错误码受控；扩展名匹配大小写不敏感且总有结论。

**fuzz（沙箱，ASan）**

- `detect_header`：200,000 runs / 2 s / cov 1158 / 无 crash。
- `metadata`：200,000 runs / 5 s / cov 1592 / 无 crash。
- 结论边界：短时定向 fuzz，不等于「任意输入不 panic」。

**夹具（宿主机 PowerShell 5.1）**

- 52 个文件 / 3,911 B / `manifest.tsv`；`verify-fixtures.ps1` 210 checks / 0 fail / 0 skip；日志 `target/verify-fixtures.log`。

**Skill（宿主机）**

- 174 checks / 0 fail / 0 skip；日志 `target/verify-skill.log`；覆盖 7 个文档文件、先决检查、五个工作流、schema、只读。

**审计（宿主机）**

- `cargo-audit 0.23.0`，1,617 条公告，32 依赖，0 vulnerabilities / 0 warnings；`-D warnings` 0；日志 `target/cargo-audit.log`。
- CI：[run #9](https://github.com/firehuzi/image-bench/actions/runs/47483922886)、[run #11](https://github.com/firehuzi/image-bench/actions/runs/47484940790)、[run #13](https://github.com/firehuzi/image-bench/actions/runs/47486743346) 常规三 job 全绿；[audit run #1](https://github.com/firehuzi/image-bench/actions/runs/47487412979) 成功。

**真实语料（Phase 4 末，Windows）**

- 356 张 JPEG；`identify` 355 + 1 个 OneDrive 瞬时 `IO_ERROR`（partial / exit 3），`meta` 356/356；EXIF parsed 169 / absent 187；GPS redacted 31 / absent 325；ICC 16、XMP 49、IPTC 31。详见 `TESTING.md` §2.2。

## 5. 已知问题 / 待决

- **属性测试与 fuzz 未提交、未上 CI**；Windows 121 / Linux 122 待复核。
- **`fuzz/Cargo.lock` 是否随功能提交一并入库**：TESTING 写「一并提交」，但当前未跟踪；若 `.gitignore` 或根 exclude 影响，提交前用 `git status` 确认。
- 夹具 / Skill 的 PowerShell 验证只在 Windows 宿主机手工跑，未进 CI；schema 校验也在这两个脚本内。
- fuzz 只在 Linux 沙箱用 `RUSTC_BOOTSTRAP=1` 短跑；没有 nightly、没有持续 fuzz、没有 CI job。
- 真实语料仅 JPEG；其它格式、损坏 / 截断 / 扩展名造假只用合成夹具。
- 真实并发修改、无权限输入、junction / 长路径 / UNC 实测未做（夹具里的长路径约 240 字符，只覆盖 `< MAX_PATH`）。
- CLI 的 limit 兜底从 core 不可达（防御性代码）；是否收敛未定。
- 文本条目重复键折叠、`--max-files` 警告无 path、table 列不稳定。
- **SPEC §6.2 与实现差异**：SPEC 说 TIFF-based RAW 分流是 `heuristic`；实现只对 SVG 返回 `heuristic`，CR2 / ORF / RW2 报 `certain`。待决定改 SPEC 措辞还是改实现。
- 未打 release；Skill ZIP 与真实 Agent 调用未做。

## 6. 下一步（按顺序）

1. **宿主机复核并提交属性测试 / fuzz**：
   ```powershell
   cd D:\Projects\MicroToolsLab\image-bench
   cargo test --workspace                    # 预期 121
   $env:RUSTFLAGS="-D warnings"; cargo test --workspace
   git status --short                        # 确认 properties.rs / fuzz/ / 三个 md
   git add crates/bench-core/tests/properties.rs fuzz HANDOFF.md TESTING.md README.md
   git commit -m "Phase 5: add property tests and fuzz targets"
   git push
   ```
   确认 CI 的 `rust` 121、`msrv` 122、`versions` OK，把 run 链接写进 `TESTING.md` §2.3 与 `HANDOFF.md`。
2. **决定 fuzz 的常态运行方式**：本地 nightly 定期跑、还是加手动 / 每周 CI job；Windows runner 不支持 ASan，需 Ubuntu + nightly 或 WSL。
3. **把夹具 / Skill 验证接进 CI**（可选）：Windows runner 上跑两份 `.ps1`，或至少把 schema 校验抽成独立步骤。
4. **真实并发修改用例**：读取期间改写文件，验证 `consistent = false` 与 `FILE_CHANGED_DURING_READ`（可做成半自动、允许跳过）。
5. **性能实测**：大目录遍历、单文件大头部、`--max-files` 边界。
6. **补充真实语料**：至少 PNG / TIFF / WebP / GIF 与损坏样本；真机 ORF/RW2。
7. **决定 limit 防御分支去留**；决定 SPEC §6.2 措辞。
8. **Phase 6 发布**：0.1.0、静态 CRT、`dumpbin`、SHA256SUMS、Skill ZIP、Release、干净环境冒烟。

## 7. 环境与坑

- **沙箱没有 PowerShell / 宿主机 cargo。** Rust 1.75 工具链在 `/tmp/rustroot`；`/tmp` 会跨会话保留，但旧目录可能归 `nobody`、可读不可写。新建自己的工作目录并复制缓存：
  ```bash
  export WORK=/tmp/fx-$UID; rm -rf "$WORK"; mkdir -p "$WORK"
  cp -a <mount>/image-bench "$WORK/image-bench"; cd "$WORK/image-bench"
  rm -rf .git target Cargo.lock
  sed -i 's|serde = { version = "1"|serde = { version = "=1.0.197"|' Cargo.toml
  sed -i 's|serde_json = "1"|serde_json = "=1.0.114"|' Cargo.toml
  sed -i 's|thiserror = "2"|thiserror = "=2.0.0"|' Cargo.toml
  sed -i 's|clap = { version = "4"|clap = { version = "=4.4.18"|' Cargo.toml
  sed -i 's|rust-version = "1.85"|rust-version = "1.75"|' Cargo.toml
  cp -a /tmp/cargo-home3 "$WORK/cargo-home" 2>/dev/null || mkdir -p "$WORK/cargo-home"
  chmod -R u+w "$WORK/cargo-home"
  export PATH=/tmp/rustroot/usr/bin:$PATH
  export LD_LIBRARY_PATH=/tmp/rustroot/usr/lib/x86_64-linux-gnu:/tmp/rustroot/usr/lib/rustlib/x86_64-unknown-linux-gnu/lib
  export CARGO_HOME="$WORK/cargo-home"
  RUSTFLAGS="-D warnings" cargo test --workspace --offline
  ```
- **fuzz 沙箱配方**：`cargo install cargo-fuzz` 可用；`cargo +1.85 fuzz run` 配 `RUSTC_BOOTSTRAP=1` 和 `-Zsanitizer=address`；确认二进制有 `__asan` 符号再信「ASan 已启用」。Windows MSVC 不支持该 sanitizer。
- **不要在 FUSE 挂载上跑 `git init` / `git status`**；只读 `.git/refs`、`.git/logs/HEAD` 可以核对提交。
- **PowerShell 5.1 坑**：`Join-Path` 不认绝对子路径；`$ErrorActionPreference="Stop"` 下原生命令 stderr 抛 `NativeCommandError`；脚本含非 ASCII 用 UTF-8 BOM；`BinaryWriter.Write` 要显式 `[byte]` / `byte[]`；`[byte[]]` 字面量不能有 >255 的数值。
- **OneDrive 按需物化**：首次读取可能 `os error 389`，瞬时错误，不要判损坏。
- 提交前用 `git status --short` 核对；不要用沙箱的 git 写操作。

## 8. 边界

- 不改 `image-viewer`。
- 不引入 `image` crate；不解码像素；不写文件。
- 不与 Image Viewer 共享代码，只共享契约。
- 不改已确认的 SPEC 语义；要改先改 SPEC 并写修订记录，再改代码。
- 不把「短时 fuzz 无 crash」写成「已证明不 panic」；不把「有代码 / 跑过一次」写成「已验证」。

## 9. 新会话第一步

1. 读 `HANDOFF.md`、`docs/SPEC_V0.1.md`、`TESTING.md`（§2.6–§2.9）、`docs/PARSER_AUDIT.md`（PA-12 / §9）、本文件。
2. 宿主机 `git status --short` 确认工作区只有预期的 6 项未提交；`cargo test --workspace` 预期 **121 passed**。
3. 从 §6 第 1 步（提交属性 / fuzz 并跑 CI）继续；不要重做已关闭的 Phase 5 项。
