# SPDX-License-Identifier: AGPL-3.0-or-later
# The release page joins these lines into one command for an interactive
# PowerShell. The invite is a separate argument, never part of this script.
param($url, $checksum, $archive, $invite);
$ErrorActionPreference = 'Stop';
$pending = $null;
try {
    if ((Get-CimInstance Win32_Processor | Select-Object -First 1).Architecture -ne 9) {
        throw 'This release needs Windows x64. You can still join in your browser.';
    }
    $folder = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'svrngs';
    $program = Join-Path $folder 'svrngs.exe';
    $candidate = $program;
    if (-not (Test-Path -LiteralPath $program)) {
        Write-Host 'Downloading svrngs for Windows…';
        New-Item -ItemType Directory -Path $folder -Force | Out-Null;
        $pending = Join-Path $folder "$([Guid]::NewGuid()).exe";
        Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $pending;
        $candidate = $pending;
    }
    if ((Get-FileHash -LiteralPath $candidate -Algorithm SHA256).Hash -ne $checksum) {
        if ($pending) { throw 'The download did not match this release. Open your invite again and retry.'; }
        throw 'The installed copy does not match this release. Open svrngs from Start to join there, or update it and try the setup command again.';
    }
    if ($pending) { Move-Item -LiteralPath $pending -Destination $program; }
    Write-Host 'Opening svrngs…';
    & $program setup $invite $archive;
    if ($LASTEXITCODE) { throw 'Setup stopped. Read the reason above, then try again from your invitation.'; }
} catch {
    Write-Error $_.Exception.Message;
} finally {
    if ($pending -and (Test-Path -LiteralPath $pending)) { Remove-Item -LiteralPath $pending; }
}
