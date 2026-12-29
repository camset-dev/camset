//! Complete Photographer guide catalog for submenu headings, custom right-pane panels, and
//! camera-only (`Line::NoRecord`) rows, plus the shared non-focusable `Photographer guide (AI)` card widget.

use crate::*;

/// Structured Photographer guide entry rendered by both Desktop (`egui`) and Web JSON endpoints.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GuideEntry {
    pub(crate) affects: String,
    pub(crate) brief: String,
    pub(crate) detailed: String,
}

impl GuideEntry {
    fn new(affects: &str, brief: &str, detailed: &str) -> Self {
        Self {
            affects: affects.to_string(),
            brief: brief.to_string(),
            detailed: detailed.to_string(),
        }
    }

    pub(crate) fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "affects": self.affects,
            "brief": self.brief,
            "detailed": self.detailed,
        })
    }
}

/// Curated guide entry for known Sony submenu headings and custom right-pane panels.
fn curated_submenu_guide(label: &str) -> Option<(&'static str, &'static str, &'static str)> {
    match label {
        // Core CustomBlock Master–Detail panels (original 10 + 11 newly covered)
        "Image Quality Settings" => Some((
            "RAW & JPEG/HEIF",
            "Sets still-image file format (RAW, JPEG, HEIF), compression, quality, and pixel dimensions—either shared across cards or split per slot.",
            "Use Slot 1, Slot 2, or Simult. Recording when shooting to a single card or mirroring backups, or switch Recording Media to Sort Recording to unlock separate Slot 1 and Slot 2 columns (for example lossless RAW on Slot 1 and lightweight JPEG/HEIF on Slot 2 for instant transfer).",
        )),
        "Movie Settings" => Some((
            "Movie",
            "Configures recording frame rate and bitrate/color sampling for the active Movie File Format.",
            "Pick frame rate first (24p/25p for cinema cadence, 30p for web, 60p/120p for smooth motion or slow-motion retiming), then choose a 10-bit 4:2:2 Record Setting when grading Log/HLG or 8-bit/lower bitrate for long unattended takes.",
        )),
        "S&Q Settings" => Some((
            "S&Q",
            "Sets output playback frame rate and sensor capture rate for in-camera Slow & Quick motion video (recorded without audio).",
            "Capturing faster than the playback rate produces smooth slow motion (e.g. 120 fps into 24p = 5× slower), while slower capture produces time-compressed quick motion.",
        )),
        "Time-lapse Settings" => Some((
            "Time-lapse",
            "Configures interval capture timing and output frame rate for in-camera time-lapse movies.",
            "Shorter intervals (1–2 s) smooth clouds and traffic; longer intervals (5–30 s) suit stars, shadows, and construction.",
        )),
        "Custom Key/Dial Set." => Some((
            "Controls & Dials",
            "Assigns physical buttons and dials separately for Stills, Movie/S&Q, and Playback.",
            "Keep critical actions (Tracking On, Eye AF, White Balance, Focus Magnifier) on identical buttons across Stills and Movie, or toggle Compare across modes to audit all modes side by side.",
        )),
        "Fn Menu Settings" => Some((
            "Controls & Dials",
            "Configures the 12 quick-access Function (Fn) menu tiles for Stills and Movie/S&Q.",
            "Reserve Fn slots for settings you adjust between scenes—Audio Rec Level, SteadyShot, Silent Mode, Peaking, Zebra, or Recording Media—leaving moment-to-moment controls on physical buttons.",
        )),
        "My Dial Settings" => Some((
            "Controls & Dials",
            "Registers up to three alternate dial-assignment banks recalled via a custom button.",
            "Handy for temporarily remapping control dials to Kelvin White Balance, ISO, or Audio Level without leaving the viewfinder.",
        )),
        "Rec. Media Settings" => Some((
            "Cards & Files",
            "Configures dual-slot card selection, simultaneous backup, sort routing, and automatic card overflow.",
            "Pair matching speed-rated cards when using Simult. Recording so burst buffer clearing and high-bitrate video are not bottlenecked by a slower card.",
        )),
        "File/Folder Settings" => Some((
            "Cards & Files",
            "Configures still-image file numbering (Series vs Reset), custom 3-character filename prefix, and Standard vs Date folder naming.",
            "Keep File Number on Series and assign each camera body a unique 3-character prefix (such as A1A / A1B) so filenames from multi-body shoots or swapped cards never collide in post.",
        )),
        "File Settings" => Some((
            "Movie & S&Q",
            "Configures movie clip numbering, filename format (Standard, Title, Date, or Cam ID + Reel#), and custom clip title prefix.",
            "Use Title + Date or Cam ID + Reel# on multi-camera productions so dailies sort chronologically and identify which body shot each clip without renaming on ingest.",
        )),
        "Reg. Custom Shoot Set" => Some((
            "Custom Holds",
            "Registers shooting-mode, exposure, AF, and drive overrides recalled instantly while holding a custom button.",
            "Check each parameter you want overridden when holding Recall Custom hold 1–3 (for example switching to AF-C, wide Tracking, and 1/2000 s for sudden birds in flight). Unchecked parameters leave your current shooting settings untouched.",
        )),
        "Recall Custom hold 1" | "Recall Custom hold 2" | "Recall Custom hold 3" | "Recall Custom hold 4" => Some((
            "Custom Holds",
            "Overrides registered shooting parameters temporarily while you hold a custom button assigned to this slot.",
            "Use separate hold slots for distinct sudden subjects—for example Hold 1 for fast action (high shutter speed + AF-C), Hold 2 for portraits (wide aperture + Eye AF), and Hold 3 for locked-exposure pan shots.",
        )),
        "Dial Customize" | "Av/Tv Rotate" => Some((
            "Controls & Dials",
            "Configures which exposure parameters the front, rear, and control dials adjust and their rotation direction.",
            "Keep dial direction consistent across your camera bodies so exposure adjustments become muscle memory in M, A, and S modes.",
        )),
        "Preset Focus/Zoom" => Some((
            "Lens Presets",
            "Shows lens focus and zoom presets saved on the camera body for instant recall via a custom button.",
            "Useful for stage, interview, or wildlife hides where you jump repeatedly between two fixed distances or focal lengths. Stored presets appear read-only here.",
        )),
        "Focus Area Limit" => Some((
            "Autofocus",
            "Chooses which AF area modes appear when cycling Focus Area from the Fn menu or a custom dial.",
            "Uncheck AF area sizes you never use so cycling between Spot, Zone, Wide, and Tracking stays fast during live shooting.",
        )),
        "Copy" => Some((
            "Playback",
            "Configures batch image copying options between memory card slots during playback.",
            "Verify target slot and date/rating filter before starting a card-to-card backup copy on location.",
        )),
        "Rating Set (Custom Key)" => Some((
            "Playback",
            "Chooses which star-rating levels cycle when pressing a custom rating button during playback.",
            "Enabling only 1★ (picks) and 5★ (selects) or Off makes one-handed culling on the back screen much faster between bursts.",
        )),
        "DISP (Screen Disp) Set" | "DISP (Screen Display)" => Some((
            "Viewfinder & LCD",
            "Selects which overlay layouts (All Info, Histogram, Level, Viewfinder-style, No Info) cycle when pressing the DISP button.",
            "Hide overlay styles you never check so toggling between a clean framing screen and Histogram + Level takes a single click.",
        )),
        "Playback Filter Condition" => Some((
            "Playback",
            "Filters which photos and videos appear during playback by card, date, file type, protection, or star rating.",
            "Remember to clear filters before handing a camera to a client or checking whether shots were saved—filtered shots stay safely on the card even when hidden.",
        )),
        "Time Code/User Bit" => Some((
            "Movie Timecode",
            "Configures SMPTE timecode preset, count-up behavior (Rec Run vs Free Run), drop-frame mode, and User Bit metadata for multi-cam sync.",
            "Use Free Run when jamming multiple bodies or audio recorders to a common clock; use Rec Run for single-camera shoots that want continuous frame counts per clip.",
        )),
        "Interval Shoot Func." => Some((
            "Interval & Time-lapse",
            "Captures timed sequences of full-resolution RAW/JPEG still frames on the card for high-resolution time-lapses or star trails.",
            "Unlike in-camera Time-lapse Movie, Interval Shoot preserves full dynamic range in RAW for LRTimelapse or post deflickering. Leave AE Tracking Sensitivity Low for smooth sunrise/sunset ramps.",
        )),
        "BULB Timer Settings" => Some((
            "Long Exposure",
            "Automates timed BULB exposures longer than 30 seconds without holding the shutter button down.",
            "Mount securely on a tripod, disable SteadyShot, and turn Long Exposure NR on if you want automatic dark-frame noise subtraction.",
        )),
        "Reg. Flash Shooting Set" => Some((
            "Flash",
            "Registers dedicated flash mode, compensation, and shutter overrides recalled with a custom flash-hold button.",
            "Keep ambient shooting dialed in normally, then hold a custom button to jump straight to bounce or fill-flash settings.",
        )),
        "Zebra Level" | "Custom 1" | "Custom 2" => Some((
            "Exposure Aid",
            "Sets luminance IRE thresholds for Zebra exposure warning stripes in the viewfinder and monitor.",
            "Use Lower Limit around 95–100+ for highlight clipping warnings in Rec.709, or custom bands calibrated to skin tones (~50–70 IRE depending on Log/HLG profile).",
        )),
        "Monitor Brightness" | "Viewfinder Bright." => Some((
            "Display",
            "Adjusts rear LCD monitor or electronic viewfinder brightness (Manual or Auto/Sunny Weather).",
            "Avoid boosting screen brightness indoors—an overly bright monitor can make correctly exposed photos look overexposed and tempt you to underexpose.",
        )),

        // Subject Recognition & AF submenus
        "Recognition Target" => Some((
            "Autofocus",
            "Selects which subject classes the AI processor can detect and track during autofocus.",
            "Enable only the subjects you expect for the shoot to avoid accidental locks on passersby, or leave Auto on for unpredictable run-and-gun work.",
        )),
        "Human" | "Animal/Bird" | "Animal" | "Bird" | "Insect" | "Car/Train" | "Airplane" | "Auto"
        | "Animal: Detailed Setting" | "Bird: Detailed Settings" => Some((
            "Subject Recognition",
            "Fine-tunes subject detection priority, eye/head/body tracking targets, and stickiness for this subject type.",
            "Keep Tracking Shift Range balanced in crowded scenes and widen Recognition Sensitivity when subjects briefly turn away or pass behind foliage.",
        )),
        "Bracket Settings" => Some((
            "Drive & Exposure",
            "Configures exposure, white balance, or DRO bracketing behavior, self-timer delay, and shot order.",
            "Shooting the metered frame first (0, −, +) makes it easier to compare exposures when reviewing thumbnails back to back.",
        )),
        "Focus Bracket Settings" => Some((
            "Focus Stacking",
            "Sets step width, shot count, and exposure smoothing for automated focus-stacked sequences.",
            "Use a narrower step width (1–3) for macro lenses at wide apertures and a wider step (5–8) for landscapes stopped down to f/8–f/11.",
        )),
        "Pre-Capture Settings" => Some((
            "Drive Mode",
            "Buffers RAW/JPEG frames continuously while the shutter is half-pressed and saves them when you press all the way down.",
            "Great for bird takeoffs, splashes, and sports reactions; set pre-capture duration to 0.3–0.5 s to balance hit rate against burst card writes.",
        )),
        "Cont. Shooting Speed" => Some((
            "Drive Mode",
            "Customizes frame rates (fps) assigned to Hi+, Hi, Mid, and Lo continuous burst modes.",
            "Tuning Lo/Mid downward saves card space on long events while reserving Hi/Hi+ for peak action.",
        )),
        "Silent Mode Settings" => Some((
            "Silent & Shutter",
            "Chooses which sounds, illuminators, and indicators turn off together when Silent Mode is enabled.",
            "Double-check AF Illuminator, tally lamps, and beeps before concerts, ceremonies, or quiet wildlife blinds.",
        )),
        "Target Function Settings" => Some((
            "Silent & Shutter",
            "Selects which individual functions respond to the master Silent Mode toggle.",
            "Leave aperture/shutter warnings visible on screen while silencing audible beeps and front lamps.",
        )),
        "Anti-flicker Set." => Some((
            "Shutter",
            "Mitigates exposure and color banding under flickering artificial lighting (50/60 Hz LEDs, fluorescents, or stadium lights).",
            "Use standard Anti-flicker for 50/60 Hz mains flicker; use Var. Shutter (high-resolution shutter) for high-frequency LED walls and digital signs.",
        )),
        "NR Shooting Settings" => Some((
            "Composite RAW",
            "Configures multi-frame noise-reduction composite bursts for cleaner high-ISO stills.",
            "Combine images in Sony Imaging Edge Desktop; best suited to static or slow-moving low-light scenes.",
        )),
        "Shooting for HDR Set" => Some((
            "Composite RAW",
            "Configures multi-frame RAW bursts captured for high-dynamic-range merging in post.",
            "Shoot on a tripod when possible and keep shutter speed fast enough to avoid ghosting on moving branches or water.",
        )),

        // Movie, Video & Audio submenus
        "Framing Settings" | "Auto Framing Settings" => Some((
            "Movie Framing",
            "Configures automatic subject tracking crop and framing behavior for solo video shoots.",
            "Start with a wider lens than needed so the camera has room to crop and smoothly pan around the speaker.",
        )),
        "Cinematic Vlog Set." => Some((
            "Movie Look",
            "Pairs S-Cinetone/Look, Mood, and AF transition speed presets with 24p cinemascope framing.",
            "A quick one-toggle starting point when shooting handheld video straight out of camera with minimal color grading.",
        )),
        "Audio NR Settings" => Some((
            "Audio",
            "Controls digital wind-noise and background noise-reduction processing on recorded movie audio.",
            "Prefer physical deadcat wind protection outdoors and keep aggressive electronic noise reduction low when clean dialogue matters.",
        )),
        "Proxy Settings" => Some((
            "Movie Workflow",
            "Records lightweight low-bitrate proxy clips alongside full-resolution masters for faster editing and wireless transfer.",
            "Match frame rate automatically via the camera and link proxies by filename/timecode in your NLE.",
        )),
        "Log Shooting Setting" => Some((
            "Movie Grading",
            "Enables S-Log3 Flexible ISO or Cine EI recording with custom color gamut and display LUT preview.",
            "Expose consistently using base ISOs and preview with a monitoring LUT so framing and skin exposure stay accurate on location.",
        )),
        "Frame Rate Settings" | "FPS" => Some((
            "Movie",
            "Controls recording frame rate and high-speed capture cadence.",
            "Keep shutter angle near 180° (shutter speed ≈ 1 / (2 × fps)) for natural motion blur.",
        )),
        "HDMI Output Settings" => Some((
            "External Output",
            "Sets HDMI output resolution, color depth, RAW/4K signal, info display, and external recorder trigger.",
            "Disable HDMI Info Display for clean capture feeds and match Time Code Output when triggering Atomos or Blackmagic recorders.",
        )),
        "Lens Compensation" => Some((
            "Optics",
            "Enables in-camera shading, chromatic aberration, distortion, and breathing compensation corrections.",
            "JPEGs and movies bake these in directly; RAW shooters can disable Shading Comp. if their converter applies lens profiles.",
        )),
        "Live View Display Set." => Some((
            "Viewfinder & LCD",
            "Controls whether live view previews final exposure/white balance (Setting Effect ON) or bright framing for studio flash (OFF).",
            "Turn Setting Effect OFF in dark studios with strobes so your viewfinder stays bright enough to compose and focus accurately.",
        )),
        "Zoom Lever Speed" | "Custom Key Z. Speed" | "Remote Zoom Speed" => Some((
            "Power Zoom",
            "Sets power-zoom motor speed independently for the camera lever, custom keys, and remote control.",
            "Use lower speeds (1–3) for smooth on-air zooms during video recording and faster speeds for quick reframing between takes.",
        )),

        // Exposure, Flash, Picture Profile & LUT submenus
        "Exposure Std. Adjust" => Some((
            "Exposure",
            "Applies a permanent micro-offset to the camera's internal light meter for Still, Movie, or S&Q.",
            "Leave at 0 EV unless you consistently calibrate metering across matched camera bodies.",
        )),
        "Auto/Manual Swt. Set." => Some((
            "Exposure",
            "Chooses whether each exposure dial toggles between Auto and Manual behavior cleanly.",
            "Helpful if you jump rapidly between manual shutter/aperture control and Auto ISO.",
        )),
        "ISO" | "Shutter Speed Range" => Some((
            "Exposure & Flash",
            "Bounds automatic ISO or shutter-speed choices to protect motion sharpness and noise levels.",
            "Set a higher Min. Shutter Speed for telephoto or active subjects so Auto ISO boosts before motion blur ruins shots.",
        )),
        "Picture Profile" | "PP1" | "PP2" | "PP3" | "PP4" | "PP5" | "PP6" | "PP7" | "PP8" | "PP9" | "PP10" | "PP11" => Some((
            "Picture Profile",
            "Configures color, gamma, black level, knee, and detail curves baked into movies (and stills when active).",
            "Use S-Log3/HLG profiles for grading flexibility or S-Cinetone for ready-to-deliver skin tones. Leave Picture Profile Off to use Creative Look.",
        )),
        "Black Gamma" | "Knee" | "Color Depth" | "Detail" | "Adjust" | "Auto Set" | "Manual Set" => Some((
            "Picture Profile",
            "Shapes tonal roll-off, shadow contrast, per-hue saturation, or sharpening inside the active Picture Profile.",
            "Make small, repeatable tweaks across matched cameras and check highlights on a waveform or zebra display.",
        )),
        "User1" | "User2" | "User3" | "User4" => Some((
            "User LUTs",
            "Maps imported .cube look-up tables into user monitor/record slots for Log or creative previews.",
            "Import .cube files on the camera or via Camset's safe LUT import tool—settings files store slot selections, not the LUT data itself.",
        )),

        // Playback, File & Network submenus
        "Slide Show" => Some((
            "Playback",
            "Configures automatic image playback interval and repeat loop for client or HDMI reviews.",
            "Pair with a clean HDMI feed and longer interval (5–10 s) for on-set review monitors.",
        )),
        "Image Jump Setting" => Some((
            "Playback",
            "Sets how many frames or which grouping (by 10, 100, rating, or date) the front dial skips in Playback.",
            "Jumping by Date or Rating helps locate key bursts quickly on large high-capacity cards.",
        )),
        "Aspect Marker Disp." => Some((
            "Framing",
            "Configures guide overlays (such as 4:5, 1:1, 9:16, or 2.39:1) for multi-aspect delivery framing.",
            "Markers never crop the captured file—they keep social and cinema crops framed safely in camera.",
        )),
        "Scan and Tag" => Some((
            "Workflow & Metadata",
            "Links barcode/QR scanning with IPTC or file-tag workflows for volume events and studio cataloging.",
            "Helpful on school, sports, and product shoots where subjects carry session ID barcodes.",
        )),
        "Selection/Memo Shot" => Some((
            "Workflow & Metadata",
            "Configures quick select/voice-memo capture tagging during fast shooting workflows.",
            "Speeds up delivery for newsroom, sports, and editorial editors sorting thousands of frames.",
        )),
        "FTP Transfer" | "FTP Transfer Func." => Some((
            "FTP & Network",
            "Controls automatic and manual FTP image/video transfer behavior and file filtering.",
            "Server hosts, usernames, passwords, and certificates live in encrypted FTPSET.DAT—use Camset's FTP Settings page to edit them.",
        )),
        "PC Remote Function" | "Remote Shoot Function" | "Remote Shoot Setting" | "Select on Cam & Send" => Some((
            "Tethering & Remote",
            "Controls wired/wireless remote shooting behavior, save destination (PC + Camera vs PC only), and selective transfer.",
            "Some pairing and connection rows stay by-hand on the camera body to protect your active link and credentials.",
        )),
        "USB Streaming" => Some((
            "Streaming",
            "Configures resolution, frame rate, and movie recording behavior when using the camera as a USB webcam.",
            "Check Auto Power OFF Temp. High for long meetings or livestreams on USB-PD power.",
        )),

        // Setup, Touch, Accessibility & Maintenance submenus
        "Touch Panel Settings" | "Touch Pad Settings" | "Shooting Screen" => Some((
            "Touch Controls",
            "Configures tap-to-focus, tracking, shutter, and swipe gestures on the LCD screen and EVF touch pad.",
            "When shooting eye-to-EVF, restrict Touch Pad Operation Area to the right half so your nose never moves the focus point.",
        )),
        "Screen Reader" | "Enlarge Screen" | "Mode Dial Control Set" => Some((
            "Accessibility",
            "Configures spoken menu guidance, display magnification, and mode-dial accessibility controls.",
            "Plug in headphones and set Screen Reader volume low first before adjusting spoken guidance on the camera body.",
        )),
        "Anti-dust Function" => Some((
            "Sensor Maintenance",
            "Configures shutter-closed-on-power-off and dust-shake sensor protection options.",
            "Closing the shutter at power-off helps keep dust out during lens swaps; active sensor cleaning runs directly on the camera body.",
        )),
        _ => None,
    }
}

