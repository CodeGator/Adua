<#
.SYNOPSIS
Takes a picture of each of Guitar Pro 8's effect pedals and notes its knobs, id and starting numbers.

.DESCRIPTION
For our own notes on how Guitar Pro 8 behaves. It works only through what Guitar Pro shows on screen
and the song it saves; it never reads Guitar Pro's program files (see docs/handoff.md). The pictures
are Guitar Pro's artwork: they stay in shots\, which Git ignores.

It takes over the screen, keyboard and mouse for about five minutes, so leave the computer alone.
It stops by itself if Guitar Pro is no longer in front.

Before running it:
  1. In Guitar Pro 8, open a scratch copy of a .gp song and save it (Ctrl+S must save without asking).
  2. In the Track panel, open the first sound, with a pedal in the third slot of its effect chain.
  3. Leave the Guitar Pro window 1276 x 1102 pixels, or give -NameX, -IconX and -SlotY.

A pedal already captured is skipped, so it can be run again after stopping.

.EXAMPLE
./tools/capture-gp8-pedals.ps1 -Song shots\pedals-trial.gp

.EXAMPLE
./tools/capture-gp8-pedals.ps1 -Song shots\pedals-trial.gp -Only Screamer -Out shots\gp8-test
#>
param(
    # The scratch song that is open in Guitar Pro. It is saved after each pedal.
    [Parameter(Mandatory)][string]$Song,
    # Where the pictures and notes go.
    [string]$Out = 'shots\gp8-effects',
    # Only the pedals whose name matches this (wildcards allowed).
    [string]$Only = '*',
    # Where, from the window's top left corner, the third slot's name and pedal picture are.
    [int]$NameX = 1110,
    [int]$IconX = 1037,
    [int]$SlotY = 658
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing, UIAutomationClient, UIAutomationTypes, WindowsBase, System.IO.Compression.FileSystem
Add-Type -TypeDefinition @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class Gp {
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint x, uint y, uint data, UIntPtr extra);
  [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out Rect r);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  delegate bool Each(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each e, IntPtr l);
  public static IntPtr[] Windows(uint pid) {
    var found = new List<IntPtr>();
    EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p); if (p == pid && IsWindowVisible(h)) found.Add(h); return true; }, IntPtr.Zero);
    return found.ToArray();
  }
}
'@
[void][Gp]::SetProcessDPIAware()

# The effect menu as Guitar Pro 8.1.5 shows it: each group, then its effects, in order.
$menu = @(
    'Distortion: Blues, Preamp, Screamer, Jordan, B-Drive, Rat, Grunge, Disto+, Classic, Metal, Machine, Fast, Pi, Bender'
    'Modulation: Ensemble, String, B-Chorus, Mistress, Jet, 90'', Stone'
    'Tremolo/Vibrato: Vibe, Opto, Bias'
    'Compressor: Orange, Sorr'''
    'Pitch: Octaver, Wham'''
    'EQ: G-EQ, B-EQ, Acoustic, P-Volume'
    'Wah: Auto-Wah, G-Wah, B-Wah, Jimi, Baby, Horse, Vintage'
    'Reverb: Spring'
    'Guitar Amp: Top-30, Clean, Tweed, Eddie, Vintage, Stack, Recti, Modern, Overloud, Rotary, UK Light'
    'Bass Amp: Classic, Aural, Light'
    'Dynamics (studio): Analog, Classic'
    'Equalizer (studio): 10-Band, 15-Band'
    'Reverb (studio): Concert, Theater, Studio, Ambience, Percussive'
    'Digital Effects: T-Delay, D-Delay, D-Chorus, D-Flanger'
)

$gp = Get-Process GuitarPro -ErrorAction SilentlyContinue | Where-Object MainWindowHandle -ne 0 | Select-Object -First 1
if (-not $gp) { throw 'Guitar Pro 8 is not running.' }
$main = $gp.MainWindowHandle
$Song = (Resolve-Path $Song).Path
$null = New-Item -ItemType Directory -Force $Out
$Out = (Resolve-Path $Out).Path
$log = Join-Path $Out 'pedals.jsonl'

