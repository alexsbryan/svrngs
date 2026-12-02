# SPDX-License-Identifier: AGPL-3.0-or-later
# The release page joins these lines into one command for an interactive
# PowerShell. The invite is a separate argument, never part of this script.
param($url, $checksum, $publisherText, $archive, $invite);
$ErrorActionPreference = 'Stop';
$pending = $null;
try {
    if ((Get-CimInstance Win32_Processor | Select-Object -First 1).Architecture -ne 9) {
        throw 'This release needs Windows x64. You can still join in your browser.';
    }
    $publisher = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($publisherText));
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
    $signature = Get-AuthenticodeSignature -LiteralPath $candidate;
    if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -cne $publisher) {
        throw 'Windows could not verify the svrngs publisher. Nothing was run.';
    }
    $current = (Get-FileHash -LiteralPath $candidate -Algorithm SHA256).Hash -eq $checksum;
    if ($pending) {
        if (-not $current) { throw 'The download did not match this release. Open your invite again and retry.'; }
        Move-Item -LiteralPath $pending -Destination $program;
    }
    Write-Host 'Opening svrngs…';
    if ($current) { & $program setup $invite $archive; } else { & $program setup $invite; }
    if ($LASTEXITCODE) { throw 'Setup stopped. Read the reason above, then try again from your invitation.'; }
} catch {
    Write-Error $_.Exception.Message;
} finally {
    if ($pending -and (Test-Path -LiteralPath $pending)) { Remove-Item -LiteralPath $pending; }
}
