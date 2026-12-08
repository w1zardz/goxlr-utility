#Requires -Version 5.1
[CmdletBinding()]
param(
    [switch]$FailOnChanges
)
$ErrorActionPreference = 'Stop'

# Silently reuse cached GitHub token from Git Credential Manager for higher API rate limits.
if ([string]::IsNullOrWhiteSpace($env:GITHUB_TOKEN)) {
    $gcm = 'C:\Program Files\Git\mingw64\bin\git-credential-manager.exe'
    if (Test-Path -LiteralPath $gcm) {
        try {
            $psi = New-Object Diagnostics.ProcessStartInfo($gcm, 'get')
            $psi.RedirectStandardInput = $true
            $psi.RedirectStandardOutput = $true
            $psi.RedirectStandardError = $true
            $psi.UseShellExecute = $false
            $psi.EnvironmentVariables['GCM_INTERACTIVE'] = 'never'
            $proc = [Diagnostics.Process]::Start($psi)
            $proc.StandardInput.Write("protocol=https`nhost=github.com`nusername=w1zardz`n`n")
            $proc.StandardInput.Close()
            $out = $proc.StandardOutput.ReadToEnd()
            $proc.WaitForExit()
            $tok = ($out -split "`r?`n" | Where-Object { $_ -like 'password=*' } | Select-Object -First 1) -replace '^password=', ''
            if (-not [string]::IsNullOrWhiteSpace($tok)) {
                $env:GITHUB_TOKEN = $tok
            }
        } catch {
            # Fallback to unauthenticated API if GCM is unavailable.
        }
    }
}

$scriptPath = Join-Path $PSScriptRoot 'monitor_ecosystem.py'
$pyArgs = @($scriptPath)
if ($FailOnChanges) { $pyArgs += '--fail-on-changes' }

$python = Get-Command python -ErrorAction SilentlyContinue
if (-not $python) { $python = Get-Command py -ErrorAction SilentlyContinue }
if (-not $python) { throw 'Python 3 is required to run monitor_ecosystem.py.' }

& $python.Source @pyArgs
exit $LASTEXITCODE