function Assert-Front {
    $front = 0
    [void][Gp]::GetWindowThreadProcessId([Gp]::GetForegroundWindow(), [ref]$front)
    if ($front -ne $gp.Id) { throw 'Guitar Pro is no longer in front; stopping so no keys go elsewhere.' }
}
function Send-Key([byte]$key, [int]$pause = 130) {
    Assert-Front
    $extended = 0
    if ($key -ge 0x25 -and $key -le 0x28) { $extended = 1 }
    [Gp]::keybd_event($key, 0, $extended, [UIntPtr]::Zero)
    [Gp]::keybd_event($key, 0, ($extended -bor 2), [UIntPtr]::Zero)
    Start-Sleep -Milliseconds $pause
}
function Send-Save {
    Assert-Front
    [Gp]::keybd_event(0x11, 0, 0, [UIntPtr]::Zero)
    [Gp]::keybd_event(0x53, 0, 0, [UIntPtr]::Zero)
    [Gp]::keybd_event(0x53, 0, 2, [UIntPtr]::Zero)
    [Gp]::keybd_event(0x11, 0, 2, [UIntPtr]::Zero)
}
function Send-Click([int]$x, [int]$y) {
    Assert-Front
    [void][Gp]::SetCursorPos($x, $y)
    Start-Sleep -Milliseconds 80
    [Gp]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero)
    [Gp]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 450
}
# A pedal opens as a window of its own.
function Get-Popup {
    foreach ($h in [Gp]::Windows($gp.Id)) {
        if ($h -eq $main) { continue }
        $r = New-Object Gp+Rect
        [void][Gp]::GetWindowRect($h, [ref]$r)
        if (($r.Right - $r.Left) -gt 120 -and ($r.Bottom - $r.Top) -gt 150) {
            return @{ Handle = $h; X = $r.Left; Y = $r.Top; Width = $r.Right - $r.Left; Height = $r.Bottom - $r.Top }
        }
    }
}
# The pedal's labels, knobs, sliders and switches, with where each is.
function Get-Controls($popup) {
    $all = [System.Windows.Automation.AutomationElement]::FromHandle($popup.Handle).FindAll(
        [System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
    foreach ($element in $all) {
        $now = $element.Current
        $value = $null
        $pattern = $null
        if ($element.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern, [ref]$pattern)) { $value = $pattern.Current.Value }
        elseif ($element.TryGetCurrentPattern([System.Windows.Automation.RangeValuePattern]::Pattern, [ref]$pattern)) { $value = $pattern.Current.Value }
        elseif ($element.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern, [ref]$pattern)) { $value = "$($pattern.Current.ToggleState)" }
        if ($now.Name -or ($null -ne $value -and "$value" -ne '')) {
            $box = $now.BoundingRectangle
            [ordered]@{
                type  = $now.ControlType.ProgrammaticName -replace 'ControlType\.', ''
                name  = $now.Name
                value = $value
                x     = [int]($box.X - $popup.X)
                y     = [int]($box.Y - $popup.Y)
            }
        }
    }
}
function Save-Picture($popup, $path) {
    $picture = New-Object System.Drawing.Bitmap $popup.Width, $popup.Height
    $drawing = [System.Drawing.Graphics]::FromImage($picture)
    $drawing.CopyFromScreen($popup.X, $popup.Y, 0, 0, (New-Object System.Drawing.Size $popup.Width, $popup.Height))
    $picture.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
    $drawing.Dispose()
    $picture.Dispose()
}
# The third pedal of the first sound, as the saved song has it.
function Read-Saved {
    $zip = [System.IO.Compression.ZipFile]::OpenRead($Song)
    try {
        $reader = New-Object System.IO.StreamReader($zip.GetEntry('Content/score.gpif').Open())
        $xml = $reader.ReadToEnd()
        $reader.Close()
    }
    finally { $zip.Dispose() }
    $sound = [regex]::Match($xml, '(?s)<Sound>.*?</Sound>').Value
    $effects = [regex]::Matches($sound, '(?s)<Effect id="([^"]*)">(.*?)</Effect>')
    if ($effects.Count -ge 3) {
        [ordered]@{
            id         = $effects[2].Groups[1].Value
            parameters = [regex]::Match($effects[2].Groups[2].Value, '<Parameters>([^<]*)').Groups[1].Value
        }
    }
}
function Get-SlotName {
    [System.Windows.Automation.AutomationElement]::FromPoint((New-Object System.Windows.Point $nameAtX, $slotAtY)).Current.Name
}

# Windows lets a window be brought forward only just after a key, so tap Alt first.
[Gp]::keybd_event(0x12, 0, 0, [UIntPtr]::Zero)
[Gp]::keybd_event(0x12, 0, 2, [UIntPtr]::Zero)
[void][Gp]::SetForegroundWindow($main)
Start-Sleep -Milliseconds 500
Assert-Front

$window = New-Object Gp+Rect
[void][Gp]::GetWindowRect($main, [ref]$window)
$nameAtX = $window.Left + $NameX
$iconAtX = $window.Left + $IconX
$slotAtY = $window.Top + $SlotY
$names = $menu | ForEach-Object { ($_ -split ': ', 2)[1] -split ', ' }
if ($names -notcontains (Get-SlotName)) { throw 'No pedal name where the third slot should be. See "Before running it" (Get-Help).' }

