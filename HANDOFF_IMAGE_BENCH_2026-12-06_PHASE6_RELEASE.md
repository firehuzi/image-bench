# 会话交接 — Image Bench（Phase 6 发布准备完成，待转公开与发 Release）

**日期：** 2026-12-06
**项目：** `D:\Projects\MicroToolsLab\image-bench`（Micro Tools Lab / 刃研社）
**规格：** `docs/SPEC_V0.1.md`（r3，已确认，唯一实现依据）
**审计：** `docs/PARSER_AUDIT.md`
**发布清单：** `docs/RELEASE_CHECKLIST.md`
**发布说明：** `RELEASE_NOTES_v0.1.0.md`
**状态：** 0.1.0 已定版。静态 CRT 候选包已构建，并在无 Rust / Visual Studio / VC++ 运行库的独立 Windows 11 VM 中冒烟通过（`RESULT=PASS`）。用户已决定**转公开 + 正式 Release（保留 git 历史）**。当前 HEAD 为 `5e31ddb`（已推送、CI run #30 绿），但工作区有 **11 个未提交文件 + 本交接文件**；tag / Release / 转公开尚未执行。

> 新会话先读 `HANDOFF.md`、`docs/SPEC_V0.1.md`（r3）、`docs/RELEASE_CHECKLIST.md`、`RELEASE_NOTES_v0.1.0.md`、`TESTING.md`（§5.1 / §5.2）、本文件。不要重做已完成的验证与文档修改。

---

## 0. 30 秒状态

- **HEAD：** `5e31ddb` *Draft Image Bench 0.1.0 release notes*（2026-12-06），`main == origin/main`，CI run #30（47561847828）成功。
- **工作区不干净：** 有 11 个文件被修改（见 §3），**全部未提交**；另有本交接文件未跟踪。这是有意为之，不是遗留垃圾。
- **候选资产：**
  - CLI ZIP `target\package\image-bench-0.1.0-x86_64-pc-windows-msvc.zip`，462,721 B，SHA-256 `f8dbc17c730d871abe2e8f77db5e9d83143e8a4a9a3cdfbca658493a6c5770cb`。**2026-12-06 04:22 重建**：打包时 README 还是发布前版本，已用 0.1.0 定版 README 重打；exe 字节不变（`5e824433…645d`）。VM 冒烟时用的是重建前旧包（478,341 B / `8fd88704…e875`）。
  - Skill ZIP `target\package\image-bench-skills-0.1.0.zip`，18,179 B，SHA-256 `57f5313ae445fee89ad9f8dab3d721cf31a7d6206efbd6255bb8d748faaf69b1`。
  - 静态 CRT EXE（包内），1,078,784 B，SHA-256 `5e824433b03373931ffec01fb935ee35ddef3159f9719cfa01efd07f1ea7645d`。
  - `target\package\SHA256SUMS.txt` 已生成，两个 ZIP 哈希与发布说明一致。
- **静态 CRT 证据：** 自写 PE 解析核对导入表，仅 `kernel32.dll`、`KERNEL32.dll`、`ntdll.dll`、`api-ms-win-core-synch-l1-2-0.dll`；无 `VCRUNTIME140*` / `MSVCP140*` / `api-ms-win-crt-*`。
- **VM 冒烟：** VirtualBox `7.2.22r175245`，VM `ImageBench-Win11Clean`（Windows 11 Enterprise Evaluation 26H2，build 26300；6 GiB / 8 vCPU / 64 GiB；EFI + TPM 2.0 + Secure Boot；快照 `clean-install`）。VM 内 `cargo/rustc/cl/vcruntime140/msvcp140` 均为 False，无 Visual Studio、无 Guest Additions；`--version`、`--help`、`identify`、`meta --redact gps`、缺失输入 exit 2、只读哈希全过。
- **尚未执行：** 最终 `cargo test` / `cargo audit` 门禁、提交推送、仓库转公开、tag `v0.1.0`、GitHub Release。
- **周一 fuzz：** 定时事件无 `inputs` 时 `|| '300'` 兜底仍待 2026-12-07 03:37 UTC 首跑。

## 1. 本会话做了什么

