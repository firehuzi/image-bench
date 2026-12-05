<#
Windows path and permission checks for image-bench.

Runs the manual checks that Linux CI cannot cover:
  1. file symbolic link
  2. directory junction (direct input, and as a child during --recursive)
  3. long path <= 260, and > 260 with and without the \\?\ prefix
  4. UNC path (only if an SMB share can be created)
  5. ACL deny (read denied)

Environment (OS build, admin, LongPathsEnabled, user, PowerShell version) is
recorded at the top. Rows are PASS / FAIL / SKIP / RECORD. SKIP means the
environment could not exercise the case and is never counted as a pass.
RECORD means the result is informational only (> 260 is best effort, not a
promise). The script exits 1 if any row is FAIL, otherwise 0.

Output: target\windows-checks-result.md, plus the same rows on the console.
Paste the table into TESTING.md section 5 and note what was skipped.

ASCII only on purpose: Windows PowerShell 5.1 reads a .ps1 without a BOM as
ANSI, so non-ASCII literals would be mangled.
#>
[CmdletBinding()]
param(
    [string]$Root = (Join-Path $env:TEMP 'ib-win-checks'),
    [string]$Bench = ''
)

$ErrorActionPreference = 'Continue'

$scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$repo = Split-Path -Parent $scriptDir

# --- locate the binary -------------------------------------------------------
if ([string]::IsNullOrEmpty($Bench)) {
    $debug = Join-Path $repo 'target\debug\image-bench.exe'
    $release = Join-Path $repo 'target\release\image-bench.exe'
    if (Test-Path -LiteralPath $debug) { $Bench = $debug }
    elseif (Test-Path -LiteralPath $release) { $Bench = $release }
    else {
        Write-Host "ERROR: no target\debug or target\release image-bench.exe under $repo"
        Write-Host "       run: cargo build --workspace"
        exit 2
    }
} elseif (-not (Test-Path -LiteralPath $Bench)) {
    Write-Host "ERROR: binary not found: $Bench"
    exit 2
}
$Bench = (Resolve-Path -LiteralPath $Bench).Path

# --- fixtures ----------------------------------------------------------------
$Sample = Join-Path $repo 'target\fixtures\valid\sample.jpg'
if (-not (Test-Path -LiteralPath $Sample)) {
    $make = Join-Path $repo 'scripts\make-fixtures.ps1'
    if (Test-Path -LiteralPath $make) {
        Write-Host "Fixtures missing; running scripts\make-fixtures.ps1 ..."
        & powershell -NoProfile -ExecutionPolicy Bypass -File $make | Out-Null
        if ($LASTEXITCODE -ne 0) {
            Write-Host "ERROR: make-fixtures.ps1 failed (exit $LASTEXITCODE)"
            exit 2
        }
    }
}
if (-not (Test-Path -LiteralPath $Sample)) {
    Write-Host "ERROR: missing fixture: $Sample"
    exit 2
}

# --- environment -------------------------------------------------------------
$os = Get-CimInstance Win32_OperatingSystem -ErrorAction SilentlyContinue
if ($os) {
    $osText = "$($os.Caption) build $($os.BuildNumber) ($($os.Version))"
} else {
    $osText = [Environment]::OSVersion.VersionString
}
$isAdmin = $false
try {
    $identity = [Security.Principal.WindowsIdentity]::GetCurrent()
    $principal = New-Object Security.Principal.WindowsPrincipal($identity)
    $isAdmin = $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
} catch { }

$longPaths = 'absent'
try {
    $value = (Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\FileSystem' `
        -Name LongPathsEnabled -ErrorAction Stop).LongPathsEnabled
    $longPaths = $value
} catch { }

# WindowsIdentity.Name is canonical on domain, local and Azure AD joined hosts.
# USERDOMAIN\USERNAME alone is empty or wrong on some Azure AD machines.
$who = ''
try { $who = [Security.Principal.WindowsIdentity]::GetCurrent().Name } catch { }
if ([string]::IsNullOrEmpty($who)) { $who = "$env:USERDOMAIN\$env:USERNAME" }
$stamp = Get-Date -Format 'yyyy-MM-dd HH:mm:ss zzz'

