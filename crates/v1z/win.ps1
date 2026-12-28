param(
    [Parameter(Position = 0)][string]$Command,
    [Parameter(Position = 1, ValueFromRemainingArguments)][string[]]$V1zArgs
)
$root = (Resolve-Path "$PSScriptRoot\..\..").Path
$run = "$root\run"
$exe = "$root\target\release\v1z.exe"

function Stop-V1z {
    if (-not (Get-Process v1z -ErrorAction SilentlyContinue)) { return }
    schtasks /create /tn V1Z-stop /tr "taskkill /im v1z.exe" /sc once /st 00:00 /it /f | Out-Null
    schtasks /run /tn V1Z-stop | Out-Null
    for ($i = 0; $i -lt 20 -and (Get-Process v1z -ErrorAction SilentlyContinue); $i++) { Start-Sleep -Milliseconds 250 }
    Get-Process v1z -ErrorAction SilentlyContinue | Stop-Process -Force
    schtasks /delete /tn V1Z-stop /f | Out-Null
}

function Allow-Remote {
    Get-NetFirewallApplicationFilter | Where-Object { $_.Program -in $exe, "$root\target\release\l1nk.exe" } | Get-NetFirewallRule | Where-Object { $_.Action -eq "Block" } | Remove-NetFirewallRule
    $rules = @{ "V1Z" = $exe; "V1Z L1NK" = "$root\target\release\l1nk.exe" }
    foreach ($name in $rules.Keys) {
        if (-not (Get-NetFirewallRule -DisplayName $name -ErrorAction SilentlyContinue)) {
            New-NetFirewallRule -DisplayName $name -Direction Inbound -Program $rules[$name] -Action Allow -Profile Private | Out-Null
        }
    }
}

switch ($Command) {
    "start" {
        Stop-V1z
        Allow-Remote
        New-Item -Force -ItemType Directory $run | Out-Null
        $quoted = ($V1zArgs | ForEach-Object { if ($_ -match '\s') { "`"$_`"" } else { $_ } }) -join " "
        Set-Content -Path "$run\start.cmd" -Value "@echo off`r`ncd /d `"$run`"`r`n`"$exe`" --shots `"$run\shots`" $quoted > v1z.log 2>&1"
        schtasks /create /tn V1Z /tr "`"$run\start.cmd`"" /sc once /st 00:00 /it /f | Out-Null
        schtasks /run /tn V1Z | Out-Null
        Start-Sleep 3
        Get-Content "$run\v1z.log" -Tail 5
    }
    "stop" { Stop-V1z }
    default {
        Write-Error "usage: win.ps1 start [v1z args] | stop"
        exit 2
    }
}
