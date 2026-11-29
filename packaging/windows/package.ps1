<#
.SYNOPSIS
Builds Adua's Windows installer and portable zip into dist\release.

.DESCRIPTION
Needs Rust (MSVC), the Windows SDK and WiX 5.0.2:
  dotnet tool install --global wix --version 5.0.2
Signs the exe and the MSI if signing is configured (see sign.ps1).

.PARAMETER SkipBuild
Package the release exe that is already built.
#>
[CmdletBinding()]
param(
    [ValidateSet('x64')]
    [string]$Arch = 'x64',
    [switch]$SkipBuild
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$wixVersion = '5.0.2'
$target = @{ x64 = @{ Triple = 'x86_64-pc-windows-msvc'; Machine = 0x8664 } }[$Arch]

# Runs a native program (cargo, wix) and stops if it fails.
function Invoke-Native([scriptblock]$Command) {
    $ErrorActionPreference = 'Continue'   # judge by the exit code, even if stderr is redirected
    $global:LASTEXITCODE = $null
    & $Command
    if ($LASTEXITCODE -ne 0) { throw "Failed (exit code $LASTEXITCODE): $Command" }
}

# Checks that the exe is a GUI program for the right machine and says it is this version.
function Assert-Exe([string]$Exe, [int]$Machine, [string]$Version) {
    $bytes = [IO.File]::ReadAllBytes($Exe)
    $pe = [BitConverter]::ToInt32($bytes, 0x3C)   # the "PE\0\0" header
    if ([BitConverter]::ToUInt32($bytes, $pe) -ne 0x4550) { throw "$Exe isn't a Windows program." }
    $found = [BitConverter]::ToUInt16($bytes, $pe + 4)
    if ($found -ne $Machine) { throw ('{0} is for machine type 0x{1:X4}, not 0x{2:X4}.' -f $Exe, $found, $Machine) }
    # Subsystem, in the optional header: 2 is GUI, 3 is console.
    if ([BitConverter]::ToUInt16($bytes, $pe + 24 + 68) -ne 2) { throw "$Exe isn't a GUI program: it would open a console." }
    $reported = [Diagnostics.FileVersionInfo]::GetVersionInfo($Exe).ProductVersion
    if ($reported -ne $Version) { throw "$Exe reports version '$reported', not '$Version'. Build it again." }
}

# Clears "no elevation needed" (bit 3 of the summary's Word Count), which WiX sets along with
# the per-user default. Without this, installing for everyone couldn't ask for an administrator.
function Enable-Elevation([string]$Msi) {
    function Invoke-Com($Object, [string]$Name, [string]$Kind, [object[]]$Arguments) {
        $Object.GetType().InvokeMember($Name, $Kind, $null, $Object, $Arguments)
    }
    $installer = New-Object -ComObject WindowsInstaller.Installer
    $database = Invoke-Com $installer OpenDatabase InvokeMethod @($Msi, 1)   # 1: transacted
    $summary = Invoke-Com $database SummaryInformation GetProperty @(1)      # 1 property to change
    $words = Invoke-Com $summary Property GetProperty @(15)
    Invoke-Com $summary Property SetProperty @(15, ($words -band -bnot 8)) | Out-Null
    Invoke-Com $summary Persist InvokeMethod @() | Out-Null
    Invoke-Com $database Commit InvokeMethod @() | Out-Null
    # Let go of the file, so that it can be signed.
    foreach ($object in $summary, $database, $installer) {
        [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($object)
    }
}

$root = (Resolve-Path -LiteralPath "$PSScriptRoot\..\..").ProviderPath
$sign = Join-Path $PSScriptRoot 'sign.ps1'

# Environment variables changed below are put back at the end.
$saved = @{}
$names = @('CARGO_TARGET_DIR', 'RUSTFLAGS', 'CARGO_ENCODED_RUSTFLAGS', 'ADUA_REQUIRE_WINRES')
$names | ForEach-Object { $saved[$_] = [Environment]::GetEnvironmentVariable($_) }
# A relative CARGO_TARGET_DIR is relative to where the script was started.
if ($env:CARGO_TARGET_DIR) {
    $env:CARGO_TARGET_DIR = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($env:CARGO_TARGET_DIR)
}

Push-Location -LiteralPath $root
try {
    $metadata = Invoke-Native { cargo metadata --locked --no-deps --format-version 1 } | ConvertFrom-Json
    $version = ($metadata.packages | Where-Object { $_.name -eq 'adua' }).version
    $targetDir = $metadata.target_directory
    $exe = Join-Path $targetDir "$($target.Triple)\release\adua.exe"

    if (-not $SkipBuild) {
        # Keep signing secrets away from the build: build scripts and macros could read them.
        $secrets = @(Get-ChildItem env:ADUA_SIGN_*)
        try {
            $secrets | ForEach-Object { Remove-Item "env:$($_.Name)" }
            # Link the C runtime statically. With --target, RUSTFLAGS leave the host's build
            # scripts and proc-macros alone.
            $env:RUSTFLAGS = "$env:RUSTFLAGS -C target-feature=+crt-static".Trim()
            $env:CARGO_ENCODED_RUSTFLAGS = $null   # would override RUSTFLAGS
            $env:ADUA_REQUIRE_WINRES = '1'
            Invoke-Native { cargo build --release --locked --target $target.Triple --package adua --bin adua }
        } finally {
            $secrets | ForEach-Object { [Environment]::SetEnvironmentVariable($_.Name, $_.Value) }
        }
    }
    if (-not (Test-Path -LiteralPath $exe)) { throw "$exe doesn't exist. Run without -SkipBuild." }
    Assert-Exe $exe $target.Machine $version

    $wix = Get-Command wix -CommandType Application -ErrorAction SilentlyContinue |
        Select-Object -First 1 -ExpandProperty Source
    if (-not $wix) { $wix = Join-Path $HOME '.dotnet\tools\wix.exe' }
    if (-not (Test-Path -LiteralPath $wix)) {
        throw "WiX wasn't found: dotnet tool install --global wix --version $wixVersion"
    }
    $found = Invoke-Native { & $wix --version }
    if ($found -notlike "$wixVersion*") { throw "WiX $wixVersion is needed; $wix is $found." }
    $extension = 'WixToolset.UI.wixext'
    if (@(Invoke-Native { & $wix extension list --global }) -notcontains "$extension $wixVersion") {
        Invoke-Native { & $wix extension add --global "$extension/$wixVersion" }
    }

    # The zip's folder, which also holds the signed copy of the exe that goes into the MSI.
    $name = "adua-$version-windows-$Arch"
    $work = Join-Path $targetDir "package\$Arch"
    $folder = Join-Path $work "$name-portable"
    $output = Join-Path $root 'dist\release'
    # Only the working folder is emptied: dist may hold other versions' packages.
    if (Test-Path -LiteralPath $work) { Remove-Item -LiteralPath $work -Recurse -Force }
    New-Item -ItemType Directory -Force $folder, $output | Out-Null
    Copy-Item -LiteralPath $exe, 'README.md', 'LICENSE' -Destination $folder
    $staged = Join-Path $folder 'adua.exe'
    & $sign $staged

    $msi = Join-Path $output "$name.msi"
    $msiVersion = $version -replace '[-+].*$'   # an MSI version is numbers only
    Invoke-Native {
        & $wix build "$PSScriptRoot\adua.wxs" -arch $Arch -d "Version=$msiVersion" -d "ExePath=$staged" `
            -ext "$extension/$wixVersion" -pdbtype none -intermediatefolder "$work\obj" -out $msi `
            -sw1008   # "FindRelatedProducts is being suppressed": adua.wxs means to
    }
    Enable-Elevation $msi
    & $sign $msi

    # Zip entries are added one by one to get "/" in their names under Windows PowerShell too.
    Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
    $zip = Join-Path $output "$name-portable.zip"
    if (Test-Path -LiteralPath $zip) { Remove-Item -LiteralPath $zip -Force }   # 'Create' won't overwrite
    $archive = [IO.Compression.ZipFile]::Open($zip, 'Create')
    try {
        foreach ($file in Get-ChildItem -LiteralPath $folder -File) {
            [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $file.FullName, "$name-portable/$($file.Name)")
        }
    } finally {
        $archive.Dispose()
    }

    # sha256sum's format: lower-case hash, two spaces, bare name, LF.
    $sums = foreach ($file in $msi, $zip) {
        "{0}  {1}`n" -f (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant(), (Split-Path $file -Leaf)
    }
    [IO.File]::WriteAllText((Join-Path $output 'SHA256SUMS.txt'), ($sums -join ''))
    Write-Host "Packaged Adua $version in $output"
    Get-ChildItem -LiteralPath $output | Format-Table Name, Length -AutoSize | Out-Host
} finally {
    Pop-Location
    $names | ForEach-Object { [Environment]::SetEnvironmentVariable($_, $saved[$_]) }
}