$runDir = Join-Path $Root ('run-' + (Get-Date -Format 'yyyyMMdd-HHmmss'))
New-Item -ItemType Directory -Force $runDir | Out-Null

# --- helpers -----------------------------------------------------------------
$rows = New-Object System.Collections.ArrayList

function Add-Row {
    param([string]$Name, [string]$Verdict, $ExitCode, [string]$Detail)
    [void]$rows.Add([pscustomobject]@{
        Case    = $Name
        Verdict = $Verdict
        Exit    = $ExitCode
        Detail  = $Detail
    })
    Write-Host ('{0,-28} {1,-6} exit={2,-4} {3}' -f $Name, $Verdict, $ExitCode, $Detail)
}

function Invoke-Bench {
    param([string[]]$Arguments)
    $raw = & $Bench @Arguments 2>$null
    $code = $LASTEXITCODE
    $json = $null
    $parsed = $false
    if ($null -ne $raw) {
        $text = ($raw | Out-String).Trim()
        if ($text.Length -gt 0) {
            try {
                $json = $text | ConvertFrom-Json
                $parsed = $true
            } catch {
                $parsed = $false
            }
        }
    }
    return [pscustomobject]@{ Exit = $code; Json = $json; Parsed = $parsed }
}

function Get-Codes {
    param($Issues)
    if ($null -eq $Issues) { return @() }
    return @($Issues | ForEach-Object { $_.code })
}

function Test-HasCode {
    param($Issues, [string]$Code)
    return (@(Get-Codes $Issues) -contains $Code)
}

