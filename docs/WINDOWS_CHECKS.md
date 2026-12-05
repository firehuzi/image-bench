# Windows 路径与权限实测清单

**状态：** 已由 `scripts/run-windows-checks.ps1` 于 2026-12-05 执行（4 PASS / 2 SKIP / 2 RECORD / 0 FAIL）；实际结果已回填 `TESTING.md` §5.1。文件符号链接与 UNC 因当前会话权限不足跳过，仍需在有权限环境补测。

## 前置

```powershell
cd D:\Projects\MicroToolsLab\image-bench
cargo build --workspace
powershell -NoProfile -File scripts\make-fixtures.ps1

$bench  = (Resolve-Path 'target\debug\image-bench.exe').Path
$root   = Join-Path $env:TEMP 'ib-win-checks'
$sample = (Resolve-Path 'target\fixtures\valid\sample.jpg').Path
New-Item -ItemType Directory -Force $root | Out-Null
```

约定：`& $bench ...` 默认输出 JSON；用 `| ConvertFrom-Json` 查看字段，`$LASTEXITCODE` 是退出码。所有测试文件放在 `$root` 下。示例使用 `target\debug`，如已构建 release 可换成 `target\release`。

**安全：** 只删链接本身。不要对 junction 用 `Remove-Item -Recurse`（PowerShell 5.1 会删进目标），用 `cmd /c rmdir <junction>`。

## 一键执行

下面的手工命令也可以交给 `scripts\run-windows-checks.ps1` 串起来跑。它会依次执行 §1–§5，记录 OS build、是否管理员、`LongPathsEnabled`、用户与 PowerShell 版本，把结果表写到 `target\windows-checks-result.md`。

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\run-windows-checks.ps1
```

判定列是 `PASS` / `FAIL` / `SKIP` / `RECORD`：`SKIP` 表示环境无法构造该用例（没有创建符号链接的权限、`New-SmbShare` 不可用、提升令牌仍能读取等），不算通过；`RECORD` 只用于 >260 的尽力而为结果。任一 `FAIL` 时脚本退出码为 1。

脚本已在 Windows 11 家庭版、非管理员、PowerShell 5.1 下实际执行。每次使用带时间戳的运行目录，并清理本次运行目录；旧运行目录不会被自动删除，避免误删历史 junction。脚本退出 0 不等于所有用例通过，必须看逐行 `PASS` / `SKIP` / `RECORD`。

## 1. 文件符号链接

```powershell
$link = Join-Path $root 'link.jpg'
New-Item -ItemType SymbolicLink -Path $link -Target $sample | Out-Null

$out = & $bench identify $link | ConvertFrom-Json
$LASTEXITCODE
$out.status; $out.data.count; $out.warnings.code; $out.errors.code
```

预期：exit 0；`status = success`；`data.count = 0`；`warnings.code` 含 `LINK_SKIPPED`；`errors` 为空；`data.inputs[0]` 是绝对路径、正斜杠。

创建文件符号链接需要开发者模式或管理员；失败就记“跳过（无法创建链接）”。

## 2. 目录 junction

```powershell
$target = Join-Path $root 'target-dir'
New-Item -ItemType Directory -Force $target | Out-Null
Copy-Item -LiteralPath $sample -Destination $target

$junction = Join-Path $root 'junction-dir'
New-Item -ItemType Junction -Path $junction -Target $target | Out-Null

# a) junction 直接作为输入
$out = & $bench identify $junction | ConvertFrom-Json
$LASTEXITCODE; $out.status; $out.data.count; $out.warnings.code

# b) 作为子目录被 --recursive 枚举
$out = & $bench identify $root --recursive | ConvertFrom-Json
$LASTEXITCODE
$out.data.items | ForEach-Object { $_.path }
$out.warnings.code
```

预期：两种方式都 exit 0。(a) `data.count = 0`，`LINK_SKIPPED` 指向 junction 本身；(b) 不进入 junction 目标，目标里的 `sample.jpg` 不计入，`$root` 里的其他真实文件照常计入，`LINK_SKIPPED` 指向 junction 路径。

junction 创建不要求管理员，但目标必须是绝对路径。

## 3. 长路径

先记录系统设置：

```powershell
Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\FileSystem' -Name LongPathsEnabled -ErrorAction SilentlyContinue
```

键不存在或值为 0 表示系统未启用长路径；记录下来，这会影响 3b 的预期。

### 3a. ≤ 260 字符（SPEC 承诺范围）

```powershell
$dir = $root
while ($dir.Length -lt 200) { $dir = Join-Path $dir ('s' * 24) }
New-Item -ItemType Directory -Force $dir | Out-Null
$file = Join-Path $dir 'sample.jpg'
Copy-Item -LiteralPath $sample -Destination $file
$file.Length

