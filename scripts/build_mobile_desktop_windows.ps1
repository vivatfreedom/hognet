$ErrorActionPreference = 'Stop'

$repoRoot = Resolve-Path (Join-Path $PSScriptRoot '..')
$mobileRoot = Join-Path $repoRoot 'apps/mobile'
$releaseBundle = Join-Path $mobileRoot 'build/windows/x64/runner/Release'
$bundleBridgeDll = Join-Path $releaseBundle 'hognet_mobile_bridge.dll'

Push-Location $mobileRoot
try {
  flutter build windows

  if (-not (Test-Path $bundleBridgeDll)) {
    throw "Rust bridge DLL was not bundled: $bundleBridgeDll"
  }

  Write-Host "Windows desktop bundle is ready at $releaseBundle"
} finally {
  Pop-Location
}
