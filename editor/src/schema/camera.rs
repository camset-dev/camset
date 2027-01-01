use super::setting::{MenuDef, Setting};
use crate::camset::{CamSet, FileFormat};
use serde::{Deserialize, Serialize};

/// Camera-specific facts, from the camera's definition file (data/<model>_fw<fw>/camera_<model>_fw<fw>.json in the kit).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Camera {
    /// Model name written in the file header (e.g. "ILCE-1M2").
    pub model: Option<String>,
    /// The name photographers know the camera by ("α1 II"), shown beside the model code; None: the code alone.
    pub display_name: Option<String>,
    /// Record count of every section (live settings first, then the memory sets).
    pub section_counts: Vec<usize>,
    /// The container the camera writes its settings in (docs/decisions/0020). None: the definition describes no
    /// file, so none opens with it.
    pub file: Option<FileFormat>,
    pub main_tiles: Option<MainTiles>,
    pub my_menu: Option<MyMenu>,
    pub memory_sets: Option<MemorySets>,
    /// Records the camera keeps as copies of each other; none: nothing is copied.
    pub mirrors: Vec<Mirror>,
    /// The live record that says which shooting mode a file was saved in, and the mode each of its values means: the
    /// mode of the live settings (`Camera::mode_of`). None: not known.
    pub live_mode: Option<LiveMode>,
    /// How long the camera link usually takes with this body.
    pub link_timing: Option<LinkTiming>,
    /// A settings file of this camera beside the definition, one it wrote with its personal text removed: Explore a
    /// sample opens it.
    pub sample: Option<String>,
    /// The name Save As offers when none of the camera's own is free; None: the file's own name.
    pub save_name: Option<SaveName>,
    /// Records that decide whether the camera stays reachable after loading a file.
    pub link_records: Vec<LinkRecord>,
    /// Live records the camera changes on every load (ignored when a read-back is compared).
    pub volatile_records: Vec<u16>,
    /// Menu tab colours, [r, g, b] by tab name (grey when missing).
    pub tab_colors: std::collections::BTreeMap<String, [u8; 3]>,
    /// Array settings shown as one table each (Picture Profiles, Creative Looks...).
    pub families: Vec<Family>,
    /// Camera wording used in hints and warnings.
    pub text: CameraText,
    /// The exposure page: which records hold each side of the exposure triangle and who sets it
    /// in each exposure mode. None = no exposure page.
    pub exposure: Option<Exposure>,
    /// The camera's menus, one per position of its switch of shooting modes, in the switch's order (`MenuDef`): the
    /// Menu shows one at a time where there are two or more (`menu_list`). Empty: one menu, the Stills rows with the
    /// other modes' after them (`Setting::row_mode`).
    pub menus: Vec<MenuDef>,
    /// Optional schema definitions for encrypted FTP transfer settings records (`FTPSET.DAT`), keyed by hex record id.
    pub ftp_records: std::collections::BTreeMap<String, FtpRecordDef>,
    /// Optional server slot count, string limits, and enum choices for `FTPSET.DAT` editing.
    pub ftp_server: Option<FtpServerSpec>,
    /// Optional declarative UI descriptors replacing editor-side Sony heuristics.
    pub ui: Option<CameraUi>,
}

/// Limits and option choices for FTP server slot editing in `FTPSET.DAT`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct FtpServerSpec {
    pub max_servers: Option<u16>,
    pub limits: FtpServerLimits,
    pub passive_mode: Vec<(u64, String)>,
    pub secure_protocol: Vec<(u64, String)>,
    pub directory_hierarchy: Vec<(u64, String)>,
    pub overwrite: Vec<(u64, String)>,
    pub root_cert_error: Vec<(u64, String)>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct FtpServerLimits {
    pub display_name: Option<usize>,
    pub host_name: Option<usize>,
    pub destination_dir: Option<usize>,
    pub user_name: Option<usize>,
    pub password: Option<usize>,
}

