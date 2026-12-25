# The app's own update, the whole way, in a folder of its own and off screen: builds this version and
# the same code once more as a higher one, installs the first into a sandbox (--root), serves the
# second from 127.0.0.1 signed with the real key, and watches BoltTorrent find it, download it, hand over
# to the installer and come back as the new version. Nothing outside -Work and the build folder is
# touched: the registry and the shortcuts are the sandbox's, the engine has no adapter and no
# listening port, and no window appears.
#
#   tools\update-test.ps1                 # builds (a few minutes) and runs everything
#   tools\update-test.ps1 -Reuse          # runs again with the packages already in -Work
#
# What is checked:
#   quit     a downloaded version goes in when BoltTorrent quits
#   button   «Restart and update»: BoltTorrent lets go of its engine and its folder, its window stands, the
#            installer puts the files in and starts the next one with the same config; the window goes when
#            that one's is there (crates\bolttorrent_desktop\src\handover.rs), and how long that took
#   tray     the same with BoltTorrent in the tray, its window let go of
#   start    a version that waited (the computer was switched off, nobody quit) goes in at the next start,
#            with the files that were unpacked while the old one ran
#   locked   a file held by another program: everything is put back, the old version says why
#   forged   an installer other than the signed one is refused
#   pictures of the news come along and are the signed ones
# Pictures of what the window said are left in -Work\shots. Needs Python 3.12 for the little server.
param(
    [string]$Key = $env:BOLTTORRENT_KEY_FILE,   # the private half of the signing key, a file (docs\RELEASING.md)
    [string]$To = "99.0.0",
    [string]$Work = (Join-Path $env:TEMP "bolttorrent-update-test"),
    [ValidateSet("en", "ru")][string]$Lang = "en",
    [switch]$Reuse
)
$ErrorActionPreference = "Stop"
if ($To -notmatch '^\d+\.\d+\.\d+$') { throw "-To is like 99.0.0" }
if (-not $Key -or -not (Test-Path $Key)) { throw "no signing key: pass -Key or set BOLTTORRENT_KEY_FILE (docs\RELEASING.md)" }
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
if (-not $env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = "C:\sb-target" }
$env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER = "link.exe"   # as make-setup.ps1 does
$rel = Join-Path $env:CARGO_TARGET_DIR "release"
$utf8 = New-Object Text.UTF8Encoding $false
$m = Select-String -Path (Join-Path $root "crates\bolttorrent_desktop\Cargo.toml") -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
$from = $m.Matches[0].Groups[1].Value

New-Item -ItemType Directory -Force $Work | Out-Null
$Work = (Resolve-Path $Work).Path
$oldSetup = Join-Path $Work "from\bolttorrent-setup.exe"
$site = Join-Path $Work "site"
$newSetup = Join-Path $site "releases\download\v$To\bolttorrent-setup.exe"
$signed = Join-Path $site "releases\latest\download\bolttorrent-update.json"
$box = Join-Path $Work "box"          # the sandbox: Programs\BoltTorrent, registry.json, launches.txt
$data = Join-Path $Work "data"        # the app's data folder
$config = Join-Path $Work "config.toml"
$shots = Join-Path $Work "shots"
$app = Join-Path $box "Programs\BoltTorrent\bolttorrent.exe"

# mbx where it is, as in deploy.ps1 (a cache of compiled work): cargo and mbx taking turns in one folder build it all again
$builder = "cargo"
if ((Get-Command mbx -ErrorAction SilentlyContinue) -and (Test-Path -LiteralPath "V:\mbx")) {
    $builder = "mbx"
    $env:MBX_CACHE_DIR = "V:\mbx"; $env:MBX_INCREMENTAL = "1"; $env:MBX_GC_MAX_TOTAL_SIZE = "35GiB"
}
function Invoke-Cargo([string[]]$arguments) {
    $prev = $ErrorActionPreference; $ErrorActionPreference = "Continue"
    Push-Location $root
    try { & $builder @arguments } finally { Pop-Location; $ErrorActionPreference = $prev }
    if ($LASTEXITCODE) { throw "cargo $($arguments -join ' ') failed" }
}
function Invoke-Pack([string]$version, [string]$out) {
    # in a process of its own: make-setup.ps1 ends with exit
    & powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot "make-setup.ps1") -NoBuild -Level 3 -Version $version -Out $out
    if ($LASTEXITCODE) { throw "packing $version failed" }
}

