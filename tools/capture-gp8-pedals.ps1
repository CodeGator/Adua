<#
.SYNOPSIS
Takes a picture of each of Guitar Pro 8's effect pedals, notes its id and starting numbers, and finds
which saved number each knob, slider and switch is.

.DESCRIPTION
For our own notes on how Guitar Pro 8 behaves. It works only through what Guitar Pro shows on screen
and the song it saves; it never reads Guitar Pro's program files (see docs/handoff.md). The pictures
are Guitar Pro's artwork: they stay in shots\, which Git ignores.

The numbers are not saved in the order the controls appear on screen, so each control is moved to a
place of its own, the song saved, and the numbers compared. What a value alone doesn't single out is
moved by itself, and each switch is clicked, saved and clicked back.

It takes over the screen, keyboard and mouse for about a quarter of an hour, so leave the computer alone.
It stops by itself if Guitar Pro is no longer in front.

Before running it:
  1. In Guitar Pro 8, open a scratch copy of a .gp song and save it (Ctrl+S must save without asking).
  2. In the Track panel, open the first sound, with a pedal in the third slot of its effect chain.
  3. Leave the Guitar Pro window 1276 x 1102 pixels, or give -NameX, -IconX and -SlotY.

A pedal already done is skipped, so it can be run again after stopping. pedals.md is rewritten from
everything done so far.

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
$knobLog = Join-Path $Out 'knobs.jsonl'

