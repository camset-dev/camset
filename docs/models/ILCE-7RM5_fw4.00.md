---
render_macros: true
---

# α7R V (ILCE-7RM5), firmware 4.00 (partly verified)

The page for this body and firmware: what was measured on it and how it behaves. It is named by its definition,
`editor/definitions/ILCE-7RM5_fw4.00.json` (`layouts[].doc`), and by `kit/tools/identify.py`. It states what the camera
does; when, how and from which state each finding was made is the mapper's own evidence, not published
(decision 16). For another body, read it as hints, never as proof.

Camera: ILCE-7RM5, body firmware 4.00 (SDK `SoftwareVersion`). Mapped with the kit as it stands for the
[ILCE-1M2](ILCE-1M2_fw4.00.md), over USB-C only. A finding that depends on the lens says so.

**What is proved:** 361 settings were proved option by option on this body, in Stills, Movie and S&Q mode, by two
mappers; Camset Editor edits them directly. The other 2,481 come from the Draft definition and stay unverified:
view-only outside Expert mode. The file's `provenance.evidence_tier` is `mixed`.

{{ appendix_measured() }}

## Connection and capture

- **USB-C:** every SDK command the kit uses works over USB (`CAMSET_USB=1`): download, upload and button presses.
  After each upload the camera restarts. With Setup > USB > USB Connection Mode on Select When Connect it then asks
  for the USB mode and the link waits; on Remote Shooting it reconnects without asking.
- **USB-LAN Connection:** opening this row drops the USB link, so the kit does not walk it.
- **Settle time:** after a settings download, the camera's lock ends about 2.1 s later over USB.
- **HDMI:** an Elgato Cam Link 4K at 1080p, 50 fps, cropped as for the ILCE-1M2. DISP must stand on Display All Info:
  on For viewfinder the shooting screen is not recognised over HDMI. In Movie mode the HDMI output follows the movie
  format (4K, 25p here) and the Cam Link shows a green picture only.
- **OSD:** the SDK's OSD image served as the only eyes in Movie and S&Q mode (`CAMSET_EYES=osd`): page scans, crawls,
  proofs and the Different Set for Still/Mv runs all ran on it.

## Screens and readers

- **Menus:** tabs My Menu, Shooting, Exposure/Color, Focus, Playback, Network, Setup; 57 pages in Stills mode, 56 in
  Movie and S&Q mode.
- **S&Q mode** shows the same rows as Movie mode. Its menus offer no choice on Audio Recording, Auto Slow Shutter,
  Rec. Media during HDMI Output, Time Code Output and Time Code Run, which Movie mode offers.
- **Different Set for Still/Mv** opens an information notice (one OK) before its checklist of eight boxes: Aperture,
  Shutter Speed, ISO, Exposure Comp., Metering Mode, White Balance, Picture Profile, Focus Mode.
- **Zoom Ring Rotate** answers with a "Lens Invalid with this lens" notice on a lens without power zoom.

## The file

- **Moves with the light:** with the lens cap off, six records change with the light alone: 0x0339, 0x04E9, 0x0EB6,
  0x0EB8, 0x12B6, 0x12B8. With the cap on, turning the camera changes nothing.
- **Live mode:** 0x13A4 says the mode a file was saved in: 0 Stills, 1 Movie, 2 S&Q. 0x19E5 held 4 in every download,
  whatever the mode. No menu offered a Time-lapse mode.
- **Records written with a menu row's own record:**
  - JPEG/HEIF Switch writes 0x01CF (0 JPEG, 1 HEIF(4:2:0), 2 HEIF(4:2:2)) and with it 0x01DD and 0x01E9: 1 under JPEG,
    2 under either HEIF. The ILCE-1M2 keeps File Format (Slot 1) and (Slot 2) at the like place.
  - File Format writes 0x01F7 (5 XAVC HS 8K, 6 XAVC HS 4K, 7 XAVC S 4K, 8 XAVC S HD, 9 XAVC S-I 4K, 10 XAVC S-I HD)
    and with it 0x16D2: 8 under the three 4K formats, 1 under XAVC S HD, XAVC S-I HD and XAVC HS 8K.
  - 0x18A5 is the frame rate of the active movie format (2 50p, 4 25p, 8 100p, the codes of the ILCE-1M2's 0x190C):
    Rec Frame Rate writes it, and so does a File Format change that changes the frame rate.

## Camera behaviour worth knowing (by design, not bugs)

- **Different Set for Still/Mv:** ISO, Metering Mode, White Balance, Picture Profile and Focus Mode each keep a Stills
  copy and a Movie copy beside the live value. With the setting's box unticked, a choice writes the live value and
  both copies. With it ticked, a choice writes the live value and the copy of the mode the camera is in, and leaves
  the other mode's copy as it was. S&Q mode uses the Movie copy. Unticking the box sets ISO and Metering Mode, each with
  both its copies, to 0, and Focus Mode with both its copies to 1.

## Open

- What the Aperture, Shutter Speed and Exposure Comp. boxes keep apart: these values are set over USB, not through a
  menu row, and their copies were not looked for.
- What unticking the White Balance and Picture Profile boxes sets: both stood on 0 already.
- Why 0x16D2 holds 1 under XAVC HS 8K, as under the HD formats.
- What the unmapped records hold: the mapping found no menu row that changes them, so it does not know, and a change to
  one is not proved on the camera.
