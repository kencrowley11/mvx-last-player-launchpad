# Copy to config.ps1 and edit.
# PowerShell: .\scripts\deploy.ps1

$Global:MVX_PROXY = "https://devnet-gateway.multiversx.com"   # or mainnet gateway
$Global:MVX_CHAIN = "D"                                       # D=devnet, T=testnet, 1=mainnet (mxpy uses '1' for mainnet)
$Global:WALLET_PEM = "C:\path\to\wallet.pem"

# Optional: the "mxpy" executable name if needed
$Global:MXPY = "mxpy"

# Gas limits (tune if needed)
$Global:GAS_DEPLOY = 120000000
$Global:GAS_SETUP  = 60000000

# Default room config (bps out of 10000)
$Global:ROOM_ID = 1
$Global:ROUND_DURATION_SECS = 30
$Global:COOLDOWN_SECS = 3
$Global:MAX_MOVES_PER_WALLET = 15

$Global:BOND_EGLD = "0.05"
$Global:BOND_LOCK_SECS = 3600

$Global:MIN_ENTRY_EGLD = "0.01"
$Global:PRICE_STEP_BPS = 50       # +0.50% per entry

$Global:HOUSE_BPS = 300           # 3.00%
$Global:JACKPOT_BPS = 200         # 2.00%

# Treasury (fees receiver). If empty, deployer will be used during setupRoom.
$Global:TREASURY = ""
