# Renders every picture and animation of README.md and README.ru.md into docs\media, off screen,
# in English and in Russian, from the demo engine (`bolttorrent.exe --demo`): stills through tools\gpui-shots.ps1, films
# through tools\gpui-film.ps1, the installer through tools\setup-shots.ps1 (nothing appears on
# screen or takes focus), then tools\readme_media.py lays them on calm cards and encodes the GIF
# with ffmpeg.
#
#   tools\readme-media.ps1                         # everything, from dist\bolttorrent.exe
#   tools\readme-media.ps1 -Only stills,looks      # parts: stills, looks, hero, killswitch, update,
#                                                  # setup, social, story
#   tools\readme-media.ps1 -Exe C:\sb-target\release\bolttorrent.exe -SetupExe C:\sb-target\release\bolttorrent-setup.exe
#   tools\readme-media.ps1 -Lang ru                # README.ru.md's, into docs\media\ru
#
# docs\media gets what README uses and the social preview. The rest goes to -Work\extras: the hero as WebP and MP4
# (for a release page or a post), and its poster. (The preview: GitHub ->
# Settings -> Social preview, uploaded by hand).
# Needs: Python 3.12 with Pillow (py -3.12), ffmpeg on PATH. Takes about six minutes a language.
# Each picture is in a dark and a light version; README serves them with <picture> and
# prefers-color-scheme. A contact sheet of everything made is left in -Work for a look.
param(
    [string]$Exe = (Join-Path $PSScriptRoot "..\dist\bolttorrent.exe"),
    # The installer: the packed dist\bolttorrent-setup.exe or the bare build of it (its screens show
    # sample data either way).
    [string]$SetupExe = (Join-Path $PSScriptRoot "..\dist\bolttorrent-setup.exe"),
    # Default: docs\media, for Russian docs\media\ru.
    [string]$Out,
    [string[]]$Only = @(),
    [ValidateSet("en", "ru")][string]$Lang = "en",
    [string]$Work,
    # Where the update's button is in the 1120x740 window (its words, so its ends, change; both languages cover these).
    [string]$UpdateCheck = "1019,208",
    [string]$UpdateGo = "955,215",
    # Keep the window's pictures and films already in -Work (to lay them out or encode them again).
    [switch]$Reuse
)
$ErrorActionPreference = "Stop"
if (-not $Out) { $Out = Join-Path $PSScriptRoot $(if ($Lang -eq "ru") { "..\docs\media\ru" } else { "..\docs\media" }) }
if (-not $Work) { $Work = Join-Path $env:TEMP "bolttorrent-readme-media-$Lang" }
if (-not (Test-Path $Exe)) { throw "$Exe not found: build it with cargo build --release -p bolttorrent-desktop" }
if (-not (Get-Command ffmpeg -ErrorAction SilentlyContinue)) { throw "ffmpeg is not on PATH" }
$Exe = (Resolve-Path $Exe).Path
$extras = Join-Path $Work "extras"
New-Item -ItemType Directory -Force $Out, $Work, $extras | Out-Null
$Out = (Resolve-Path $Out).Path
$Work = (Resolve-Path $Work).Path
$py = Join-Path $PSScriptRoot "readme_media.py"
$themes = @("dark", "light")

# The window reads its look from %APPDATA%\bolttorrent\window.json: the pictures get a profile of their own, so
# nobody's settings show in them, with the two themes in the colours of the logo.
$clean = Join-Path $Work "profile"
New-Item -ItemType Directory -Force (Join-Path $clean "bolttorrent") | Out-Null
[IO.File]::WriteAllText((Join-Path $clean "bolttorrent\window.json"),
    '{"appearance":{"tablo_dark":"night","tablo_light":"paper","classic_dark":"classic-dark","classic_light":"classic-light"}}')
