# SPDX-License-Identifier: AGPL-3.0-or-later
$ErrorActionPreference = 'Stop'
trap {
    [Console]::Error.WriteLine($_.Exception.Message)
    exit 1
}
$program = $env:SVRNGS_SETUP_PROGRAM
$sid = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$task = "svrngs-$sid"
if (-not $program) {
    # The old node can release its lock one moment before the task exits.
    $until = [DateTime]::UtcNow.AddSeconds(10)
    while ((Get-ScheduledTask -TaskName $task).State -eq 'Running') {
        if ([DateTime]::UtcNow -ge $until) { throw 'The previous svrngs task is still running.' }
        Start-Sleep -Milliseconds 100
    }
    Start-ScheduledTask -TaskName $task
    exit
}

# Relaunch only after apply_update put verified new bytes in place. A
# normal stop still ends the task. Paths are data, even with quotes.
$exeText = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($program))
$dataText = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($env:SVRNGS_SETUP_DATA))
$logText = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($env:SVRNGS_SETUP_LOG))
$watch = @"
`$exe = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('$exeText'))
`$env:SVRNGS_DIR = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('$dataText'))
`$log = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('$logText'))
# Even a headless console has terminal input. With that input, bare svrngs
# opens home instead of running the node, then asks this same task to start.
do {
    @() | & `$exe 2>&1 | Out-File -LiteralPath `$log -Append -Encoding utf8
} while (`$LASTEXITCODE -eq $env:SVRNGS_REPLACED)
exit `$LASTEXITCODE
"@
$watch = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($watch))
$conhost = Join-Path ([Environment]::SystemDirectory) 'conhost.exe'
$powershell = Join-Path $PSHOME 'powershell.exe'
$arguments = '--headless "{0}" -NoProfile -NonInteractive -EncodedCommand {1}' -f $powershell, $watch
$action = New-ScheduledTaskAction -Execute $conhost -Argument $arguments
$trigger = New-ScheduledTaskTrigger -AtLogOn -User $sid
$principal = New-ScheduledTaskPrincipal -UserId $sid -LogonType Interactive -RunLevel Limited
$settings = New-ScheduledTaskSettingsSet -ExecutionTimeLimit ([TimeSpan]::Zero) `
    -MultipleInstances IgnoreNew -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries
Register-ScheduledTask -TaskName $task -Action $action -Trigger $trigger `
    -Principal $principal -Settings $settings -Force | Out-Null

# Start menu points at the stable per-user path, including after an update.
$programs = [Environment]::GetFolderPath('Programs')
$shell = New-Object -ComObject WScript.Shell
$shortcut = $shell.CreateShortcut((Join-Path $programs 'svrngs.lnk'))
$shortcut.TargetPath = $conhost
$shortcut.Arguments = '--headless "{0}" open' -f $program
$shortcut.Save()
