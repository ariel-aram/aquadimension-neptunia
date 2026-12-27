# Tests the app and builds the single .exe for players. Developers only.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
cargo test --locked; if ($LASTEXITCODE) { exit 1 }
cargo build --release --locked; if ($LASTEXITCODE) { exit 1 }
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
New-Item -ItemType Directory -Force dist | Out-Null
Copy-Item "$target\release\AquadimensionNeptuniaLauncher.exe" dist\ -Force
Get-FileHash dist\AquadimensionNeptuniaLauncher.exe | Format-List Hash, Path