$out = & $bench identify $file | ConvertFrom-Json
$LASTEXITCODE; $out.data.items[0].detected_format; $out.data.items[0].path.Length
```

预期：路径长度 ≤260 时 exit 0、`detected_format = jpeg`；`path` 为绝对路径、正斜杠，长度与输入一致（`\` → `/` 不改变长度）。

### 3b. > 260 字符（尽力而为，不是承诺）

```powershell
$long = $dir
while ($long.Length -lt 280) { $long = Join-Path $long ('l' * 24) }
$longOs = '\\?\' + $long
New-Item -ItemType Directory -Force $longOs | Out-Null
[IO.File]::Copy($sample, (Join-Path $longOs 'sample.jpg'))
$long.Length

& $bench identify $long   | ConvertFrom-Json | Select-Object status
"exit=$LASTEXITCODE"
& $bench identify $longOs | ConvertFrom-Json | Select-Object status
"exit=$LASTEXITCODE"
```

预期：不 panic、不挂起。无 `\\?\` 前缀时可能是 exit 0（系统已启用长路径）或 exit 2 + `IO_ERROR`；带 `\\?\` 前缀时通常可读。记录实际结果，不把 >260 写成承诺。

若 `New-Item` / `Copy-Item` 在 `\\?\` 路径上失败，可改用 `[IO.Directory]::CreateDirectory` 或 `cmd /c mkdir`，并在记录里注明创建方式。

## 4. UNC

有管理员权限时创建临时共享；否则使用可访问的现有共享（例如管理员共享 `\\localhost\C$`）。

```powershell
if (Get-Command New-SmbShare -ErrorAction SilentlyContinue) {
    New-SmbShare -Name ibtest -Path $root -ReadAccess "$env:USERDOMAIN\$env:USERNAME"
    $unc = "\\$env:COMPUTERNAME\ibtest\sample.jpg"
} else {
    Write-Host 'SKIP: New-SmbShare 不可用（家庭版或无 SMB 服务），改用现有 UNC 或跳过'
}

if ($unc) {
    $out = & $bench identify $unc | ConvertFrom-Json
    $LASTEXITCODE; $out.data.items[0].detected_format; $out.data.items[0].path
    if (Get-Command Remove-SmbShare -ErrorAction SilentlyContinue) {
        Remove-SmbShare -Name ibtest -Confirm:$false -ErrorAction SilentlyContinue
    }
}
```

Windows 11 家庭版不支持创建 SMB 共享（`New-SmbShare` 不存在）；此时用可访问的现有 UNC，或记“跳过（无可用 UNC）”。

预期：exit 0、识别为 jpeg；`path` 用正斜杠并保留 UNC 双斜杠，形如 `//MACHINE/ibtest/sample.jpg`（显示层只替换分隔符）。

无共享权限时记“跳过（无可用 UNC）”。如果测试 `\\?\UNC\...` 形式，记录实际显示（可能为 `//?/UNC/...`）；该形式不作为承诺。

## 5. 无读取权限（与自动用例对照）

```powershell
$locked = Join-Path $root 'locked.jpg'
Copy-Item -LiteralPath $sample -Destination $locked
$me = "$env:USERDOMAIN\$env:USERNAME"
icacls $locked /deny "$($me):(R)"

$out = & $bench identify $locked | ConvertFrom-Json
$LASTEXITCODE; $out.status; $out.data; $out.errors.code; $out.warnings.code

icacls $locked /remove:d $me
```

预期：exit 2；`status = error`；`data = null`；`errors.code` 含 `PERMISSION_DENIED`；`warnings` 为空。

自动用例 `unreadable_input_reports_permission_denied_or_skips` 已于 2026-12-05 在 Windows 宿主实际命中该断言，没有走跳过分支。本节仍保留手工对照步骤，用于记录当前用户、ACL 变更和可见输出。

如果宿主以提升令牌运行且仍能读取文件，记录实际并注明——这正是自动用例走跳过分支的情形。

## 6. 清理

```powershell
Remove-Item -LiteralPath (Join-Path $root 'link.jpg') -Force -ErrorAction SilentlyContinue
cmd /c rmdir (Join-Path $root 'junction-dir')
Remove-Item -LiteralPath $root -Recurse -Force
```

先删链接，再递归删根；不要对 junction 直接使用 `-Recurse`。

## 7. 记录模板

| 用例 | OS build / 是否管理员 | exit | 关键字段 | 结论 |
| --- | --- | --- | --- | --- |
| 文件符号链接 | | | | |
| 目录 junction（直接输入） | | | | |
| 目录 junction（递归枚举） | | | | |
| 长路径 ≤260 | | | | |
| 长路径 >260（无前缀） | | | | |
| 长路径 >260（`\\?\`） | | | | |
| UNC | | | | |
| 无读取权限 | | | | |

2026-12-05 的脚本结果已写进 `TESTING.md` §5.1，并注明 Windows build、是否管理员与 `LongPathsEnabled`。文件符号链接和 UNC 仍保持 `SKIP`，不是通过；有权限环境复跑后只回填这两项。`scripts\run-windows-checks.ps1` 生成同形英文表到 `target/windows-checks-result.md`（gitignored）。