/// Complete `GuideEntry` for any submenu heading or `CustomEntry` panel, with a smart child-setting fallback
/// so zero submenu headings across any firmware ever render without a Photographer guide box.
pub(crate) fn submenu_photographer_guide(
    tab: &str,
    group: &str,
    label: &str,
    child_settings: &[&Setting],
) -> GuideEntry {
    if let Some((affects, brief, detailed)) = curated_submenu_guide(label) {
        return GuideEntry::new(affects, brief, detailed);
    }
    let affects = child_settings
        .iter()
        .find_map(|s| (!s.affects.trim().is_empty()).then(|| s.affects.trim().to_string()))
        .unwrap_or_else(|| {
            if !group.trim().is_empty() {
                group.trim().to_string()
            } else if !tab.trim().is_empty() {
                tab.trim().to_string()
            } else {
                "Camera menu".to_string()
            }
        });
    let mut names: Vec<String> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for s in child_settings {
        let nm = s.name.trim();
        if !nm.is_empty() && seen.insert(nm.to_ascii_lowercase()) {
            names.push(nm.to_string());
            if names.len() >= 5 {
                break;
            }
        }
    }
    let brief = if names.is_empty() {
        format!("Groups related {label} options under {tab} › {group}.")
    } else {
        format!("Groups {} settings including {}.", label, names.join(", "))
    };
    let mut tips: Vec<String> = Vec::new();
    for s in child_settings {
        let b = s.ai_brief().trim();
        if !b.is_empty() && !tips.iter().any(|t| t == b) {
            tips.push(format!("{}: {}", s.name.trim(), b));
            if tips.len() >= 2 {
                break;
            }
        }
    }
    let detailed = if tips.is_empty() {
        format!(
            "Expand {label} to inspect and edit the settings inside {tab} › {group}. Use Enter or Space to fold/expand in the middle pane, or arrow keys inside the right pane."
        )
    } else {
        tips.join(" ")
    };
    GuideEntry { affects, brief, detailed }
}

