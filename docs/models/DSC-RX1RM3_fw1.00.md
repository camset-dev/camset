---
render_macros: true
---

# Sony RX1R III (DSC-RX1RM3), firmware 1.00

This partial mapping covers still photography, selected Movie controls and 12 rows of the S&Q menu. The White Balance fine-tune grids and the color temperature are mapped. Which of their copies belongs to stills and which to Movie is not tested. Most Playback menu settings are mapped. Flash Comp. has 19 steps of 0.3 EV, and the menu has no Exposure Step setting. The mode dial has Auto, P, A, S, M, Movie, S&Q and the memories 1 to 3, so the Still menu has no Shoot Mode row. Shoot Mode in the Movie and S&Q menus is not mapped yet. A memory also stores its aperture and shutter speed, which one registration showed in record `0x0184` of each memory set (with live mirror blocks in `0x0190`). The definition holds one of these fields, the live copy of memory 3's aperture, with all 22 stops from F2 to F22 read on this body. The aperture ring has no A position, so the stops were reached in mode S, where the camera chooses the aperture and registering the memory stores it. The apertures of memories 1 and 2, the shutter speeds and the raw stop fields are left out until registrations prove them. Rating Set(Custom Key) is not mapped: opening it on the camera changes its boxes. Custom keys are not mapped. The per-profile Picture Profile resets (`--take "Picture Profile PP"`) have not been run on the sample. Initialize left all 75 Picture Profile records as they were, and they equal those in the ILCE-7CR, ILCE-7CM2, ILCE-7M5 and ILCE-1M2 samples. Records `0x1011` and `0x1013` change without a setting being changed and are treated as volatile. They appear to follow the ISO in use. The file contains 1,437 live records and three memory sections of 1,060 records each.

## Touch operation

In stills A, **Touch Func. in Shooting** uses record `0x047a`. Touch Focus, Touch Tracking, Touch Shutter, Touch AE and Off correspond to codes 0 through 4 respectively. The first three have separate AE flags in `0x1206`, `0x1207` and `0x1208`. The camera required the exposure compensation dial at zero to enable AE with Touch Focus and Touch Tracking. Touch Shutter was unavailable with Expand Spot and available with Wide.

## Picture Profile

All 25 settings of PP1 to PP6, PP10 and PP11 are mapped, 75 records of 11 elements each. PP1 is element 0 and PP11 element 10. The camera has no PP7, PP8 or PP9. Each setting keeps the value in use and two copies. In mode A a change in the menu wrote all three alike, so which copy is for stills and which for Movie is not known. Movie and S&Q were not tried.

Two rows depend on the profile's Gamma. Color Mode offered only BT.2020 and 709 with HLG (read on PP1) and HLG2 (PP10), and greyed those two out under the other Gammas tried. Black Gamma Level was greyed on PP10 with HLG2 and could be set once its Gamma was Movie. The definition greys it for that one case. How both rows behave with HLG1 and HLG3 was not read.

## Creative Look

The look in use is `0x0375`, numbered 0 to 17 in the order of its screen. The values of each look are arrays of 18 elements in another order: ST to FL are 0 to 5, IN to SE 6 to 9, Custom Look 1 to 6 10 to 15, FL2 16 and FL3 17. The base looks of the custom looks (`0x0cc4`) are numbered 0 to 11 with FL2 and FL3 last.

Choosing a base look also brings that look's own values. Saturation cannot be changed on BW and SE, nor on Custom Look 6 while its base is BW, as it is after Initialize, so those three are not mapped. Records `0x0fc5` and `0x0fe9` have the size and place of two more base look copies, but no choice in mode A changed them, so they are left out.

## After Initialize

Initialize empties the three memories. A settings file brings back what they hold, but not their registration marks (`0x0240`, `0x121c` and `0x121e` in each memory set), so each slot has to be registered once by hand before the file is loaded. Record `0x1197` reads 7 after Initialize, and a settings file does not change it back. Its meaning is not known. USB Connection Mode had to be set to Remote Shooting again before the sample was downloaded.

## Mapping limits

The still **File Format** is record `0x01de`: 0 RAW, 1 RAW & JPEG, 3 JPEG, proved with JPEG/HEIF Switch on JPEG. Switching to HEIF writes 2 and Initialize writes 4. Neither was read on the File Format row, so they have no label.

The ISO Range Limit controls each changed three records together. The observed shot-count and bulb-timer values are samples. Their outer bounds may be incomplete. The still-image filename prefix is personal data and must be preserved when transferring settings between owners.

The filename prefix has three characters. The editor currently limits entry to letters and digits. The camera also permits an underscore in positions two and three. See [Sony’s file and folder settings](https://helpguide.sony.net/dsc/2510/v1/en/contents/0601_file_folder_settings.html).
