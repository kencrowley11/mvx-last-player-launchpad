$ErrorActionPreference="Stop"
$root = Split-Path -Parent $PSScriptRoot
. (Join-Path $PSScriptRoot "config.ps1")

function Run([string]$exe, [string[]]$argv) {
  Write-Host ">> $exe $($argv -join ' ')"
  & $exe @argv
  if ($LASTEXITCODE -ne 0) { throw "Failed: $exe" }
}

$abi = Join-Path $root "contract\contract\output\last-player-launchpad.abi.json"

param(
  [Parameter(Mandatory=$true)][string]$Func,
  [Parameter(ValueFromRemainingArguments=$true)][string[]]$Args
)

$base = @(
  "contract","call",$CONTRACT,
  "--pem",$WALLET_PEM,
  "--proxy",$PROXY,
  "--chain",$CHAIN,
  "--gas-limit","60000000",
  "--abi",$abi,
  "--send"
)

Run "mxpy" ($base + @("--function",$Func) + @("--arguments") + $Args)
