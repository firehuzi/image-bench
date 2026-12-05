#requires -Version 5.1
<#
.SYNOPSIS
  校验 Image Bench 夹具的 CLI 行为与输出 schema。

.DESCRIPTION
  读取 target/fixtures/manifest.tsv，对夹具运行 identify / meta，按 SPEC §8.2、
  §9.3 与 §13.3 断言关键行为；可选地用 python + jsonschema 校验 envelope 与
  item schema；最后重算夹具的 SHA-256 与 mtime，证明校验过程只读。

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

$workDir = [System.IO.Path]::Combine($env:TEMP, ('image-bench-verify-' + $PID))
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

function Get-ItemByLeaf($Result, [string]$Leaf) {
    if ($null -eq $Result.Json -or $null -eq $Result.Json.data) { return $null }
    return $Result.Json.data.items | Where-Object { (Split-Path -Leaf $_.path) -eq $Leaf } | Select-Object -First 1
}

function Get-Codes($List) {
    if ($null -eq $List) { return @() }
    return @($List | ForEach-Object { $_.code })
}

function Nearly([double]$A, [double]$B, [double]$Tolerance) {
    return [Math]::Abs($A - $B) -le $Tolerance
}

function Get-Manifest([string]$Directory) {
    $path = [System.IO.Path]::Combine($Directory, 'manifest.tsv')
    if (-not (Test-Path -LiteralPath $path)) { return $null }
    $map = @{}
    foreach ($line in Get-Content -LiteralPath $path -Encoding UTF8) {
        if ($line.StartsWith('#')) { continue }
        $parts = $line -split "`t"
        if ($parts.Count -ge 4) { $map[$parts[0]] = @{ Bytes = $parts[1]; Hash = $parts[2]; Mtime = $parts[3] } }
    }
    return $map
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

$manifest = Get-Manifest $FixturesDir
Check ($null -ne $manifest) 'manifest.tsv 存在'
$before = Get-Snapshot $FixturesDir

# ---------- valid ----------

Write-Host "`n[valid]"
$valid = Invoke-Json @('identify', ([System.IO.Path]::Combine($FixturesDir, 'valid')), '--recursive')
Check-Equal $valid.Exit 0 'identify valid exit 0'
Check-Equal $valid.Json.status 'success' 'identify valid status'
Check-Equal $valid.Json.data.count 15 'identify valid count'

$expect = @{
    'sample.jpg'  = @('jpeg', 2, 1, $false)
    'sample.png'  = @('png', 2, 1, $false)
    'sample.gif'  = @('gif', 2, 1, $false)
    'sample.webp' = @('webp', 2, 1, $false)
    'sample.tif'  = @('tiff', 2, 1, $false)
    'sample.bmp'  = @('bmp', 2, 1, $false)
    'sample.ico'  = @('ico', 2, 1, $false)
    'sample.avif' = @('avif', 2, 1, $false)
    'sample.heic' = @('heic', 2, 1, $false)
    'sample.psd'  = @('psd', 2, 1, $false)
    'sample.svg'  = @('svg', $null, $null, $false)
    'sample.cr2'  = @('cr2', 2, 1, $false)
    'sample.orf'  = @('orf', 2, 1, $false)
    'sample.rw2'  = @('rw2', 2, 1, $false)
    'sample.raf'  = @('raf', $null, $null, $false)
}
foreach ($leaf in $expect.Keys | Sort-Object) {
    $item = Get-ItemByLeaf $valid $leaf
    if ($null -eq $item) { Check $false ("$leaf 出现在 identify 输出"); continue }
    $e = $expect[$leaf]
    Check-Equal $item.detected_format $e[0] "$leaf 格式"
    Check-Equal $item.width $e[1] "$leaf 宽"
    Check-Equal $item.height $e[2] "$leaf 高"
    Check-Equal $item.damaged $e[3] "$leaf damaged"
    Check-Equal $item.extension_matches $true "$leaf 扩展名匹配"
}

$validMeta = Invoke-Json @('meta', ([System.IO.Path]::Combine($FixturesDir, 'valid')), '--recursive')
Check-Equal $validMeta.Exit 0 'meta valid exit 0'
foreach ($leaf in @('sample.bmp', 'sample.ico', 'sample.avif', 'sample.heic', 'sample.psd', 'sample.svg', 'sample.raf')) {
    $item = Get-ItemByLeaf $validMeta $leaf
    if ($null -eq $item) { Check $false "$leaf 出现在 meta 输出"; continue }
    Check ($null -ne $item.metadata -and $item.metadata.supported -eq $false -and
        $item.metadata.reason -eq 'format_metadata_not_implemented') "$leaf metadata 不支持"
}
foreach ($leaf in @('sample.jpg', 'sample.png', 'sample.gif', 'sample.webp', 'sample.tif', 'sample.cr2', 'sample.orf', 'sample.rw2')) {
    $item = Get-ItemByLeaf $validMeta $leaf
    if ($null -eq $item) { Check $false "$leaf 出现在 meta 输出"; continue }
    Check ($item.metadata.supported -eq $true) "$leaf metadata 支持"
}
# TIFF-based formats always get an EXIF scan; the minimal samples have no EXIF
# tags, so the segment is `parsed` with no fields rather than `absent`.
foreach ($leaf in @('sample.tif', 'sample.cr2', 'sample.orf', 'sample.rw2')) {
    $item = Get-ItemByLeaf $validMeta $leaf
    Check ($item.metadata.exif.state -eq 'parsed') "$leaf exif parsed"
}
foreach ($leaf in @('sample.jpg', 'sample.png', 'sample.gif', 'sample.webp')) {
    $item = Get-ItemByLeaf $validMeta $leaf
    Check ($item.metadata.exif.state -eq 'absent') "$leaf exif absent"
}

# ---------- meta ----------

Write-Host "`n[meta]"
$metaRun = Invoke-Json @('meta', ([System.IO.Path]::Combine($FixturesDir, 'meta')), '--recursive')
Check-Equal $metaRun.Exit 0 'meta meta exit 0'
Check-Equal $metaRun.Json.data.count 8 'meta meta count'

$jpeg = Get-ItemByLeaf $metaRun 'jpeg_exif_gps.jpg'
Check ($jpeg.metadata.exif.state -eq 'parsed') 'JPEG EXIF parsed'
Check-Equal $jpeg.metadata.exif.camera.make 'Canon' 'JPEG make'
Check-Equal $jpeg.metadata.exif.camera.model 'EOS R6' 'JPEG model'
Check-Equal $jpeg.metadata.exif.camera.lens 'RF24-70mm F2.8 L IS USM' 'JPEG lens'
Check-Equal $jpeg.metadata.exif.captured_at '2026-01-02T03:04:05' 'JPEG captured_at'
Check-Equal $jpeg.metadata.exif.orientation 6 'JPEG orientation'
Check-Equal $jpeg.metadata.exif.exposure.time '1/125' 'JPEG exposure time'
Check (Nearly $jpeg.metadata.exif.exposure.f_number 2.8 1e-9) 'JPEG f_number'
Check (Nearly $jpeg.metadata.exif.exposure.focal_length_mm 35.0 1e-9) 'JPEG focal length'
Check-Equal $jpeg.metadata.exif.exposure.iso 100 'JPEG iso'
Check-Equal $jpeg.metadata.exif.color_space 'sRGB' 'JPEG color space'
Check ($jpeg.metadata.gps.state -eq 'parsed') 'JPEG GPS parsed'
Check (Nearly $jpeg.metadata.gps.latitude 31.2304 1e-4) 'JPEG latitude'
Check (Nearly $jpeg.metadata.gps.longitude 121.4737 1e-4) 'JPEG longitude'
Check (Nearly $jpeg.metadata.gps.altitude_m 12.3 1e-9) 'JPEG altitude'

$noExif = Get-ItemByLeaf $metaRun 'jpeg_no_exif.jpg'
Check ($noExif.metadata.exif.state -eq 'absent') 'JPEG 无 EXIF -> absent'

$corrupt = Get-ItemByLeaf $metaRun 'jpeg_corrupt_exif.jpg'
Check ($corrupt.metadata.exif.state -eq 'corrupt') 'JPEG 损坏 EXIF -> corrupt'
Check ((Get-Codes $metaRun.Json.warnings) -contains 'METADATA_PARSE_FAILED') '损坏 EXIF 记警告'

$pngMeta = Get-ItemByLeaf $metaRun 'png_exif_text.png'
Check ($pngMeta.metadata.exif.state -eq 'parsed') 'PNG eXIf parsed'
Check ($pngMeta.metadata.text.state -eq 'parsed') 'PNG 文本 parsed'
Check-Equal $pngMeta.metadata.text.entries.Software 'Firmware 1.0' 'PNG tEXt Software'

$webpMeta = Get-ItemByLeaf $metaRun 'webp_exif.webp'
Check ($webpMeta.metadata.exif.state -eq 'parsed') 'WebP EXIF parsed'

$tiffMeta = Get-ItemByLeaf $metaRun 'tiff_exif.tif'
Check ($tiffMeta.metadata.exif.state -eq 'parsed') 'TIFF EXIF parsed'
Check-Equal $tiffMeta.width 4032 'TIFF 宽来自 IFD0'
Check-Equal $tiffMeta.height 3024 'TIFF 高来自 IFD0'

$gifMeta = Get-ItemByLeaf $metaRun 'gif_comment.gif'
Check ($gifMeta.metadata.text.state -eq 'parsed') 'GIF 注释 parsed'
Check-Equal $gifMeta.metadata.text.entries.Comment 'fixture gif comment' 'GIF 注释内容'

$iccMeta = Get-ItemByLeaf $metaRun 'png_icc_xmp.png'
Check ($iccMeta.metadata.icc.state -eq 'present') 'PNG iCCP present'
Check-Equal $iccMeta.metadata.icc.bytes 21 'PNG iCCP bytes'
Check ($iccMeta.metadata.xmp.state -eq 'present') 'PNG XMP present'
Check-Equal $iccMeta.metadata.xmp.bytes 12 'PNG XMP bytes'

# ---------- spoofed ----------

Write-Host "`n[spoofed]"
$spoofed = Invoke-Json @('identify', ([System.IO.Path]::Combine($FixturesDir, 'spoofed')), '--recursive')
Check-Equal $spoofed.Exit 0 'identify spoofed exit 0'
$spoofExpect = @{
    'png_as_jpg.jpg'      = @('png', 'jpg', $false)
    'jpeg_as_png.png'     = @('jpeg', 'png', $false)
    'webp_as_gif.gif'     = @('webp', 'gif', $false)
    'no_extension'        = @('png', $null, $null)
    'double_ext.png.jpg'  = @('png', 'jpg', $false)
    'uppercase.JPG'       = @('jpeg', 'jpg', $true)
}
foreach ($leaf in $spoofExpect.Keys | Sort-Object) {
    $item = Get-ItemByLeaf $spoofed $leaf
    if ($null -eq $item) { Check $false "$leaf 出现在 spoofed 输出"; continue }
    $e = $spoofExpect[$leaf]
    Check-Equal $item.detected_format $e[0] "$leaf 真实格式"
    Check-Equal $item.declared_extension $e[1] "$leaf 声明扩展名"
    Check-Equal $item.extension_matches $e[2] "$leaf 匹配结果"
}

# ---------- damaged ----------

Write-Host "`n[damaged]"
$damagedDir = [System.IO.Path]::Combine($FixturesDir, 'damaged')

$empty = Invoke-Json @('identify', ([System.IO.Path]::Combine($damagedDir, 'empty.bin')))
Check-Equal $empty.Exit 0 'empty exit 0'
Check-Equal $empty.Json.data.items[0].detected_format $null 'empty 格式 null'
Check-Equal $empty.Json.data.items[0].confidence 'none' 'empty confidence none'

$tiny = Invoke-Json @('identify', ([System.IO.Path]::Combine($damagedDir, 'tiny.bin')))
Check-Equal $tiny.Exit 0 'tiny exit 0'
Check-Equal $tiny.Json.data.items[0].detected_format $null 'tiny 格式 null'

$random = Invoke-Json @('identify', ([System.IO.Path]::Combine($damagedDir, 'random.bin')))
Check-Equal $random.Exit 0 'random exit 0'
Check-Equal $random.Json.data.items[0].detected_format $null 'random 格式 null'

$prefix = Invoke-Json @('identify', ([System.IO.Path]::Combine($damagedDir, 'png_truncated_prefix.png')))
Check-Equal $prefix.Exit 2 '截断前缀 exit 2'
Check-Equal $prefix.Json.status 'error' '截断前缀 status error'
Check ((Get-Codes $prefix.Json.errors) -contains 'DECODE_FAILED') '截断前缀 DECODE_FAILED'
Check ($null -eq $prefix.Json.data) '截断前缀 data null'

foreach ($leaf in @('png_signature_only.png', 'png_bad_ihdr_length.png')) {
    $run = Invoke-Json @('identify', ([System.IO.Path]::Combine($damagedDir, $leaf)))
    Check-Equal $run.Exit 0 "$leaf exit 0"
    Check-Equal $run.Json.data.items[0].damaged $true "$leaf damaged"
    Check ((Get-Codes $run.Json.warnings) -contains 'HEADER_PARSE_FAILED') "$leaf 记 HEADER_PARSE_FAILED"
    Check-Equal $run.Json.data.items[0].width $null "$leaf 宽 null"
}

$cyclic = Invoke-Json @('identify', ([System.IO.Path]::Combine($damagedDir, 'cyclic_ifd.tif')))
Check-Equal $cyclic.Exit 0 '循环 IFD exit 0'
Check-Equal $cyclic.Json.data.items[0].damaged $false '循环 IFD 不算损坏'
Check ((Get-Codes $cyclic.Json.warnings) -contains 'METADATA_LIMIT_REACHED') '循环 IFD 记 limit'

$multi = Invoke-Json @('identify', ([System.IO.Path]::Combine($damagedDir, 'multiple_ispe.avif')))
Check-Equal $multi.Exit 0 '多 ispe exit 0'
Check-Equal $multi.Json.data.items[0].width 2 '多 ispe 取第一个'
Check-Equal $multi.Json.data.items[0].height 1 '多 ispe 高度取第一个'

$gifBad = Invoke-Json @('identify', ([System.IO.Path]::Combine($damagedDir, 'gif_truncated.gif')))
Check-Equal $gifBad.Exit 0 '截断 GIF exit 0'
Check-Equal $gifBad.Json.data.items[0].damaged $true '截断 GIF damaged'
Check ((Get-Codes $gifBad.Json.warnings) -contains 'HEADER_PARSE_FAILED') '截断 GIF 记 HEADER_PARSE_FAILED'

# ---------- redaction ----------

Write-Host "`n[redact]"
$jpegPath = [System.IO.Path]::Combine($FixturesDir, 'meta', 'jpeg_exif_gps.jpg')
$redacted = Invoke-Json @('meta', $jpegPath, '--redact', 'gps', '--verbose')
Check-Equal $redacted.Exit 0 'redact exit 0'
$gps = $redacted.Json.data.items[0].metadata.gps
Check-Equal $gps.state 'redacted' 'GPS state redacted'
Check (-not ($gps.PSObject.Properties.Name -contains 'latitude')) 'redact 后无 latitude 键'
Check (-not ($gps.PSObject.Properties.Name -contains 'longitude')) 'redact 后无 longitude 键'
Check ($redacted.Stderr -notmatch '31\.2|121\.4') 'stderr 无坐标'

$table = Invoke-Cli @('meta', $jpegPath, '--redact', 'gps', '--format', 'table')
Check-Equal $table.Exit 0 'table exit 0'
Check ($table.Stdout -match 'redacted') 'table 显示 redacted'
Check ($table.Stdout -notmatch '31\.2|121\.4') 'table 无坐标'

# ---------- scan ----------

Write-Host "`n[scan]"
$many = Invoke-Json @('identify', ([System.IO.Path]::Combine($FixturesDir, 'many')), '--max-files', '2')
Check-Equal $many.Exit 0 'max-files exit 0'
Check-Equal $many.Json.data.count 2 'max-files count 2'
Check-Equal $many.Json.data.truncated $true 'max-files truncated'
$leaves = @($many.Json.data.items | ForEach-Object { Split-Path -Leaf $_.path })
Check ($leaves -contains '01.png' -and $leaves -contains '02.png') 'max-files 保留排序前两个'
Check ((Get-Codes $many.Json.warnings) -contains 'SCAN_TRUNCATED') 'max-files 记 SCAN_TRUNCATED'

$depth = Invoke-Json @('identify', ([System.IO.Path]::Combine($FixturesDir, 'paths')), '--recursive', '--max-depth', '8')
Check-Equal $depth.Exit 0 'max-depth exit 0'
Check-Equal $depth.Json.data.truncated $true 'max-depth truncated'
$deepSeen = @($depth.Json.data.items | Where-Object { $_.path -replace '\\', '/' -match '/deep/l9/' }).Count
Check-Equal $deepSeen 0 'max-depth 8 排除 l9 文件'
Check ((Get-Codes $depth.Json.warnings) -contains 'SCAN_TRUNCATED') 'max-depth 记 SCAN_TRUNCATED'

$mixed = Invoke-Json @('identify',
    ([System.IO.Path]::Combine($FixturesDir, 'valid', 'sample.png')),
    ([System.IO.Path]::Combine($FixturesDir, 'damaged', 'png_truncated_prefix.png')))
Check-Equal $mixed.Exit 3 'mixed exit 3'
Check-Equal $mixed.Json.status 'partial' 'mixed status partial'
Check-Equal $mixed.Json.data.count 1 'mixed 保留成功项'
Check ((Get-Codes $mixed.Json.errors) -contains 'DECODE_FAILED') 'mixed 记 DECODE_FAILED'

# ---------- determinism ----------

Write-Host "`n[determinism]"
$d1 = Invoke-Cli @('identify', ([System.IO.Path]::Combine($FixturesDir, 'meta')))
$d2 = Invoke-Cli @('identify', ([System.IO.Path]::Combine($FixturesDir, 'meta')))
Check ($d1.Stdout -ceq $d2.Stdout) '两次 identify 输出逐字节相等'

# ---------- schema ----------

Write-Host "`n[schema]"
$identifyAllPath = [System.IO.Path]::Combine($workDir, 'identify-all.json')
$metaAllPath = [System.IO.Path]::Combine($workDir, 'meta-all.json')
$allIdentify = Invoke-Cli @('identify', $FixturesDir, '--recursive')
[System.IO.File]::WriteAllText($identifyAllPath, $allIdentify.Stdout, (New-Object System.Text.UTF8Encoding($false)))
$allMeta = Invoke-Cli @('meta', $FixturesDir, '--recursive')
[System.IO.File]::WriteAllText($metaAllPath, $allMeta.Stdout, (New-Object System.Text.UTF8Encoding($false)))

function Find-SchemaPython {
    foreach ($name in @('py', 'python', 'python3')) {
        $command = Get-Command $name -ErrorAction SilentlyContinue
        if ($null -eq $command) { continue }
        $source = $command.Source
        if (-not $source) { continue }
        if ($source -match '\\WindowsApps\\') { continue }
        $null = & $source -c 'from jsonschema import Draft202012Validator' 2>$null
        if ($LASTEXITCODE -eq 0) { return $source }
    }
    return $null
}

if ($SkipSchema) {
    $script:skips++
    Write-Host 'SKIP schema 校验（-SkipSchema）'
}
else {
    $python = Find-SchemaPython
    if ($null -eq $python) {
        $script:skips++
        Write-Host 'SKIP schema 校验：未找到带 jsonschema>=4 的 python（pip install "jsonschema>=4"）'
    }
    else {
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

        $identifyOut = & $python $validatorPath $envelopeSchema $identifySchema $identifyAllPath 2>&1
        $identifyCode = $LASTEXITCODE
        Check-Equal $identifyCode 0 'identify 输出通过 envelope + item schema'
        if ($identifyCode -ne 0) { Write-Host ($identifyOut | Out-String) }

        $metaOut = & $python $validatorPath $envelopeSchema $metaSchema $metaAllPath 2>&1
        $metaCode = $LASTEXITCODE
        Check-Equal $metaCode 0 'meta 输出通过 envelope + item schema'
        if ($metaCode -ne 0) { Write-Host ($metaOut | Out-String) }
    }
}

# ---------- 只读证明 ----------

Write-Host "`n[read-only]"
$after = Get-Snapshot $FixturesDir
Check ($after.Count -eq $before.Count) '文件数量不变'
$changed = @()
foreach ($relative in $before.Keys) {
    if (-not $after.ContainsKey($relative)) { $changed += $relative; continue }
    if ($before[$relative].Hash -ne $after[$relative].Hash) { $changed += $relative; continue }
    if ([string]$before[$relative].Bytes -ne [string]$after[$relative].Bytes) { $changed += $relative; continue }
    if ($before[$relative].Mtime -ne $after[$relative].Mtime) { $changed += $relative }
}
Check ($changed.Count -eq 0) ('夹具 SHA-256 / 大小 / mtime 未变（变更 ' + $changed.Count + ' 个）')
if ($changed.Count -gt 0) { $changed | ForEach-Object { Write-Host ('  changed: ' + $_) } }

if ($null -ne $manifest) {
    $mismatch = @()
    foreach ($relative in $manifest.Keys) {
        if (-not $before.ContainsKey($relative)) { $mismatch += $relative; continue }
        if ($manifest[$relative].Hash -ne $before[$relative].Hash) { $mismatch += $relative }
    }
    Check ($mismatch.Count -eq 0) ('manifest.tsv 与磁盘一致（不一致 ' + $mismatch.Count + ' 个）')
}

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
