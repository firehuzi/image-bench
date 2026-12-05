# Image Bench 0.1.0 发布清单

**状态：** 草稿（2026-12-05），**未执行**。三项口径已定：发布态用 `released`；当前机器没有可用的 Windows 干净环境；首个 GitHub Release 先标 pre-release。本清单不把任何未实际执行的项写成通过。
**范围：** 首个发布，Windows x64（`x86_64-pc-windows-msvc`）；Skill 包随发布附带。
**依据：** `docs/SPEC_V0.1.md`（r3）、`TESTING.md`、`HANDOFF.md` 决策 1–22。

## 0. 发布前冻结

- [ ] 工作区干净，`main == origin/main`；记录 HEAD 与提交日期。
- [ ] CI 全绿（`ci` / `audit` / `fuzz`），记录 run id 与日期。
- [ ] 版本一致：`Cargo.toml [workspace.package]`、`tool.json`、`skills/image-bench/SKILL.md` 里出现的 `0.1.0` 一致；`node scripts/check-versions.mjs` 通过。
- [x] 已定：`tool.json` 的 `status` 在正式发布提交中从 `in-development` 改为 `released`。依据是同系列现有 `image-viewer/tool.json` 的取值，不新增 `release-candidate` 等未经定义的状态。
- [ ] 文档状态行与发布口径一致：`README.md` 的“状态”仍写 Phase 5 进行中，`HANDOFF.md` 仍写 Phase 6 未开始；发布时一并更新。
- [ ] `cargo test --workspace --locked`；`RUSTFLAGS="-D warnings" cargo test --workspace`。
- [ ] `cargo audit` 手动跑一次（每周 workflow 有约 7 天空窗），记录 0 vulnerabilities / 0 warnings。
- [ ] 性能实测：至少 1 万文件目录与接近 300 MiB 上限的行为（SPEC §13）。**未做则发布说明不得写性能。**
- [ ] 发布说明的能力边界先写好：真实语料只有 356 张 JPEG；PNG / GIF / WebP / TIFF 等只有合成夹具；ORF / RW2 无真机样本；文件符号链接与 UNC 本次为 SKIP。

## 1. 构建

- [ ] 记录工具链：`rustc -Vv`、`cargo -V`。
- [ ] 基线构建：`cargo build --release --locked`；`target\release\image-bench.exe --version` 输出 `image-bench 0.1.0`、退出码 0。
- [ ] 静态 CRT 构建：

```powershell
$env:RUSTFLAGS = '-C target-feature=+crt-static'
cargo build --release --locked --target x86_64-pc-windows-msvc
Remove-Item Env:RUSTFLAGS
```

产物在 `target\x86_64-pc-windows-msvc\release\image-bench.exe`。`RUSTFLAGS` 会改变指纹并重编依赖，构建后清掉，避免污染后续命令。

- [ ] 若在 proc-macro（`clap_derive` / `serde_derive`）上链接失败，记录原始错误再决定；不要靠改依赖或降版本绕过去。

## 2. 静态 CRT 验证（以实测为准）

```powershell
# Visual Studio 开发者命令提示符
dumpbin /dependents target\x86_64-pc-windows-msvc\release\image-bench.exe

# 没有 dumpbin 时
llvm-objdump -p target\x86_64-pc-windows-msvc\release\image-bench.exe | Select-String 'DLL Name'
```

- [ ] 判定：依赖列表不得出现 `VCRUNTIME140*.dll`、`MSVCP140*.dll`、`api-ms-win-crt-*.dll`。把实际列表贴进 §6。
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