1. **核对上轮结果。** TESTING §5.1 与 `target/windows-checks-result.md` 一致：4 PASS / 2 SKIP / 2 RECORD / 0 FAIL。
2. **独立验证候选包。** 解压 ZIP，逐个核对 LICENSE / README 与仓库哈希；用 Python 解析 PE 导入表，确认无动态 CRT 依赖；确认 exe 内含 `0.1.0`。
3. **发布清单执行到冒烟。** 用户完成 VM 安装、payload.iso 与自动冒烟；结果写入 TESTING §5.2 与清单 §5。
4. **转公开前扫描。** 全库 grep：无密码 / token / 私钥 / 邮箱；唯一 `secrets.GITHUB_TOKEN` 是 `audit.yml` 的正常用法；有本机路径与账户名。
5. **清洗当前树。** `TESTING.md` 与 5 份历史交接里的本机绝对用户路径改为 `%USERPROFILE%...`；原句中写死的具体用户名改为通用说法。**git 历史仍含旧路径与 10 份内部交接，用户已明确接受。**
6. **发布状态文档。** README 改为 0.1.0 并新增下载段；`tool.json` 的 `status` 改为 `released`；HANDOFF 状态与若干“未打 release / Skill ZIP 未打”更新；清单勾掉版本一致与文档状态两项，新增转公开与仓库设置两项。
7. **清理 FUSE 锁。** 沙箱 `git status` 留下 `.git/index.lock`，已通过 `allow_cowork_file_delete` + `rm` 清除；当前无锁。
8. **接手复核 + 重建 CLI ZIP。** 核对 11 个修改文件、两个 ZIP 哈希与 `check-versions.mjs`；发现包内 README 还是打包时旧版（写着 Phase 5 进行中、无下载段），用 0.1.0 定版 README 重打 CLI ZIP。包内 `image-bench.exe` 字节不变（`5e8244…645d`）；新 ZIP 462,721 B / `f8dbc17c…70cb`，已同步 `SHA256SUMS.txt`、RELEASE_NOTES、清单 §6、TESTING §5.2。重建后未再跑 VM，按 exe 级口径记录。

## 2. 已定决策（不要重开）

既有决策 1–22 继续有效（见 `HANDOFF.md` §2）。本会话新增：

23. **转公开 + 正式 Release，保留 git 历史。** 当前树已清洗本机路径；历史暴露已接受。
24. **`tool.json` 发布态用 `released`**，沿用同系列 `image-viewer/tool.json` 的取值，不新增未定义状态。
25. **正式 Release 不勾 pre-release。** 原计划等无 VC++ 运行库冒烟；该条件已满足。
26. **tag 必须打在发布提交上，不是 `5e31ddb`。** 发布提交需包含这 11 个文件与本交接文件（已定：交接一并提交）。
27. **未做性能实测，发布说明不写性能。** 已在 `RELEASE_NOTES_v0.1.0.md` 的“已知限制”中写明。

## 3. 工作区状态（重要）

**未提交（11 个文件，`git diff --stat` 为 29 insertions / 21 deletions）：**

```text
HANDOFF.md                                         状态与发布陈述
HANDOFF_IMAGE_BENCH_2026-12-05.md                  路径清洗
HANDOFF_IMAGE_BENCH_2026-12-05_PHASE2.md           路径清洗
HANDOFF_IMAGE_BENCH_2026-12-05_PHASE3.md           路径清洗
HANDOFF_IMAGE_BENCH_2026-12-05_PHASE4.md           路径清洗
HANDOFF_IMAGE_BENCH_2026-12-05_PHASE4_ACCEPTED.md  路径清洗
README.md                                          0.1.0 状态 + 下载段
RELEASE_NOTES_v0.1.0.md                            CLI ZIP 新哈希（重建后）
TESTING.md                                         语料路径清洗 + §5.2 重建说明
docs/RELEASE_CHECKLIST.md                          勾选与转公开条目
tool.json                                          status = released
```

**本文件（新，未跟踪）：** `HANDOFF_IMAGE_BENCH_2026-12-06_PHASE6_RELEASE.md`。

提交前建议 `git diff` 逐条过一遍；`git diff --check` 已确认无空白错误。

## 4. 验证记录

```text
HEAD 5e31ddb；CI run #30（47561847828）成功
Windows 宿主：123 passed；Linux MSRV：124 passed
夹具 210/210；Skill 174/174；均 0 failure / 0 skip
cargo audit 0 vulnerabilities / 0 warnings（上次结果；发布前应再跑一次）
Windows 路径 / ACL：4 PASS / 2 SKIP / 2 RECORD / 0 FAIL（TESTING §5.1）
CLI ZIP（重建后）462,721 B  sha256 f8dbc17c…70cb
Skill ZIP 18,179 B sha256 57f5313a…69b1
EXE 1,078,784 B    sha256 5e824433…645d
VM：Win11 Ent Eval 26H2 build 26300；无 Rust / VS / VC++ 运行库 / Guest Additions；RESULT=PASS
```

