# Image Bench 0.1.0 发布清单

**状态：** 已执行（2026-12-06 正式发布）。静态 CRT 候选、CLI / Skill ZIP、SHA256SUMS、独立 Windows VM 冒烟、仓库转公开、tag `v0.1.0`、GitHub Release 与资产上传均已完成。发布态用 `released`；Release 未勾选 pre-release。
**范围：** 首个发布，Windows x64（`x86_64-pc-windows-msvc`）；Skill 包随发布附带。
**依据：** `docs/SPEC_V0.1.md`（r3）、`TESTING.md`、`HANDOFF.md` 决策 1–27。

## 0. 发布前冻结

- [x] 工作区干净，`main == origin/main`；发布提交 `7fdd91c268e47ebb66d25defc163c3d6e474c9c5`（2026-12-06 10:14 +0800）。
- [x] CI 全绿：发布提交的 `rust` / `msrv` / `versions` 三个 job 通过，run `47597155251`（2026-12-06）；`audit` / `fuzz` 是独立的定时 workflow，不在本次 push 里。
- [x] 版本一致（2026-12-06 复核）：`Cargo.toml [workspace.package]`、`tool.json`、`skills/image-bench/SKILL.md` 里出现的 `0.1.0` 一致；`node scripts/check-versions.mjs` 通过。
- [x] 已定：`tool.json` 的 `status` 在正式发布提交中从 `in-development` 改为 `released`。依据是同系列现有 `image-viewer/tool.json` 的取值，不新增 `release-candidate` 等未经定义的状态。
- [x] 文档状态行与发布口径一致（2026-12-06 更新）：`README.md` 改为 0.1.0 并增加下载段；`HANDOFF.md` 改为 0.1.0 定版；`tool.json` 的 `status` 改为 `released`。
- [x] `cargo test --workspace --locked`；`RUSTFLAGS="-D warnings" cargo test --workspace`。由 CI 覆盖：`msrv` job 在 Linux 1.85 跑 `--locked`，`rust` job 在 Windows stable 跑并带 `-D warnings`。
- [x] `cargo audit` 手动跑一次（每周 workflow 有约 7 天空窗），记录 0 vulnerabilities / 0 warnings。2026-12-06 发布前在宿主机执行：加载 1617 条 advisory，扫描 32 个依赖，退出码 0，无漏洞或 warning 输出。
- [ ] 性能实测：至少 1 万文件目录与接近 300 MiB 上限的行为（SPEC §13）。**未做则发布说明不得写性能。** 本次未做，发布说明未写性能。
- [x] 发布说明的能力边界先写好：真实语料只有 356 张 JPEG；PNG / GIF / WebP / TIFF 等只有合成夹具；ORF / RW2 无真机样本；文件符号链接与 UNC 本次为 SKIP。

## 1. 构建

- [x] 记录工具链：`rustc 1.100.1 (20ddd0171 2026-11-25)`、`cargo 1.100.1 (3acc79c0c 2026-11-05)`。
- [x] 基线构建由同一静态 CRT target 构建覆盖：`target\x86_64-pc-windows-msvc\release\image-bench.exe --version` 输出 `image-bench 0.1.0`、退出码 0。
- [x] 静态 CRT 构建：

```powershell
$env:RUSTFLAGS = '-C target-feature=+crt-static'
cargo build --release --locked --target x86_64-pc-windows-msvc
Remove-Item Env:RUSTFLAGS
```

产物在 `target\x86_64-pc-windows-msvc\release\image-bench.exe`。`RUSTFLAGS` 会改变指纹并重编依赖，构建后清掉，避免污染后续命令。

- [x] proc-macro 链接通过；未改依赖或降版本。

## 2. 静态 CRT 验证（以实测为准）

```powershell
# Visual Studio 开发者命令提示符
dumpbin /dependents target\x86_64-pc-windows-msvc\release\image-bench.exe

# 没有 dumpbin 时
llvm-objdump -p target\x86_64-pc-windows-msvc\release\image-bench.exe | Select-String 'DLL Name'
```

