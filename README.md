<p align="center"><img src="assets/icon.png" width="160" alt="NexusArmory icon"></p>

# NexusArmory
**by NexusStudios.** Blocky blasters for vanilla Minecraft clients. Requires NexusBridge 0.3.2.

| Weapon | Rounds | Damage | Range | Notes |
|---|---|---|---|---|
| Pistol | 12 | 5 | 32 | All-rounder |
| SMG | 30 | 3 | 24 | Fast, less accurate |
| Rifle | 20 | 6 | 56 | Accurate |
| Shotgun | 6 | 8 x 2.5 | 16 | Wide spread |
| Sniper Rifle | 4 | 16 | 96 | Slow, exact |

Damage is in health points (2 = one heart) before armour.

## Controls
- Right click (or hold) to fire.
- Sneak and right click to reload. An empty weapon reloads on the next click.
- Reloading uses **Rounds** from your inventory, except in creative.

Get items from `/nexusmenu` (operators and creative players). Shift click gives 16 rounds.

**Server owners:** shots hurt players as well as mobs, and do not check protected areas or team rules.

## Build
    rustup target add wasm32-unknown-unknown
    cargo build --release