function Describe {
    param($Result)
    if (-not $Result.Parsed) { return 'stdout is not JSON' }
    $j = $Result.Json
    $errors = @(Get-Codes $j.errors)
    $warnings = @(Get-Codes $j.warnings)
    $count = 'null'
    if ($null -ne $j.data) { $count = $j.data.count }
    return ('status={0} count={1} errors=[{2}] warnings=[{3}]' -f `
        $j.status, $count, ($errors -join ','), ($warnings -join ','))
}

function Add-CheckedRow {
    param([string]$Name, $Result, [int]$ExpectedExit, [scriptblock]$Assert)
    $fails = @()
    if (-not $Result.Parsed) {
        $fails += 'stdout is not JSON'
    } else {
        if ($Result.Exit -ne $ExpectedExit) {
            $fails += ('exit={0}, expected {1}' -f $Result.Exit, $ExpectedExit)
        }
        $fails += @(& $Assert $Result.Json)
    }
    $detail = Describe $Result
    if ($fails.Count -eq 0) {
        Add-Row $Name 'PASS' $Result.Exit $detail
    } else {
        Add-Row $Name 'FAIL' $Result.Exit ($detail + ' :: ' + ($fails -join '; '))
    }
}

# Record a best-effort case: only a non-JSON or unexpected exit counts as FAIL.
function Add-RecordedRow {
    param([string]$Name, $Result)
    if (-not $Result.Parsed -or (@(0, 2, 3) -notcontains $Result.Exit)) {
        Add-Row $Name 'FAIL' $Result.Exit ((Describe $Result) + ' :: not a controlled exit')
    } else {
        Add-Row $Name 'RECORD' $Result.Exit (Describe $Result)
    }
}

# --- 1. file symbolic link ---------------------------------------------------
$d1 = Join-Path $runDir 'link'
New-Item -ItemType Directory -Force $d1 | Out-Null
$link = Join-Path $d1 'link.jpg'
$linkOk = $false
$linkWhy = ''
try {
    New-Item -ItemType SymbolicLink -Path $link -Target $Sample -ErrorAction Stop | Out-Null
    $linkOk = $true
} catch {
    $linkWhy = $_.Exception.Message
}
if ($linkOk) {
    $r = Invoke-Bench @('identify', $link)
    Add-CheckedRow 'file-symlink' $r 0 {
        param($j)
        if ($j.status -ne 'success') { 'status is not success' }
        if ($null -eq $j.data) { 'data is null' }
        elseif ($j.data.count -ne 0) { 'count is not 0' }
        if (-not (Test-HasCode $j.warnings 'LINK_SKIPPED')) { 'missing LINK_SKIPPED warning' }
        $warnPaths = @($j.warnings | ForEach-Object { $_.path })
        if (-not (@($warnPaths) | Where-Object { $_ -match '/link\.jpg$' })) {
            'LINK_SKIPPED does not point at the link path'
        }
        if (@($j.errors).Count -ne 0) { 'unexpected errors' }
        if ($null -eq $j.data -or @($j.data.inputs)[0] -notmatch '^[A-Za-z]:/') {
            'inputs[0] is not an absolute forward-slash path'
        }
    }
} else {
    Add-Row 'file-symlink' 'SKIP' '-' ('cannot create symbolic link: ' + $linkWhy)
}

# --- 2. directory junction ---------------------------------------------------
$d2 = Join-Path $runDir 'junction'
$target = Join-Path $d2 'target-dir'
$scan = Join-Path $d2 'scan-root'
$junction = Join-Path $scan 'junction-dir'
New-Item -ItemType Directory -Force $target | Out-Null
New-Item -ItemType Directory -Force $scan | Out-Null
Copy-Item -LiteralPath $Sample -Destination (Join-Path $target 'inside.jpg')
Copy-Item -LiteralPath $Sample -Destination (Join-Path $scan 'real.jpg')

$junctionOk = $false
$junctionWhy = ''
try {
    New-Item -ItemType Junction -Path $junction -Target $target -ErrorAction Stop | Out-Null
    $junctionOk = $true
} catch {
    $junctionWhy = $_.Exception.Message
}

if ($junctionOk) {
    $r = Invoke-Bench @('identify', $junction)
    Add-CheckedRow 'junction-direct' $r 0 {
        param($j)
        if ($j.status -ne 'success') { 'status is not success' }
        if ($null -eq $j.data) { 'data is null' }
        elseif ($j.data.count -ne 0) { 'count is not 0' }
        if (-not (Test-HasCode $j.warnings 'LINK_SKIPPED')) { 'missing LINK_SKIPPED warning' }
        $paths = @($j.warnings | ForEach-Object { $_.path })
        if (-not (@($paths) | Where-Object { $_ -match '/junction-dir$' })) {
            'LINK_SKIPPED does not point at the junction path'
        }
    }

    $r = Invoke-Bench @('identify', $scan, '--recursive')
    Add-CheckedRow 'junction-recursive' $r 0 {
        param($j)
        if ($j.status -ne 'success') { 'status is not success' }
        if ($null -eq $j.data) { 'data is null' }
        elseif ($j.data.count -ne 1) { 'count is not 1 (junction target was entered?)' }
        elseif (@($j.data.items).Count -ne 1 -or @($j.data.items)[0].path -notmatch '/real\.jpg$') {
            'only real.jpg should be enumerated'
        }
        if (-not (Test-HasCode $j.warnings 'LINK_SKIPPED')) { 'missing LINK_SKIPPED warning' }
    }
} else {
    Add-Row 'junction-direct' 'SKIP' '-' ('cannot create junction: ' + $junctionWhy)
    Add-Row 'junction-recursive' 'SKIP' '-' ('cannot create junction: ' + $junctionWhy)
}

# --- 3a. long path <= 260 ----------------------------------------------------
$d3 = Join-Path $runDir 'longpath'
New-Item -ItemType Directory -Force $d3 | Out-Null
$deep = $d3
for ($i = 0; $i -lt 40 -and $deep.Length -lt 200; $i++) {
    $deep = [IO.Path]::Combine($deep, ('s' * 20))
}
New-Item -ItemType Directory -Force $deep | Out-Null
$file3 = [IO.Path]::Combine($deep, 'sample.jpg')
Copy-Item -LiteralPath $Sample -Destination $file3

if ($file3.Length -ge 260) {
    Add-Row 'longpath-le-260' 'SKIP' '-' ('constructed path is {0} chars; choose a shorter -Root' -f $file3.Length)
} else {
    $r = Invoke-Bench @('identify', $file3)
    Add-CheckedRow 'longpath-le-260' $r 0 {
        param($j)
        if ($null -eq $j.data) { 'data is null' }
        elseif (@($j.data.items)[0].detected_format -ne 'jpeg') { 'detected_format is not jpeg' }
        if ($null -ne $j.data -and @($j.data.items)[0].path.Length -ne $file3.Length) {
            'output path length differs from input length'
        }
        if ($null -ne $j.data -and @($j.data.items)[0].path -match '\\') {
            'output path still contains backslashes'
        }
    }
}

# --- 3b. long path > 260 -----------------------------------------------------
$deep2 = $deep
for ($i = 0; $i -lt 40 -and $deep2.Length -lt 280; $i++) {
    $deep2 = [IO.Path]::Combine($deep2, ('l' * 20))
}
$deepOs = '\\?\' + $deep2
$deep2Dir = $false
$deep2Ok = $false
$deep2Why = ''
try {
    [void][IO.Directory]::CreateDirectory($deepOs)
    $deep2Dir = $true
    [IO.File]::Copy($Sample, [IO.Path]::Combine($deepOs, 'sample.jpg'), $true)
    $deep2Ok = $true
} catch {
    $deep2Why = $_.Exception.Message
}
if ($deep2Ok) {
    $r = Invoke-Bench @('identify', $deep2)
    Add-RecordedRow 'longpath-gt260-noprefix' $r
    $r = Invoke-Bench @('identify', $deepOs)
    Add-RecordedRow 'longpath-gt260-prefix' $r
} else {
    Add-Row 'longpath-gt260-noprefix' 'SKIP' '-' ('cannot create > 260 path: ' + $deep2Why)
    Add-Row 'longpath-gt260-prefix' 'SKIP' '-' ('cannot create > 260 path: ' + $deep2Why)
}

# --- 4. UNC ------------------------------------------------------------------
$d4 = Join-Path $runDir 'unc'
New-Item -ItemType Directory -Force $d4 | Out-Null
Copy-Item -LiteralPath $Sample -Destination (Join-Path $d4 'sample.jpg')

# Unique name: never remove a share that this run did not create.
$share = 'ibtest' + (Get-Random -Minimum 10000 -Maximum 99999)
$shareOk = $false
$shareWhy = ''
if (Get-Command New-SmbShare -ErrorAction SilentlyContinue) {
    try {
        New-SmbShare -Name $share -Path $d4 -ReadAccess $who -ErrorAction Stop | Out-Null
        $shareOk = $true
    } catch {
        $shareWhy = $_.Exception.Message
    }
} else {
    $shareWhy = 'New-SmbShare not available (Home edition or SMB service missing)'
}
if ($shareOk) {
    try {
        $unc = "\\$env:COMPUTERNAME\$share\sample.jpg"
        $r = Invoke-Bench @('identify', $unc)
        if (-not $r.Parsed) {
            Add-Row 'unc' 'FAIL' $r.Exit (Describe $r)
        } elseif ($r.Exit -ne 0) {
            # The share exists but the process cannot read it (Server service,
            # firewall, access). That is an environment result, not a pass.
            Add-Row 'unc' 'SKIP' $r.Exit ((Describe $r) + ' :: share created but not readable')
        } else {
            $fails = @()
            if ($null -eq $r.Json.data) {
                $fails += 'data is null'
            } else {
                if (@($r.Json.data.items)[0].detected_format -ne 'jpeg') {
                    $fails += 'detected_format is not jpeg'
                }
                if (@($r.Json.data.items)[0].path -notmatch ('^//[^/]+/' + [regex]::Escape($share) + '/')) {
                    $fails += 'UNC display path does not stay on the share'
                }
            }
            if ($fails.Count -eq 0) {
                Add-Row 'unc' 'PASS' $r.Exit (Describe $r)
            } else {
                Add-Row 'unc' 'FAIL' $r.Exit ((Describe $r) + ' :: ' + ($fails -join '; '))
            }
        }
    } finally {
        Remove-SmbShare -Name $share -Force -ErrorAction SilentlyContinue | Out-Null
    }
} else {
    Add-Row 'unc' 'SKIP' '-' $shareWhy
}

# --- 5. ACL deny -------------------------------------------------------------
$d5 = Join-Path $runDir 'acl'
New-Item -ItemType Directory -Force $d5 | Out-Null
$locked = Join-Path $d5 'locked.jpg'
Copy-Item -LiteralPath $Sample -Destination $locked

& icacls $locked /deny "$($who):(R)" 2>&1 | Out-Null
$aclSet = ($LASTEXITCODE -eq 0)
if ($aclSet) {
    try {
        $r = Invoke-Bench @('identify', $locked)
        if ($r.Parsed -and $r.Exit -eq 0 -and $r.Json.status -eq 'success') {
            Add-Row 'acl-deny' 'SKIP' $r.Exit ((Describe $r) + ' :: still readable (elevated token?)')
        } else {
            Add-CheckedRow 'acl-deny' $r 2 {
                param($j)
                if ($j.status -ne 'error') { 'status is not error' }
                if ($null -ne $j.data) { 'data is not null' }
                if (-not (Test-HasCode $j.errors 'PERMISSION_DENIED')) { 'missing PERMISSION_DENIED error' }
                if (@($j.warnings).Count -ne 0) { 'unexpected warnings' }
            }
        }
    } finally {
        & icacls $locked /remove:d $who 2>&1 | Out-Null
    }
} else {
    Add-Row 'acl-deny' 'SKIP' '-' 'icacls /deny failed'
}

# --- cleanup -----------------------------------------------------------------
if ($junctionOk) { cmd /c rmdir "$junction" 2>$null | Out-Null }
if (Test-Path -LiteralPath $link) { Remove-Item -LiteralPath $link -Force -ErrorAction SilentlyContinue }
if ($deep2Dir) {
    # cmd's rmdir rejects the \\?\ prefix and PS 5.1 Remove-Item keeps the
    # 260-char limit, so delete through .NET, which honours verbatim paths.
    try { [IO.Directory]::Delete($deepOs, $true) } catch { }
}
Remove-Item -LiteralPath $runDir -Recurse -Force -ErrorAction SilentlyContinue

# --- output ------------------------------------------------------------------
$md = New-Object System.Text.StringBuilder
[void]$md.AppendLine("# Windows path checks - $stamp")
[void]$md.AppendLine('')
[void]$md.AppendLine("- OS: $osText")
[void]$md.AppendLine("- Admin: $isAdmin")
[void]$md.AppendLine("- LongPathsEnabled: $longPaths")
[void]$md.AppendLine("- User: $who")
[void]$md.AppendLine("- Bench: $Bench")
[void]$md.AppendLine("- PowerShell: $($PSVersionTable.PSVersion)")
[void]$md.AppendLine('')
[void]$md.AppendLine('| Case | Verdict | Exit | Details |')
[void]$md.AppendLine('| --- | --- | --- | --- |')
foreach ($row in $rows) {
    $detail = [string]$row.Detail
    $detail = $detail.Replace('|', '\|')
    [void]$md.AppendLine("| $($row.Case) | $($row.Verdict) | $($row.Exit) | $detail |")
}
$outFile = Join-Path $repo 'target\windows-checks-result.md'
$md.ToString() | Set-Content -LiteralPath $outFile -Encoding UTF8

$failed = @($rows | Where-Object { $_.Verdict -eq 'FAIL' }).Count
$skipped = @($rows | Where-Object { $_.Verdict -eq 'SKIP' }).Count
$recorded = @($rows | Where-Object { $_.Verdict -eq 'RECORD' }).Count
Write-Host ''
Write-Host ("Rows: {0} total, {1} fail, {2} skip, {3} record" -f $rows.Count, $failed, $skipped, $recorded)
Write-Host "Wrote $outFile"
Write-Host 'SKIP and RECORD are not passes. Record them as such in TESTING.md section 5.'

if ($failed -gt 0) { exit 1 } else { exit 0 }