/// Declarative UI facts stored in `camera.ui` (docs/decisions/0020).
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct CameraUi {
    pub also_kept_label: Option<String>,
    pub memory_menu_rows: Vec<String>,
    pub memory_register_path: Option<String>,
    pub card_presets_note: Option<String>,
    pub card_folders: Vec<String>,
    pub card_presets: Option<CardPresetsUiSpec>,
    pub per_body_label: Option<String>,
    pub per_body_hover: Option<String>,
    pub tab_icons: std::collections::BTreeMap<String, String>,
    pub movie_menus: Vec<String>,
    pub video_system_row: Option<String>,
    pub af_registration: Option<AfRegistrationUiSpec>,
    pub screen_hidden_keys: Vec<String>,
    pub also_kept_groups: Vec<AlsoKeptGroupSpec>,
    pub wb_ctemp: Option<WbCtempUiSpec>,
    pub no_record_notes: Option<NoRecordNotesSpec>,
    pub shoot_mode_dial: Option<ShootModeDialSpec>,
    pub memory_filled: Option<MemoryFilledSpec>,
    pub unregistered_write_warning: Option<String>,
    pub memories_hud: Option<MemoriesHudSpec>,
    pub drive_mode: Option<DriveModeUiSpec>,
    pub orientation_groups: Vec<OrientationGroupSpec>,
    pub image_quality: Option<ImageQualityUiSpec>,
    pub codec_groups: Vec<CodecGroupSpec>,
    pub custom_holds: Option<CustomHoldsUiSpec>,
    pub parent_gates: Vec<ParentGateSpec>,
    pub dedup_twins: Vec<DedupTwinSpec>,
    pub diagnostics: Option<DiagnosticsUiSpec>,
    pub panels: Vec<UiPanelSpec>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct CardPresetsUiSpec {
    pub relative_dir: String,
    pub file_prefix: String,
    pub digits: usize,
    pub file_ext: String,
    pub video_system_tags: std::collections::BTreeMap<String, String>,
    pub slots_per_mode: usize,
    pub slot_prefix: String,
    pub name_prefix: String,
    pub standalone_name: String,
    pub write_blocked_reason: String,
    pub memory_signature: Option<String>,
}

impl CardPresetsUiSpec {
    /// Video system suffix tag (e.g. `"N"` or `"P"`) for stored header video-system byte `vsys`.
    pub fn video_tag(&self, vsys: Option<u8>) -> String {
        if let Some(b) = vsys {
            if let Some(t) = self.video_system_tags.get(&b.to_string()) {
                return t.clone();
            }
        }
        self.video_system_tags.values().next().cloned().unwrap_or_default()
    }

    /// Canonical filename for 1-based card preset `slot` (`1..=total_slots`) and video-system byte.
    pub fn file_name(&self, slot: u8, vsys: Option<u8>) -> String {
        let width = self.digits.max(2);
        let tag = self.video_tag(vsys);
        format!("{}{slot:0width$}{tag}{}", self.file_prefix, self.file_ext)
    }

    /// Parse `(slot_1_based, optional_video_tag)` from a card-preset filename (case-insensitive).
    pub fn parse_file_name(&self, file_name: &str) -> Option<(u8, Option<String>)> {
        let upper = file_name.to_ascii_uppercase();
        let pref = self.file_prefix.to_ascii_uppercase();
        let ext = self.file_ext.to_ascii_uppercase();
        let inner = upper.strip_prefix(&pref)?.strip_suffix(&ext)?;
        let d = self.digits.max(1);
        if inner.len() < d || !inner[..d].bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let slot: u8 = inner[..d].parse().ok().filter(|&s| s >= 1)?;
        let rem = &inner[d..];
        if rem.is_empty() {
            return if self.video_system_tags.is_empty() { Some((slot, None)) } else { None };
        }
        let matched = self.video_system_tags.values().find(|t| t.eq_ignore_ascii_case(rem))?;
        Some((slot, Some(matched.clone())))
    }
}

/// Body-specific diagnostic wording for camera link prompts and failure causes (`camera.ui.diagnostics`).
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct DiagnosticsUiSpec {
    pub login_hover: Option<String>,
    pub switch_usb_hover: Option<String>,
    pub net_service_weak_detail: Option<String>,
    pub net_service_down_detail: Option<String>,
    pub causes: std::collections::BTreeMap<String, String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct AlsoKeptGroupSpec {
    pub title: String,
    pub keys: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct WbCtempUiSpec {
    pub owner_keys: Vec<String>,
    pub option_values: Vec<i64>,
    pub kelvin_keys: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct NoRecordNotesSpec {
    pub version_row: Option<String>,
    pub version_note: Option<String>,
    pub video_system_note: Option<String>,
    pub ftp_rows: Vec<String>,
    pub ftp_groups: Vec<String>,
    pub ftp_note: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct AfRegistrationUiSpec {
    pub master_keys: Vec<String>,
    pub stored_data_keys: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct ShootModeDialSpec {
    pub override_key: Option<String>,
    pub menu_override_value: Option<i64>,
    pub menu_override_label: Option<String>,
    pub shoot_mode_keys: Vec<String>,
    pub mr_keys: std::collections::BTreeMap<String, String>,
    pub badge_prefixes: std::collections::BTreeMap<String, String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct MemoryFilledSpec {
    pub key: Option<String>,
    pub filled_values: Vec<i64>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct MemoriesHudSpec {
    pub mode_key: Option<String>,
    pub aperture_key: Option<String>,
    pub shutter_num_key: Option<String>,
    pub shutter_den_key: Option<String>,
    pub shutter_key: Option<String>,
    pub iso_key: Option<String>,
    pub comp_key: Option<String>,
    pub wb_key: Option<String>,
    pub focus_area_key: Option<String>,
    pub af_mode_key: Option<String>,
    pub drive_key: Option<String>,
    pub metering_key: Option<String>,
    pub creative_look_key: Option<String>,
    pub picture_profile_key: Option<String>,
    pub file_format_key: Option<String>,
    pub shutter_caption: Option<String>,
    pub aperture_caption: Option<String>,
    pub iso_caption: Option<String>,
    pub comp_caption: Option<String>,
    pub stills_items: Vec<MemoriesHudItemSpec>,
    pub video_items: Vec<MemoriesHudItemSpec>,
    pub by_mode: std::collections::BTreeMap<String, Vec<MemoriesHudItemSpec>>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct MemoriesHudItemSpec {
    pub caption: String,
    pub tile_captions: Vec<String>,
    pub keys: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct DriveModeUiSpec {
    pub key: Option<String>,
    pub cont_speed_key: Option<String>,
    pub cont_values: Vec<i64>,
    pub speed_prio_values: Vec<i64>,
    pub single_burst_values: Vec<i64>,
    pub cont_timer_values: Vec<i64>,
    pub single_timer_values: Vec<i64>,
    pub wb_bracket_values: Vec<i64>,
    pub dro_bracket_values: Vec<i64>,
    pub burst_key: Option<String>,
    pub cont_timer_key: Option<String>,
    pub single_timer_key: Option<String>,
    pub wb_bracket_key: Option<String>,
    pub dro_bracket_key: Option<String>,
    pub eshutter_speed_keys: std::collections::BTreeMap<String, String>,
    pub cont_label: Option<String>,
    pub single_burst_label: Option<String>,
    pub cont_timer_label: Option<String>,
    pub single_timer_label: Option<String>,
    pub wb_bracket_label: Option<String>,
    pub dro_bracket_label: Option<String>,
    pub eshutter_suffix: Option<String>,
    pub brackets: Vec<DriveBracketSpec>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct DriveBracketSpec {
    pub kind: Option<String>,
    pub label: Option<String>,
    pub short_label: Option<String>,
    pub drive_values: Vec<i64>,
    pub sub_key: Option<String>,
    pub order_key: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct OrientationGroupSpec {
    pub label: String,
    pub short_label: Option<String>,
    pub owner_row: Option<String>,
    pub heading: Option<String>,
    pub default_open: bool,
    pub sync_vertical_when_off: bool,
    pub switch_key: Option<String>,
    pub vertical_on_values: Vec<i64>,
    pub off_values: Vec<i64>,
    pub area_switch_values: Vec<i64>,
    pub entries: Vec<OrientationEntrySpec>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct OrientationEntrySpec {
    pub orientation: String,
    pub keys: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct ImageQualityUiSpec {
    pub heading: Option<String>,
    pub rec_media_heading: Option<String>,
    pub rec_media_still_key: Option<String>,
    pub rec_media_movie_key: Option<String>,
    pub rec_media_keys: Vec<String>,
    pub auto_switch_key: Option<String>,
    pub sort_value: Option<i64>,
    pub slot1_value: Option<i64>,
    pub slot2_value: Option<i64>,
    pub simult_value: Option<i64>,
    pub jh_switch_key: Option<String>,
    pub jh_heif_values: Vec<i64>,
    pub standard_label: Option<String>,
    pub slot1_label: Option<String>,
    pub slot2_label: Option<String>,
    pub simult_label: Option<String>,
    pub jpeg_label: Option<String>,
    pub heif_label: Option<String>,
    pub rows: Vec<ImageQualityRowSpec>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct ImageQualityRowSpec {
    pub label: String,
    pub standard_key: Option<String>,
    pub slot1_key: Option<String>,
    pub slot2_key: Option<String>,
    pub gate: Option<String>,
    pub raw_values: Vec<i64>,
    pub jh_values: Vec<i64>,
    pub slot_raw_values: Vec<i64>,
    pub slot_jh_values: Vec<i64>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct CodecGroupSpec {
    pub heading: Vec<String>,
    pub kind: String,
    pub tile_set: Option<String>,
    pub file_format_key: Option<String>,
    pub capture_fps_key: Option<String>,
    pub capture_fps_by_value: std::collections::BTreeMap<String, f64>,
    pub interval_key: Option<String>,
    pub interval_sec_by_value: std::collections::BTreeMap<String, f64>,
    pub formats: Vec<CodecFormatSpec>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct CodecFormatSpec {
    pub label: String,
    pub match_values: Vec<i64>,
    pub fps_key: Option<String>,
    pub record_setting_key: Option<String>,
    pub capture_fps_key: Option<String>,
    pub playback_fps_key: Option<String>,
    pub rate_buckets_by_value: std::collections::BTreeMap<String, String>,
    pub fps_by_value: std::collections::BTreeMap<String, f64>,
    pub record_setting_by_rate: Vec<CodecRateRecordSpec>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct CodecRateRecordSpec {
    pub fps_values: Vec<i64>,
    pub key: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct CustomHoldsUiSpec {
    pub heading: Vec<String>,
    pub max_visible_slot: Option<usize>,
    pub working_copy_label: Option<String>,
    pub slots: Vec<HoldSlotSpec>,
    pub rows: Vec<HoldRowSpec>,
    pub extra_keys: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct HoldSlotSpec {
    pub index: usize,
    pub label: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct HoldRowSpec {
    pub canon: String,
    pub label: String,
    pub cells: Vec<HoldCellSpec>,
    pub subs: Vec<HoldSubSpec>,
    pub companion_heading: Option<String>,
    pub companion_subtitle: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct HoldCellSpec {
    pub slot: usize,
    pub reg_key: String,
    pub reg_elem: Option<u16>,
    pub val_key: Option<String>,
    pub on_value: Option<i64>,
    pub off_value: Option<i64>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct HoldSubSpec {
    pub label: String,
    pub trigger_kind: String,
    pub trigger_values: Vec<i64>,
    pub slots: Vec<HoldSubSlotSpec>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct HoldSubSlotSpec {
    pub slot: usize,
    pub key: String,
    pub elem: Option<u16>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct ParentGateSpec {
    pub child_key: Option<String>,
    pub child_keys: Vec<String>,
    pub parent_key: String,
    pub enabled_values: Vec<i64>,
    pub note: Option<String>,
}

impl ParentGateSpec {
    /// True when this gate applies to `key` (via either singular `child_key` or grouped `child_keys`).
    pub fn matches_child(&self, key: &str) -> bool {
        self.child_key.as_deref() == Some(key) || self.child_keys.iter().any(|k| k == key)
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct DedupTwinSpec {
    pub primary_key: String,
    pub duplicate_keys: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct UiPanelSpec {
    pub kind: String,
    pub sub_kind: Option<String>,
    pub heading: Vec<String>,
    pub display_label: Option<String>,
    pub summary_word: Option<String>,
    pub caption: Option<String>,
    pub leading_only: bool,
    pub separate_key: Option<String>,
    pub separate_on_value: Option<i64>,
    pub separate_off_value: Option<i64>,
    pub gate_key: Option<String>,
    pub gate_values: Vec<i64>,
    pub follow_custom_values: Vec<i64>,
    pub option_label: Option<String>,
    pub lower_values: Vec<i64>,
    pub defaults: Vec<i64>,
    pub ire_max: Option<i64>,
    pub controls: Vec<UiControlSpec>,
    pub fn_groups: Vec<UiFnGroupSpec>,
    pub my_dial_sets: Vec<UiMyDialSetSpec>,
    pub keys: Vec<String>,
    pub slots: Vec<UiPanelSlotSpec>,
    pub format_key: Option<String>,
    pub df_values: Vec<i64>,
    pub mode_key: Option<String>,
    pub lower_key: Option<String>,
    pub std_key: Option<String>,
    pub range_key: Option<String>,
    pub setup_key: Option<String>,
    pub manual_key: Option<String>,
    pub auto_values: Vec<i64>,
    pub preview: Option<UiFilePreviewSpec>,
    pub zones: Vec<UiZoneSpec>,
    pub axis_x_key: Option<String>,
    pub axis_y_key: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct UiControlSpec {
    pub key: String,
    pub surface: String,
    pub short_label: String,
    pub cross_short_label: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct UiFnGroupSpec {
    pub label: String,
    pub short_label: Option<String>,
    pub upper: Vec<Option<String>>,
    pub lower: Vec<Option<String>>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct UiMyDialSetSpec {
    pub label: String,
    pub slots: Vec<UiMyDialSlotSpec>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct UiMyDialSlotSpec {
    pub slot_label: String,
    pub key: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct UiSubToggleSpec {
    pub label: String,
    pub key: String,
    pub on_value: i64,
    pub off_value: i64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct UiPanelSlotSpec {
    pub label: String,
    pub key: String,
    pub on_value: Option<i64>,
    pub off_value: Option<i64>,
    pub tag: Option<String>,
    pub group: Option<String>,
    pub role: Option<String>,
    pub m_key: Option<String>,
    pub other_key: Option<String>,
    pub timeout_key: Option<String>,
    pub timeout_on: Option<i64>,
    pub timeout_off: Option<i64>,
    pub sub_toggles: Vec<UiSubToggleSpec>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct UiMovieFormatSpec {
    pub match_values: Vec<i64>,
    pub match_token: Option<String>,
    pub template: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct UiFilePreviewSpec {
    pub kind: Option<String>,
    pub still_template: Option<String>,
    pub default_folder: Option<String>,
    pub date_folder: Option<String>,
    pub default_prefix: Option<String>,
    pub sample_ext: Option<String>,
    pub sample_stem: Option<String>,
    pub number_key: Option<String>,
    pub prefix_key: Option<String>,
    pub folder_form_key: Option<String>,
    pub reset_values: Vec<i64>,
    pub date_folder_values: Vec<i64>,
    pub format_key: Option<String>,
    pub title_key: Option<String>,
    pub cam_id_key: Option<String>,
    pub reel_key: Option<String>,
    pub cam_pos_key: Option<String>,
    pub movie_formats: Vec<UiMovieFormatSpec>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct UiZoneSpec {
    pub value: i64,
    pub mask: u16,
    pub short_label: Option<String>,
    pub group: Option<String>,
}

/// Optional definition entry describing one record inside an encrypted FTP settings file.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct FtpRecordDef {
    pub name: String,
    /// Optional type override: `"text"`, `"uint"`, `"flag"`, or `"bytes"`.
    pub kind: Option<String>,
    /// Whether this text field should be masked by default in the UI (credentials / secrets).
    pub sensitive: bool,
    /// Optional decimal value labels for byte flags / small enums.
    pub values: std::collections::BTreeMap<String, String>,
}

/// The exposure page's definition. Keys are setting keys from the schema; an empty key means the
/// file does not store that value there (`ExposureSide::live_note` says why).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Exposure {
    pub title: String,
    /// The exposure mode in the live settings and in a memory set.
    pub mode_key: String,
    pub memory_mode_key: String,
    /// What the live mode record holds, shown under it (e.g. the mode dial's position).
    pub mode_note: String,
    /// Who sets the aperture and the shutter in each mode, by the mode record's label.
    pub control: std::collections::BTreeMap<String, Control>,
    pub aperture: ExposureSide,
    pub shutter: ExposureSide,
    pub iso: ExposureSide,
    /// Exposure compensation and its step.
    pub comp_key: String,
    pub step_key: String,
    /// The page's columns; empty: the live settings and the dial's memories.
    pub sections: Vec<usize>,
}

/// "you" or "camera" for the aperture, the shutter and (optionally) ISO in one exposure mode.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Control {
    pub aperture: String,
    pub shutter: String,
    /// Empty: the camera sets ISO when it holds its AUTO value (`ExposureSide::auto_value`), else you do.
    pub iso: String,
}

/// One side of the triangle: where its value is stored, the scale it is drawn on, and the limits
/// on what the camera may choose for it.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ExposureSide {
    pub key: String,
    pub memory_key: String,
    /// A time stored as a fraction (seconds = numerator / denominator), in a memory set.
    pub memory_numerator_key: String,
    pub memory_denominator_key: String,
    /// The record whose value labels span the scale (its lowest and highest stops).
    pub scale_key: String,
    /// The value that hands this side to the camera (ISO AUTO).
    pub auto_value: Option<i64>,
    pub limits: Vec<ExposureLimit>,
    /// Why the live settings hold no value for this side ("on the camera's dials, not in the file").
    pub live_note: String,
}

/// A limit on one side: a range (min_key..max_key) or one bound (key), in force "always", while
/// the camera sets the side ("camera"), or while it does and ISO is on AUTO ("camera_iso_auto").
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ExposureLimit {
    pub name: String,
    pub min_key: String,
    pub max_key: String,
    pub key: String,
    pub applies: String,
    /// How a single bound reads on the scale, e.g. "slowest".
    pub bound: String,
}

/// Absent column/row combinations in a family table (e.g. Saturation on monochrome looks).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct AbsentCellRule {
    pub columns: Vec<String>,
    pub rows: Vec<String>,
}

/// Groups whose name starts with `prefix` are shown together as one table titled `title`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Family {
    pub prefix: String,
    /// How the family is shown; only "table" so far.
    pub kind: String,
    pub title: String,
    /// Each column's title: "group_suffix" the last word of its group's name ("PP3"), else the whole name.
    pub column_label: String,
    /// A line under the table.
    pub note: String,
    /// Column/row combinations that do not exist on the camera outside Expert Show hidden.
    pub absent_cells: Vec<AbsentCellRule>,
    /// Menu row path owning this family's Copy/Reset actions or table link.
    pub owner_row: Vec<String>,
    /// Whether this family exposes Copy and Reset actions.
    pub copy_reset: bool,
}

impl Family {
    /// A column's title from its group's name.
    pub fn column_title(&self, group: &str) -> String {
        if self.column_label == "group_suffix" { group.rsplit(' ').next().unwrap_or("").to_string() } else { group.to_string() }
    }

    /// True when `(col, row)` is marked absent on the camera body.
    pub fn is_absent_cell(&self, col: &str, row: &str) -> bool {
        self.absent_cells.iter().any(|r| {
            r.columns.iter().any(|c| c == col) && r.rows.iter().any(|rn| rn == row)
        })
    }
}

/// Camera wording; every field is optional and the editor words things generically without it.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct CameraText {
    /// A menu tab whose items cannot be added to My Menu, and why.
    pub mymenu_excluded_tab: Option<String>,
    pub mymenu_excluded_reason: Option<String>,
    /// The camera menu item that registers the live settings into a memory.
    pub memory_register_menu: Option<String>,
    /// What recalls memory {m} on the camera, e.g. "turning the dial to {m}".
    pub memory_dial_hint: Option<String>,
    /// The Memories page's title, "{list}" standing for the dial's memories ("Memories {list}": "Memories 1, 2, 3"),
    /// and what it says the memories are.
    pub memories_title: Option<String>,
    pub memories_intro: Option<String>,
    /// Where the camera saves a settings file.
    pub save_load_path: Option<String>,
    /// How many settings files the camera's Load list shows.
    pub max_settings_files_on_card: Option<usize>,
    /// The folder on the card that holds the settings files, with "/" between folders (the editor's default:
    /// CAMSET).
    pub card_folder: Option<String>,
    /// How the camera names a settings file, "nn" standing for its two-digit number (the editor's default:
    /// CAMSETnn.DAT).
    pub settings_file_name: Option<String>,
    /// Connect dialog: what to set on the camera for each link, a note under the network steps,
    /// and where the camera shows its network address. Generic steps are shown without them.
    pub connect_usb_steps: Vec<String>,
    pub connect_network_steps: Vec<String>,
    pub connect_network_note: Option<String>,
    pub address_hint: Option<String>,
    /// What to check after a read failed and the camera link named no cause, over USB and over the network.
    pub read_failed_usb: Option<String>,
    pub read_failed_network: Option<String>,
    /// Said when only the records the camera changes on every load differ after a write; "{n}" is how many.
    pub volatile_note: Option<String>,
    /// Where a setting's shooting modes ("Applies in") come from.
    pub modes_source: Option<String>,
    /// The Main page's name and My Menu's, as the camera calls them.
    pub main_title: Option<String>,
    pub my_menu_name: Option<String>,
    /// The Menu's entry for the settings the camera's menus do not hold (the editor's "Not in the menus" without it).
    pub off_menu_name: Option<String>,
    /// The words before the buttons that pick one of the camera's menus (`Camera::menus`), and their hover.
    pub menus_label: Option<String>,
    pub menus_hover: Option<String>,
}

impl CameraText {
    /// The Main page's name ("Main").
    pub fn main_title(&self) -> &str {
        self.main_title.as_deref().filter(|t| !t.is_empty()).unwrap_or("Main")
    }

    /// My Menu's name ("My Menu").
    pub fn my_menu_name(&self) -> &str {
        self.my_menu_name.as_deref().filter(|t| !t.is_empty()).unwrap_or("My Menu")
    }

    /// The Menu's entry for the settings the camera's menus do not hold ("Not in the menus").
    pub fn off_menu_name(&self) -> &str {
        self.off_menu_name.as_deref().filter(|t| !t.is_empty()).unwrap_or("Not in the menus")
    }

    /// The words before the buttons that pick one of the camera's menus ("Camera menu:").
    pub fn menus_label(&self) -> &str {
        self.menus_label.as_deref().filter(|t| !t.is_empty()).unwrap_or("Camera menu:")
    }

    /// The hover of the buttons that pick one of the camera's menus, window and page alike.
    pub fn menus_hover(&self) -> &str {
        self.menus_hover.as_deref().filter(|t| !t.is_empty())
            .unwrap_or("The camera's menu shows other settings in each shooting mode. Pick one to see the menu as the camera shows it. This changes nothing in the file.")
    }
}

/// How long the camera link usually takes, in seconds. Without the definition's, the link's usual times.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct LinkTiming {
    /// A read, until this computer has timed its own (the editor then names the median of its last reads).
    pub read_s: u32,
    /// How long after an upload the camera is usually back: the first try to read it back starts then.
    pub restart_s: u32,
    /// After a try to read it back that failed, the next starts once this has passed since that one began (at once
    /// when the try took longer).
    pub poll_s: u32,
    /// When to give up reading the camera back, counted from the end of the upload.
    pub timeout_s: u32,
}

impl Default for LinkTiming {
    /// A camera whose definition names no times: the times measured on a body back 28 s after an upload (so a
    /// restart of 30). A slower body costs only a failed try or two, `poll_s` apart, before it answers; a faster one
    /// would cost the wait.
    fn default() -> Self {
        LinkTiming { read_s: 5, restart_s: 30, poll_s: 8, timeout_s: 180 }
    }
}

/// The name Save As offers when it finds none of the camera's own free: the opened file's name cut to `stem_chars`
/// characters, upper case, then `suffix`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct SaveName {
    pub stem_chars: usize,
    pub suffix: String,
}

/// The camera's Main page tiles, left to right, top to bottom.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct MainTiles(pub Vec<TileSet>);

/// One Main page of the camera (e.g. Stills, Movie, S&Q): its name and tiles.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct TileSet {
    pub name: String,
    pub tiles: Vec<Tile>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TileKind {
    /// Fixed settings (`keys`).
    #[default]
    Keys,
    /// `keys` in the live settings, `memory_keys` in a memory set.
    LiveOrMemory,
    /// A fraction stored in memory sets only (shutter speed): n/d, or n" when d is 1.
    Fraction,
}

/// One Main page tile; keys are setting keys from the schema.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Tile {
    pub caption: String,
    /// How many columns of the 4-column Main grid this tile spans (`1..=4`, default `1`).
    pub col_span: Option<u8>,
    /// Optional sub-page heading the camera groups this tile under (e.g. `"Main1"`, `"Main2"`).
    pub page: Option<String>,
    pub kind: TileKind,
    pub keys: Vec<String>,
    pub memory_keys: Vec<String>,
    pub numerator_key: Option<String>,
    pub denominator_key: Option<String>,
    /// What the tile shows in the live settings when they hold no value for it ("not stored (live)").
    pub live_text: String,
    /// Optional semantic role (`shoot_mode`, `image_quality`, `codec_frame_rate`, `codec_record_setting`, `drive_mode`).
    pub role: Option<String>,
}

impl Tile {
    /// Columns spanned on the 4-column Main grid (clamped to `1..=4`, default `1`).
    pub fn span(&self) -> usize {
        usize::from(self.col_span.unwrap_or(1).clamp(1, 4))
    }

    /// The setting keys the tile shows when editing `target` (0 = live settings).
    pub fn keys_for(&self, target: usize) -> Vec<&str> {
        match self.kind {
            TileKind::Keys => self.keys.iter().map(String::as_str).collect(),
            TileKind::LiveOrMemory => if target == 0 { &self.keys } else { &self.memory_keys }.iter().map(String::as_str).collect(),
            TileKind::Fraction => if target == 0 { vec![] } else { self.numerator_key.iter().chain(&self.denominator_key).map(String::as_str).collect() },
        }
    }
}

/// My Menu: one array record per page in the live settings.
#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct MyMenu {
    pub records: Vec<u16>,
    /// The code of an empty slot.
    pub empty: i64,
    pub max_items: usize,
    /// The camera keeps the items packed from the top: adding fills the first empty slot, removing closes the gap.
    /// False: removing only empties the slot.
    pub packed: bool,
}

impl Default for MyMenu {
    fn default() -> Self {
        MyMenu { records: Vec::new(), empty: 0, max_items: 0, packed: true }
    }
}

/// The memory sets on the mode dial and how the others are named.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct MemorySets {
    /// Sections the mode dial recalls (1 = the first memory set).
    pub dial: Vec<usize>,
    /// The memory sets of each shooting mode, by mode ("Stills": [1, 2, 3], "Movie": [4, 5, 6], …). Ordered by
    /// their first set where an order is needed (`Camera::modes`).
    pub modes: std::collections::BTreeMap<String, Vec<usize>>,
    pub names: std::collections::BTreeMap<String, String>,
    /// Name of the other memory sets: "<prefix> <n>".
    pub other_prefix: String,
    /// Short column labels by section ("1": "M1"); a section left out is "M<n>" on the dial, "S<n>" off it.
    pub short_names: std::collections::BTreeMap<String, String>,
    /// The sections Compare starts with (0 = the live settings); empty: the live settings and the dial's memories.
    pub default_columns: Vec<usize>,
}

/// The live record that says which shooting mode a file was saved in (`Camera::live_mode`): the setting's key, and the
/// mode each value means, by the value written as a number ("1": "Movie"), the modes named as `memory_sets.modes` names
/// them.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct LiveMode {
    pub key: String,
    pub modes: std::collections::BTreeMap<String, String>,
}

/// Two records the camera keeps as copies of each other (docs/decisions/0020): a live record holding one element
/// per memory set, and the same block in each set. A write to either is made to the other too.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Mirror {
    /// What the copies are, in words, for the note when a file does not hold them as the definition says.
    pub what: String,
    pub live_record: u16,
    pub set_record: u16,
    /// Bytes per element; None: the live record's element size in the file.
    pub element_bytes: Option<usize>,
    /// The section the live record's first element is the copy of.
    pub first_section: usize,
    /// The sections that hold a copy.
    pub sections: Vec<usize>,
}

impl Mirror {
    /// The element size, when `c` holds both records as the mirror needs them: the live record as one element of
    /// that size per section listed, and each of those sections' record of that size. None: the mirror is off for
    /// this file.
    pub fn stride_in(&self, c: &CamSet) -> Option<usize> {
        if self.first_section == 0 || self.sections.is_empty() {
            return None;
        }
        let live = c.sections.first()?.get(self.live_record)?;
        let stride = self.element_bytes.unwrap_or(live.elem_size as usize);
        let live_len = stride.checked_mul(self.sections.len())?;
        if stride == 0 || live.value.len() < live_len || live.value.len() % stride != 0 {
            return None;
        }
        let mut seen = std::collections::HashSet::with_capacity(self.sections.len());
        for &s in &self.sections {
            let offset = s.checked_sub(self.first_section)?;
            if offset >= self.sections.len() || !seen.insert(s) {
                return None;
            }
            if c.sections.get(s)?.get(self.set_record)?.value.len() != stride {
                return None;
            }
        }
        Some(stride)
    }

    /// The other place of bytes [`at`, `at + n`) of record `id` in section `sec`: (section, record, offset).
    fn other_place(&self, sec: usize, id: u16, at: usize, n: usize, stride: usize) -> Option<(usize, u16, usize)> {
        if stride == 0 || n == 0 || n > stride {
            return None;
        }
        if sec == 0 && id == self.live_record {
            let s = self.first_section.checked_add(at / stride)?;
            let elem_off = at % stride;
            (self.sections.contains(&s) && elem_off.checked_add(n).is_some_and(|end| end <= stride))
                .then_some((s, self.set_record, elem_off))
        } else if sec != 0 && id == self.set_record && self.sections.contains(&sec) && at.checked_add(n).is_some_and(|end| end <= stride) {
            let rel = sec.checked_sub(self.first_section)?;
            let live_off = rel.checked_mul(stride)?.checked_add(at)?;
            Some((0, self.live_record, live_off))
        } else {
            None
        }
    }

    /// Whether byte `at` of record `id` in section `sec` is one the mirror keeps a copy of in `c`, and holds what that
    /// copy holds.
    pub fn in_step(&self, c: &CamSet, sec: usize, id: u16, at: usize) -> bool {
        let Some(stride) = self.stride_in(c) else { return false };
        let Some((s2, id2, at2)) = self.other_place(sec, id, at, 1, stride) else { return false };
        let byte = |s: usize, i: u16, a: usize| c.sections.get(s).and_then(|x| x.get(i)).and_then(|r| r.value.get(a)).copied();
        byte(sec, id, at).is_some() && byte(sec, id, at) == byte(s2, id2, at2)
    }

    /// After bytes [`at`, `at + n`) of record `id` in section `sec` were written: the same bytes in the copy.
    pub fn sync_bytes(&self, c: &mut CamSet, sec: usize, id: u16, at: usize, n: usize, stride: usize) {
        let Some((s2, id2, at2)) = self.other_place(sec, id, at, n, stride) else { return };
        let Some(bytes) = c.sections.get(sec).and_then(|x| x.get(id)).and_then(|r| r.value.get(at..at + n)).map(<[u8]>::to_vec) else { return };
        if let Some(dst) = c.sections.get_mut(s2).and_then(|x| x.get_mut(id2)).and_then(|r| r.value.get_mut(at2..at2 + n)) {
            dst.copy_from_slice(&bytes);
        }
    }

    /// After record `id` of section `sec` was replaced whole: every element of it in its copies.
    pub fn sync_record(&self, c: &mut CamSet, sec: usize, id: u16, stride: usize) {
        if sec == 0 && id == self.live_record {
            for &s in &self.sections {
                self.sync_bytes(c, 0, id, (s - self.first_section) * stride, stride, stride);
            }
        } else {
            self.sync_bytes(c, sec, id, 0, stride, stride);
        }
    }
}

/// A live record that can cut the link the editor uses. Records sharing a `group` warn only when
/// all of them are outside their ok values; a record without a group warns on its own.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct LinkRecord {
    pub record: u16,
    pub name: String,
    /// "network" or "usb".
    pub link: String,
    pub ok_values: Vec<i64>,
    pub group: Option<String>,
    pub message: String,
}

/// One shooting-mode cluster of sections (`None` for sections not listed under any mode).
pub type SectionGroup<'a> = (Option<&'a str>, Vec<usize>);
/// Partitioned sections: `(has_live_section_0, grouped_non_live_sections)`.
pub type GroupedSections<'a> = (bool, Vec<SectionGroup<'a>>);

/// One shooting-mode cluster in Compare's unified column picker: optional group header (`"Stills"`, `"Movie"`, ...),
/// optional per-mode Live menu `(menu_index, menu_name)`, and member memory sections `(section_idx, slot_label)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompareModeGroup {
    pub label: Option<String>,
    pub live_menu: Option<(usize, String)>,
    pub sections: Vec<(usize, String)>,
}

impl Camera {
    pub fn dial(&self) -> &[usize] {
        self.memory_sets.as_ref().map_or(&[], |m| m.dial.as_slice())
    }
    pub fn is_dial(&self, section: usize) -> bool {
        self.dial().contains(&section)
    }
    pub fn body_section_count(&self) -> usize {
        self.section_counts.len()
    }

    pub fn card_presets(&self) -> Option<&CardPresetsUiSpec> {
        self.ui.as_ref()?.card_presets.as_ref()
    }

    pub fn memory_bank_count(&self) -> usize {
        let m = self.modes().len();
        if m > 0 {
            m
        } else if self.section_counts.len() > 1 {
            1
        } else {
            0
        }
    }

    pub fn total_card_preset_slots(&self) -> usize {
        self.card_presets().map_or(0, |cp| self.memory_bank_count() * cp.slots_per_mode.max(1))
    }

    /// Logical section index (`>= body_section_count()`) for 1-based card preset `slot` (`1..=total_card_preset_slots`).
    pub fn card_preset_section(&self, slot: u8) -> Option<usize> {
        let total = self.total_card_preset_slots();
        let idx = (slot as usize).checked_sub(1)?;
        (idx < total && !self.section_counts.is_empty()).then(|| self.section_counts.len() + idx)
    }

    /// If `section` is a logical card-preset section, returns `(slot_1_based, bank_idx_0_based, idx_in_bank_1_based)`.
    pub fn card_preset_slot(&self, section: usize) -> Option<(u8, usize, usize)> {
        let cp = self.card_presets()?;
        let base = self.section_counts.len();
        if base == 0 || section < base {
            return None;
        }
        let rel = section - base;
        let total = self.total_card_preset_slots();
        if rel >= total {
            return None;
        }
        let spm = cp.slots_per_mode.max(1);
        let slot = u8::try_from(rel + 1).ok()?;
        Some((slot, rel / spm, (rel % spm) + 1))
    }

    pub fn is_card_preset_section(&self, section: usize) -> bool {
        self.card_preset_slot(section).is_some()
            || (!self.section_counts.is_empty() && section >= self.section_counts.len())
    }

    /// Map a card-preset logical `section` back to its mode bank's representative in-body section (`1, 4, 7, 10...`)
    /// so per-set metadata (`unproved_sets`, mode lookups) applies identically to card presets of that bank.
    pub fn representative_body_section(&self, section: usize) -> usize {
        if let Some((_, bank_idx, _)) = self.card_preset_slot(section) {
            if let Some((_, secs)) = self.modes().get(bank_idx) {
                if let Some(&first) = secs.first() {
                    return first;
                }
            }
            return 1;
        }
        if !self.section_counts.is_empty() && section >= self.section_counts.len() {
            return 1;
        }
        section
    }

    /// Display name of a file section: live settings, a dial memory, another memory set, or a card preset (`M1`–`M4`).
    pub fn target_name(&self, section: usize) -> String {
        if section == 0 {
            return "Live settings".into();
        }
        if let (Some(cp), Some((_, bank_idx, idx_in_bank))) = (self.card_presets(), self.card_preset_slot(section)) {
            if let Some((mode_name, _)) = self.modes().get(bank_idx) {
                return format!("{mode_name} · {}{idx_in_bank}", cp.name_prefix);
            }
            return format!("{}{idx_in_bank}", cp.name_prefix);
        }
        if let Some(cp) = self.card_presets().filter(|_| !self.section_counts.is_empty() && section >= self.section_counts.len()) {
            return cp.standalone_name.clone();
        }
        match &self.memory_sets {
            Some(m) => m.names.get(&section.to_string()).cloned()
                .unwrap_or_else(|| format!("{} {section}", if m.other_prefix.is_empty() { "Set" } else { &m.other_prefix })),
            None => format!("Set {section}"),
        }
    }
    /// Short column label: Live, else the definition's (`memory_sets.short_names`), card preset (`Still M1` / `M1`),
    /// `<n>` for dial memories, or `S<n>` for the other sets.
    pub fn short_name(&self, section: usize) -> String {
        if let (Some(cp), Some((_, bank_idx, idx_in_bank))) = (self.card_presets(), self.card_preset_slot(section)) {
            if let Some((mode_name, secs)) = self.modes().get(bank_idx) {
                let bank_prefix = secs.first()
                    .map(|&s| self.short_name(s))
                    .and_then(|sn| sn.rsplit_once(' ').map(|(p, _)| p.to_string()))
                    .filter(|p| !p.is_empty())
                    .unwrap_or_else(|| (*mode_name).to_string());
                return format!("{bank_prefix} {}{idx_in_bank}", cp.slot_prefix);
            }
            return format!("{}{idx_in_bank}", cp.slot_prefix);
        }
        if let Some(cp) = self.card_presets().filter(|_| !self.section_counts.is_empty() && section >= self.section_counts.len()) {
            return cp.standalone_name.clone();
        }
        if let Some(s) = self.memory_sets.as_ref().and_then(|m| m.short_names.get(&section.to_string())).filter(|s| !s.is_empty()) {
            return s.clone();
        }
        match section {
            0 => "Live".into(),
            n if self.is_dial(n) => n.to_string(),
            n => format!("S{n}"),
        }
    }

    /// The shooting mode of a memory set (1 = the first) or card preset: the mode `memory_sets.modes` lists it under.
    /// The live settings' mode is in the file itself (`live_mode`), so it is None here for set 0, as for a set no mode lists.
    pub fn memory_mode(&self, section: usize) -> Option<&str> {
        if section == 0 {
            return None;
        }
        if let Some((_, bank_idx, _)) = self.card_preset_slot(section) {
            return self.modes().into_iter().nth(bank_idx).map(|(m, _)| m);
        }
        self.memory_sets.as_ref()?.modes.iter().find(|(_, sets)| sets.contains(&section)).map(|(m, _)| m.as_str())
    }

    /// The shooting modes' memory sets, ordered by their first set ("Stills" 1-3, "Movie" 4-6, …).
    pub fn modes(&self) -> Vec<(&str, &[usize])> {
        let mut v: Vec<(&str, &[usize])> = self.memory_sets.as_ref().map(|m| m.modes.iter().map(|(k, s)| (k.as_str(), s.as_slice())).collect()).unwrap_or_default();
        v.sort_by_key(|(_, s)| s.iter().min().copied().unwrap_or(usize::MAX));
        v
    }

    /// Ordered distinct shooting mode names from `memory_sets.modes` (or `menu_list()` when none are listed).
    pub fn mode_names(&self) -> Vec<String> {
        let from_mem: Vec<String> = self.modes().into_iter().map(|(m, _)| m.to_string()).collect();
        if !from_mem.is_empty() {
            return from_mem;
        }
        let mut out = Vec::new();
        for menu in self.menu_list() {
            let names: Vec<&str> = if !menu.modes.is_empty() {
                menu.modes.iter().map(String::as_str).collect()
            } else if !menu.name.is_empty() {
                vec![menu.name.as_str()]
            } else {
                vec![]
            };
            for n in names {
                if !n.is_empty() && !out.iter().any(|x: &String| x == n) {
                    out.push(n.to_string());
                }
            }
        }
        out
    }

    /// One shooting-mode cluster of sections (`None` for sections not listed under any mode).
    pub fn grouped_sections(&self, sections: &[usize]) -> GroupedSections<'_> {
        let has_live = sections.contains(&0);
        let mut groups: Vec<(Option<&str>, Vec<usize>)> = Vec::new();
        let mut covered: std::collections::HashSet<usize> = std::collections::HashSet::new();
        for (mode, mode_secs) in self.modes() {
            let picked: Vec<usize> = sections.iter().copied()
                .filter(|&s| s != 0 && (mode_secs.contains(&s) || self.memory_mode(s) == Some(mode)))
                .collect();
            if !picked.is_empty() {
                for &s in &picked {
                    covered.insert(s);
                }
                groups.push((Some(mode), picked));
            }
        }
        let rest: Vec<usize> = sections.iter().copied()
            .filter(|&s| s != 0 && !covered.contains(&s))
            .collect();
        if !rest.is_empty() {
            groups.push((None, rest));
        }
        (has_live, groups)
    }

    /// Unified Compare column-picker layout for `sections`: returns `(standalone_live, groups)`.
    /// When `per_mode_live` is true and `menus.len() >= 2`, Live (`0`) moves inline into each shooting-mode cluster
    /// (`live_menu = Some((menu_idx, menu.name))`) and any menus without memory sections still appear in order so
    /// every mode's Live view stays toggleable without extra-column pills.
    pub fn compare_mode_groups(
        &self,
        sections: &[usize],
        menus: &[MenuDef],
        per_mode_live: bool,
    ) -> (bool, Vec<CompareModeGroup>) {
        let (has_live, raw_groups) = self.grouped_sections(sections);
        let use_per_mode = has_live && per_mode_live && menus.len() >= 2;
        if !use_per_mode {
            let groups = raw_groups
                .into_iter()
                .map(|(mode_opt, secs)| CompareModeGroup {
                    label: mode_opt.map(str::to_string),
                    live_menu: None,
                    sections: secs
                        .into_iter()
                        .map(|s| {
                            let lbl = mode_opt
                                .map_or_else(|| self.short_name(s), |m| self.slot_in_mode_label(m, s));
                            (s, lbl)
                        })
                        .collect(),
                })
                .collect();
            return (has_live, groups);
        }

        let mut used_menus = vec![false; menus.len()];
        let claim_menu = |mode_name: &str, used: &mut [bool]| -> Option<(usize, String)> {
            // Exact match on menu's primary mode (`modes[0]`) or menu `name` (case-insensitive)
            // so a secondary mode listed under another menu does not claim that menu a second time.
            let idx = menus.iter().enumerate().position(|(i, m)| {
                !used[i]
                    && (m.modes.first().is_some_and(|first| first == mode_name)
                        || m.name.eq_ignore_ascii_case(mode_name))
            });
            idx.map(|i| {
                used[i] = true;
                (i, menus[i].name.clone())
            })
        };

        let mut labeled_groups: Vec<CompareModeGroup> = Vec::new();
        let mut ungrouped_sections: Vec<(usize, String)> = Vec::new();
        for (mode_opt, secs) in raw_groups {
            match mode_opt {
                Some(mode) => {
                    let live_menu = claim_menu(mode, &mut used_menus);
                    let items = secs
                        .into_iter()
                        .map(|s| (s, self.slot_in_mode_label(mode, s)))
                        .collect();
                    labeled_groups.push(CompareModeGroup {
                        label: Some(mode.to_string()),
                        live_menu,
                        sections: items,
                    });
                }
                None => {
                    ungrouped_sections.extend(secs.into_iter().map(|s| (s, self.short_name(s))));
                }
            }
        }

        let mut unclaimed_groups: Vec<CompareModeGroup> = Vec::new();
        for (i, m) in menus.iter().enumerate() {
            if !used_menus[i] {
                let lbl = m.modes.first().filter(|x| !x.is_empty()).cloned().unwrap_or_else(|| m.name.clone());
                unclaimed_groups.push(CompareModeGroup {
                    label: Some(lbl),
                    live_menu: Some((i, m.name.clone())),
                    sections: Vec::new(),
                });
            }
        }

        let mut out: Vec<CompareModeGroup> = Vec::new();
        if labeled_groups.is_empty() {
            out.extend(unclaimed_groups);
        } else {
            let mut by_menu: std::collections::BTreeMap<usize, CompareModeGroup> = std::collections::BTreeMap::new();
            let mut tail: Vec<CompareModeGroup> = Vec::new();
            for g in labeled_groups.into_iter().chain(unclaimed_groups) {
                if let Some((mi, _)) = &g.live_menu {
                    by_menu.insert(*mi, g);
                } else {
                    tail.push(g);
                }
            }
            out.extend(by_menu.into_values());
            out.extend(tail);
        }
        if !ungrouped_sections.is_empty() {
            out.push(CompareModeGroup {
                label: None,
                live_menu: None,
                sections: ungrouped_sections,
            });
        }
        (false, out)
    }

    /// Compact slot label inside a labeled shooting-mode group (`"Still 1"` -> `"1"`, `"Still M1"` -> `"M1"`).
    pub fn slot_in_mode_label(&self, mode: &str, section: usize) -> String {
        if let (Some(cp), Some((_, _, idx_in_bank))) = (self.card_presets(), self.card_preset_slot(section)) {
            return format!("{}{idx_in_bank}", cp.slot_prefix);
        }
        let short = self.short_name(section);
        if let Some((_, tail)) = short.rsplit_once(' ') {
            if !tail.is_empty() && tail.chars().all(|c| c.is_ascii_digit()) {
                return tail.to_string();
            }
        }
        if short.strip_prefix('S').is_some_and(|t| !t.is_empty() && t.chars().all(|c| c.is_ascii_digit())) {
            if let Some((_, secs)) = self.modes().into_iter().find(|(m, _)| m == &mode) {
                if let Some(idx) = secs.iter().position(|&s| s == section) {
                    return (idx + 1).to_string();
                }
            }
        }
        short
    }

    /// Bank selector label for `mode`: `"Stills (1–3)"` when short names share a prefix (`"Still 1"`..`"Still 3"`),
    /// else `"Stills (M1–M3)"`.
    pub fn bank_range_label(&self, mode: &str, secs: &[usize]) -> String {
        if secs.len() <= 1 {
            return mode.to_string();
        }
        let s0 = self.short_name(secs[0]);
        let s1 = self.short_name(*secs.last().unwrap());
        if let (Some((p0, t0)), Some((p1, t1))) = (s0.rsplit_once(' '), s1.rsplit_once(' ')) {
            if p0 == p1 && !t0.is_empty() && !t1.is_empty() {
                return format!("{mode} ({t0}–{t1})");
            }
        }
        format!("{mode} ({s0}–{s1})")
    }

    /// The columns Compare starts with: the definition's `default_columns`, else the live settings and the dial's
    /// memories; with `more`, every additional shooting mode's memories too (`modes`).
    pub fn start_columns(&self, more: bool) -> Vec<usize> {
        let mut v: Vec<usize> = match self.memory_sets.as_ref().map(|m| m.default_columns.clone()).filter(|c| !c.is_empty()) {
            Some(c) => c,
            None => std::iter::once(0).chain(self.dial().iter().copied()).collect(),
        };
        if more {
            for (_, sets) in self.modes().into_iter().skip(1) {
                v.extend(sets.iter().filter(|s| !v.contains(s)).copied().collect::<Vec<_>>());
            }
        }
        v
    }

    /// Short recall slot code for 0-based slot index `idx` within a bank (e.g. `"MR1"`).
    pub fn recall_slot_code(&self, idx: usize) -> String {
        format!("MR{}", idx + 1)
    }

    /// Human range label for `count` recall slots in a bank (e.g. `"MR1–MR3"`).
    pub fn recall_range_label(&self, count: usize) -> String {
        match count {
            0 => String::new(),
            1 => "MR1".to_string(),
            n => format!("MR1–MR{n}"),
        }
    }

    /// Names of shooting modes beyond the primary mode (`modes[1..]`).
    pub fn extra_modes(&self) -> Vec<String> {
        self.modes().into_iter().skip(1).map(|(m, _)| m.to_string()).collect()
    }

    /// The camera's menus the Menu shows one at a time (`menus`): all of them where the definition lists two or more,
    /// none otherwise (one menu: no choice of menu, the rows as before menus).
    pub fn menu_list(&self) -> &[MenuDef] {
        if self.menus.len() >= 2 { &self.menus } else { &[] }
    }

    /// The menu of `menu_list` named `name`.
    pub fn menu_named(&self, name: &str) -> Option<&MenuDef> {
        self.menu_list().iter().find(|m| m.name == name)
    }

    /// The menu of `menu_list` whose shooting modes hold `mode` (the first, should two).
    pub fn menu_of_mode(&self, mode: &str) -> Option<&MenuDef> {
        self.menu_list().iter().find(|m| m.modes.iter().any(|x| x == mode))
    }

    /// The menus of `menu_list` whose rows hold setting `s` (in their order): its `row_menus` that name one, else
    /// `row_mode`'s menu where it names one, else the first menu; and those its `row_places` place it in. None for a
    /// setting placed on no row, or without menus. A copy follows its setting (`App::menus_of`), not this.
    pub fn menus_of(&self, s: &Setting) -> Vec<&str> {
        let list = self.menu_list();
        if list.is_empty() || !s.placed_anywhere() {
            return Vec::new();
        }
        let named: Vec<&str> = s.row_menus.iter().filter_map(|n| self.menu_named(n)).map(|m| m.name.as_str()).collect();
        let mut out: Vec<&str> = if !named.is_empty() {
            named
        } else if !s.placed() {
            Vec::new()
        } else if let Some(m) = s.row_mode.as_deref().and_then(|m| self.menu_named(m)) {
            vec![m.name.as_str()]
        } else {
            vec![list[0].name.as_str()]
        };
        for (m, _) in s.row_places.iter().filter(|(m, _)| s.place_in(m).placed()) {
            if let Some(d) = self.menu_named(m) {
                if !out.contains(&d.name.as_str()) {
                    out.push(d.name.as_str());
                }
            }
        }
        list.iter().map(|m| m.name.as_str()).filter(|n| out.contains(n)).collect()
    }

    /// The first two shooting modes' names, for the switch that adds the second's memories to Compare's columns;
    /// None with fewer than two modes.
    pub fn more_columns_modes(&self) -> Option<(String, String)> {
        let m = self.modes();
        Some((m.first()?.0.to_string(), m.get(1)?.0.to_string()))
    }
    /// Whether a file matches this camera's model and full-body section sizes. Parts the definition leaves out are not checked
    /// (the layout signature still has to match); the container is, as the file is read with the block.
    pub fn knows(&self, c: &crate::camset::CamSet) -> bool {
        c.is_known_layout_for(self.model.as_deref(), &self.section_counts)
    }

    /// Whether `c` is a 1-section card-preset file matching this camera's model and memory-section record count.
    pub fn knows_preset(&self, c: &crate::camset::CamSet) -> bool {
        self.model.as_deref().is_none_or(|m| c.model() == m)
            && self.section_counts.get(1).is_some_and(|&n| c.layout() == [n])
    }

    /// Whether `c` matches either the full settings layout or the 1-section card-preset layout of this camera.
    pub fn knows_any(&self, c: &crate::camset::CamSet) -> bool {
        self.knows(c) || self.knows_preset(c)
    }
    /// Messages for every link record that would cut `link` ("network" or "usb"), given the
    /// live value of a record.
    pub fn link_warnings(&self, link: &str, live: impl Fn(u16) -> Option<i64>) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let recs: Vec<&LinkRecord> = self.link_records.iter().filter(|r| r.link == link).collect();
        let fails = |r: &LinkRecord| live(r.record).is_some_and(|v| !r.ok_values.contains(&v));
        for r in &recs {
            let warn = match &r.group {
                Some(g) => recs.iter().filter(|x| x.group.as_ref() == Some(g)).all(|x| fails(x)),
                None => fails(r),
            };
            if warn && !out.contains(&r.message) {
                out.push(r.message.clone());
            }
        }
        out
    }
}
