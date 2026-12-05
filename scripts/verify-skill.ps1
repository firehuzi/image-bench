#requires -Version 5.1
<#
.SYNOPSIS
  按 Skill 文档实测 Image Bench 的五个工作流。

.DESCRIPTION
  以 skills/image-bench/SKILL.md 与其 examples/ 为断言来源：
  - 静态检查 SKILL.md 的 frontmatter 与它引用的文件
  - 先决检查 --version，并与 references/cli.md 记录的一致
  - 逐条执行 identify-batch / inspect-metadata / detect-mislabelled /
    audit-formats / audit-privacy 用到的命令，核对文档承诺的字段、
    状态、退出码与安全行为
  - 验证 GPS redact 后全输出无坐标、输出确定性、夹具只读
  - 可选地用 python + jsonschema 校验本次输出

  需要先运行 scripts/make-fixtures.ps1，并构建 CLI（cargo build）。

.PARAMETER FixturesDir
  夹具目录。默认 <仓库根>/target/fixtures。

.PARAMETER Cli
  image-bench 可执行文件。默认优先 target/release，其次 target/debug。

.PARAMETER SkipSchema
  跳过 JSON Schema 校验（宿主机没有 python + jsonschema 时）。

.PARAMETER KeepOutput
  保留本次运行生成的 JSON 与日志。
#>
[CmdletBinding()]
param(
    [string]$FixturesDir,
    [string]$Cli,
    [switch]$SkipSchema,
    [switch]$KeepOutput
)

$ErrorActionPreference = 'Continue'

$repoRoot = Split-Path -Parent $PSScriptRoot
if (-not $FixturesDir) {
    $FixturesDir = [System.IO.Path]::Combine($repoRoot, 'target', 'fixtures')
}
$FixturesDir = [System.IO.Path]::GetFullPath($FixturesDir)

if (-not (Test-Path -LiteralPath $FixturesDir)) {
    throw "夹具目录不存在：$FixturesDir。先运行 scripts/make-fixtures.ps1。"
}

if (-not $Cli) {
    $candidates = @(
        [System.IO.Path]::Combine($repoRoot, 'target', 'release', 'image-bench.exe'),
        [System.IO.Path]::Combine($repoRoot, 'target', 'debug', 'image-bench.exe')
    )
    foreach ($candidate in $candidates) {
        if (Test-Path -LiteralPath $candidate) { $Cli = $candidate; break }
    }
}
if (-not $Cli -or -not (Test-Path -LiteralPath $Cli)) {
    throw "找不到 image-bench 可执行文件。先运行 cargo build --workspace，或用 -Cli 指定路径。"
}
$Cli = [System.IO.Path]::GetFullPath($Cli)

$workDir = [System.IO.Path]::Combine($env:TEMP, ('image-bench-skill-' + $PID))
if (Test-Path -LiteralPath $workDir) { Remove-Item -LiteralPath $workDir -Recurse -Force }
New-Item -ItemType Directory -Path $workDir -Force | Out-Null

$script:checks = 0
$script:failures = 0
$script:skips = 0

function Check([bool]$Condition, [string]$Message) {
    $script:checks++
    if ($Condition) {
        Write-Host ("ok   " + $Message)
    }
    else {
        $script:failures++
        Write-Host ("FAIL " + $Message) -ForegroundColor Red
    }
}

function Check-Equal($Actual, $Expected, [string]$Message) {
    $ok = $false
    if ($null -eq $Actual -and $null -eq $Expected) { $ok = $true }
    elseif ($null -ne $Actual -and $null -ne $Expected) {
        $ok = ($Actual.ToString() -eq $Expected.ToString())
    }
    Check $ok ($Message + " (expected '$Expected', got '$Actual')")
}

function Quote-Argument([string]$Value) {
    if ($Value -match '^[A-Za-z0-9_./:\\-]+$') { return $Value }
    return '"' + $Value.Replace('"', '\"') + '"'
}

