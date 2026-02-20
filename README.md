# MultiversX – Last Player Wins (Launchpad / Multi-room)

This repo contains:
- A **single smart contract** that hosts **multiple "Last Player Wins" rooms** (each room has its own pot, timer, rules).
- Anti-bot / anti-sybil mechanics (cooldown, per-round move caps, refundable bond, dynamic price).
- A PowerShell **one-command deploy** script (Windows friendly).
- A minimal frontend mock you can wire to wallet providers.

## What the game is
Players call `enterGame(roomId)` and send EGLD.
- Pot increases (minus house fee)
- `endTimestamp` resets (e.g. +30s)
- `lastPlayer` becomes the caller

When timer expires, the last player can `claim(roomId)`.

## Anti-bot mechanics included
Per room you can configure:
- **Cooldown seconds** per wallet (e.g. 3s)
- **Max moves per wallet per round** (e.g. 15)
- **Refundable bond** required to play (anti-sybil friction) with unlock delay
- **Dynamic entry price** that increases each entry (reduces bot spamming and makes pots grow sustainably)

## Sustainable tokenomics (defaults)
Each entry is split:
- Winner pot: `100% - house_bps - jackpot_bps`
- Treasury fee: `house_bps`
- Jackpot pool: `jackpot_bps` (rolled over across rounds for that room)

You can tune bps per room. Example:
- house_bps = 300 (3%)
- jackpot_bps = 200 (2%)

## Folder layout
- `contract/` : MultiversX smart contract (Rust)
- `scripts/`  : PowerShell deploy + interact helpers
- `frontend/` : Minimal UI (static HTML)

## Quick start (Windows PowerShell)
1) Install tooling (once):
- `pip install multiversx-sdk-cli`
- Install Rust + wasm target:
  - `rustup target add wasm32-unknown-unknown`
- Install `multiversx-sc-meta`:
  - `cargo install multiversx-sc-meta --locked`

2) Configure:
- Copy `scripts/config.example.ps1` to `scripts/config.ps1` and edit paths.

3) Deploy:
- From repo root: `powershell -ExecutionPolicy Bypass -File .\scripts\deploy.ps1`

The deploy script will:
- Build + optimize wasm
- Deploy contract
- Save deployed address to `scripts/deployed.json`

## Endpoints (main)
- `setupRoom(roomId, roomConfig)` (owner only)
- `joinRoom(roomId)` payable bond
- `leaveRoom(roomId)` withdraw bond after lock expires
- `enterGame(roomId)` payable EGLD entry
- `claim(roomId)`

---

If you want, I can also generate a **factory contract** that deploys per-room instances instead of multi-room-in-one.