/// Complete `GuideEntry` for every camera-only (`Line::NoRecord`) menu row.
pub(crate) fn no_record_photographer_guide(tab: &str, group: &str, label: &str) -> GuideEntry {
    let n_lbl = menu_rows::norm(label);
    let n_grp = menu_rows::norm(group);
    let n_tab = menu_rows::norm(tab);

    if n_lbl == "version" {
        return GuideEntry::new(
            "Camera Body",
            "Displays the camera body model and installed firmware version.",
            "Reported from the open settings file / loaded definition. Firmware updates must be performed directly on the camera body.",
        );
    }
    if n_lbl.contains("ntscpalselector") {
        return GuideEntry::new(
            "Video System",
            "Switches the camera between NTSC (24/30/60/120p) and PAL (25/50/100p) frame-rate families.",
            "Shown from the open settings file header. Switching between NTSC and PAL reboots the camera and requires compatible memory cards on the body.",
        );
    }
    if n_grp.contains("ftp") || n_lbl.contains("ftp") || n_lbl.contains("serversetting") {
        return GuideEntry::new(
            "FTP & Network",
            "Sony keeps FTP servers, usernames, passwords, and certificates in encrypted FTPSET.DAT, separate from camera settings files.",
            "Use the Open FTP Settings button below (or File › FTP Settings) to open, read, inspect, or edit your FTP server slots securely.",
        );
    }
    if n_lbl.contains("copyright") || n_lbl.contains("iptc") || n_lbl.contains("photographer") {
        return GuideEntry::new(
            "Metadata",
            "Camera-body metadata text entry or display (kept outside plain camera settings files).",
            "Edit photographer, copyright, and IPTC strings directly on the camera body using its on-screen keyboard or Sony's IPTC metadata tool.",
        );
    }
    if n_tab == "shooting" && n_lbl.contains("zoom") {
        return GuideEntry::new(
            "Live Zoom",
            "Live lens, Clear Image, or digital zoom control operated during shooting.",
            "Only the Zoom Range selector is stored in camera settings files; live focal/zoom position changes on the lens or rocker directly.",
        );
    }
    if n_lbl.contains("focusmagnifier") || n_lbl.contains("focusmagnif") {
        return GuideEntry::new(
            "Manual Focus Aid",
            "One-shot live-view Focus Magnifier trigger operated on the camera body.",
            "Focus Magnif. Time and Initial Focus Mag. preferences are stored separately in camera settings files.",
        );
    }
    if n_lbl == "varshutterset" || n_lbl == "variableshutterset" {
        return GuideEntry::new(
            "Anti-flicker",
            "Live high-resolution shutter speed tuned on the camera while Var. Shutter is On.",
            "Like live dial shutter speed, Var. Shutter Set. is not saved in camera settings files (only the Var. Shutter On/Off switch and any saved Camera Set. Memory snapshots are stored).",
        );
    }
    if n_lbl.contains("format") {
        return GuideEntry::new(
            "Memory Cards",
            "Formats a memory card directly inside the camera body—never stored in settings files.",
            "Always back up important photos and video first and format cards in-camera so folder structure and database files match the body.",
        );
    }
    if n_lbl.contains("initialize") || n_lbl.contains("reset") && !n_lbl.contains("filenumber") && !n_lbl.contains("seriescounter") {
        return GuideEntry::new(
            "Camera Reset",
            "Resets camera, network, or password settings immediately on the camera body.",
            "Save a backup CAMSET file before performing any reset on the body so you can reload your shooting setup afterwards.",
        );
    }
    if n_grp.contains("wifi") || n_grp.contains("wiredlan") || n_grp.contains("networkstreaming") || n_lbl.contains("ipaddress") || n_lbl.contains("ssid") {
        return GuideEntry::new(
            "Network",
            "Private network identity, credentials, pairing, or live connection status stored only on the camera body.",
            "Sony omits Wi-Fi/LAN credentials from plain camera settings files for security. Configure pairing and network passwords directly on the camera.",
        );
    }
    if n_lbl.contains("serialnumber") || n_lbl.contains("deviceaddress") || n_lbl.contains("certif") {
        return GuideEntry::new(
            "Hardware Info",
            "Read-only camera identity or regulatory logo screen displayed on the body.",
            "Serial numbers and regulatory screens stay on the camera body and are never written into shareable camera definitions.",
        );
    }
    if n_lbl.contains("sensorclean") || n_lbl.contains("pixelmapping") {
        return GuideEntry::new(
            "Sensor Maintenance",
            "Active hardware sensor action executed immediately on the camera body.",
            "Sensor cleaning and pixel mapping are intentionally run by hand on the camera body for hardware safety.",
        );
    }
    if n_grp.contains("areadate") || n_lbl.contains("datetime") || n_lbl.contains("language") {
        return GuideEntry::new(
            "Body Setup",
            "Camera clock, region, or language setup configured directly on the camera body.",
            "Keep your clock synced across multi-camera shoots right before rolling so files sort cleanly by capture timestamp.",
        );
    }
    if n_lbl == "forcedfilenumberreset" {
        return GuideEntry::new(
            "Cards & Files",
            "One-shot action that creates a new folder and resets still-image numbering to 0001 for the next shot.",
            "Runs directly on the active memory card even when File Number is set to Series (not stored in camera settings files).",
        );
    }
    if n_lbl == "seriescounterreset" {
        return GuideEntry::new(
            "Cards & Files",
            "One-shot action that resets the movie clip counter back to 0001 on the active memory card.",
            "Runs directly on the camera body for the next recording (not stored in camera settings files).",
        );
    }
    if n_lbl == "createnewfolder" || n_lbl == "selectrecfolder" {
        return GuideEntry::new(
            "Cards & Files",
            "Card-specific folder action executed directly on the active memory card.",
            "Creates or selects the active still-image recording folder on the card inside the camera (not stored in camera settings files).",
        );
    }
    if n_lbl.contains("userlut") {
        return GuideEntry::new(
            "User LUTs",
            "Manages .cube look-up table files stored on the camera body.",
            "LUT files live inside camera memory separately from CAMSET settings files; load them from card or with Camset's safe LUT import tool.",
        );
    }
    GuideEntry::new(
        if !group.trim().is_empty() { group.trim() } else { "Camera Body" },
        "Displayed in the camera's menu, but not stored as an editable record inside camera settings files.",
        "This row either opens a body-only status/pairing screen or executes an immediate action directly on the camera body.",
    )
}