# Names the screen doesn't give away: a label over its knob where the others' are under them, a control
# with no label of its own, or a saved number with no control. By saved number, as of Guitar Pro 8.1.5.
$corrections = @{
    'Distortion|Blues'          = @{ 2 = 'TONE' }
    'Distortion|Preamp'         = @{ 2 = 'TONE' }
    'Distortion|Screamer'       = @{ 2 = 'TONE' }
    'Distortion|Classic'        = @{ 3 = 'LEVEL' }
    'Modulation|B-Chorus'       = @{ 3 = 'LEVEL' }
    'Modulation|Stone'          = @{ 3 = '(nothing on the pedal)' }
    'Pitch|Octaver'             = @{ 3 = 'DIRECT LEVEL' }
    'EQ|P-Volume'               = @{ 1 = 'FILTER (foot slider)' }
    'Wah|Jimi'                  = @{ 1 = 'FILTER (foot slider)' }
    'Wah|Baby'                  = @{ 1 = 'FILTER (foot slider)' }
    'Wah|Horse'                 = @{ 1 = 'FILTER (foot slider)' }
    'Wah|Vintage'               = @{ 1 = 'FILTER (foot slider)' }
    'Guitar Amp|Modern'         = @{ 1 = 'channel switch LEAD / CRUNCH / CLEAN' }
    'Guitar Amp|Rotary'         = @{
        1 = 'MODE'; 2 = 'Tube GAIN'; 3 = 'Room AMOUNT'; 4 = 'ROTOR'
        5 = 'Bass Rotation, left'; 6 = 'Bass Rotation, right'; 7 = 'Treble Rotation, left'; 8 = 'Treble Rotation, right'
        9 = 'Bass Transmission, left'; 10 = 'Bass Transmission, right'
        11 = 'Treble Transmission, left'; 12 = 'Treble Transmission, right'; 13 = 'Global LEVEL'
    }
    'Bass Amp|Classic'          = @{ 2 = 'Ultra Lo box'; 3 = 'Ultra Hi box' }
    'Bass Amp|Aural'            = @{
        4 = 'EQ slider 1'; 5 = 'FREQUENCY 1'; 6 = 'EQ slider 2'; 7 = 'FREQUENCY 2'
        8 = 'EQ slider 3'; 9 = 'FREQUENCY 3'; 10 = 'EQ slider 4'; 11 = 'FREQUENCY 4'
    }
    'Dynamics (studio)|Analog'  = @{
        1 = 'Gate Threshold'; 2 = 'Gate Ratio'; 3 = 'Threshold'; 4 = 'Ratio'
        5 = 'Attack'; 6 = 'Release'; 7 = 'Output Gain'; 8 = 'Limiter Threshold'
    }
    'Equalizer (studio)|10-Band' = @{ 1 = 'Global Boost'; 2 = 'Low Cut box'; 3 = 'Input Gain' }
    'Equalizer (studio)|15-Band' = @{ 1 = 'Global Boost'; 2 = 'Low Cut box'; 3 = 'Input Gain' }
}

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
# Chooses the effect $i of group $g from the third slot's menu, and leaves its pedal open.
function Select-Pedal([int]$g, [int]$i) {
    if (Get-Popup) { Send-Key 0x1B 350 }
    # Open the slot's menu, go down to the group, into it, and down to the effect.
    Send-Click $nameAtX $slotAtY
    for ($k = 0; $k -le $g; $k++) { Send-Key 0x28 90 }
    Send-Key 0x27 250
    for ($k = 0; $k -lt $i; $k++) { Send-Key 0x28 90 }
    Send-Key 0x0D 800
}
function Open-Popup {
    $popup = Get-Popup
    if (-not $popup) {
        Send-Click $iconAtX $slotAtY
        Start-Sleep -Milliseconds 500
        $popup = Get-Popup
    }
    $popup
}
function Save-Song {
    $before = (Get-Item $Song).LastWriteTime
    Send-Save
    $waited = 0
    while ((Get-Item $Song).LastWriteTime -eq $before -and $waited -lt 40) { Start-Sleep -Milliseconds 150; $waited++ }
    if ($waited -ge 40) { throw 'The song was not saved.' }
    Start-Sleep -Milliseconds 300
    Read-Saved
}
# The open pedal's labels, and the knobs, sliders and switches that can be moved.
function Get-Movable {
    $popup = Get-Popup
    $all = [System.Windows.Automation.AutomationElement]::FromHandle($popup.Handle).FindAll(
        [System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
    $labels = @(); $knobs = @(); $switches = @()
    foreach ($element in $all) {
        $now = $element.Current
        $type = $now.ControlType.ProgrammaticName -replace 'ControlType\.', ''
        $box = $now.BoundingRectangle
        $at = @{ x = $box.X + $box.Width / 2; y = $box.Y + $box.Height / 2 }
        if ($type -eq 'Text' -and $now.Name) { $labels += $at + @{ name = $now.Name } }
        if ($type -eq 'CheckBox') { $switches += $at }
        if ($type -eq 'Custom' -or $type -eq 'Slider') {
            $pattern = $null
            if ($element.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern, [ref]$pattern) -or
                $element.TryGetCurrentPattern([System.Windows.Automation.RangeValuePattern]::Pattern, [ref]$pattern)) {
                $knobs += $at + @{ type = $type; pattern = $pattern; value = "$($pattern.Current.Value)" }
            }
        }
    }
    @{
        x = $popup.X; y = $popup.Y; labels = $labels; switches = $switches
        knobs = @($knobs | Sort-Object @{ e = { [math]::Floor($_.y / 20) } }, @{ e = { $_.x } })
    }
}
# A knob's value runs to 10000, a slider's to 100.
function Get-Full($knob) { if ($knob.type -eq 'Slider') { 100 } else { 10000 } }
function Set-Knob($knob, [double]$share) {
    $want = [int][math]::Round((Get-Full $knob) * $share)
    if ($knob.pattern -is [System.Windows.Automation.ValuePattern]) { $knob.pattern.SetValue("$want") }
    else { $knob.pattern.SetValue([double]$want) }
    Start-Sleep -Milliseconds 80
}
# Saves with the pedal closed, as its window swallows Ctrl+S, then opens it again. Returns the numbers.
function Save-Numbers([string]$id) {
    Send-Key 0x1B 350
    $saved = Save-Song
    if ($saved.id -ne $id) { throw "The file has $($saved.id), not $id." }
    if (-not (Open-Popup)) { throw 'Its pedal did not open again.' }
    @($saved.parameters -split ' ' | Where-Object { $_ -ne '' } |
        ForEach-Object { [double]::Parse($_, [Globalization.CultureInfo]::InvariantCulture) })
}
# Which numbers, counted from 1, differ.
function Compare-Numbers($old, $new) {
    for ($p = 0; $p -lt $new.Count; $p++) { if ([math]::Abs($old[$p] - $new[$p]) -gt 0.001) { $p + 1 } }
}
# The labels are all under their controls on some pedals and all over them on others: take whichever
# names more of them.
function Get-Labels($things, $labels) {
    $best = $null
    foreach ($way in 1, -1) {
        $names = @(); $far = 0
        foreach ($t in $things) {
            $near = $labels |
                Where-Object { $_.name -notin 'Off', 'On' -and [math]::Abs($_.x - $t.x) -lt 26 -and ($_.y - $t.y) * $way -gt 0 -and ($_.y - $t.y) * $way -lt 60 } |
                Sort-Object { [math]::Abs($_.y - $t.y) + [math]::Abs($_.x - $t.x) } | Select-Object -First 1
            if ($near) { $names += $near.name; $far += [math]::Abs($near.y - $t.y) } else { $names += '?' }
        }
        $count = @($names | Where-Object { $_ -ne '?' } | Sort-Object -Unique).Count
        if (-not $best -or $count -gt $best.count -or ($count -eq $best.count -and $far -lt $best.far)) {
            $best = @{ names = $names; count = $count; far = $far }
        }
    }
    $best.names
}
# Finds which saved number each control of the open pedal is.
function Measure-Pedal([string]$id) {
    $start = Get-Movable
    $count = $start.knobs.Count
    # Every knob and slider to a place of its own, so that its number can be told by its value.
    for ($n = 0; $n -lt $count; $n++) { Set-Knob $start.knobs[$n] (0.04 + 0.9 * $n / [math]::Max($count - 1, 1)) }
    Start-Sleep -Milliseconds 150
    $moved = Get-Movable
    $numbers = @(Save-Numbers $id)
    $places = @{}
    for ($n = 0; $n -lt $count; $n++) {
        $share = [double]$moved.knobs[$n].value / (Get-Full $moved.knobs[$n])
        $places[$n] = @(for ($p = 0; $p -lt $numbers.Count; $p++) { if ([math]::Abs($numbers[$p] - $share) -le 0.006) { $p + 1 } })
    }
    # One its value didn't single out is moved alone, to see which number follows.
    for ($n = 0; $n -lt $count; $n++) {
        if ($places[$n].Count -eq 1) { continue }
        $old = $numbers
        foreach ($share in 1.0, 0.0) {
            Set-Knob (Get-Movable).knobs[$n] $share
            $numbers = @(Save-Numbers $id)
            $places[$n] = @(Compare-Numbers $old $numbers)
            if ($places[$n].Count) { break }
        }
    }
    # Each switch is clicked, saved, and clicked back. Setting one through UI Automation changes
    # its picture but not the song, so it has to be a real click.
    $flips = @()
    foreach ($flip in $moved.switches) {
        $old = $numbers
        Send-Click ([int]$flip.x) ([int]$flip.y)
        $numbers = @(Save-Numbers $id)
        $flips += , @(Compare-Numbers $old $numbers)
        Send-Click ([int]$flip.x) ([int]$flip.y)
        $numbers = @(Save-Numbers $id)
    }
    $knobNames = @(Get-Labels $moved.knobs $moved.labels)
    $switchNames = @(Get-Labels $moved.switches $moved.labels)
    $controls = @(
        for ($n = 0; $n -lt $count; $n++) {
            $knob = $moved.knobs[$n]
            [ordered]@{
                kind = $(if ($knob.type -eq 'Slider') { 'slider' } else { 'knob' }); label = $knobNames[$n]
                x = [int]($knob.x - $moved.x); y = [int]($knob.y - $moved.y); numbers = @($places[$n])
            }
        }
        for ($n = 0; $n -lt $moved.switches.Count; $n++) {
            $flip = $moved.switches[$n]
            [ordered]@{
                kind = 'switch'; label = $switchNames[$n]
                x = [int]($flip.x - $moved.x); y = [int]($flip.y - $moved.y); numbers = @($flips[$n])
            }
        }
    )
    $used = @($controls | ForEach-Object { $_.numbers })
    [ordered]@{
        count     = $numbers.Count
        controls  = $controls
        labels    = @($moved.labels | ForEach-Object { [ordered]@{ name = $_.name; x = [int]($_.x - $moved.x); y = [int]($_.y - $moved.y) } })
        unmatched = @(for ($p = 1; $p -le $numbers.Count; $p++) { if ($used -notcontains $p) { $p } })
    }
}
# The newest entry for each pedal in one of the logs.
function Read-Log([string]$path) {
    $entries = [ordered]@{}
    if (Test-Path $path) {
        Get-Content $path -Encoding utf8 | Where-Object { $_.Trim() } | ForEach-Object {
            $entry = $_ | ConvertFrom-Json
            if ($null -eq $entry.ok -or $entry.ok) { $entries["$($entry.group)|$($entry.name)"] = $entry }
        }
    }
    $entries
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

$captured = Read-Log $log
$matched = Read-Log $knobLog
$bad = 0
$g = -1
foreach ($line in $menu) {
    $g++
    $group, $rest = $line -split ': ', 2
    $items = $rest -split ', '
    for ($i = 0; $i -lt $items.Count; $i++) {
        $name = $items[$i]
        $key = "$group|$name"
        if ($name -notlike $Only -or ($captured[$key] -and $matched[$key])) { continue }
        try {
            # Another pedal first, so that this one starts afresh.
            if ($g -eq 0 -and $i -eq 0) { Select-Pedal 0 1 } else { Select-Pedal 0 0 }
            Select-Pedal $g $i
            $popup = Open-Popup
            if (-not $popup) { throw 'Its pedal did not open.' }
            $shown = Get-SlotName
            if ($shown -ne $name) { throw "The slot shows $shown." }
            $file = (("$group-$name") -replace '[^\w\- +]', '' -replace ' ', '-') + '.png'
            Save-Picture $popup (Join-Path $Out $file)
            $controls = @(Get-Controls $popup)
            Send-Key 0x1B 400
            $saved = Save-Song
            if (-not $saved) { throw 'The saved song has no third pedal.' }
            if (-not $captured[$key]) {
                $entry = [ordered]@{ group = $group; name = $name; ok = $true; shown = $shown; picture = $file; saved = $saved; controls = $controls }
                $entry | ConvertTo-Json -Compress -Depth 5 | Add-Content -Encoding utf8 $log
            }
            if (-not (Open-Popup)) { throw 'Its pedal did not open again.' }
            $found = Measure-Pedal $saved.id
            Send-Key 0x1B 350
            $entry = [ordered]@{ group = $group; name = $name; id = $saved.id } + $found
            $entry | ConvertTo-Json -Compress -Depth 5 | Add-Content -Encoding utf8 $knobLog
            $pairs = $found.controls | Where-Object { $_.numbers.Count } | ForEach-Object { "$($_.numbers -join '+')=$($_.label)" }
            "$group / $name : id=$($saved.id) numbers=$($saved.parameters) : $($pairs -join ', ') unmatched: $($found.unmatched -join ',')"
            $bad = 0
        }
        catch {
            "$group / $name : FAILED: $($_.Exception.Message)"
            Assert-Front
            $bad++
            if ($bad -ge 3) { throw 'Three in a row went wrong; stopping.' }
        }
    }
}

# A table of everything captured so far, and all the pictures on one sheet.
if (-not (Test-Path $log)) { throw "Nothing captured: no pedal matches '$Only'." }
$latest = Read-Log $log
$matched = Read-Log $knobLog
$text = @(
    "# Guitar Pro 8's pedals", ''
    'Read from its screen and from the song it saved, each pedal chosen fresh from the menu, so the'
    "numbers are Guitar Pro's starting ones. Which control each number is follows the tables, in the"
    'order the file has them.'
)
$group = ''
$ordered = [ordered]@{}
foreach ($line in $menu) {
    $group, $rest = $line -split ': ', 2
    foreach ($name in $rest -split ', ') { if ($latest["$group|$name"]) { $ordered["$group|$name"] = $latest["$group|$name"] } }
}
$latest = $ordered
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
$text += '', '## Which saved number is which control', '', 'Each was found by moving that control and saving. On/off is saved separately, as `<Bypass />`.'
$group = ''
foreach ($key in $latest.Keys) {
    $entry = $matched[$key]
    if (-not $entry) { continue }
    if ($entry.group -ne $group) {
        $group = $entry.group
        $text += '', "### $group", ''
    }
    $names = @{}
    foreach ($control in $entry.controls) { foreach ($number in $control.numbers) { $names[[int]$number] = $control.label } }
    if ($corrections[$key]) { foreach ($number in $corrections[$key].Keys) { $names[[int]$number] = $corrections[$key][$number] } }
    $list = for ($p = 1; $p -le $entry.count; $p++) { "$p $(if ($names[$p]) { $names[$p] } else { '?' })" }
    $text += "- **$($entry.name)** (``$($entry.id)``): $($list -join ', ')"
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
