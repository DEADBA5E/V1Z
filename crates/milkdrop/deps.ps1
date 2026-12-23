$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"

$repo = Resolve-Path "$PSScriptRoot\..\.."
$deps = "$env:USERPROFILE\src\V1Z-deps"
$vkd3d = "$deps\vkd3d-dl\vkd3d-2.2"
$tools = "$deps\win_flex_bison"
$spirv = "$deps\spirv-headers"
$spirvTag = "vulkan-sdk-1.4.370.0"
$patch = "C:\Program Files\Git\usr\bin\patch.exe"

New-Item -Force -ItemType Directory $deps | Out-Null

if (-not (Test-Path "$tools\win_bison.exe")) {
    Invoke-WebRequest https://github.com/lexxmark/winflexbison/releases/download/v2.5.26/win_flex_bison-2.5.26.zip -OutFile "$deps\win_flex_bison.zip"
    Expand-Archive -Force "$deps\win_flex_bison.zip" $tools
}

if (-not (Test-Path "$spirv\include\spirv\unified1\spirv.h")) {
    Invoke-WebRequest "https://github.com/KhronosGroup/SPIRV-Headers/archive/refs/tags/$spirvTag.tar.gz" -OutFile "$deps\spirv-headers.tar.gz"
    Remove-Item -Recurse -Force $spirv -ErrorAction SilentlyContinue
    New-Item -ItemType Directory $spirv | Out-Null
    tar -xzf "$deps\spirv-headers.tar.gz" -C $spirv --strip-components 1
}

Remove-Item -Recurse -Force $vkd3d -ErrorAction SilentlyContinue
New-Item -Force -ItemType Directory (Split-Path $vkd3d) | Out-Null
Invoke-WebRequest https://dl.winehq.org/vkd3d/source/vkd3d-2.2.tar.xz -OutFile "$deps\vkd3d-2.2.tar.xz"
tar -xJf "$deps\vkd3d-2.2.tar.xz" -C (Split-Path $vkd3d)
& $patch -d $vkd3d -p1 -i "$repo\third_party\vkd3d.patch"
if ($LASTEXITCODE) { throw "patch failed" }
Set-Content -Path "$vkd3d\include\private\vkd3d_version.h" -Value "#define VKD3D_VCS_ID `"`""
Push-Location "$vkd3d\libs\vkd3d-shader"
foreach ($g in "preproc", "hlsl") {
    & "$tools\win_flex.exe" --wincompat -o "$g.yy.c" "$g.l"
    if ($LASTEXITCODE) { throw "flex $g failed" }
    & "$tools\win_bison.exe" -d -o "$g.tab.c" "$g.y"
    if ($LASTEXITCODE) { throw "bison $g failed" }
}
Pop-Location

Write-Output "vkd3d source: $vkd3d"
Write-Output "SPIR-V headers: $spirv\include"