impl App {
    /// Non-focusable top-right `▾ Guide: Brief | Detailed | Off` disclosure strip shared across
    /// normal settings, hybrid inspectors, submenu/custom panels, and camera-only rows.
    /// Keeps `SelectableLabel` / `Toggled` AccessKit metadata without trapping keyboard focus.
    pub(crate) fn detail_guide_tabs_bar_ui(&self, ui: &mut egui::Ui) -> Option<AiHelpMode> {
        let mut clicked_mode = None;
        let mode = self.prefs.clean_ai_help_mode();
        let last_id = egui::Id::new("camset_last_ai_help_mode");
        let last_expanded = if mode != AiHelpMode::Off {
            ui.ctx().data_mut(|d| d.insert_temp(last_id, mode));
            mode
        } else {
            ui.ctx().data(|d| d.get_temp::<AiHelpMode>(last_id)).unwrap_or(AiHelpMode::Brief)
        };
        let active_col = tone::focus(ui.visuals());
        let weak_col = tone::weak(ui.visuals());
        let strong_col = ui.visuals().strong_text_color();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            let fold_lbl = if mode == AiHelpMode::Off { "▸ Guide:" } else { "▾ Guide:" };
            let font = egui::TextStyle::Small.resolve(ui.style());
            let fg = ui.painter().layout_no_wrap(fold_lbl.to_string(), font.clone(), weak_col);
            let fpad = egui::vec2(3.0, 2.0);
            let (frect, fresp) = ui.allocate_exact_size(fg.size() + fpad * 2.0, egui::Sense::CLICK);
            fresp.widget_info(|| {
                egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, ui.is_enabled(), mode != AiHelpMode::Off, "Guide")
            });
            if ui.is_rect_visible(frect) {
                if fresp.hovered() {
                    ui.painter().rect_filled(frect, 2.0, ui.visuals().widgets.hovered.weak_bg_fill);
                }
                let fpos = egui::pos2(frect.left() + fpad.x, frect.center().y - fg.size().y * 0.5);
                ui.painter().galley(fpos, fg, weak_col);
            }
            if fresp
                .on_hover_text("Collapse or expand Camset's AI-assisted Photographer guide")
                .clicked()
            {
                clicked_mode = Some(if mode == AiHelpMode::Off { last_expanded } else { AiHelpMode::Off });
            }
            for (m, tab_lbl, tip) in [
                (AiHelpMode::Brief, "Brief", "Show concise 1-sentence summary"),
                (AiHelpMode::Detailed, "Detailed", "Show summary plus full photographer tips"),
                (AiHelpMode::Off, "Off", "Hide AI photographer guide (keeps real camera help)"),
            ] {
                let is_on = mode == m;
                let text_col = if is_on { strong_col } else { weak_col };
                let galley = ui.painter().layout_no_wrap(tab_lbl.to_string(), font.clone(), text_col);
                let pad = egui::vec2(5.0, 2.0);
                let desired = galley.size() + pad * 2.0;
                let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::CLICK);
                resp.widget_info(|| {
                    egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, ui.is_enabled(), is_on, tab_lbl)
                });
                if ui.is_rect_visible(rect) {
                    if resp.hovered() {
                        ui.painter().rect_filled(rect, 2.0, ui.visuals().widgets.hovered.weak_bg_fill);
                    } else if is_on {
                        ui.painter().rect_filled(rect, 2.0, tone::muted_chosen(ui.visuals()));
                    }
                    let text_pos = egui::pos2(rect.left() + pad.x, rect.center().y - galley.size().y * 0.5);
                    ui.painter().galley(text_pos, galley, text_col);
                    if is_on {
                        ui.painter().hline(
                            rect.x_range(),
                            rect.bottom() - 1.0,
                            egui::Stroke::new(2.0_f32, active_col),
                        );
                    }
                }
                if resp.on_hover_text(tip).clicked() {
                    clicked_mode = Some(m);
                }
            }
        });
        clicked_mode
    }

    /// Top breadcrumb/title row with the non-focusable `▾ Guide: Brief | Detailed | Off` strip flush right.
    pub(crate) fn detail_header_top_row_ui(
        &self,
        ui: &mut egui::Ui,
        left_text: &str,
        left_color: egui::Color32,
        is_title: bool,
    ) -> Option<AiHelpMode> {
        let mut clicked_mode = None;
        let make_left = |ui: &mut egui::Ui, truncate: bool| {
            let rt = if is_title {
                RichText::new(left_text).strong().color(left_color)
            } else {
                RichText::new(left_text).small().color(left_color)
            };
            let lbl = if truncate { egui::Label::new(rt).truncate() } else { egui::Label::new(rt).wrap() };
            ui.add(lbl);
        };
        if ui.available_width() >= 300.0 {
            let row_w = ui.available_width();
            ui.horizontal(|ui| {
                ui.set_width(row_w);
                let left_max = (row_w - 178.0).max(60.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(left_max, ui.spacing().interact_size.y.max(18.0)),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_max_width(left_max);
                        make_left(ui, true);
                    },
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    clicked_mode = self.detail_guide_tabs_bar_ui(ui);
                });
            });
        } else {
            ui.horizontal_wrapped(|ui| {
                make_left(ui, false);
                clicked_mode = self.detail_guide_tabs_bar_ui(ui);
            });
        }
        clicked_mode
    }

    /// Compact inline metadata badge for `Affects:` scope labels.
    pub(crate) fn affects_chip_ui(ui: &mut egui::Ui, affects: &str) {
        let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
        let weak_col = tone::weak(ui.visuals());
        egui::Frame::NONE
            .fill(ui.visuals().faint_bg_color)
            .stroke(stroke)
            .corner_radius(2.0)
            .inner_margin(egui::Margin::symmetric(5, 1))
            .show(ui, |ui| {
                ui.label(RichText::new(format!("Affects: {affects}")).small().color(weak_col));
            });
    }

    /// Deduplicated camera help + AI Photographer guide body:
    /// shows `cam_help` once when available (never repeating `brief`), or `brief` otherwise;
    /// appends `detailed` only in `AiHelpMode::Detailed`.
    pub(crate) fn photographer_guide_body_ui(
        &self,
        ui: &mut egui::Ui,
        cam_help: Option<&str>,
        brief: &str,
        detailed: &str,
        compact: bool,
        brief_hover: Option<&str>,
    ) {
        let mode = self.prefs.clean_ai_help_mode();
        let weak_col = tone::weak(ui.visuals());
        if let Some(ch) = cam_help {
            let lbl = if compact { RichText::new(ch).small() } else { RichText::new(ch) };
            ui.add(egui::Label::new(lbl).wrap())
                .on_hover_text(self.help_hover(true, &self.schema.help_src));
            if mode == AiHelpMode::Detailed && !detailed.is_empty() {
                ui.add_space(3.0);
                let tip_lbl = if compact { RichText::new(detailed).small().color(weak_col) } else { RichText::new(detailed).small() };
                ui.add(egui::Label::new(tip_lbl).wrap())
                    .on_hover_text("Extended photographer tip (Camset AI-assisted guide)");
            }
            return;
        }
        if mode == AiHelpMode::Off {
            return;
        }
        let lead = if !brief.is_empty() { brief } else { detailed };
        if !lead.is_empty() {
            let lbl = if compact { RichText::new(lead).small() } else { RichText::new(lead) };
            let r = ui.add(egui::Label::new(lbl).wrap());
            if let Some(h) = brief_hover {
                r.on_hover_text(h);
            }
        }
        if mode == AiHelpMode::Detailed && !detailed.is_empty() && !brief.is_empty() {
            ui.add_space(3.0);
            let tip_lbl = if compact { RichText::new(detailed).small().color(weak_col) } else { RichText::new(detailed).small() };
            ui.add(egui::Label::new(tip_lbl).wrap())
                .on_hover_text("Extended photographer tip (Camset AI-assisted guide)");
        }
    }
}