$done = @{}
if (Test-Path $log) {
    Get-Content $log -Encoding utf8 | ForEach-Object {
        $entry = $_ | ConvertFrom-Json
        if ($entry.ok) { $done["$($entry.group)|$($entry.name)"] = $true }
    }
}
$bad = 0
$g = -1
foreach ($line in $menu) {
    $g++
    $group, $rest = $line -split ': ', 2
    $items = $rest -split ', '
    for ($i = 0; $i -lt $items.Count; $i++) {
        $name = $items[$i]
        if ($name -notlike $Only -or $done["$group|$name"]) { continue }
        # Open the slot's menu, go down to the group, into it, and down to the effect.
        Send-Click $nameAtX $slotAtY
        for ($k = 0; $k -le $g; $k++) { Send-Key 0x28 }
        Send-Key 0x27 300
        for ($k = 0; $k -lt $i; $k++) { Send-Key 0x28 }
        Send-Key 0x0D 900
        $popup = Get-Popup
        if (-not $popup) {
            Send-Click $iconAtX $slotAtY
            Start-Sleep -Milliseconds 500
            $popup = Get-Popup
        }
        $controls = @()
        $file = $null
        if ($popup) {
            $file = (("$group-$name") -replace '[^\w\- +]', '' -replace ' ', '-') + '.png'
            Save-Picture $popup (Join-Path $Out $file)
            $controls = @(Get-Controls $popup)
            Send-Key 0x1B 400
        }
        $before = (Get-Item $Song).LastWriteTime
        Send-Save
        $waited = 0
        while ((Get-Item $Song).LastWriteTime -eq $before -and $waited -lt 40) { Start-Sleep -Milliseconds 150; $waited++ }
        Start-Sleep -Milliseconds 300
        $saved = Read-Saved
        $shown = Get-SlotName
        $ok = [bool]($popup -and $saved -and $shown -eq $name)
        $entry = [ordered]@{ group = $group; name = $name; ok = $ok; shown = $shown; picture = $file; saved = $saved; controls = $controls }
        $entry | ConvertTo-Json -Compress -Depth 5 | Add-Content -Encoding utf8 $log
        "$group / $name : ok=$ok id=$($saved.id) numbers=$($saved.parameters)"
        if ($ok) { $bad = 0 } else { $bad++ }
        if ($bad -ge 3) { throw 'Three in a row went wrong; stopping.' }
    }
}

# A table of everything captured so far, and all the pictures on one sheet.
if (-not (Test-Path $log)) { throw "Nothing captured: no pedal matches '$Only'." }
$latest = [ordered]@{}
Get-Content $log -Encoding utf8 | ForEach-Object {
    $entry = $_ | ConvertFrom-Json
    if ($entry.ok) { $latest["$($entry.group)|$($entry.name)"] = $entry }
}
$text = @(
    "# Guitar Pro 8's pedals", ''
    'Read from its screen and from the song it saved, each pedal chosen fresh from the menu, so the'
    "numbers are Guitar Pro's starting ones. Which number belongs to which knob is not established:"
    'they are not always in the order the knobs appear on screen.'
)
$group = ''
foreach ($entry in $latest.Values) {
    if ($entry.group -ne $group) {
        $group = $entry.group
        $text += '', "## $group", '', '| Pedal | Id in the file | Saved numbers (0 to 1) | Labels on screen |', '|---|---|---|---|'
    }
    $labels = $entry.controls | Where-Object { $_.type -eq 'Text' -and $_.name } |
        Sort-Object @{ e = { [math]::Floor($_.y / 12) } }, x | ForEach-Object { $_.name }
    $text += "| $($entry.name) | ``$($entry.saved.id)`` | $($entry.saved.parameters) | $($labels -join ', ') |"
}
$text | Set-Content -Encoding utf8 (Join-Path $Out 'pedals.md')

$files = @($latest.Values | ForEach-Object { Join-Path $Out $_.picture } | Where-Object { Test-Path $_ })
if ($files) {
    $pictures = @($files | ForEach-Object { [System.Drawing.Image]::FromFile($_) })
    $cellWidth = ($pictures | Measure-Object Width -Maximum).Maximum
    $cellHeight = ($pictures | Measure-Object Height -Maximum).Maximum + 18
    $columns = [math]::Min(10, $pictures.Count)
    $rows = [math]::Ceiling($pictures.Count / $columns)
    $sheet = New-Object System.Drawing.Bitmap ([int]($columns * $cellWidth)), ([int]($rows * $cellHeight))
    $drawing = [System.Drawing.Graphics]::FromImage($sheet)
    $drawing.Clear([System.Drawing.Color]::White)
    $font = New-Object System.Drawing.Font 'Segoe UI', 11
    for ($n = 0; $n -lt $pictures.Count; $n++) {
        $x = [int](($n % $columns) * $cellWidth)
        $y = [int]([math]::Floor($n / $columns) * $cellHeight)
        $drawing.DrawString([IO.Path]::GetFileNameWithoutExtension($files[$n]), $font, [System.Drawing.Brushes]::Black, $x, $y)
        $drawing.DrawImage($pictures[$n], $x, $y + 18, $pictures[$n].Width, $pictures[$n].Height)
    }
    $sheet.Save((Join-Path $Out 'all-pedals.png'), [System.Drawing.Imaging.ImageFormat]::Png)
    $drawing.Dispose()
    $sheet.Dispose()
    $pictures | ForEach-Object { $_.Dispose() }
}
"Done: $($latest.Count) pedals in $Out"
