# Gets the tree ready for a new version: checks that both changelogs tell about it and that its story with
# pictures is there (docs\releases), sets it in the crates, refreshes Cargo.lock and THIRD-PARTY-NOTICES.md,
# runs the tests and commits. It tags and sends nothing: docs\RELEASING.md says what comes after.
#
#   tools\release.ps1 -Version 2.2.0            # everything
#   tools\release.ps1 -Version 2.2.0 -NoTests   # when they have just run
param(
    [Parameter(Mandatory = $true)][string]$Version,
    [switch]$NoTests
)
$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$utf8 = New-Object Text.UTF8Encoding $false
# The crates that carry BoltTorrent's version (the rqbit ones keep rqbit's).
$crates = "bolttorrent_desktop", "bolttorrent", "bolttorrent_services", "bolttorrent_setup", "bolttorrent_winint"

function Invoke-Tool([string]$what, [scriptblock]$run) {
    Write-Host "== $what"
    # cargo and git talk on stderr; only the exit code says whether a step failed
    $prev = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    try { & $run } finally { $ErrorActionPreference = $prev }
    if ($LASTEXITCODE) { throw "$what failed (exit code $LASTEXITCODE)" }
}

if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw "-Version is like 2.2.0" }
if (-not $env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = "C:\sb-target" }   # a long path breaks the linker (LNK1104)
Push-Location $root
try {
    # What was gathered under "Next" since the last version gets its number and its day.
    foreach ($log in @{ File = "CHANGELOG.md"; Next = "Next" }, @{ File = "CHANGELOG.ru.md"; Next = "Дальше" }) {
        $path = Join-Path $root $log.File
        $text = [IO.File]::ReadAllText($path)
        if ($text -match "(?m)^## $([regex]::Escape($Version)) ") { continue }
        $named = [regex]::Replace($text, "(?m)^## $($log.Next)[ \t]*(?=\r?$)", "## $Version — $(Get-Date -Format yyyy-MM-dd)")
        if ($named -ne $text) { [IO.File]::WriteAllText($path, $named, $utf8); Write-Host "   $($log.File): $($log.Next) -> $Version" }
    }
    $missing = @("CHANGELOG.md", "CHANGELOG.ru.md" | Where-Object {
        -not (Select-String -Path $_ -Pattern "^## $([regex]::Escape($Version)) " -Quiet)
    })
    if ($missing) {
        throw "$($missing -join ' and '): no section `"## $Version — $(Get-Date -Format yyyy-MM-dd)`". Write what changes for the user first: the app shows it before installing."
    }
    # A version without its own cover, pictures and words about each feature is not ready (docs\RELEASING.md).
    foreach ($f in "docs\releases\$Version.md", "docs\media\releases\$Version\cover.png") {
        if (-not (Test-Path (Join-Path $root $f))) { throw "$f is missing: every version tells its story with pictures of its own (docs\RELEASING.md)" }
    }
    & "$PSScriptRoot\release-notes.ps1" -Version $Version -Out (Join-Path $env:TEMP "bolttorrent-notes.md")

    foreach ($c in $crates) {
        $file = Join-Path $root "crates\$c\Cargo.toml"
        $text = [IO.File]::ReadAllText($file)
        $m = [regex]::Match($text, '(?m)^version\s*=\s*"([^"]+)"')
        $now = $m.Groups[1].Value
        if ([version]$now -gt [version]$Version) { throw "$c is $now already, newer than $Version" }
        $text = $text.Remove($m.Index, $m.Length).Insert($m.Index, "version = `"$Version`"")
        [IO.File]::WriteAllText($file, $text, $utf8)
        Write-Host "   $c $now -> $Version"
    }
    Invoke-Tool "Cargo.lock" { cargo update --workspace --offline }

    $meta = Join-Path $env:TEMP "bolttorrent-meta.json"
    # through cmd: Windows PowerShell's own > writes UTF-16
    Invoke-Tool "THIRD-PARTY-NOTICES.md" {
        cmd /c "cargo metadata --format-version 1 --offline --filter-platform x86_64-pc-windows-msvc --filter-platform aarch64-apple-darwin --filter-platform x86_64-apple-darwin > `"$meta`""
        if (-not $LASTEXITCODE) { py -3.12 -I -X utf8 tools\third_party.py $meta THIRD-PARTY-NOTICES.md }
    }
    Remove-Item $meta -ErrorAction SilentlyContinue

    if (-not $NoTests) {
        Invoke-Tool "tests" { cargo test --locked -p bolttorrent-core -p bolttorrent -p bolttorrent-services -p bolttorrent-desktop -p bolttorrent-setup -p bolttorrent-winint }
        Invoke-Tool "clippy" { cargo clippy --locked --release --all-targets -- -D warnings }
    }

    Invoke-Tool "commit" {
        git add -- Cargo.lock THIRD-PARTY-NOTICES.md CHANGELOG.md CHANGELOG.ru.md docs/releases docs/media/releases ($crates | ForEach-Object { "crates/$_/Cargo.toml" })
        git diff --cached --quiet
        if ($LASTEXITCODE) { git commit -q -m "BoltTorrent $Version" } else { Write-Host "   nothing to commit: the tree is at $Version already" }
    }
    Write-Host ""
    if (Test-Path (Join-Path $root "tools\publish.ps1")) {
        # the working repository: its history is private, and a tag on it would take all of it along
        Write-Host "BoltTorrent $Version is ready. Next: tools\publish.ps1 (it makes the public commit and the tag; do not tag this one)."
    } else {
        Write-Host "BoltTorrent $Version is ready to be tagged (v$Version). docs\RELEASING.md has the rest."
    }
} finally {
    Pop-Location
}
