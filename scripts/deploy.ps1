$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
. (Join-Path $PSScriptRoot "config.ps1")

function Run-External([string]$exe, [string[]]$argv) {
  Write-Host ">> $exe $($argv -join ' ')"
  & $exe @argv
  if ($LASTEXITCODE -ne 0) {
    throw "Command failed (exit code $LASTEXITCODE): $exe"
  }
}

# Build via meta crate
Push-Location (Join-Path $root "contract\contract\meta")
Run-External "cargo" @("run","--","build")
Pop-Location

$wasm = Join-Path $root "contract\contract\output\last-player-launchpad.wasm"
if (!(Test-Path $wasm)) { throw "WASM not found at $wasm" }

# Deploy (new mxpy: no --recall-nonce)
Run-External "mxpy" @(
  "contract","deploy",
  "--bytecode",$wasm,
  "--pem",$WALLET_PEM,
  "--gas-limit","60000000",
  "--proxy",$PROXY,
  "--chain",$CHAIN,
  "--send",
  "--outfile",(Join-Path $root "deployed.json")
)

Write-Host ""
Write-Host "✅ Deploy OK. Saved: deployed.json"