- [x] 判定：实际导入 DLL 为 `kernel32.dll`、`KERNEL32.dll`、`ntdll.dll`、`api-ms-win-core-synch-l1-2-0.dll`，不含 `VCRUNTIME140*.dll`、`MSVCP140*.dll`、`api-ms-win-crt-*.dll`。
- 宿主机没有 `dumpbin` / `llvm-objdump`；实际使用 Python `pefile 2024.8.26` 读取 PE 导入表。
- [ ] 若仍出现上述 DLL：**不能写“静态 CRT”**。要么继续排查，要么在发布说明里写明需要 VC++ 运行库。

## 3. 打包

```powershell
$stage = 'target\package\stage'
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item target\x86_64-pc-windows-msvc\release\image-bench.exe $stage
Copy-Item LICENSE, README.md $stage

Compress-Archive -Path "$stage\*" `
  -DestinationPath target\package\image-bench-0.1.0-x86_64-pc-windows-msvc.zip -Force
Compress-Archive -Path skills\image-bench `
  -DestinationPath target\package\image-bench-skills-0.1.0.zip -Force
```

- [x] 只用 `target\package\`，不要从仓库根直接压缩（`/target` 已 gitignore）。
- [x] CLI 包内容平铺：`image-bench.exe`、`LICENSE`、`README.md`。
- [x] Skill 包根目录为 `image-bench\`（`SKILL.md`、`references\`、`examples\`）。若要走 Claude 的安装按钮，另存一份 `.skill` 扩展名——**该形式未验证，不要写成已可用**。
- [x] 解压到空目录核对结构与文件数，并在解压目录运行 `--version`。
- [x] 生成校验和（`target\package\SHA256SUMS.txt` 已生成，两个 ZIP 与 Release 资产一致）：

```powershell
Get-ChildItem target\package -File | ForEach-Object {
  $hash = (Get-FileHash -Algorithm SHA256 $_.FullName).Hash.ToLower()
  "$hash  $($_.Name)"
} | Set-Content target\package\SHA256SUMS.txt -Encoding ASCII
```

- [x] 在独立 Windows VM 中复核候选 ZIP 与 EXE 的 SHA-256 能对上。

## 4. 发布

- [x] `RELEASE_NOTES_v0.1.0.md` 已起草，包含下载资产、快速开始、格式、验证摘要、校验和与已知限制。
- [x] 仓库由 PRIVATE 转公开（不可逆）。2026-12-06 已完成；当前树已清洗本机用户路径；**git 历史仍含旧路径与 10 份内部交接文件，已明确接受**。
- [x] 公开后检查仓库 Settings：description / topics、Secret scanning 与 push protection。2026-12-06 已完成：description 与 7 个 topics 已设置，Secret scanning 与 push protection 已开启；workflow 不使用仓库 Secret，只用 `secrets.GITHUB_TOKEN`。
- [x] 注释 tag：`v0.1.0` 打在发布提交 `7fdd91c268e47ebb66d25defc163c3d6e474c9c5` 上，已推送。
- [x] GitHub Release [Image Bench 0.1.0](https://github.com/firehuzi/image-bench/releases/tag/v0.1.0) 已创建（2026-12-06 10:16 UTC+8，非 pre-release，已设为 latest）；正文包含一句话承诺、命令示例、格式矩阵、已知限制、验证摘要、`schema_version = 1` 与校验和。
- [x] 上传两个 zip 与 `SHA256SUMS.txt`；GitHub API 摘要与本地一致，公开下载复核的 CLI ZIP 哈希为 `f8dbc17c…5770cb`。
- [x] 宿主 `gh` 未登录时用网页发布；未把 token 写进脚本或仓库。
- [x] 已定：首个 `v0.1.0` 原计划先勾选 **pre-release**，直到无 VC++ 运行库的独立 Windows 冒烟通过。2026-12-06 该冒烟已通过，因此若发布前没有新阻塞，正式 Release 不勾 pre-release；如有新阻塞则先保留 pre-release 并写清原因。

## 5. 干净环境冒烟（发布前或发布后 24 小时内）

- [x] 环境盘点（2026-12-05）：当前宿主是 Windows 11 家庭版，没有 Windows Sandbox；没有 VirtualBox / VMware / QEMU 命令。WSL2 Ubuntu 和 Docker Linux 容器存在，但不能验证 Windows exe，不能算 Windows 干净环境。`windows-latest` CI runner 装有开发工具与 VC++ 运行库，也不能证明“无需 VC++ 运行库”。2026-12-06 已在宿主安装 VirtualBox 并建立独立 VM（见下条）。
- [x] 环境已就绪并执行（2026-12-06）：VirtualBox `7.2.22r175245`；VM `ImageBench-Win11Clean`（Windows 11 Enterprise Evaluation 26H2，build 26300；6 GiB 内存 / 8 vCPU / 64 GiB 动态磁盘；EFI、TPM 2.0、Secure Boot；干净快照 `clean-install`）。`payload.iso` 提供候选包、样例图与冒烟脚本，结果见 TESTING §5.2。
- [x] 在独立 Windows x64 VM 中执行本节。
- [x] 目标环境：VM 内 `cargo=False`、`rustc=False`、`cl=False`、`vcruntime140=False`、`msvcp140=False`、Visual Studio 目录不存在、Guest Additions 未安装。
- [x] 解压 zip，实际运行 `--version`、`--help`、`identify <sample>`、`meta <sample> --redact gps`、一个缺失输入错误（exit 2）。
- [x] 只读校验：命令前后对样例文件算 SHA-256，结果相同。
- [x] 记录：Windows 11 Enterprise Eval 26H2 build 26300；未安装 VC++ 运行库；无失败弹窗或错误码；脚本最终 `RESULT=PASS`。
- [ ] 失败则撤回 Release，或继续保留 pre-release，并记录原因。

## 6. 发布记录（执行后填；未执行不填“通过”）

| 项 | 值 |
| --- | --- |
| 发布日期 | 2026-12-06 10:16（UTC+8） |
| tag / commit | `v0.1.0` / `7fdd91c268e47ebb66d25defc163c3d6e474c9c5` |
| rustc | `rustc 1.100.1 (20ddd0171 2026-11-25)` |
| 构建命令 | `$env:RUSTFLAGS='-C target-feature=+crt-static'; cargo build --release --locked --target x86_64-pc-windows-msvc` |
| dumpbin 依赖（摘要） | `kernel32.dll`、`KERNEL32.dll`、`ntdll.dll`、`api-ms-win-core-synch-l1-2-0.dll`；无 VC Runtime / MSVCP / api-ms-win-crt |
| CLI zip SHA-256 | `f8dbc17c730d871abe2e8f77db5e9d83143e8a4a9a3cdfbca658493a6c5770cb`（462,721 B；2026-12-06 重建，仅包内 README 更新，exe 字节与冒烟版一致） |
| Skill zip SHA-256 | `57f5313ae445fee89ad9f8dab3d721cf31a7d6206efbd6255bb8d748faaf69b1` |
| CI run id | `47597155251`（2026-12-06；`rust` / `msrv` / `versions` 全绿） |
| 冒烟环境 | VirtualBox `7.2.22r175245` / Windows 11 Enterprise Eval 26H2 build 26300 / 无 Rust、VS、VC++ 运行库、Guest Additions |
| 结论 | 正式发布：Release `v0.1.0` 非 pre-release，已设为 latest；仓库已公开 |

## 7. 明确不做 / 不承诺

- 不解码像素、不写文件、不上传；发布物不改变这些边界。
- 0.1.0 只发 Windows x64 二进制。Linux 只在 CI 用源码测试，不发二进制。
- 文件符号链接与 UNC 本次为 SKIP，>260 为 RECORD；发布说明不得写成“已支持”。
- 短时 fuzz 与 20 万次属性测试不等于“证明不会 panic”。
- Skill 包不等于“已被真实 Agent 自动调用”；`verify-skill.ps1` 是脚本级验证。