if (-not $Reuse) {
    Write-Host "== building $from"
    Invoke-Cargo @("build", "--release", "-p", "bolttorrent-desktop", "-p", "bolttorrent", "-p", "bolttorrent-services", "--bins")
    Invoke-Cargo @("build", "--profile", "setup", "-p", "bolttorrent-setup")
    Invoke-Pack $from $oldSetup
    Write-Host "== building the same as $To"
    try {
        $env:BOLTTORRENT_BUILD_VERSION = $To
        Invoke-Cargo @("build", "--release", "-p", "bolttorrent-desktop")
        Invoke-Pack $To $newSetup
    } finally {
        Remove-Item Env:BOLTTORRENT_BUILD_VERSION -ErrorAction SilentlyContinue
        # an exe that calls itself $To must not be taken for a release build (make-setup.ps1 -NoBuild)
        Remove-Item (Join-Path $rel "bolttorrent.exe") -ErrorAction SilentlyContinue
    }
    # A small repository for its news: both changelogs, a story with a cover and one feature, the Russian words.
    $repo = Join-Path $Work "repo"
    $media = Join-Path $repo "docs\media\releases\$To"
    New-Item -ItemType Directory -Force $media, (Join-Path $repo "docs\releases"), (Split-Path $signed -Parent) | Out-Null
    [IO.File]::WriteAllText((Join-Path $repo "CHANGELOG.md"), "## $To — 2027-01-10`n`n### New`n`n- The first change`n- The second change, a little longer than the first one`n", $utf8)
    [IO.File]::WriteAllText((Join-Path $repo "CHANGELOG.ru.md"), "## $To — 2027-01-10`n`n### Новое`n`n- Первое изменение`n- Второе изменение, чуть длиннее первого`n", $utf8)
    $pictures = "../media/releases/$To"
    [IO.File]::WriteAllText((Join-Path $repo "docs\releases\$To.md"), "# BoltTorrent $To`: a test`n`n![Cover]($pictures/cover.png)`n`n<table><tr><td><img src=`"$pictures/one.png`"><br><b>One thing.</b> It is new.</td></tr></table>`n", $utf8)
    [IO.File]::WriteAllText((Join-Path $repo "docs\releases\$To.ru.md"), "# BoltTorrent $To`: проверка`n`n- ``one.png`` **Одна вещь.** Она новая.`n", $utf8)
    Copy-Item (Join-Path $root "docs\media\releases\2.6.0\cover.png") (Join-Path $media "cover.png")
    Copy-Item (Join-Path $root "docs\media\releases\2.6.0\stops.png") (Join-Path $media "one.png")
    $raw = Join-Path $site "raw\v$To\docs\media\releases\$To"
    New-Item -ItemType Directory -Force $raw | Out-Null
    Copy-Item "$media\*" $raw
    & (Join-Path $rel "bolttorrent-sign.exe") sign --setup $newSetup --version $To --out $signed --key $Key --root $repo
    if ($LASTEXITCODE) { throw "signing failed" }
}

# ---- helpers -------------------------------------------------------------------------------------

$script:failed = 0
function Assert-That([string]$what, [bool]$ok, [string]$more = "") {
    if ($ok) { Write-Host "   ok    $what" } else { $script:failed++; Write-Host "   FAIL  $what $more" -ForegroundColor Red }
}
function Start-Quiet([string]$exe, [string]$line, [int]$timeoutSec) {
    $p = Start-Process -FilePath $exe -ArgumentList $line -WindowStyle Hidden -PassThru
    $null = $p.Handle
    if (-not $p.WaitForExit($timeoutSec * 1000)) { Stop-Process -Id $p.Id -Force; throw "$exe $line did not end in $timeoutSec s (stopped)" }
    return $p.ExitCode
}
# The old version installed in an empty sandbox, with fresh data.
function Reset-Box {
    foreach ($d in $box, $data) { if (Test-Path $d) { Remove-Item -Recurse -Force $d } }
    New-Item -ItemType Directory -Force $data, $shots | Out-Null
    # Air has no adapter to come up on; with a proxy Intake opens no port (no firewall question)
    [IO.File]::WriteAllText($config, "interface = `"bolttorrent-update-test`"`ndata_dir = `"$($data.Replace('\', '\\'))`"`n", $utf8)
    [IO.File]::WriteAllText((Join-Path $data "seeds.json"), '{"seeds":[],"settings":{"intake_proxy":"socks5h://127.0.0.1:9"}}', $utf8)
    $code = Start-Quiet $oldSetup "--install --quiet --root `"$box`"" 120
    if ($code) { throw "installing $from into the sandbox ended with $code" }
}
function Start-App([string]$line, [int]$timeoutSec = 90) {
    $code = Start-Quiet $app "--offscreen --config `"$config`" --lang $Lang --look tablo --layout default --theme dark $line" $timeoutSec
    if ($code) { throw "BoltTorrent ended with $code; run it by hand to see why: $app --offscreen --config $config" }
}
function Get-AppHash { (Get-FileHash $app -Algorithm SHA256).Hash }
function Get-Record { (Get-Content (Join-Path $box "Programs\BoltTorrent\install.json") -Raw | ConvertFrom-Json).version }
# The new files, unpacked beside the installed ones while the old version runs
function Get-Prepared { @(Get-ChildItem (Split-Path $app -Parent) -Filter "*.new" -ErrorAction SilentlyContinue) }
function Wait-For([scriptblock]$there, [int]$timeoutSec) {
    $till = (Get-Date).AddSeconds($timeoutSec)
    while ((Get-Date) -lt $till) { if (& $there) { return $true }; Start-Sleep -Milliseconds 50 }
    return $false
}
function Wait-Result([int]$timeoutSec = 120) {
    $file = Join-Path $data "updates\result"
    $till = (Get-Date).AddSeconds($timeoutSec)
    while ((Get-Date) -lt $till) {
        if (Test-Path $file) { Start-Sleep -Milliseconds 500; return (Get-Content $file -Raw).Trim() }
        Start-Sleep -Milliseconds 200
    }
    return "none after $timeoutSec s"
}

$listener = New-Object Net.Sockets.TcpListener ([Net.IPAddress]::Loopback, 0)
$listener.Start(); $port = $listener.LocalEndpoint.Port; $listener.Stop()
$python = (& py -3.12 -I -c "import sys; print(sys.executable)").Trim()
$server = Start-Process -FilePath $python -ArgumentList "-I -m http.server $port --bind 127.0.0.1 --directory `"$site`"" -WindowStyle Hidden -PassThru
$env:BOLTTORRENT_UPDATE_BASE = "http://127.0.0.1:$port"
try {
    Start-Sleep -Milliseconds 800
    if ($server.HasExited) { throw "the local server did not start" }

    Write-Host "== quit: the version goes in when BoltTorrent quits"
    Reset-Box
    $old = Get-AppHash
    Start-App "--open updates --shot `"$shots\1-ready.png`" --shot-delay-ms 9000"
    $r = Wait-Result
    Assert-That "the installer ended well" ($r -eq "0") "(result: $r)"
    Assert-That "bolttorrent.exe is another file" ((Get-AppHash) -ne $old)
    Assert-That "the installed version is $To" ((Get-Record) -eq $To) "($(Get-Record))"
    Assert-That "nothing was started on the way out" (-not (Test-Path (Join-Path $box "launches.txt")))
    $pictures = @(Get-ChildItem (Join-Path $data "updates\pictures") -ErrorAction SilentlyContinue)
    Assert-That "the pictures of its news came along" ($pictures.Count -eq 2) "($($pictures.Count))"
    Start-App "--open updates --shot `"$shots\2-updated.png`" --shot-delay-ms 4000"
    $memo = Get-Content (Join-Path $data "updates\state.json") -Raw -Encoding utf8 | ConvertFrom-Json
    Assert-That "the new version knows it has just come" ($memo.updated[0] -eq $To -and -not $memo.pending)
    Assert-That "the downloaded installer is cleared away" (-not (Get-ChildItem (Join-Path $data "updates") -Filter "*.exe"))
    Assert-That "the list is untouched" ((Get-Content (Join-Path $data "seeds.json") -Raw) -match "intake_proxy")

    Write-Host "== button: restart and update"
    Reset-Box
    $say = "--offscreen --config `"$config`" --lang $Lang --look tablo --layout default --theme dark"
    $first = Start-Process -FilePath $app -ArgumentList "$say --open updates --film `"$Work\film`" --film-span 60000-60100 --act `"9000 update`"" -WindowStyle Hidden -PassThru
    $null = $first.Handle
    try {
        $r = Wait-Result
        Assert-That "the installer ended well" ($r -eq "0") "(result: $r)"
        Assert-That "the installed version is $To" ((Get-Record) -eq $To) "($(Get-Record))"
        $list = Join-Path $box "launches.txt"
        $launch = Get-Content $list -ErrorAction SilentlyContinue
        Assert-That "it is started again with the same config" ("$launch" -eq "$app`t--shown --config `"$config`"") "($launch)"
        $note = Join-Path $data "handover.json"
        Assert-That "what was open is written down for it" (Test-Path $note)
        if ((Test-Path $note) -and (Test-Path $list)) {
            # The note is the last thing written before the engine closes.
            $took = ((Get-Item $list).LastWriteTime - (Get-Item $note).LastWriteTime).TotalSeconds
            Write-Host ("         {0:N1} s from closing the engine to starting the new version" -f $took)
        }
        Assert-That "the old one's window stands until the new one is there" (-not $first.HasExited)
        # The sandbox only writes down what it would start.
        $second = Start-Process -FilePath $app -ArgumentList "$say --shown --shot `"$shots\6-back.png`" --shot-delay-ms 4000" -WindowStyle Hidden -PassThru
        $null = $second.Handle
        $t = Get-Date
        $gone = $first.WaitForExit(20000)
        Assert-That "then the old one goes" ($gone -and $first.ExitCode -eq 0) "(exit code: $($first.ExitCode))"
        if ($gone) { Write-Host ("         {0:N1} s from the new one's start to the old one's end" -f ($first.ExitTime - $t).TotalSeconds) }
        Assert-That "while the new one runs" (-not $second.HasExited)
        Assert-That "the new one ends well" ($second.WaitForExit(60000) -and $second.ExitCode -eq 0) "(exit code: $($second.ExitCode))"
        Assert-That "the note was for this start alone" (-not (Test-Path $note))
        Assert-That "nothing unpacked is left over" ((Get-Prepared).Count -eq 0)
        Assert-That "the list is untouched" ((Get-Content (Join-Path $data "seeds.json") -Raw) -match "intake_proxy")
    } finally {
        foreach ($p in $first, $second) { if ($p -and -not $p.HasExited) { Stop-Process -Id $p.Id -Force } }
    }

    Write-Host "== tray: the same, and the window was let go of there long before"
    Reset-Box
    $first = Start-Process -FilePath $app -ArgumentList "$say --open updates --film `"$Work\film`" --film-span 60000-60100 --act `"8000 tray; 11000 update`"" -WindowStyle Hidden -PassThru
    $null = $first.Handle
    $second = $null
    try {
        $r = Wait-Result
        Assert-That "the installer ended well" ($r -eq "0") "(result: $r)"
        Assert-That "the installed version is $To" ((Get-Record) -eq $To) "($(Get-Record))"
        $launch = Get-Content (Join-Path $box "launches.txt") -ErrorAction SilentlyContinue
        Assert-That "it is started again in the tray" ("$launch" -match "`t--(shown|minimized) --config") "($launch)"
        $note = Join-Path $data "handover.json"
        Assert-That "the note says there was no window" ((Test-Path $note) -and (Get-Content $note -Raw) -match '"away"')
        $how = if ("$launch" -match "--shown") { "--shown" } else { "--minimized" }
        $second = Start-Process -FilePath $app -ArgumentList "$say $how" -WindowStyle Hidden -PassThru
        $null = $second.Handle
        Assert-That "the old one goes" ($first.WaitForExit(20000) -and $first.ExitCode -eq 0) "(exit code: $($first.ExitCode))"
        Start-Sleep -Seconds 3
        Assert-That "while the new one runs" (-not $second.HasExited)
        $null = Start-Quiet $app "--offscreen --config `"$config`" --do quit" 60
        Assert-That "the new one ends well" ($second.WaitForExit(30000) -and $second.ExitCode -eq 0) "(exit code: $($second.ExitCode))"
    } finally {
        foreach ($p in $first, $second) { if ($p -and -not $p.HasExited) { Stop-Process -Id $p.Id -Force } }
    }

    Write-Host "== start: a version that waited goes in at the next start"
    Reset-Box
    $line = "--offscreen --config `"$config`" --lang $Lang"
    $open = Start-Process -FilePath $app -ArgumentList "$line --film `"$Work\film`" --film-span 60000-60100" -WindowStyle Hidden -PassThru
    $null = $open.Handle
    $till = (Get-Date).AddSeconds(60)
    while ((Get-Date) -lt $till -and -not (Test-Path (Join-Path $data "updates\bolttorrent-update.json"))) { Start-Sleep -Milliseconds 200 }
    Assert-That "its files are unpacked while the old one runs" (Wait-For { (Get-Prepared).Count -ge 1 } 30)
    # Asked like this, as an installer asks, it leaves what is downloaded alone.
    $null = Start-Quiet $app "$line --do quit" 60
    if (-not $open.WaitForExit(30000)) { Stop-Process -Id $open.Id -Force }
    Start-Sleep -Seconds 1
    Assert-That "it was left waiting" ((Get-Record) -eq $from -and (Test-Path (Join-Path $data "updates\bolttorrent-setup-$To.exe"))) "($(Get-Record))"
    $t = Get-Date
    $null = Start-Quiet $app $line 60
    $r = Wait-Result
    $list = Get-Item (Join-Path $box "launches.txt") -ErrorAction SilentlyContinue
    if ($list) { Write-Host ("         {0:N1} s from the start to the new version's start" -f ($list.LastWriteTime - $t).TotalSeconds) }
    Assert-That "the installer ended well" ($r -eq "0") "(result: $r)"
    Assert-That "the installed version is $To" ((Get-Record) -eq $To) "($(Get-Record))"
    Start-Sleep -Seconds 1
    $launch = Get-Content (Join-Path $box "launches.txt") -ErrorAction SilentlyContinue
    Assert-That "it is started again as it was" ("$launch" -eq "$app`t--config `"$config`"") "($launch)"
    Assert-That "nothing unpacked is left over" ((Get-Prepared).Count -eq 0)

    Write-Host "== locked: another program holds a file"
    Reset-Box
    $old = Get-AppHash
    $hold = [IO.File]::Open((Join-Path $box "Programs\BoltTorrent\bolttorrent-classic.exe"), "Open", "Read", "None")
    try {
        Start-App "--shot `"$shots\3-before.png`" --shot-delay-ms 9000"
        $r = Wait-Result
    } finally { $hold.Close() }
    Assert-That "the installer says the file is in use" ($r -eq "8") "(result: $r)"
    Assert-That "bolttorrent.exe is the old one" ((Get-AppHash) -eq $old)
    Assert-That "the installed version is still $from" ((Get-Record) -eq $from) "($(Get-Record))"
    $env:BOLTTORRENT_UPDATE_BASE = "http://127.0.0.1:9"   # nobody there: the window shows what is known
    Start-App "--open updates --shot `"$shots\4-locked.png`" --shot-delay-ms 2500"
    $r = Wait-Result
    Assert-That "with the file free again the second try goes in" ($r -eq "0" -and (Get-Record) -eq $To) "(result: $r)"
    $env:BOLTTORRENT_UPDATE_BASE = "http://127.0.0.1:$port"

    Write-Host "== forged: another installer in place of the signed one"
    Reset-Box
    $good = [IO.File]::ReadAllBytes($newSetup)
    try {
        $bad = $good.Clone(); $bad[1000000] = $bad[1000000] -bxor 1
        [IO.File]::WriteAllBytes($newSetup, $bad)
        Start-App "--open updates --shot `"$shots\5-forged.png`" --shot-delay-ms 9000"
    } finally { [IO.File]::WriteAllBytes($newSetup, $good) }
    Start-Sleep -Seconds 2
    Assert-That "nothing was installed" ((Get-Record) -eq $from -and -not (Test-Path (Join-Path $data "updates\result")))
    Assert-That "the file was thrown away" (-not (Get-ChildItem (Join-Path $data "updates") -Filter "*.exe" -ErrorAction SilentlyContinue))
    Assert-That "nothing of it was unpacked" ((Get-Prepared).Count -eq 0)
} finally {
    Remove-Item Env:BOLTTORRENT_UPDATE_BASE -ErrorAction SilentlyContinue
    if (-not $server.HasExited) { Stop-Process -Id $server.Id -Force }
}
Write-Host ""
if ($script:failed) { Write-Host "$($script:failed) checks failed; the log: $data\logs, pictures: $shots" -ForegroundColor Red; exit 1 }
Write-Host "All good. Pictures: $shots"
exit 0
