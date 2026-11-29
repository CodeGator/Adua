<#
.SYNOPSIS
Authenticode-signs files (SHA-256, timestamped) and verifies the signatures.

.DESCRIPTION
Environment variables choose how. Set all of one group, or none (the files then stay unsigned).

A certificate file:
  ADUA_SIGN_PFX_BASE64           the .pfx file, base64
  ADUA_SIGN_PFX_PASSWORD         its password

Azure Artifact Signing (formerly Trusted Signing); needs the .NET 10 runtime or later:
  ADUA_SIGN_AZURE_TENANT_ID      the app registration that signs
  ADUA_SIGN_AZURE_CLIENT_ID
  ADUA_SIGN_AZURE_CLIENT_SECRET
  ADUA_SIGN_AZURE_ENDPOINT       such as https://weu.codesigning.azure.net
  ADUA_SIGN_AZURE_ACCOUNT        the signing account's name
  ADUA_SIGN_AZURE_PROFILE        the certificate profile's name

.EXAMPLE
.\sign.ps1 adua.exe adua.msi
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory, ValueFromRemainingArguments)]
    [string[]]$Path
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$ProgressPreference = 'SilentlyContinue'   # Windows PowerShell downloads slowly otherwise

# Microsoft's signtool plug-in, from nuget.org. Update the version and the hash together.
$clientVersion = '1.0.151'
$clientSha256 = '35375a4bc4e1102da729fc3d8d9925f774c3baae6b8b7ff6398d948ca9ab0d8a'

$files = @($Path | ForEach-Object { (Resolve-Path -LiteralPath $_).ProviderPath })

function Get-Setting([string]$Name) { [Environment]::GetEnvironmentVariable($Name) }

$pfxNames = 'ADUA_SIGN_PFX_BASE64', 'ADUA_SIGN_PFX_PASSWORD'
$azureNames = 'TENANT_ID', 'CLIENT_ID', 'CLIENT_SECRET', 'ENDPOINT', 'ACCOUNT', 'PROFILE' |
    ForEach-Object { "ADUA_SIGN_AZURE_$_" }
$usePfx = @($pfxNames | Where-Object { Get-Setting $_ }).Count -gt 0
$useAzure = @($azureNames | Where-Object { Get-Setting $_ }).Count -gt 0

if (-not ($usePfx -or $useAzure)) {
    $message = "Signing isn't configured: left unsigned: $(($files | Split-Path -Leaf) -join ', ')"
    if ($env:GITHUB_ACTIONS -eq 'true') { Write-Host "::warning::$message" } else { Write-Warning $message }
    return
}
if ($usePfx -and $useAzure) {
    throw 'Both ADUA_SIGN_PFX_* and ADUA_SIGN_AZURE_* are set. Configure only one way of signing.'
}
$needed = if ($usePfx) { $pfxNames } else { $azureNames }
$missing = @($needed | Where-Object { -not (Get-Setting $_) })
if ($missing) { throw "Signing is only partly configured. Not set: $($missing -join ', ')" }
# Windows PowerShell can't pass a quote to a program intact, and pieces could end up in errors.
if ($usePfx -and $env:ADUA_SIGN_PFX_PASSWORD.Contains('"')) {
    throw "The .pfx password can't contain a double quote."
}

$signtool = Get-Command signtool.exe -CommandType Application -ErrorAction SilentlyContinue |
    Select-Object -First 1 -ExpandProperty Source
if (-not $signtool) {
    # The newest Windows SDK that has it.
    $signtool = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.*\x64\signtool.exe" -ErrorAction SilentlyContinue |
        Sort-Object { [version]$_.Directory.Parent.Name } |
        Select-Object -Last 1 -ExpandProperty FullName
}
if (-not $signtool) { throw "signtool.exe wasn't found. Install the Windows SDK." }

function Invoke-SignTool([string[]]$Arguments) {
    $ErrorActionPreference = 'Continue'   # judge by the exit code, even if stderr is redirected
    & $signtool @Arguments
    # The arguments aren't shown: they can hold the password.
    if ($LASTEXITCODE -ne 0) { throw "signtool $($Arguments[0]) failed with exit code $LASTEXITCODE." }
}

$temp = Join-Path ([IO.Path]::GetTempPath()) "adua-sign-$([guid]::NewGuid())"
$azureEnvironment = 'AZURE_TENANT_ID', 'AZURE_CLIENT_ID', 'AZURE_CLIENT_SECRET'
$saved = @{}
$azureEnvironment | ForEach-Object { $saved[$_] = Get-Setting $_ }
New-Item -ItemType Directory $temp | Out-Null
try {
    if ($usePfx) {
        $pfx = Join-Path $temp 'certificate.pfx'
        [IO.File]::WriteAllBytes($pfx, [Convert]::FromBase64String($env:ADUA_SIGN_PFX_BASE64))
        $timestamp = 'http://timestamp.digicert.com'
        $method = '/f', $pfx, '/p', $env:ADUA_SIGN_PFX_PASSWORD
    } else {
        $package = Join-Path $temp 'client.zip'
        $id = 'microsoft.artifactsigning.client'
        [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
        Invoke-WebRequest "https://api.nuget.org/v3-flatcontainer/$id/$clientVersion/$id.$clientVersion.nupkg" -OutFile $package -UseBasicParsing
        if ((Get-FileHash -LiteralPath $package -Algorithm SHA256).Hash -ne $clientSha256) {
            throw "The download of $id $clientVersion doesn't have the expected SHA-256."
        }
        Expand-Archive -LiteralPath $package -DestinationPath (Join-Path $temp 'client')
        $metadata = Join-Path $temp 'metadata.json'
        $json = @{
            Endpoint               = $env:ADUA_SIGN_AZURE_ENDPOINT
            CodeSigningAccountName = $env:ADUA_SIGN_AZURE_ACCOUNT
            CertificateProfileName = $env:ADUA_SIGN_AZURE_PROFILE
        } | ConvertTo-Json
        [IO.File]::WriteAllText($metadata, $json)
        # The plug-in signs in with these standard variables.
        foreach ($name in $azureEnvironment) {
            [Environment]::SetEnvironmentVariable($name, (Get-Setting "ADUA_SIGN_$name"))
        }
        $timestamp = 'http://timestamp.acs.microsoft.com'
        $method = '/dlib', (Join-Path $temp 'client\bin\x64\Azure.CodeSigning.Dlib.dll'), '/dmdf', $metadata
    }
    $options = '/fd', 'SHA256', '/tr', $timestamp, '/td', 'SHA256', '/d', 'Adua', '/du', 'https://github.com/CodeGator/Adua'
    Invoke-SignTool (@('sign') + $options + $method + $files)
    # /pa: as Windows checks downloaded programs. /tw: complain about a missing timestamp.
    Invoke-SignTool (@('verify', '/pa', '/tw') + $files)
} finally {
    foreach ($name in $azureEnvironment) { [Environment]::SetEnvironmentVariable($name, $saved[$name]) }
    Remove-Item -LiteralPath $temp -Recurse -Force -ErrorAction SilentlyContinue
}