**未验证：** 最终发布提交上的 `cargo test --locked` 与 `cargo audit`；性能；文件符号链接与 UNC（SKIP）；>260（仅 RECORD）；真实非 JPEG / RAW 语料；周一 fuzz schedule 兜底。

## 5. 下一步（按顺序，命令已给）

1. **门禁（宿主）：**

```powershell
cargo test --workspace --locked
$env:RUSTFLAGS = '-D warnings'; cargo test --workspace; Remove-Item Env:RUSTFLAGS
cargo audit
node scripts/check-versions.mjs
```

2. **提交并推送。** 建议提交信息 `Release Image Bench 0.1.0`。等 CI 三个 job 绿，记录 run id。**tag 打在这个提交上。**
3. **转公开。** GitHub Settings → Danger Zone → Change visibility。随后检查 description / topics，开启 Secret scanning 与 push protection。workflow 不需要仓库 Secret。
4. **打 tag：**

```powershell
git tag -a v0.1.0 -m "Image Bench 0.1.0"
git push origin v0.1.0
```

5. **创建 Release `v0.1.0`。** 正文用 `RELEASE_NOTES_v0.1.0.md`；上传 `target\package\` 下两个 ZIP 与 `SHA256SUMS.txt`（`target` 已 gitignore，不会随仓库走）；**不勾 pre-release**。
6. **回填记录。** 把发布日期、tag、CI run id 填进 `docs/RELEASE_CHECKLIST.md` §6，做一次纯文档提交。
7. **收尾。** VM 内改密码并删除 `E:\VMs\ImageBench-Win11Clean\credentials.txt`；不要在仓库或交接里写密码。
8. **2026-12-07 03:37 UTC 之后** 核对 fuzz schedule 首跑日志：应出现 `-max_total_time=300` 与约 301 秒完成行。这条才验证 `|| '300'` 兜底。

## 6. 已知问题 / 明确缺口

- 仓库仍是 PRIVATE；转公开是单向动作，历史会一并公开（已接受）。
- 历史中含旧的本机用户路径与 10 份 `HANDOFF_IMAGE_BENCH_*` 内部交接；当前树已清洗，历史未重写。
- 文件符号链接与 UNC 在现有环境为 SKIP；>260 为 RECORD，不是契约承诺。
- 真实语料只有 356 张 JPEG；其它格式主要是合成夹具；ORF / RW2 无真机样本。
- 未做性能基准；发布说明不得出现性能承诺。
- fuzz 是每周限时短跑、空 corpus 起步；“跑过”不等于“已证明”。
- `cargo audit` 有约 7 天空窗；发布前手动跑一次。
- 宿主 `gh` 未登录；Release 用网页发，不要把 token 写进脚本或仓库。

## 7. 环境与坑

- **沙箱没有 cargo / rustc。** 不要试图在沙箱跑 Rust 测试；宿主负责门禁。
- **FUSE git 锁：** 沙箱 `git status` 可能留下 `.git/index.lock`。遇到 `Operation not permitted`，先 `mcp__cowork__allow_cowork_file_delete`，再 `rm -f .git/index.lock`。本会话已授权删除并清过一次；提交前再确认无锁。
- **PowerShell 5.1：** `Join-Path` 不认绝对子路径；`$ErrorActionPreference="Stop"` 下原生命令 stderr 抛 `NativeCommandError`；含非 ASCII 的 .ps1 用 UTF-8 BOM。
- **OneDrive：** 首次读取可能 `os error 389`，瞬时错误，不要判损坏。
- **VirtualBox：** VM 目录 `E:\VMs\ImageBench-Win11Clean`；快照 `clean-install` 可用于复测。沙箱与文件工具都够不到 `E:\VMs`。
- **发布物料：** `target\package\` 已 gitignore；ZIP 只存在于本机，上传时不要漏。

## 8. 边界

- 不改 `image-viewer`。
- 不引入 `image` crate；不解码像素；不写文件。
- 不改已确认的 SPEC 语义；要改先改 SPEC 并写修订记录。
- 不把 SKIP / RECORD 写成通过；不把“短时 fuzz 无 crash”写成“已证明不 panic”；不把“未做性能”写成性能结论。

## 9. 新会话第一步

1. 读 `HANDOFF.md`、`docs/SPEC_V0.1.md`（r3）、`docs/RELEASE_CHECKLIST.md`、`RELEASE_NOTES_v0.1.0.md`、`TESTING.md` §5.1 / §5.2、本文件。
2. `git status --short` 应显示 §3 的 11 个修改文件与本交接文件；这是预期状态，不要回滚。
3. 从 §5 第 1 步继续：门禁 → 提交 → 转公开 → tag → Release。