function Invoke-Cli {
    param([string[]]$Arguments)

    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = $Cli
    $psi.UseShellExecute = $false
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $quoted = @()
    foreach ($argument in $Arguments) { $quoted += (Quote-Argument $argument) }
    $psi.Arguments = ($quoted -join ' ')

    $process = New-Object System.Diagnostics.Process
    $process.StartInfo = $psi
    [void]$process.Start()

    $stdoutStream = New-Object System.IO.MemoryStream
    $stderrStream = New-Object System.IO.MemoryStream
    $stdoutTask = $process.StandardOutput.BaseStream.CopyToAsync($stdoutStream)
    $stderrTask = $process.StandardError.BaseStream.CopyToAsync($stderrStream)
    $process.WaitForExit()
    [void]$stdoutTask.Wait(5000)
    [void]$stderrTask.Wait(5000)

    $utf8 = New-Object System.Text.UTF8Encoding($false)
    return @{
        Exit = $process.ExitCode
        Stdout = $utf8.GetString($stdoutStream.ToArray())
        Stderr = $utf8.GetString($stderrStream.ToArray())
    }
}

function Invoke-Json {
    param([string[]]$Arguments)
    $run = Invoke-Cli $Arguments
    $json = $null
    $text = $run.Stdout.Trim()
    if ($text.Length -gt 0) {
        try { $json = $text | ConvertFrom-Json } catch { $json = $null }
    }
    return @{ Exit = $run.Exit; Stdout = $run.Stdout; Stderr = $run.Stderr; Json = $json }
}

function Has-Key($Object, [string]$Name) {
    if ($null -eq $Object) { return $false }
    return ($Object.PSObject.Properties.Name -contains $Name)
}

function Get-ItemByLeaf($Result, [string]$Leaf) {
    if ($null -eq $Result.Json -or $null -eq $Result.Json.data) { return $null }
    return $Result.Json.data.items | Where-Object { (Split-Path -Leaf $_.path) -eq $Leaf } | Select-Object -First 1
}

function Get-Codes($List) {
    if ($null -eq $List) { return @() }
    return @($List | ForEach-Object { $_.code })
}

function Get-Leaves($Result) {
    if ($null -eq $Result.Json -or $null -eq $Result.Json.data) { return @() }
    return @($Result.Json.data.items | ForEach-Object { Split-Path -Leaf $_.path } | Sort-Object)
}

function Nearly([double]$A, [double]$B, [double]$Tolerance) {
    return [Math]::Abs($A - $B) -le $Tolerance
}

