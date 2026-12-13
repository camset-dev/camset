"""Records that no settings file sets back, by model. A memory slot's (NOT_BY_FILE, and SET_EXTRA in some sets): an
upload leaves them as the slot's last registration wrote them; kit/provers/memreg_run.py expects its section's three
to differ after its restore, and kit/tools/upload_check.py and kit/provers/mode_switch.py's --restore leave a slot's
out of a restore's count only where the camera's download shows that slot filled (filled_left_of): a slot that reads
empty tolerates nothing. A user LUT's (USER_LUT): kit/tools/lut_import.py takes them, and only them, as the LUT's own
state when they differ after its restore (docs/decisions/0026); any other record that did not go back fails its
restore."""
from pathlib import Path
import json

from . import camset


def _parse_not_by_file(camera_files=None) -> dict:
    """Load per-(model, firmware) and per-model not_by_file metadata from data/*/camera_*_fw*.json."""
    by_slot: dict[str, tuple[int, ...]] = {}
    by_filled: dict[str, tuple[int, tuple[int, ...]]] = {}
    by_sections: dict[str, tuple[int, ...]] = {}
    by_extra: dict[str, dict[int, tuple[int, ...]]] = {}
    by_lut: dict[str, tuple[str, ...]] = {}
    by_fw: dict[str, dict[tuple[str, str], object]] = {
        "slot_records": {},
        "filled_mark": {},
        "memory_sections": {},
        "set_extra": {},
        "user_lut": {},
    }
    files = camset._current_camera_files() if camera_files is None else [Path(p) for p in camera_files]
    for path in files:
        if not Path(path).exists():
            continue
        doc = json.loads(Path(path).read_text(encoding="utf-8"))
        nbf = doc.get("not_by_file")
        if not isinstance(nbf, dict):
            continue
        model, fw = camset._camera_doc_identity(doc, Path(path))
        if not model:
            continue
        if "slot_records" in nbf:
            val = tuple(int(x, 16) for x in nbf.get("slot_records") or ())
            by_slot[model] = val
            if fw:
                by_fw["slot_records"][(model, fw)] = val
        fm = nbf.get("filled_mark")
        if isinstance(fm, dict) and "record" in fm:
            val_fm = (int(fm["record"], 16), tuple(int(v) for v in fm.get("values") or ()))
            by_filled[model] = val_fm
            if fw:
                by_fw["filled_mark"][(model, fw)] = val_fm
        if "memory_sections" in nbf:
            val_sec = tuple(int(x) for x in nbf.get("memory_sections") or ())
            by_sections[model] = val_sec
            if fw:
                by_fw["memory_sections"][(model, fw)] = val_sec
        if "set_extra" in nbf:
            val_ex = {
                int(sec): tuple(int(x, 16) for x in rids)
                for sec, rids in (nbf.get("set_extra") or {}).items()
            }
            by_extra[model] = val_ex
            if fw:
                by_fw["set_extra"][(model, fw)] = val_ex
        if "user_lut" in nbf:
            val_lut = tuple(str(x) for x in nbf.get("user_lut") or ())
            by_lut[model] = val_lut
            if fw:
                by_fw["user_lut"][(model, fw)] = val_lut
    return {
        "slot_records": by_slot,
        "filled_mark": by_filled,
        "memory_sections": by_sections,
        "set_extra": by_extra,
        "user_lut": by_lut,
        "by_fw": by_fw,
    }


_LOADED = _parse_not_by_file()
_DISK_CACHE = _LOADED
_BY_FW = {k: dict(v) for k, v in _LOADED["by_fw"].items()}
_CACHE_STAMP = (camset.ROOT.as_posix(), camset._files_stamp(camset._current_camera_files()))

# the slot's filled mark, its registration family and the exposure mode it was registered in (kit2_small_1109:
# 00159_restored.DAT and 00289_restored.DAT differ from the files before the registrations in these alone)
NOT_BY_FILE = dict(_LOADED["slot_records"])

