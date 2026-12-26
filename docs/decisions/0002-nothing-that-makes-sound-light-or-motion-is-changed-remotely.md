# 2. Nothing that makes sound, light or motion is changed remotely

- **Date:** 2026-10 (first kit); changed 2026-11-15, 2026-11-19 and 2026-12-07
- **Status:** accepted
- **Area:** Camera Safety & Mapping Rules
- **Never broken:** 1st in AGENTS.md's list
- **Rule:** Audio output settings (beeps, audio signals, volume, speaker, headphone and monitoring levels) are changed remotely only with headphones plugged in or explicit `--allow-audio` / `--headphones` owner consent, and the Screen Reader only as [decision 3](0003-the-screen-reader-only-with-headphones-in.md) says; active flash triggers (`Test Flash`, `Modelling`) and hardware sensor, shutter or lens actions (`Cleaning Mode`, `Sensor Cleaning`, `Pixel Mapping`, `Auto Pixel Mapping`, `Anti-dust Function`, `Preset Focus/Zoom`) stay blocked remotely. Harmless menu-only settings (flash mode, wireless flash, red-eye, illuminator, tally lamps, video light, Pre-AF, Eye-Start AF, Shutter When Pwr OFF, SteadyShot, monitor brightness, Auto Power OFF Temp., cooling fan) open normally. The one picture for the Playback rows is taken only on the owner's word, which they type themselves at their own terminal to `kit/tools/take_picture.py`, never an agent for them.

## Context

Audio output can startle people at night if changed remotely without headphones, and active hardware triggers or sensor/shutter maintenance actions (`Test Flash`, `Modelling`, `Cleaning Mode`, `Sensor Cleaning`, `Pixel Mapping`, `Anti-dust Function`, `Preset Focus/Zoom`) must not fire or move hardware unattended. By contrast, ordinary menu toggles for flash mode, lamps, Pre-AF, Eye-Start AF, Shutter When Pwr OFF, SteadyShot, monitor brightness, thermal threshold, and fan speed only flip configuration state during unattended mapping without triggering flash discharge or waking a household.

## Decision

Audio output rows (beeps, audio signals, volumes, speaker/headphone levels, voice memo playback, `4ch Audio Monitoring`) stay gated unless the owner plugs in headphones and passes `--allow-audio` or `--headphones`. The `Screen Reader` stays under [decision 3](0003-the-screen-reader-only-with-headphones-in.md) and is never lifted by `--allow-audio`. Active flash triggers (`Test Flash`, `Modelling`) and hardware maintenance/lens actions remain locked by default, as do the matching SDK control properties in `kit/camkit/safety/inputs.py`.

Harmless menu-only light, motion, flash-configuration, thermal, brightness, and fan settings are unlocked for unattended crawls and proving, and their passive configuration properties are no longer listed in `NEVER_PROPERTIES`.

The kit releases the shutter once via `kit/tools/take_picture.py` so Playback rows have an image to inspect: in a stills mode on the shooting screen, never when Drive Mode is not Single Shooting, interval shooting or Pre-Capture is on, or flash is enabled, and only after the owner types confirmation at their own terminal; that confirmation is stored dated in the reviewed scope and the image remains on the card.

## Consequences

Unattended runs map menu-only flash, light, stabilization, Pre-AF, Shutter When Pwr OFF, thermal, brightness, and fan settings without pausing for hand changes, and can also map audio rows when `--allow-audio` / `--headphones` is given. Active test/fire triggers and sensor/lens/shutter maintenance actions stay blocked.