function Get-Snapshot([string]$Directory) {
    $snapshot = @{}
    foreach ($file in Get-ChildItem -LiteralPath $Directory -Recurse -File) {
        $relative = $file.FullName.Substring($Directory.Length + 1).Replace('\', '/')
        $snapshot[$relative] = @{
            Bytes = $file.Length
            Hash = (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
            Mtime = $file.LastWriteTimeUtc.ToString('yyyy-MM-ddTHH:mm:ssZ',
                [System.Globalization.CultureInfo]::InvariantCulture)
        }
    }
    return $snapshot
}

# ---------- 只读基线 ----------

$before = Get-Snapshot $FixturesDir

# ---------- 静态检查：SKILL.md 与它引用的文件 ----------

Write-Host "[skill-static]"
$skillDir = [System.IO.Path]::Combine($repoRoot, 'skills', 'image-bench')
$skillPath = [System.IO.Path]::Combine($skillDir, 'SKILL.md')
Check (Test-Path -LiteralPath $skillPath) 'SKILL.md 存在'

$skillText = ''
if (Test-Path -LiteralPath $skillPath) {
    $skillText = Get-Content -LiteralPath $skillPath -Raw -Encoding UTF8
}
Check ($skillText -match '(?m)^---\s*$') 'SKILL.md 有 frontmatter'
Check ($skillText -match '(?m)^name:\s*image-bench\s*$') 'frontmatter name 是 image-bench'
Check ($skillText -match '(?m)^description:\s*\S') 'frontmatter description 非空'
Check ($skillText -match 'read-only|只读') 'SKILL.md 写明只读'

foreach ($relative in @('references/cli.md', 'references/json-schema.md', 'references/security.md',
        'examples/identify-batch.md', 'examples/inspect-metadata.md', 'examples/detect-mislabelled.md',
        'examples/audit-formats.md', 'examples/audit-privacy.md')) {
    $full = [System.IO.Path]::Combine($skillDir, $relative)
    Check (Test-Path -LiteralPath $full) ("引用的文件存在：" + $relative)
}
foreach ($example in @('identify-batch', 'inspect-metadata', 'detect-mislabelled', 'audit-formats', 'audit-privacy')) {
    Check ($skillText -match [regex]::Escape("examples/$example.md")) ("工作流索引包含：" + $example)
}

# ---------- 先决检查：--version / --help ----------

Write-Host "`n[precondition]"
$version = Invoke-Cli @('--version')
Check-Equal $version.Exit 0 '--version 退出码 0'
Check-Equal $version.Stdout.Trim() 'image-bench 0.1.0' '--version 输出'
$versionInDoc = [regex]::Match($skillText, 'image-bench \d+\.\d+\.\d+')
Check ($versionInDoc.Success) 'SKILL.md 写出版本号'
if ($versionInDoc.Success) {
    Check-Equal $version.Stdout.Trim() $versionInDoc.Value 'SKILL.md 版本与 CLI 一致'
}

$help = Invoke-Cli @('--help')
Check-Equal $help.Exit 0 '--help 退出码 0'
Check ($help.Stdout.Length -gt 0) '--help 输出非空'
Check ($help.Stdout -notmatch '^\s*\{') '--help 输出不是 JSON'

# ---------- 工作流：identify-batch ----------

Write-Host "`n[workflow: identify-batch]"
$all = Invoke-Json @('identify', $FixturesDir, '--recursive', '--max-depth', '16')
Check-Equal $all.Exit 3 'identify 全量退出码 3（partial）'
Check-Equal $all.Json.schema_version 1 'schema_version 为 1'
Check-Equal $all.Json.status 'partial' 'identify 全量 status partial'
Check-Equal $all.Json.data.recursive $true 'identify 全量 recursive'
Check-Equal $all.Json.data.truncated $false 'identify 全量 truncated false'
Check-Equal $all.Json.data.count 52 'identify 全量 count 52'
Check ((Get-Codes $all.Json.errors) -contains 'DECODE_FAILED') 'identify 全量记 DECODE_FAILED'

$items = @($all.Json.data.items)
$readFields = @('detected_format', 'confidence', 'damaged', 'consistent', 'extension_matches', 'is_image', 'path')
$missingFields = @($items | Where-Object {
        $item = $_
        @($readFields | Where-Object { -not (Has-Key $item $_) }).Count -gt 0
    })
Check-Equal $missingFields.Count 0 '每个 item 都有工作流读取的字段'

$formatExpect = @{
    png = 22; jpeg = 6; gif = 3; tiff = 3; webp = 3; avif = 2
    bmp = 1; cr2 = 1; heic = 1; ico = 1; orf = 1; psd = 1; raf = 1; rw2 = 1; svg = 1
}
foreach ($format in $formatExpect.Keys | Sort-Object) {
    $count = @($items | Where-Object { $_.detected_format -eq $format }).Count
    Check-Equal $count $formatExpect[$format] ("格式计数：" + $format)
}
Check-Equal (@($items | Where-Object { $null -eq $_.detected_format }).Count) 4 '未知格式 4 个'
Check-Equal (@($items | Where-Object { $_.is_image -ne $true }).Count) 4 'is_image=false 4 个'

$damagedLeaves = @($items | Where-Object { $_.damaged } | ForEach-Object { Split-Path -Leaf $_.path } | Sort-Object)
Check-Equal ($damagedLeaves -join ',') 'gif_truncated.gif,png_bad_ihdr_length.png,png_signature_only.png' 'damaged 列表'
Check-Equal (@($items | Where-Object { $_.consistent -ne $true }).Count) 0 'consistent=false 0 个'

$heuristic = @($items | Where-Object { $_.confidence -eq 'heuristic' })
Check-Equal $heuristic.Count 1 'heuristic 只有 1 个'
if ($heuristic.Count -eq 1) { Check-Equal $heuristic[0].detected_format 'svg' 'heuristic 项是 svg' }

$normRoot = $FixturesDir.Replace('\', '/')
Check-Equal $all.Json.data.inputs[0] $normRoot 'data.inputs 为绝对正斜杠路径'
$badPaths = @($items | Where-Object {
        $p = [string]$_.path
        ($p -notmatch '^(?:[A-Za-z]:/|/)') -or ($p -match '\\')
    })
Check-Equal $badPaths.Count 0 'item.path 绝对且为正斜杠'

# ---------- 工作流：inspect-metadata ----------

Write-Host "`n[workflow: inspect-metadata]"
$jpegPath = [System.IO.Path]::Combine($FixturesDir, 'meta', 'jpeg_exif_gps.jpg')
$red = Invoke-Json @('meta', $jpegPath, '--redact', 'gps')
Check-Equal $red.Exit 0 'meta JPEG --redact gps 退出码 0'
$redItem = $red.Json.data.items[0]
Check-Equal $redItem.metadata.supported $true 'JPEG metadata 支持'
Check-Equal $redItem.format 'jpeg' 'JPEG format'
Check-Equal $redItem.mime 'image/jpeg' 'JPEG mime'
Check-Equal $redItem.width 2 'JPEG 宽'
Check-Equal $redItem.height 1 'JPEG 高'
Check-Equal $redItem.bit_depth 8 'JPEG bit_depth'
Check-Equal $redItem.bit_depth_basis 'per_channel' 'JPEG bit_depth_basis'
Check-Equal $redItem.has_alpha $false 'JPEG has_alpha'
Check-Equal $redItem.animated $false 'JPEG animated'
Check-Equal $redItem.frame_count 1 'JPEG frame_count'
Check-Equal $redItem.metadata.exif.state 'parsed' 'JPEG exif parsed'
Check-Equal $redItem.metadata.exif.camera.make 'Canon' 'JPEG make'
Check-Equal $redItem.metadata.exif.camera.model 'EOS R6' 'JPEG model'
Check-Equal $redItem.metadata.exif.camera.lens 'RF24-70mm F2.8 L IS USM' 'JPEG lens'
Check ($red.Stdout -match '"captured_at":"\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}"') 'captured_at 无时区格式'
Check-Equal $redItem.metadata.exif.orientation 6 'JPEG orientation'
Check-Equal $redItem.metadata.exif.exposure.time '1/125' 'JPEG exposure time'
Check (Nearly $redItem.metadata.exif.exposure.f_number 2.8 1e-9) 'JPEG f_number'
Check-Equal $redItem.metadata.exif.exposure.iso 100 'JPEG iso'
Check (Nearly $redItem.metadata.exif.exposure.focal_length_mm 35.0 1e-9) 'JPEG focal length'
Check-Equal $redItem.metadata.exif.software 'Firmware 1.0' 'JPEG software'
Check-Equal (($redItem.metadata.exif.pixel_dimensions -join 'x')) '4032x3024' 'JPEG pixel_dimensions'
Check-Equal $redItem.metadata.exif.color_space 'sRGB' 'JPEG color_space'
Check-Equal $redItem.metadata.gps.state 'redacted' 'JPEG GPS redacted'
Check (-not (Has-Key $redItem.metadata.gps 'latitude')) 'redacted 无 latitude 键'
Check (-not (Has-Key $redItem.metadata.gps 'longitude')) 'redacted 无 longitude 键'
Check (-not (Has-Key $redItem.metadata.gps 'altitude_m')) 'redacted 无 altitude_m 键'
Check ($red.Stdout -notmatch 'latitude|longitude|altitude_m|31\.2304|121\.4737') 'redact 后 stdout 无坐标'

$rawGps = Invoke-Json @('meta', $jpegPath)
Check-Equal $rawGps.Exit 0 '单文件不带 redact 退出码 0'
Check-Equal $rawGps.Json.data.items[0].metadata.gps.state 'parsed' '单文件 GPS parsed'
Check (Nearly $rawGps.Json.data.items[0].metadata.gps.latitude 31.2304 1e-4) '单文件 latitude'
Check (Nearly $rawGps.Json.data.items[0].metadata.gps.longitude 121.4737 1e-4) '单文件 longitude'

$noExif = Invoke-Json @('meta', ([System.IO.Path]::Combine($FixturesDir, 'meta', 'jpeg_no_exif.jpg')))
$noExifItem = $noExif.Json.data.items[0]
Check-Equal $noExifItem.metadata.exif.state 'absent' '无 EXIF -> absent'
Check (-not (Has-Key $noExifItem.metadata.exif 'camera')) '无 EXIF 时省略 camera'
Check (-not (Has-Key $noExifItem.metadata.exif 'captured_at')) '无 EXIF 时省略 captured_at'

# ---------- 工作流：detect-mislabelled ----------

Write-Host "`n[workflow: detect-mislabelled]"
$spoofed = Invoke-Json @('identify', ([System.IO.Path]::Combine($FixturesDir, 'spoofed')), '--recursive')
Check-Equal $spoofed.Exit 0 'identify spoofed 退出码 0'
$falseItems = @($spoofed.Json.data.items | Where-Object { $_.extension_matches -eq $false })
Check-Equal $falseItems.Count 4 'extension_matches=false 4 个'
$falseLeaves = @($falseItems | ForEach-Object { Split-Path -Leaf $_.path } | Sort-Object)
Check-Equal ($falseLeaves -join ',') 'double_ext.png.jpg,jpeg_as_png.png,png_as_jpg.jpg,webp_as_gif.gif' '扩展名不符集合'
Check-Equal (@($falseItems | Where-Object { $_.damaged }).Count) 0 '扩展名不符不等于损坏'

$upper = Get-ItemByLeaf $spoofed 'uppercase.JPG'
Check ($null -ne $upper) 'uppercase.JPG 出现在输出'
if ($null -ne $upper) {
    Check-Equal $upper.declared_extension 'jpg' '大写扩展名按小写比较'
    Check-Equal $upper.extension_matches $true '大写扩展名不误报'
}
$noExt = Get-ItemByLeaf $spoofed 'no_extension'
Check ($null -ne $noExt) 'no_extension 出现在输出'
if ($null -ne $noExt) { Check-Equal $noExt.extension_matches $null '无扩展名 -> null' }
$doubleExt = Get-ItemByLeaf $spoofed 'double_ext.png.jpg'
Check ($null -ne $doubleExt) 'double_ext.png.jpg 出现在输出'
if ($null -ne $doubleExt) { Check-Equal $doubleExt.declared_extension 'jpg' '多段文件名取最后一段扩展名' }

# ---------- 工作流：audit-formats ----------

Write-Host "`n[workflow: audit-formats]"
$damagedDir = [System.IO.Path]::Combine($FixturesDir, 'damaged')
$prefix = Invoke-Json @('identify', ([System.IO.Path]::Combine($damagedDir, 'png_truncated_prefix.png')))
Check-Equal $prefix.Exit 2 '截断前缀退出码 2'
Check-Equal $prefix.Json.status 'error' '截断前缀 status error'
Check ($null -eq $prefix.Json.data) '截断前缀 data null'
Check ((Get-Codes $prefix.Json.errors) -contains 'DECODE_FAILED') '截断前缀 DECODE_FAILED'

$empty = Invoke-Json @('identify', ([System.IO.Path]::Combine($damagedDir, 'empty.bin')))
Check-Equal $empty.Exit 0 '空文件退出码 0'
Check-Equal $empty.Json.data.items[0].detected_format $null '空文件格式 null'
Check-Equal $empty.Json.data.items[0].confidence 'none' '空文件 confidence none'
Check-Equal $empty.Json.data.items[0].is_image $false '空文件 is_image false'

$signature = Invoke-Json @('identify', ([System.IO.Path]::Combine($damagedDir, 'png_signature_only.png')))
Check-Equal $signature.Exit 0 '仅签名退出码 0'
Check-Equal $signature.Json.data.items[0].detected_format 'png' '仅签名仍识别 png'
Check-Equal $signature.Json.data.items[0].damaged $true '仅签名 damaged'
Check ($null -eq $signature.Json.data.items[0].width) '仅签名 width null'
Check ((Get-Codes $signature.Json.warnings) -contains 'HEADER_PARSE_FAILED') '仅签名 HEADER_PARSE_FAILED'

$bmp = Invoke-Json @('meta', ([System.IO.Path]::Combine($FixturesDir, 'valid', 'sample.bmp')))
Check-Equal $bmp.Exit 0 'BMP meta 退出码 0'
Check-Equal $bmp.Json.data.items[0].metadata.supported $false 'BMP metadata 不支持'
Check-Equal $bmp.Json.data.items[0].metadata.reason 'format_metadata_not_implemented' 'BMP reason'
Check-Equal $bmp.Json.data.items[0].damaged $false 'BMP 头部未损坏'

$corruptMeta = Invoke-Json @('meta', ([System.IO.Path]::Combine($FixturesDir, 'meta', 'jpeg_corrupt_exif.jpg')))
Check-Equal $corruptMeta.Exit 0 '损坏 EXIF meta 退出码 0'
Check-Equal $corruptMeta.Json.data.items[0].metadata.exif.state 'corrupt' '损坏 EXIF state corrupt'
Check-Equal $corruptMeta.Json.data.items[0].damaged $false '损坏 EXIF 不影响容器'
Check ((Get-Codes $corruptMeta.Json.warnings) -contains 'METADATA_PARSE_FAILED') '损坏 EXIF 记警告'

$okMeta = Invoke-Json @('meta', ([System.IO.Path]::Combine($FixturesDir, 'valid', 'sample.png')))
Check-Equal $okMeta.Exit 0 '正常 PNG meta 退出码 0'
Check-Equal $okMeta.Json.data.items[0].damaged $false '正常 PNG damaged false'
Check-Equal $okMeta.Json.data.items[0].metadata.supported $true '正常 PNG metadata 支持'
Check-Equal $okMeta.Json.data.items[0].metadata.exif.state 'absent' '正常 PNG exif absent'

$verbose = Invoke-Cli @('identify', ([System.IO.Path]::Combine($FixturesDir, 'valid', 'sample.png')), '--verbose')
Check-Equal $verbose.Exit 0 '--verbose 退出码 0'
$verboseJson = $null
try { $verboseJson = $verbose.Stdout.Trim() | ConvertFrom-Json } catch { $verboseJson = $null }
Check ($null -ne $verboseJson) '--verbose 时 stdout 仍是纯 JSON'
Check ($verbose.Stderr -match 'read \d+ bytes') '--verbose 把读取字节写 stderr'

# ---------- 工作流：audit-privacy ----------

Write-Host "`n[workflow: audit-privacy]"
$privacy = Invoke-Json @('meta', $FixturesDir, '--recursive', '--max-depth', '16', '--redact', 'gps')
Check-Equal $privacy.Exit 3 '批量 meta --redact gps 退出码 3（partial）'
Check-Equal $privacy.Json.status 'partial' '批量 meta status partial'
Check-Equal $privacy.Json.data.count 52 '批量 meta count 52'
Check ($privacy.Stdout -notmatch '"latitude"|"longitude"|"altitude_m"') '批量输出无坐标键'
Check ($privacy.Stdout -notmatch '31\.2304|121\.4737|12\.3') '批量输出无坐标值'

$metaItems = @($privacy.Json.data.items)
$supported = @($metaItems | Where-Object { $_.metadata.supported -eq $true })
$unsupported = @($metaItems | Where-Object { $_.metadata.supported -eq $false })
Check-Equal $supported.Count 37 '支持元数据的项 37 个'
Check-Equal $unsupported.Count 15 '不支持元数据的项 15 个'

$gpsRedacted = @($supported | Where-Object { $_.metadata.gps.state -eq 'redacted' })
$gpsAbsent = @($supported | Where-Object { $_.metadata.gps.state -eq 'absent' })
Check-Equal $gpsRedacted.Count 4 'GPS redacted 4 个'
Check-Equal $gpsAbsent.Count 33 'GPS absent 33 个'
Check-Equal (@($supported | Where-Object { $_.metadata.gps.state -eq 'parsed' }).Count) 0 '批量输出没有 parsed GPS'
$leaked = @($gpsRedacted | Where-Object {
        (Has-Key $_.metadata.gps 'latitude') -or (Has-Key $_.metadata.gps 'longitude') -or (Has-Key $_.metadata.gps 'altitude_m')
    })
Check-Equal $leaked.Count 0 'redacted 段只剩 state'

Check-Equal (@($supported | Where-Object { (Has-Key $_.metadata.exif 'camera') }).Count) 4 '含设备信息的项 4 个'
Check-Equal (@($supported | Where-Object { (Has-Key $_.metadata.exif 'captured_at') }).Count) 4 '含拍摄时间的项 4 个'
Check-Equal (@($supported | Where-Object { (Has-Key $_.metadata.exif 'software') }).Count) 4 '含软件字段的项 4 个'
Check-Equal (@($supported | Where-Object { (Has-Key $_.metadata.text 'entries') -and $_.metadata.text.entries }).Count) 2 '含文本条目的项 2 个'
Check-Equal (@($supported | Where-Object { $_.metadata.icc.state -eq 'present' }).Count) 1 'ICC present 1 个'
foreach ($leaf in @('sample.bmp', 'sample.svg', 'sample.raf')) {
    $item = Get-ItemByLeaf $privacy $leaf
    Check ($null -ne $item -and $item.metadata.supported -eq $false) "$leaf 不参与元数据判断"
}

# ---------- 遍历、确定性与流 ----------

Write-Host "`n[scan-and-stream]"
$flat = Invoke-Json @('identify', $FixturesDir)
Check-Equal $flat.Exit 0 '默认不递归退出码 0'
Check-Equal $flat.Json.data.recursive $false '默认不递归'
Check-Equal $flat.Json.data.truncated $false '默认不递归 truncated false'
Check-Equal $flat.Json.data.count 1 '默认不递归只取第一层'
Check-Equal ((Get-Leaves $flat) -join ',') 'manifest.tsv' '默认不递归只看到 manifest.tsv'

$limited = Invoke-Json @('identify', $FixturesDir, '--recursive', '--max-files', '5', '--max-depth', '16')
Check-Equal $limited.Exit 0 'max-files 退出码 0'
Check-Equal $limited.Json.data.truncated $true 'max-files truncated'
Check-Equal $limited.Json.data.count 5 'max-files count 5'
$truncWarnings = @($limited.Json.warnings | Where-Object { $_.code -eq 'SCAN_TRUNCATED' })
Check-Equal $truncWarnings.Count 1 'max-files 只记一个 SCAN_TRUNCATED'
Check (-not (Has-Key $truncWarnings[0] 'path')) 'max-files 警告不带 path'

$d1 = Invoke-Cli @('meta', $FixturesDir, '--recursive', '--max-depth', '16', '--redact', 'gps')
$d2 = Invoke-Cli @('meta', $FixturesDir, '--recursive', '--max-depth', '16', '--redact', 'gps')
Check ($d1.Stdout -ceq $d2.Stdout) '两次 meta 输出逐字节相等'

$quiet = Invoke-Json @('identify', ([System.IO.Path]::Combine($damagedDir, 'png_signature_only.png')), '--quiet')
Check-Equal $quiet.Exit 0 '--quiet 退出码 0'
Check-Equal $quiet.Stderr '' '--quiet 时 stderr 为空'
Check (($null -ne $quiet.Json) -and ((Get-Codes $quiet.Json.warnings) -contains 'HEADER_PARSE_FAILED')) '--quiet 不改变 JSON 警告'

$table = Invoke-Cli @('meta', $jpegPath, '--redact', 'gps', '--format', 'table')
Check-Equal $table.Exit 0 'meta table 退出码 0'
Check ($table.Stdout -match 'redacted') 'table 显示 redacted'
Check ($table.Stdout -notmatch '31\.2304|121\.4737') 'table 无坐标'

$tableError = Invoke-Cli @('identify', ([System.IO.Path]::Combine($FixturesDir, 'nope.png')), '--format', 'table')
Check-Equal $tableError.Exit 2 'table 参数/文件错误退出码 2'
Check-Equal $tableError.Stdout.Trim() '' 'table 错误时 stdout 为空'
Check ($tableError.Stderr.Length -gt 0) 'table 错误写 stderr'

# ---------- schema ----------

Write-Host "`n[schema]"
if ($SkipSchema) {
    $script:skips++
    Write-Host 'SKIP schema 校验（-SkipSchema）'
}
else {
    $python = $null
    foreach ($name in @('py', 'python', 'python3')) {
        $command = Get-Command $name -ErrorAction SilentlyContinue
        if ($null -eq $command) { continue }
        $source = $command.Source
        if (-not $source) { continue }
        if ($source -match '\\WindowsApps\\') { continue }
        $null = & $source -c 'from jsonschema import Draft202012Validator' 2>$null
        if ($LASTEXITCODE -eq 0) { $python = $source; break }
    }

    if ($null -eq $python) {
        $script:skips++
        Write-Host 'SKIP schema 校验：未找到带 jsonschema>=4 的 python（pip install "jsonschema>=4"）'
    }
    else {
        $identifyPath = [System.IO.Path]::Combine($workDir, 'identify-all.json')
        $metaPath = [System.IO.Path]::Combine($workDir, 'meta-all.json')
        [System.IO.File]::WriteAllText($identifyPath, $all.Stdout, (New-Object System.Text.UTF8Encoding($false)))
        [System.IO.File]::WriteAllText($metaPath, $privacy.Stdout, (New-Object System.Text.UTF8Encoding($false)))

        $validatorPath = [System.IO.Path]::Combine($workDir, 'validate_schema.py')
        $validator = @'
import json
import sys

from jsonschema import Draft202012Validator


def load(path):
    with open(path, encoding="utf-8") as handle:
        return json.load(handle)


def main():
    envelope_schema = load(sys.argv[1])
    data_schema = load(sys.argv[2])
    document = load(sys.argv[3])
    Draft202012Validator(envelope_schema).validate(document)
    if document.get("data") is not None:
        Draft202012Validator(data_schema).validate(document["data"])


if __name__ == "__main__":
    main()
'@
        [System.IO.File]::WriteAllText($validatorPath, $validator, (New-Object System.Text.UTF8Encoding($false)))

        $envelopeSchema = [System.IO.Path]::Combine($repoRoot, 'schema', 'envelope-v1.json')
        $identifySchema = [System.IO.Path]::Combine($repoRoot, 'schema', 'identify-v1.json')
        $metaSchema = [System.IO.Path]::Combine($repoRoot, 'schema', 'meta-v1.json')

        $identifyOut = & $python $validatorPath $envelopeSchema $identifySchema $identifyPath 2>&1
        Check-Equal $LASTEXITCODE 0 'Skill 的 identify 输出通过 schema'
        if ($LASTEXITCODE -ne 0) { Write-Host ($identifyOut | Out-String) }

        $metaOut = & $python $validatorPath $envelopeSchema $metaSchema $metaPath 2>&1
        Check-Equal $LASTEXITCODE 0 'Skill 的 meta 输出通过 schema'
        if ($LASTEXITCODE -ne 0) { Write-Host ($metaOut | Out-String) }
    }
}

# ---------- 只读证明 ----------

Write-Host "`n[read-only]"
$after = Get-Snapshot $FixturesDir
Check ($after.Count -eq $before.Count) '夹具文件数量不变'
$changed = @()
foreach ($relative in $before.Keys) {
    if (-not $after.ContainsKey($relative)) { $changed += $relative; continue }
    if ($before[$relative].Hash -ne $after[$relative].Hash) { $changed += $relative; continue }
    if ([string]$before[$relative].Bytes -ne [string]$after[$relative].Bytes) { $changed += $relative; continue }
    if ($before[$relative].Mtime -ne $after[$relative].Mtime) { $changed += $relative }
}
Check ($changed.Count -eq 0) ('夹具 SHA-256 / 大小 / mtime 未变（变更 ' + $changed.Count + ' 个）')
if ($changed.Count -gt 0) { $changed | ForEach-Object { Write-Host ('  changed: ' + $_) } }

# ---------- 汇总 ----------

Write-Host ''
Write-Host ("Checks: {0}  Failures: {1}  Skips: {2}" -f $script:checks, $script:failures, $script:skips)
if ($KeepOutput) {
    Write-Host ("Output kept: " + $workDir)
}
else {
    Remove-Item -LiteralPath $workDir -Recurse -Force
}

if ($script:failures -gt 0) { exit 1 }
exit 0
