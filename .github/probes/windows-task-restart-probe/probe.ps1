# SPDX-License-Identifier: AGPL-3.0-or-later
# Does Task Scheduler start a per-user task's program again once it ends
# (issue #6, Keeper on Windows)? systemd's Restart= and launchd's KeepAlive
# do; Keeper keeps a program running by one of them. Each case is its own
# task, all watched for $Watch seconds, every start a line in its log:
#
#   exit0    exits 0 after 20 s, restart-on-failure set
#   exit1    exits 1 after 20 s, restart-on-failure set
#   killed   runs on, killed at 30 s, restart-on-failure set
#   repeat   exits 1 after 20 s, a trigger repeating every minute, one at a time
#   control  exits 1 after 20 s, nothing set: must start exactly once, or the
#            count of starts is not to be read
#
# Also said: each program's parent and its parent's name (who a kept job's
# holders descend from), and the settings' default ExecutionTimeLimit.
#
#   pwsh -File probe.ps1 -Out C:\taskprobe

param([string]$Out = 'C:\taskprobe', [int]$Watch = 300)
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force $Out | Out-Null
$said = Join-Path $Out 'said.txt'
function Say([string]$line) { $line | Tee-Object -Append $said }

$defaults = New-ScheduledTaskSettingsSet
Say "default ExecutionTimeLimit=$($defaults.ExecutionTimeLimit) MultipleInstances=$($defaults.MultipleInstances) RestartCount=$($defaults.RestartCount)"

$me = [Security.Principal.WindowsIdentity]::GetCurrent().Name
# S4U: the runner's account has no interactive session to start in.
$principal = New-ScheduledTaskPrincipal -UserId $me -LogonType S4U -RunLevel Limited
$cases = [ordered]@{
  exit0   = @{ code = 0; sleep = 20; restart = $true; repeat = $false }
  exit1   = @{ code = 1; sleep = 20; restart = $true; repeat = $false }
  killed  = @{ code = 0; sleep = 900; restart = $true; repeat = $false }
  repeat  = @{ code = 1; sleep = 20; restart = $false; repeat = $true }
  control = @{ code = 1; sleep = 20; restart = $false; repeat = $false }
}
foreach ($name in $cases.Keys) {
  $c = $cases[$name]
  $log = Join-Path $Out "$name.log"
  $line = "Add-Content -Path '$log' -Value ((Get-Date -Format o) + ' pid=' + `$PID + ' parent=' + (Get-CimInstance Win32_Process -Filter ('ProcessId=' + `$PID)).ParentProcessId); Start-Sleep $($c.sleep); exit $($c.code)"
  $action = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument "-NoProfile -NonInteractive -Command `"$line`""
  $settings = @{ ExecutionTimeLimit = [TimeSpan]::Zero; MultipleInstances = 'IgnoreNew'; AllowStartIfOnBatteries = $true; DontStopIfGoingOnBatteries = $true }
  if ($c.restart) { $settings.RestartCount = 5; $settings.RestartInterval = New-TimeSpan -Minutes 1 }
  $set = New-ScheduledTaskSettingsSet @settings
  $task = @{ TaskName = "svrngs-probe-$name"; Action = $action; Settings = $set; Principal = $principal }
  if ($c.repeat) {
    $task.Trigger = New-ScheduledTaskTrigger -Once -At (Get-Date).AddSeconds(5) -RepetitionInterval (New-TimeSpan -Minutes 1) -RepetitionDuration (New-TimeSpan -Hours 1)
  }
  Register-ScheduledTask @task | Out-Null
  if (-not $c.repeat) { Start-ScheduledTask -TaskName "svrngs-probe-$name" }
  Say "registered $($name): $($c | ConvertTo-Json -Compress)"
}

Start-Sleep 30
$first = Get-Content (Join-Path $Out 'killed.log') -ErrorAction SilentlyContinue | Select-Object -First 1
if ($first -match 'pid=(\d+)') { Stop-Process -Id $Matches[1] -Force; Say "killed pid $($Matches[1]) at 30 s" }
else { Say "could-not-judge killed: no start logged by 30 s" }
Start-Sleep ($Watch - 30)

foreach ($name in $cases.Keys) {
  $log = Join-Path $Out "$name.log"
  $starts = @(Get-Content $log -ErrorAction SilentlyContinue)
  $info = Get-ScheduledTaskInfo -TaskName "svrngs-probe-$name"
  Say "$name starts=$($starts.Count) last_result=$($info.LastTaskResult) missed=$($info.NumberOfMissedRuns)"
  $starts | ForEach-Object { Say "  $_" }
  foreach ($p in ($starts | ForEach-Object { if ($_ -match 'parent=(\d+)') { $Matches[1] } } | Select-Object -Unique)) {
    $parent = Get-CimInstance Win32_Process -Filter "ProcessId=$p" -ErrorAction SilentlyContinue
    Say "  parent $p is $(if ($parent) { $parent.Name + ' ' + $parent.CommandLine } else { 'gone' })"
  }
}
$verdict = switch ($true) {
  { @(Get-Content (Join-Path $Out 'control.log') -ErrorAction SilentlyContinue).Count -ne 1 } { 'could-not-judge: the control did not start exactly once' }
  default { 'judged: read each case''s starts above' }
}
Say $verdict

Get-WinEvent -LogName Microsoft-Windows-TaskScheduler/Operational -ErrorAction SilentlyContinue |
  Where-Object { $_.Message -match 'svrngs-probe-' } | Sort-Object TimeCreated |
  ForEach-Object { "$($_.TimeCreated.ToString('o')) $($_.Id) $($_.Message -replace '\s+', ' ')" } |
  Out-File (Join-Path $Out 'events.txt')
foreach ($name in $cases.Keys) { Unregister-ScheduledTask -TaskName "svrngs-probe-$name" -Confirm:$false }