# a set's filled mark and the codes it holds once the slot is registered (2 empty, 3 registered under PAL and 4
# registered under NTSC on the a1 II)
FILLED_MARK = dict(_LOADED["filled_mark"])

# the file sections of the body's memory slots (data/<camera>/camera_<camera>.json's memory_sets: on the a1 II Stills
# 1-3, Movie 4-6, S&Q 7-9, Time-lapse 10-12). A set section's records share one layout (the definition's set: keys), so
# NOT_BY_FILE's three are the same records in each; seen in section 1 (kit2_small_1109), and in a Movie, S&Q or
# Time-lapse section first by that family's first registration, whose own restore check (memreg_run's) counts every
# other record of the file (branch memreg-slots)
MEMORY_SECTIONS = dict(_LOADED["memory_sections"])

# what a registration writes besides NOT_BY_FILE in some sections, by model and section: in the S&Q and Time-lapse sets,
# 0x0170 (the maintainer's log: "Records only registration writes: 0x023c, 0x11ab..., 0x11ad and,
# in S&Q and Time-lapse sets, 0x0170"; kit2_memmirror 00316-00325 wrote set7:0x0170 beside set7:0x023c and 0x11ab,
# 00427-00436 the same in set10). Whether a settings file puts it back has never been checked: memreg_run's own restore
# leaves it counted (its section's three alone), so the first S&Q or Time-lapse registration shows it by key
SET_EXTRA = dict(_LOADED["set_extra"])

# the records that hold a user LUT in the camera, as keys ("global:0x0123"), named from a first import's run once its
# downloads have been looked at; none yet, so every record that does not go back after an import fails its restore
USER_LUT = dict(_LOADED["user_lut"])

_MODULE_DICTS = {
    "slot_records": NOT_BY_FILE,
    "filled_mark": FILLED_MARK,
    "memory_sections": MEMORY_SECTIONS,
    "set_extra": SET_EXTRA,
    "user_lut": USER_LUT,
}


def _refresh_cache() -> dict:
    """Reload cached model/firmware maps when camera_*_fw*.json files or ROOT change, preserving module globals when
    ROOT/CAMERA_FILES are swapped in tests and always honoring monkeypatched module dicts."""
    global _CACHE_STAMP, _DISK_CACHE
    files = camset._current_camera_files()
    stamp = (camset.ROOT.as_posix(), camset._files_stamp(files))
    if stamp == _CACHE_STAMP and _DISK_CACHE is not None:
        return _DISK_CACHE
    fresh = _parse_not_by_file(files)
    _DISK_CACHE = fresh
    _CACHE_STAMP = stamp
    if camset.ROOT == camset._INITIAL_ROOT and tuple(camset.CAMERA_FILES) == camset._INITIAL_CAMERA_FILES:
        for key, mod_dict in _MODULE_DICTS.items():
            prev = _LOADED[key]
            nxt = fresh[key]
            for k, v in prev.items():
                if mod_dict.get(k) == v and k not in nxt:
                    mod_dict.pop(k, None)
            for k, v in nxt.items():
                if k not in prev or mod_dict.get(k) == prev[k]:
                    mod_dict[k] = v
            _LOADED[key] = dict(nxt)
            _BY_FW[key] = dict(fresh["by_fw"][key])
    return _DISK_CACHE


def _lookup(key: str, model, camera_files, firmware: str | None, default):
    if not isinstance(model, str):
        if firmware is None:
            firmware = getattr(model, "firmware", None)
        model = getattr(model, "model", "") or ""
    elif "_fw" in model and firmware is None:
        model, firmware = model.split("_fw", 1)
    if camera_files is not None:
        parsed = _parse_not_by_file(camera_files)
        if firmware is not None and (model, firmware) in parsed["by_fw"][key]:
            return parsed["by_fw"][key][(model, firmware)]
        return parsed[key].get(model, default)
    disk = _refresh_cache()
    mod_dict = _MODULE_DICTS[key]
    loaded_model = _LOADED[key]
    if model in mod_dict and (model not in loaded_model or mod_dict[model] != loaded_model[model]):
        return mod_dict[model]
    if firmware is not None and (model, firmware) in disk["by_fw"][key]:
        return disk["by_fw"][key][(model, firmware)]
    if model in disk[key]:
        return disk[key][model]
    return mod_dict.get(model, default)


