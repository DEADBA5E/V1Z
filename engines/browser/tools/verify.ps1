param(
    [Parameter(Mandatory = $true)][string]$Presets,
    [Parameter(Mandatory = $true)][string]$Out,
    [string]$Textures = "",
    [int]$Frames = 120,
    [string]$Audio = "pulse",
    [string[]]$Modes = @("gpu", "swiftshader"),
    [int]$Runs = 2
)
$ErrorActionPreference = "Stop"
$browser = Split-Path -Parent $PSScriptRoot
Push-Location $browser
if (-not (Test-Path "node_modules")) { & npm.cmd ci --no-audit --no-fund }
& npx.cmd puppeteer browsers install chrome | Out-Null
Pop-Location
$render = Join-Path $browser "render.mjs"
$manifest = @()
foreach ($mode in $Modes) {
    foreach ($run in 1..$Runs) {
        $dir = Join-Path $Out "$mode-run$run"
        New-Item -ItemType Directory -Force -Path $dir | Out-Null
        $status = @()
        foreach ($preset in Get-ChildItem -Path $Presets -Filter *.milk | Sort-Object Name) {
            $name = $preset.BaseName
            $cliArgs = @($render, "-preset", $preset.FullName, "-frames", $Frames, "-size", "640x360", "-seed", "1", "-audio", $Audio, "-print-state", "-out", (Join-Path $dir "$name.png"))
            if ($Textures) { $cliArgs += @("-root", $Textures) }
            if ($mode -eq "swiftshader") { $cliArgs += "-swiftshader" }
            $quoted = $cliArgs | ForEach-Object { '"' + "$_" + '"' }
            $process = Start-Process -FilePath node -ArgumentList $quoted -NoNewWindow -Wait -PassThru -RedirectStandardOutput (Join-Path $dir "$name.log") -RedirectStandardError (Join-Path $dir "$name.err")
            $status += "$name $($process.ExitCode)"
            $hash = Select-String -Path (Join-Path $dir "$name.log") -Pattern '^pixels_sha256=(.*)$' | ForEach-Object { $_.Matches[0].Groups[1].Value }
            $manifest += "$hash  $mode-run$run/$name"
        }
        $status | Set-Content -Encoding ascii (Join-Path $dir "status.txt")
    }
}
$manifest | Set-Content -Encoding ascii (Join-Path $Out "pixels.txt")
Get-Content (Join-Path $Out "pixels.txt")