$appData = $env:APPDATA
$env:APPDATA = $clean
try {
function Test-Part([string]$part) { -not $Only.Count -or $Only -contains $part }
function Invoke-Py { & py -3.12 -I $py @args; if ($LASTEXITCODE) { throw "readme_media.py $($args[0]) failed" } }

# ---- stills: the views of README's sections, each in both themes (gpui-shots -Extra views)
# An ordinary client (scenario=plain) everywhere but in the section about seeding through a VPN; there the
# two networks stand in tabs of their own.
$stills = [ordered]@{
    "air"        = "mode=air&layout=tabs-split"                    # seeding on Air, for the storyboard
    "intake"     = "mode=intake&pick=arch&layout=tabs-split"       # downloads beside it
    "tablo"      = "scenario=plain&pick=arch"                      # Tablo: downloads and seeds in one list
    "details"    = "scenario=plain&open=details&pick=kdenlive&tab=2"  # a download's files
    "health"     = "scenario=unwell&open=health"                   # why Air stands
    "fixes"      = "scenario=troubles&open=fixes"                  # everything that is wrong, with buttons
    "classic"    = "scenario=plain&look=classic&pick=arch"         # Classic
    "stats"      = "scenario=plain&open=stats"
    "awards"     = "open=achievements"
    "search"     = "scenario=plain&open=search&q=ubuntu"
    "rss"        = "scenario=plain&open=rss"
    "settings"   = "scenario=plain&open=settings&section=network"
    "appearance" = "scenario=plain&open=settings&section=appearance"
    "gate"       = "mode=intake&open=gate"                         # adding a torrent
}
$stillDir = Join-Path $Work "stills"
$needStills = (Test-Part "stills") -or (Test-Part "looks") -or (Test-Part "story") -or (Test-Part "social")
if ($needStills) {
    $extra = [ordered]@{}
    foreach ($name in $stills.Keys) {
        foreach ($t in $themes) {
            $view = "readme-$name-$t"
            if ($Reuse -and (Test-Path (Join-Path $stillDir "$view.png"))) { continue }
            $extra[$view] = "$($stills[$name])&theme=$t"
        }
    }
    if ($extra.Count) {
        & (Join-Path $PSScriptRoot "gpui-shots.ps1") -Exe $Exe -Out $stillDir -Lang $Lang `
            -Width 1200 -Height 800 -Extra $extra -Only @($extra.Keys)
    }
}
function Get-Still([string]$name, [string]$theme) { Join-Path $stillDir "readme-$name-$theme.png" }

if (Test-Part "stills") {
    foreach ($name in $stills.Keys) {
        if ($name -in "air", "intake", "tablo", "classic") { continue }   # only inside the storyboard, looks and social
        $more = @(if ($name -eq "awards") { "--full" })   # the trophies have more than 256 colours
        foreach ($t in $themes) { Invoke-Py still (Get-Still $name $t) (Join-Path $Out "$name-$t.png") @more }
    }
}

# ---- the two looks on one card
if (Test-Part "looks") {
    foreach ($t in $themes) {
        Invoke-Py looks (Get-Still "tablo" $t) (Get-Still "classic" $t) (Join-Path $Out "looks-$t.png") --theme $t --lang $Lang
    }
}

# ---- films. README shows the GIFs; the WebP, MP4 and poster go to the extras. -Pointer: the window's
# pictures have no pointer, so one is drawn where the acts press.
function New-Film([string]$name, [string]$span, [string]$act, [string]$flags, [string]$pointer) {
    $filmDir = Join-Path $Work "film"
    foreach ($t in $themes) {
        if (-not ($Reuse -and (Test-Path (Join-Path $filmDir "$name-$t")))) {
            & (Join-Path $PSScriptRoot "gpui-film.ps1") -Exe $Exe -Out $filmDir -Name "$name-$t" -Lang $Lang `
                -Width 1120 -Height 740 -Span $span -Sheet 12 -Act $act -Flags "--theme $t $flags"
        }
        $more = @(if ($pointer) { "--pointer=$pointer" })
        Invoke-Py film (Join-Path $filmDir "$name-$t") (Join-Path $extras "$name-$t") --theme $t @more
        Move-Item -Force (Join-Path $extras "$name-$t.gif") (Join-Path $Out "$name-$t.gif")
    }
}

# The main flow, calm: the list, adding a torrent, Statistics.
if (Test-Part "hero") {
    New-Film "hero" "500-9800" "2400 open gate; 5400 close; 6800 stats" "--scenario plain" ""
}

# The VPN goes (Ctrl+Shift+L of the demo engine): Air stops, Intake downloads on, Air comes back.
if (Test-Part "killswitch") {
    New-Film "killswitch" "800-12200" "2200 key ctrl-shift-l; 5200 intake; 7800 air; 8800 key ctrl-shift-l" "--mode air --layout `"$PSScriptRoot\layouts\tabs-split.json`"" ""
}

# Settings -> General -> Updates: check, download, what's new, restart as the new version.
if (Test-Part "update") {
    New-Film "update" "1300-12600" "700 open updates; 2400 move $UpdateCheck; 2700 click $UpdateCheck; 8200 move $UpdateGo; 8500 click $UpdateGo" "--scenario plain" `
        "0 620,560; 2700 $UpdateCheck click; 8500 $UpdateGo click"
}

# ---- the installer when BoltTorrent is installed: update, repair, uninstall
if (Test-Part "setup") {
    if (-not (Test-Path $SetupExe)) { throw "$SetupExe not found: tools\make-setup.ps1 builds it (or pass -SetupExe)" }
    $setupDir = Join-Path $Work "setup"
    & (Join-Path $PSScriptRoot "setup-shots.ps1") -Exe (Resolve-Path $SetupExe).Path -Out $setupDir `
        -Only maintenance -Lang $Lang -Theme both
    foreach ($t in $themes) {
        Invoke-Py card (Join-Path $setupDir "maintenance-$Lang-$t.png") (Join-Path $Out "setup-$t.png") --theme $t --width 900
    }
}

# ---- the storyboard (add -> download -> seed) and GitHub's social preview
if (Test-Part "story") {
    foreach ($t in $themes) {
        Invoke-Py story (Join-Path $extras "story-$t") (Get-Still "gate" $t) (Get-Still "intake" $t) (Get-Still "air" $t) --theme $t --lang $Lang
        Move-Item -Force (Join-Path $extras "story-$t.gif") (Join-Path $Out "story-$t.gif")
    }
}
if (Test-Part "social") {
    if ($Lang -eq "en") { Invoke-Py social (Get-Still "tablo" "dark") (Join-Path $Out "social-preview.png") }
}

# ---- a contact sheet of everything made, to look at before committing
$made = @(Get-ChildItem $Out, $extras -File | Where-Object { $_.Extension -in ".png", ".gif" } | Sort-Object Name)
if ($made) {
    Invoke-Py sheet (Join-Path $Work "check.png") @($made.FullName)
    $mb = (Get-ChildItem $Out -File | Measure-Object Length -Sum).Sum / 1MB
    Write-Host ("docs\media: {0} files, {1:N1} MB; extras in {2}; contact sheet: {3}" -f (Get-ChildItem $Out -File).Count, $mb, $extras, (Join-Path $Work "check.png"))
}
} finally { $env:APPDATA = $appData }