- [ ] 只用 `target\package\`，不要从仓库根直接压缩（`/target` 已 gitignore）。
- [ ] CLI 包内容平铺：`image-bench.exe`、`LICENSE`、`README.md`。
- [ ] Skill 包根目录为 `image-bench\`（`SKILL.md`、`references\`、`examples\`）。若要走 Claude 的安装按钮，另存一份 `.skill` 扩展名——**该形式未验证，不要写成已可用**。
- [ ] 解压到空目录核对结构与文件数，并在解压目录运行 `--version`。
- [ ] 生成校验和：

```powershell
Get-ChildItem target\package -File | ForEach-Object {
  $hash = (Get-FileHash -Algorithm SHA256 $_.FullName).Hash.ToLower()
  "$hash  $($_.Name)"
} | Set-Content target\package\SHA256SUMS.txt -Encoding ASCII
```

- [ ] 在另一台机器或另一个目录复核 `SHA256SUMS.txt` 能对上。

## 4. 发布

- [ ] 注释 tag：`git tag -a v0.1.0 -m "Image Bench 0.1.0"`，`git push origin v0.1.0`。
- [ ] GitHub Release 标题 `Image Bench 0.1.0`；正文包含：一句话承诺、两条命令示例、格式矩阵、已知限制、验证摘要（测试数、Windows 路径 4 PASS / 2 SKIP / 2 RECORD / 0 FAIL、相关 CI run id）、`schema_version = 1`、校验和。
- [ ] 上传两个 zip 与 `SHA256SUMS.txt`。
- [ ] 宿主 `gh` 未登录时用网页发布；不要把 token 写进脚本或仓库。
- [x] 已定：首个 `v0.1.0` 先勾选 **pre-release**，原因是尚未在无 VC++ 运行库的独立 Windows 环境完成冒烟。干净环境通过后，在 GitHub Release 页面取消 pre-release；失败则继续保留并写清原因。

## 5. 干净环境冒烟（发布前或发布后 24 小时内）

- [x] 环境盘点（2026-12-05）：当前宿主是 Windows 11 家庭版，没有 Windows Sandbox；没有 VirtualBox / VMware / QEMU 命令。WSL2 Ubuntu 和 Docker Linux 容器存在，但不能验证 Windows exe，不能算 Windows 干净环境。`windows-latest` CI runner 装有开发工具与 VC++ 运行库，也不能证明“无需 VC++ 运行库”。
- [ ] 在另一台 Windows x64 物理机，或安装独立 VM 后执行本节；若两者暂时都没有，则先维持 pre-release，不把本项写成通过。
- [ ] 目标环境：**没有 Rust、没有 Visual Studio、没有 VC++ 运行库**的 Windows x64。Windows 11 家庭版没有 Windows Sandbox，改用 VM、另一台机器或全新系统；新建用户配置不能替代（VCRedist 是机器级）。
- [ ] 解压 zip，运行 `--version`、`--help`、`identify <sample>`、`meta <sample> --redact gps`、一个用法错误（期望 exit 2）。
- [ ] 只读校验：命令前后对样例文件算 SHA-256，必须相同。
- [ ] 记录：OS build、是否安装过 VC++ 运行库、失败时的弹窗或错误码。
- [ ] 失败则撤回 Release，或继续保留 pre-release，并记录原因。

## 6. 发布记录（执行后填；未执行不填“通过”）

| 项 | 值 |
| --- | --- |
| 发布日期 | |
| tag / commit | |
| rustc | |
| 构建命令 | |
| dumpbin 依赖（摘要） | |
| CLI zip SHA-256 | |
| Skill zip SHA-256 | |
| CI run id | |
| 冒烟环境 | |
| 结论 | |

## 7. 明确不做 / 不承诺

- 不解码像素、不写文件、不上传；发布物不改变这些边界。
- 0.1.0 只发 Windows x64 二进制。Linux 只在 CI 用源码测试，不发二进制。
- 文件符号链接与 UNC 本次为 SKIP，>260 为 RECORD；发布说明不得写成“已支持”。
- 短时 fuzz 与 20 万次属性测试不等于“证明不会 panic”。
- Skill 包不等于“已被真实 Agent 自动调用”；`verify-skill.ps1` 是脚本级验证。
