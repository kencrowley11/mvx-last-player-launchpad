param(
  [Parameter(Mandatory=$true)][string]$Function,
  [int]$RoomId = 1,
  [string]$ValueEgld = ""
)

$ErrorActionPreference = "Stop"

$root = Resolve-Path (Join-Path $PSScriptRoot "..")
Set-Location $root

if (!(Test-Path ".\scripts\config.ps1")) { throw "Missing scripts\config.ps1" }
. .\scripts\config.ps1

if (!(Test-Path ".\scripts\deployed.json")) { throw "Missing scripts\deployed.json (deploy first)" }
$dep = Get-Content ".\scripts\deployed.json" -Raw | ConvertFrom-Json
$addr = $dep.contract

$proxy = $Global:MVX_PROXY
$chain = $Global:MVX_CHAIN
$pem   = $Global:WALLET_PEM
$mxpy  = $Global:MXPY

function EgldToWei([string]$egld) {
  if ($egld -eq "") { return "" }
  $parts = $egld.Split(".")
  $whole = [System.Numerics.BigInteger]::Parse($parts[0])
  $frac = "0"
  if ($parts.Length -gt 1) { $frac = $parts[1] }
  if ($frac.Length -gt 18) { $frac = $frac.Substring(0,18) }
  $frac = $frac.PadRight(18,"0")
  $wei = ($whole * [System.Numerics.BigInteger]::Pow(10,18)) + [System.Numerics.BigInteger]::Parse($frac)
  return $wei.ToString()
}

$gas = 60000000
$args = "$RoomId"

$valFlag = ""
if ($ValueEgld -ne "") {
  $wei = EgldToWei $ValueEgld
  $valFlag = "--value $wei"
}

Write-Host "Calling $Function(roomId=$RoomId) on $addr" -ForegroundColor Cyan
iex "$mxpy contract call $addr --recall-nonce --pem `"$pem`" --gas-limit $gas --proxy `"$proxy`" --chain $chain --function $Function --arguments $args $valFlag --send"
