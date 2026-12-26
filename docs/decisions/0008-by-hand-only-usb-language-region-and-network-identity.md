# 8. By hand only: USB, language, region and network identity

- **Date:** 2026-10 (first kit); changed 2026-11 through 2026-12-07
- **Status:** accepted
- **Area:** Camera Safety & Mapping Rules
- **Never broken:** 8th in AGENTS.md's list
- **Rule:** Language, `Date/Time Setup`, root `Area/Date/Time`, `Remote Shoot Function`, `PC Remote Function` /
  `PC Remote Cnct`, pairing/WPS/access-point/cloud rows, and keyboard entry screens (`Edit Device Name`, `Set Photographer`,
  `Set Copyright`, `Register IPTC Info`, `Server Setting`) stay by hand: no `--allow` opens them, and `--network` chooses
  only via a dated owner decision (never in Language or root Area/Date/Time, and with `"link_loss": true` only as
  `kit/drive.py --owner --confirm`'s armed last press after typing the row's name, never an agent). Transport-conflicting
  rows stay gated on the active link: over USB, refuse USB rows (`USB Streaming`, `Output Res/Frame Rate`, `Movie Rec
  During Streaming`, `USB Connection Mode`, `USB-LAN`, `Tethering`) while allowing LAN/Wi-Fi rows (`Wired LAN Connect`,
  `Wi-Fi Connect`, `Airplane Mode`, `Bluetooth Rmt Ctrl`, `IP Address Setting`, `FTP Function`, `Cnct. while Power OFF`,
  `Network Streaming`); over LAN/Wi-Fi, refuse network-dropping rows while allowing USB rows (`USB Connection Mode`,
  `USB Streaming`, `USB LUN Setting`, `USB Power Supply`). `NTSC/PAL Selector`, `Wi-Fi Frequency Band`, `Wake On LAN`,
  `Bluetooth Function`, `Wi-Fi Direct Settings`, `Area Setting`, `Daylight Savings`, `Write IPTC Info`, `Write Copyright
  Info`, and privacy-only read screens (`local_only`) are allowed remotely.

## Context

Blocking all network and USB items unconditionally forced owners to prove dozens of safe configuration toggles by hand,
even when connected over the opposite link (for example, changing Wi-Fi settings while wired over USB, or changing
`USB Connection Mode` while connected over wired LAN). Meanwhile, genuine link-breaking risks depend on the active
transport, and privacy-only display screens (such as serial number or MAC/IP info) can be read safely on local readers
without sending frames to hosted cloud VLMs.

## Decision

1. **Transport-aware link safety (`safety.link_refused`, `safety.transport_lifted`):**
   - Over USB (`--usb` or `link.connection == "usb"`): refuse USB-conflicting rows (`USB Streaming`, `Output Res/Frame Rate`, `Movie Rec During Streaming`, `USB Connection Mode`/`USB Cnct`, `USB-LAN`, `Tethering`), while lifting LAN/Wi-Fi rows (`Wired LAN Connect`, `Wi-Fi Connect`, `Airplane Mode`, `Bluetooth Rmt Ctrl`, `IP Address Setting`, `FTP Function`, `Cnct. while Power OFF`, `Network Streaming`).
   - Over LAN or Wi-Fi (`link.connection in ("lan", "wifi", "network")`): refuse network-dropping rows (`Wired LAN Connect`, `IP Address Setting`, `Wi-Fi Connect`, `Airplane Mode`, `Network Streaming`, `Access Authen.`, `FTP Function`, `Cnct. while Power OFF`, `Reset Network Set.`, `SSID/PW Reset`), while lifting USB rows (`USB Connection Mode`/`USB Cnct`, `USB Streaming`, `USB LUN Setting`, `USB Power Supply`).
   - When the active transport is unknown (`never_open` alone), both conflict sets stay closed by default.
2. **Unlocked harmless menu rows:** `Wake On LAN`, `Bluetooth Function`, `Wi-Fi Direct Settings` (keeps `Wi-Fi Direct Info.` locked; some Sony bodies, confirmed on ILCE-1M2 fw 4.00, refuse it with `"Connected to Remote Shooting. Cannot be executed."` during both LAN and USB remote sessions, so proving it requires toggling while disconnected), `Area Setting`, `Daylight Savings`, `NTSC/PAL Selector`, `Wi-Fi Frequency Band`, `USB LUN Setting`, `USB Power Supply`, `Write IPTC Info`, and `Write Copyright Info` are ordinary menu rows.
3. **Privacy-only read screens:** `Display Serial Number`, `Display Wi-Fi Info.`, `Display Wired LAN Info.`, `Disp Device Address`, `Display FTP Result`, `Disp. Copyright Info`, `Display IPTC Info`, `Privacy Notice`, and `Certification Logo` are unlocked for menu mapping under local-only VLM enforcement (`safety.secret_screen_row`, never sent to cloud VLMs).
4. **Hard-locked by-hand rows:** `Language`, `Date/Time Setup`, root `Area/Date/Time`, `Remote Shoot Function`, `PC Remote Function` / `PC Remote Cnct`, pairing/WPS/access-point/cloud rows, `IP Address Setting` on LAN, `Tethering`, and keyboard/credential entry screens (`Edit Device Name`, `Set Photographer`, `Set Copyright`, `Register IPTC Info`, `Server Setting`, `Access Authen.`, `Wi-Fi Direct Info.`) remain closed by `--allow`.

Dated `--network` and `--owner` decision rules (local-only readers, `kept_screen` redaction, owner terminal confirmation
for `"confirm"` / `"link_loss"`, and `RESTORE_BY_HAND.json`) continue to govern owner-lifted network and action runs.

## Consequences

Unattended runs on USB can safely prove LAN/Wi-Fi settings, unattended runs on LAN/Wi-Fi can safely prove USB settings,
and owners no longer probe `Wake On LAN`, `Bluetooth Function`, `Wi-Fi Direct Settings`, `Area Setting`, or `Daylight
Savings` by hand. Active link-dropping rows and credential/pairing/keyboard screens stay protected.