def slot_records(model: str, camera_files=None, firmware: str | None = None) -> tuple[int, ...] | None:
    return _lookup("slot_records", model, camera_files, firmware, None)


def filled_mark(model: str, camera_files=None, firmware: str | None = None) -> tuple[int | None, tuple[int, ...] | None]:
    return _lookup("filled_mark", model, camera_files, firmware, (None, None))


def memory_sections(model: str, camera_files=None, firmware: str | None = None) -> tuple[int, ...]:
    return _lookup("memory_sections", model, camera_files, firmware, ())


def set_extra(model: str, camera_files=None, firmware: str | None = None) -> dict[int, tuple[int, ...]]:
    return _lookup("set_extra", model, camera_files, firmware, {})


def user_lut(model: str, camera_files=None, firmware: str | None = None) -> tuple[str, ...]:
    return _lookup("user_lut", model, camera_files, firmware, ())


def memory_left(model: str, sections=None, camera_files=None, firmware: str | None = None) -> frozenset:
    """The keys ("set7:0x023c") of the records a registration writes and no settings file sets back (NOT_BY_FILE, and
    SET_EXTRA's for the section) in each of `sections` (default: every one of the model's MEMORY_SECTIONS); empty for a
    model they do not name."""
    recs = slot_records(model, camera_files, firmware=firmware)
    if recs is None:
        return frozenset()
    secs = memory_sections(model, camera_files, firmware=firmware) if sections is None else sections
    extra = set_extra(model, camera_files, firmware=firmware)
    return frozenset(f"set{n}:0x{rid:04x}" for n in secs for rid in (*recs, *extra.get(n, ())))


def is_filled(cs, section: int, model: str | None = None, camera_files=None, firmware: str | None = None) -> bool:
    """Whether `section` of the settings file `cs` shows filled: its FILLED_MARK record holds one of the filled
    codes (a single int or a collection such as (3, 4))."""
    target_model = model or cs.model
    fw = firmware if firmware is not None else (getattr(cs, "firmware", None) if target_model == getattr(cs, "model", None) else None)
    rid, codes = filled_mark(target_model, camera_files, firmware=fw)
    if rid is None:
        return False
    rec = cs.get(section, rid)
    allowed = codes if isinstance(codes, (tuple, list, set, frozenset)) else (codes,)
    return rec is not None and rec.value() in allowed


def filled_sections(cs, camera_files=None) -> tuple:
    """The memory sections the settings file `cs` (camkit.camset) shows filled: its FILLED_MARK record holds a filled
    code there."""
    fw = getattr(cs, "firmware", None)
    rid, _ = filled_mark(cs.model, camera_files, firmware=fw)
    if rid is None:
        return ()
    return tuple(n for n in memory_sections(cs.model, camera_files, firmware=fw)
                 if is_filled(cs, n, camera_files=camera_files, firmware=fw))


def filled_left_of(after, camera_files=None) -> frozenset:
    """memory_left for the slots the camera's download `after` (a path) shows filled, nothing for a slot it shows empty:
    the records a restore check leaves out of its count, decided by the download itself (camkit.session takes it as its
    `expected`). Nothing where the file cannot be read."""
    try:
        cs = camset.read(Path(after))
        return memory_left(
            cs.model,
            filled_sections(cs, camera_files=camera_files),
            camera_files=camera_files,
            firmware=getattr(cs, "firmware", None),
        )
    except Exception:
        return frozenset()
