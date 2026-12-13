"""When the camera greys a row that inactive_when cannot say truly: a setting's grey_in (the shooting modes in which
the camera draws its row grey whatever the file holds) and inactive_if (inactive_when's rule, true only in some
shooting modes, `family`, or only with a device on the HDMI socket, `hdmi_device`), the hand tables' alone
(GREY_RULES), and the private looks that must prove each side (the hand evidence's GREY_RULES part, "looks").

The modes are the camera's own names for its shooting modes (camera.live_mode's, the a1 II's Stills, Movie, S&Q and
Time-lapse), never menu names: the S&Q menu serves both S&Q Motion and Time-lapse, so a fact that differs between them
is written by naming only the mode it holds in. inactive_if is a key of its own, not more keys inside inactive_when:
an editor that predates it reads inactive_when and ignores keys it does not know, and would show the rule's grey with
no cable and in every mode; it ignores inactive_if whole. No rule of either kind stands on the live-mode record itself:
the editor would grey the row in every menu's view whenever the file stands in that mode (grey_in says it instead).
problems() is what the writer refuses and kit/tools/check_public.py holds a definition to; look_problems() is the
sides of a hand-table entry its looks do not prove (docs/DATA_CONTRACTS.md, "When the camera greys a row")."""

import re

RULE_KEYS = ("record", "index", "name", "values", "except", "unlock", "unlock_label")  # inactive_when's, kept in inactive_if
CONDITIONS = ("family", "hdmi_device")      # what inactive_if adds: the modes it holds in, a device on the HDMI socket
FIELDS = ("grey_in", "inactive_if", "inactive_rules", "option_inactive")  # hand tables' alone (GREY_RULES)
EVIDENCE = ("looks",)                       # a GREY_RULES entry's private fields (the hand evidence): never copied
DRAWN = ("grey", "white")                   # what a look saw of the row
KIT_SET = ("mode", "blocker", "blockers")   # what the kit set in a look's run
HDMI = ("in", "out")                        # the HDMI cable in a look, as the chain's context line gives it
HELP = ("shoot mode", "another setting", "none")        # what the camera's Help or its notice on the grey row named
LOOK_KEYS = ("run", "line", "mode", "drawn", "blocker", "blockers", "option", "kit_set", "hdmi", "help")
BLOCKER_KEY_RE = re.compile(r"^0x[0-9a-f]{4}(\[\d+\])?$")


def live_names(camera: dict) -> list:
    """The camera's names for its shooting modes, in the order of the live-mode record's values (camera.live_mode's
    modes, {value: name}); [] where the camera file gives none."""
    modes = ((camera or {}).get("live_mode") or {}).get("modes") or {}
    try:
        return [modes[k] for k in sorted(modes, key=int)]
    except (TypeError, ValueError):
        return list(modes.values())


def live_record(camera: dict) -> int | None:
    """The live-mode record's id (camera.live_mode's key, "global:0x13bf" -> 0x13bf), or None."""
    key = str(((camera or {}).get("live_mode") or {}).get("key") or "")
    try:
        return int(key.split(":")[1].split("[")[0], 16) if key.startswith("global:0x") else None
    except (IndexError, ValueError):
        return None


def menu_modes(camera: dict) -> dict:
    """{a camera menu's name: the shooting modes it serves} (camera.menus)."""
    return {m.get("name"): list(m.get("modes") or []) for m in (camera or {}).get("menus") or [] if isinstance(m, dict)}


def _names(x, field: str, names: list, where: str) -> list:
    """What is wrong with a list of mode names (`x`): not a list of names, empty, one twice, or one the camera lacks."""
    if not isinstance(x, list) or not x or not all(isinstance(m, str) and m for m in x):
        return [f"{where}: {field} is not a list of the camera's shooting-mode names"]
    out = [f"{where}: {field} names {m!r} twice" for m in sorted({m for m in x if x.count(m) > 1})]
    if names:
        out += [f"{where}: {field} names {m!r}, none of the camera's shooting modes ({', '.join(names)})"
                for m in x if m not in names]
    return out


def _is_int(x) -> bool:
    return isinstance(x, int) and not isinstance(x, bool)


def _index_problem(rule: dict, where: str, field: str) -> list:
    if "index" in rule and (not _is_int(rule["index"]) or not 0 <= rule["index"] <= 65535):
        return [f"{where}: {field}'s index is not an array slot number"]
    return []


def _single_rule_problems(rule, where: str, field: str, names: list = (), live: int | None = None,
                          allow_conditions: bool = True) -> list:
    if not isinstance(rule, dict):
        return [f"{where}: {field} is not an object"]
    allowed = RULE_KEYS + (CONDITIONS if allow_conditions else ())
    hint = "inactive_when's keys, family, hdmi_device" if allow_conditions else "inactive_when's keys"
    out = [f"{where}: {field} holds {k!r}, which it does not have ({hint})" for k in rule if k not in allowed]
    for k, t in (("record", int), ("unlock", int), ("name", str), ("unlock_label", str)):
        if not isinstance(rule.get(k), t) or isinstance(rule.get(k), bool):
            out.append(f"{where}: {field} has no {k} ({'a whole number' if t is int else 'words'})")
    out += _index_problem(rule, where, field)
    for k in ("values", "except"):
        if (k in rule or k == "values") and not (isinstance(rule.get(k), list) and all(_is_int(v) for v in rule[k])):
            out.append(f"{where}: {field}'s {k} is not a list of whole numbers")
    vals = rule.get("values")
    exc = rule.get("except")
    vals_ok = isinstance(vals, list) and all(_is_int(v) for v in vals)
    exc_ok = exc is None or (isinstance(exc, list) and all(_is_int(v) for v in exc))
    if vals_ok and exc_ok:
        if not vals and not exc:
            out.append(f"{where}: {field} leaves both values and except empty (rule can never hold)")
        elif vals and exc:
            out.append(f"{where}: {field} sets both values and except (ambiguous condition)")
    if live is not None and rule.get("record") == live:
        out.append(f"{where}: {field} stands on the live-mode record: write the modes it holds in as grey_in, or as "
                   "the family of a rule on another record")
    return out


def _clause_cond_problems(clause: dict, where: str, field: str, names: list = ()) -> list:
    out = []
    if "family" in clause:
        out += _names(clause["family"], f"{field}'s family", names, where)
        if names and isinstance(clause["family"], list) and set(names) <= set(clause["family"]):
            out.append(f"{where}: {field}'s family names every shooting mode: leave family out when it holds in all of them")
    if "hdmi_device" in clause and clause["hdmi_device"] is not True:
        out.append(f"{where}: {field}'s hdmi_device is only ever true")
    return out


def rule_problems(rule, where: str, names: list = (), live: int | None = None) -> list:
    """What is wrong with an inactive_if (`rule`): its keys (inactive_when's, record, optional index, values and unlock
    among them, and one or both conditions, nothing else), a family that is not some of the camera's modes, an
    hdmi_device other than true, or a rule on the live-mode record."""
    if not isinstance(rule, dict):
        return [f"{where}: inactive_if is not an object"]
    out = _single_rule_problems(rule, where, "inactive_if", names, live, allow_conditions=True)
    if not any(k in rule for k in CONDITIONS):
        out.append(f"{where}: inactive_if names no condition (family, hdmi_device): a rule that holds always is "
                   "inactive_when")
    if "family" in rule:
        out += _names(rule["family"], "inactive_if's family", names, where)
        if names and isinstance(rule["family"], list) and set(names) <= set(rule["family"]):
            out.append(f"{where}: inactive_if's family names every shooting mode: a rule that holds in all of them is "
                       "inactive_when")
    if "hdmi_device" in rule and rule["hdmi_device"] is not True:
        out.append(f"{where}: inactive_if's hdmi_device is only ever true")
    return out


def inactive_rules_problems(rules, where: str, names: list = (), live: int | None = None) -> list:
    """Validate compound OR-of-AND `inactive_rules`."""
    if not isinstance(rules, list) or not rules:
        return [f"{where}: inactive_rules is not a non-empty list of clauses"]
    if len(rules) == 1 and isinstance(rules[0], dict) and len(rules[0].get("all") or []) == 1:
        return [f"{where}: inactive_rules with one clause and one condition belongs in inactive_if or inactive_when"]
    out = []
    for i, c in enumerate(rules):
        f = f"inactive_rules[{i}]"
        if not isinstance(c, dict):
            out.append(f"{where}: {f} is not an object")
            continue
        out += [f"{where}: {f} holds {k!r}, which it does not have (all, family, hdmi_device)"
                for k in c if k not in ("all",) + CONDITIONS]
        all_rules = c.get("all")
        if not isinstance(all_rules, list) or not all_rules:
            out.append(f"{where}: {f}'s all is not a non-empty list of rules")
        else:
            for j, sub in enumerate(all_rules):
                out += _single_rule_problems(sub, where, f"{f}.all[{j}]", names, live, allow_conditions=False)
        out += _clause_cond_problems(c, where, f, names)
    return out


def option_inactive_problems(entries, where: str, names: list = (), live: int | None = None) -> list:
    """Validate conditional `option_inactive` entries."""
    if not isinstance(entries, list) or not entries:
        return [f"{where}: option_inactive is not a non-empty list of entries"]
    out = []
    for i, e in enumerate(entries):
        f = f"option_inactive[{i}]"
        if not isinstance(e, dict):
            out.append(f"{where}: {f} is not an object")
            continue
        out += [f"{where}: {f} holds {k!r}, which it does not have (option_values, all, family, hdmi_device)"
                for k in e if k not in ("option_values", "all") + CONDITIONS]
        ovs = e.get("option_values")
        if not isinstance(ovs, list) or not ovs or not all(_is_int(v) for v in ovs) or len(set(ovs)) != len(ovs):
            out.append(f"{where}: {f}'s option_values is not a non-empty list of distinct whole numbers")
        all_rules = e.get("all")
        if not isinstance(all_rules, list) or not all_rules:
            out.append(f"{where}: {f}'s all is not a non-empty list of rules")
        else:
            for j, sub in enumerate(all_rules):
                out += _single_rule_problems(sub, where, f"{f}.all[{j}]", names, live, allow_conditions=False)
        out += _clause_cond_problems(e, where, f, names)
    return out


def grey_in_problems(grey, where: str, names: list = (), served: list = None) -> list:
    """What is wrong with a grey_in (`grey`): not some of the camera's mode names; with `served` (the modes of the
    menus that list the row, None when unknown), a mode none of them serves, or every one (the row must be drawn white
    somewhere)."""
    out = _names(grey, "grey_in", names, where)
    if out or served is None:
        return out
    if not served:
        return [f"{where}: grey_in on a setting listed in no camera menu"]
    out += [f"{where}: grey_in names {m!r}, which no menu that lists the row serves ({', '.join(served)})"
            for m in grey if m not in served]
    if set(served) <= set(grey):
        out.append(f"{where}: grey_in names every mode its menus serve: the row would be drawn white nowhere")
    return out


def _slot_from_setting(s: dict) -> tuple[int, int | None] | None:
    """Return `(record_id, index)` for a global setting dict, or None for non-global/unparseable entries."""
    key = str(s.get("key") or "")
    is_global = s.get("area") == "global" or key.startswith("global:")
    if not is_global:
        return None
    rid = s.get("id")
    if not _is_int(rid):
        m = re.match(r"^global:0x([0-9a-fA-F]+)(?:@\d+)?(?:\[(\d+)\])?$", key)
        if not m:
            return None
        rid = int(m.group(1), 16)
        idx = int(m.group(2)) if m.group(2) is not None else None
        return (rid, idx)
    idx = s.get("index") if _is_int(s.get("index")) else None
    if idx is None and "[" in key and key.endswith("]"):
        part_idx = key.rsplit("[", 1)[1][:-1]
        if part_idx.isdigit():
            idx = int(part_idx)
    return (rid, idx)


def iter_rule_clauses(setting: dict):
    """Yield `(field_label, rule_dict)` for every blocker clause attached to `setting`."""
    iw = setting.get("inactive_when")
    if isinstance(iw, dict):
        yield "inactive_when", iw
    iif = setting.get("inactive_if")
    if isinstance(iif, dict):
        yield "inactive_if", iif
    for i, clause in enumerate(setting.get("inactive_rules") or ()):
        if isinstance(clause, dict):
            for j, sub in enumerate(clause.get("all") or ()):
                if isinstance(sub, dict):
                    yield f"inactive_rules[{i}].all[{j}]", sub
    for i, entry in enumerate(setting.get("option_inactive") or ()):
        if isinstance(entry, dict):
            for j, sub in enumerate(entry.get("all") or ()):
                if isinstance(sub, dict):
                    yield f"option_inactive[{i}].all[{j}]", sub


def reference_problems(doc: dict) -> list[str]:
    """Validate referential integrity of grey rules in a full definition: existing blocker record/index,
    non-self-triggering unlock value, and valid unlock code when the blocker defines enumerated values."""
    by_slot: dict[tuple[int, int | None], list[dict]] = {}
    for s in doc.get("settings") or ():
        if isinstance(s, dict):
            slot = _slot_from_setting(s)
            if slot is not None:
                by_slot.setdefault(slot, []).append(s)

    out: list[str] = []
    for s in doc.get("settings") or ():
        if not isinstance(s, dict):
            continue
        where = s.get("key") or s.get("name") or "a setting"
        own_slot = _slot_from_setting(s)
        known_opt = {
            v for v, _ in (s.get("values") or ()) if isinstance(v, int) and not isinstance(v, bool)
        }
        if known_opt and "range" not in s:
            for i, entry in enumerate(s.get("option_inactive") or ()):
                if not isinstance(entry, dict):
                    continue
                for v in entry.get("option_values") or ():
                    if _is_int(v) and v not in known_opt:
                        out.append(f"{where}: option_inactive[{i}]'s option_values includes {v}, which is not among its values")
        for field, rule in iter_rule_clauses(s):
            rec = rule.get("record")
            if not _is_int(rec):
                continue
            idx = rule.get("index") if _is_int(rule.get("index")) else None
            if own_slot is not None and own_slot == (rec, idx):
                out.append(f"{where}: {field} references its own setting record")
                continue
            hits = by_slot.get((rec, idx))
            if not hits:
                slot_s = f"0x{rec:04x}[{idx}]" if idx is not None else f"0x{rec:04x}"
                out.append(f"{where}: {field} references missing blocker record {slot_s}")
                continue
            unlock = rule.get("unlock")
            if rule.get("unlock_label") and not _is_int(unlock):
                out.append(f"{where}: {field} has unlock_label without an integer unlock")
            if not rule.get("values") and not rule.get("except"):
                out.append(f"{where}: {field} leaves both values and except empty (rule can never hold)")
                continue
            if _is_int(unlock) and holds(rule, unlock):
                out.append(f"{where}: {field}'s unlock value {unlock} triggers its own grey rule")
                continue
            known = {
                v
                for h in hits
                for v, _ in (h.get("values") or ())
                if isinstance(v, int) and not isinstance(v, bool)
            }
            if len(known) >= 2 and not any("range" in h for h in hits) and not any(holds(rule, v) for v in known):
                slot_s = f"0x{rec:04x}[{idx}]" if idx is not None else f"0x{rec:04x}"
                out.append(f"{where}: {field}'s rule never holds for any value of blocker {slot_s}")
                continue
            if known and not any("range" in h for h in hits) and _is_int(unlock) and unlock not in known:
                slot_s = f"0x{rec:04x}[{idx}]" if idx is not None else f"0x{rec:04x}"
                out.append(f"{where}: {field}'s unlock value {unlock} is not among blocker {slot_s}'s values")
    return out


def problems(doc: dict) -> list:
    """Each place a definition's grey_in, inactive_if or inactive_when is not as this module says, one line each,
    naming the setting and the field, never a value but the camera's mode names: grey_in and inactive_if as
    grey_in_problems and rule_problems say (the modes the camera's live_mode names; grey_in within the modes of the
    menus in the setting's row_menus), an inactive_when on the live-mode record, and a setting holding a look (the
    hand evidence's, never public)."""
    cam = doc.get("camera") or {}
    names, live, by_menu = live_names(cam), live_record(cam), menu_modes(cam)
    out = []
    for s in doc.get("settings") or []:
        where = s.get("key") or s.get("name") or "a setting"
        if "grey_in" in s:
            served = None
            if by_menu:
                served = list(dict.fromkeys(m for menu in s.get("row_menus") or [] for m in by_menu.get(menu) or []))
            out += grey_in_problems(s["grey_in"], where, names, served)
        if "inactive_if" in s:
            out += rule_problems(s["inactive_if"], where, names, live)
        if "inactive_rules" in s:
            out += inactive_rules_problems(s["inactive_rules"], where, names, live)
        if "option_inactive" in s:
            out += option_inactive_problems(s["option_inactive"], where, names, live)
        iw = s.get("inactive_when")
        if "inactive_when" in s and not isinstance(iw, dict):
            out.append(f"{where}: inactive_when is not an object")
        elif isinstance(iw, dict):
            out += _index_problem(iw, where, "inactive_when")
            if live is not None and iw.get("record") == live:
                out.append(f"{where}: inactive_when stands on the live-mode record: write the modes it holds in as grey_in")
        out += [f"{where}: holds {k!r}, the hand evidence's (a look), never the definition's" for k in EVIDENCE if k in s]
    return out


def slot_key(rule: dict) -> str:
    """Canonical blocker key (`0xXXXX` or `0xXXXX[i]`) used inside look `blockers` dicts."""
    rid = int(rule["record"])
    return f"0x{rid:04x}[{rule['index']}]" if rule.get("index") is not None else f"0x{rid:04x}"


def look_blocker_val(look: dict, rule: dict):
    """Read a blocker rule's stored value from a look entry (`blockers` dict or scalar `blocker`)."""
    bs = look.get("blockers")
    sk = slot_key(rule)
    if isinstance(bs, dict) and sk in bs:
        return bs[sk]
    return look.get("blocker")


def kit_set_blocker(look: dict) -> bool:
    """Whether the kit itself set the blocker(s) in this look."""
    ks = look.get("kit_set") or ()
    return "blocker" in ks or "blockers" in ks


def clause_holds(clause: dict, look: dict) -> bool:
    """Whether all record conditions in a clause (plus family/hdmi if specified) hold in `look`."""
    fam = clause.get("family")
    if isinstance(fam, list) and look.get("mode") not in fam:
        return False
    if clause.get("hdmi_device") is True and look.get("hdmi") != "in":
        return False
    return all(holds(r, look_blocker_val(look, r)) for r in clause.get("all") or ())


def holds(rule: dict, value) -> bool:
    """Whether the rule's record value greys the row (inactive_when's sense: one of values, or any but except)."""
    if not isinstance(value, int) or isinstance(value, bool):
        return False
    return value in (rule.get("values") or []) or (bool(rule.get("except")) and value not in rule["except"])


def shape_problems(looks, names: list = ()) -> list:
    """What is wrong with a list of looks as the hand evidence holds them: each {run, line, mode, drawn, kit_set[,
    blocker][, blockers][, option][, hdmi][, help]} with those words only."""
    if not isinstance(looks, list) or not looks:
        return ["looks is not a list of looks"]
    out = []
    for i, x in enumerate(looks):
        w = f"looks[{i}]"
        if not isinstance(x, dict):
            out.append(f"{w} is not an object")
            continue
        out += [f"{w} holds {k!r}, which a look does not have" for k in x if k not in LOOK_KEYS]
        out += [f"{w} has no {k}" for k in ("run", "line", "mode", "drawn", "kit_set") if k not in x]
        if "run" in x and not (isinstance(x["run"], str) and x["run"]):
            out.append(f"{w}'s run is not a run's name")
        if "line" in x and not (isinstance(x["line"], int) and not isinstance(x["line"], bool) and x["line"] > 0):
            out.append(f"{w}'s line is not a line number")
        if "mode" in x and (not isinstance(x["mode"], str) or (names and x["mode"] not in names)):
            out.append(f"{w}'s mode is none of the camera's shooting modes")
        for k, words in (("drawn", DRAWN), ("hdmi", HDMI), ("help", HELP)):
            if k in x and x[k] not in words:
                out.append(f"{w}'s {k} is none of {', '.join(map(repr, words))}")
        if "blocker" in x and not _is_int(x["blocker"]):
            out.append(f"{w}'s blocker is not a whole number")
        if "option" in x and not _is_int(x["option"]):
            out.append(f"{w}'s option is not a whole number")
        if "blockers" in x:
            bs = x["blockers"]
            if not isinstance(bs, dict) or not bs or not all(
                isinstance(k, str) and BLOCKER_KEY_RE.match(k) and _is_int(v) for k, v in bs.items()
            ):
                out.append(f"{w}'s blockers is not a mapping of record slots to whole numbers")
        ks = x.get("kit_set")
        if "kit_set" in x and (not isinstance(ks, list) or "mode" not in ks or any(k not in KIT_SET for k in ks)
                               or len(set(ks)) != len(ks)):
            out.append(f"{w}'s kit_set is not \"mode\", with \"blocker\" where the kit set the blocker's value")
    return out


def _clause_look_problems(clause: dict, all_clauses: list, subset_looks: list, prefix: str) -> list:
    """Validate looks for one AND clause (or option_inactive entry) against `subset_looks`."""
    out = []
    all_rules = clause.get("all") or []
    family = clause.get("family") if isinstance(clause.get("family"), list) else None
    hdmi = clause.get("hdmi_device") is True

    def cond_ok(x, in_family=True, cable="in"):
        return ((family is None or (x["mode"] in family) == in_family)
                and (not hdmi or x.get("hdmi") == cable))

    def has_kit_vals(x):
        return kit_set_blocker(x) and all(_is_int(look_blocker_val(x, r)) for r in all_rules)

    def other_clause_holds(x):
        return any(c is not clause and clause_holds(c, x) for c in all_clauses)

    set_looks = [x for x in subset_looks if has_kit_vals(x)]
    cond = (f" in {', '.join(family)}" if family else "") + (" with the HDMI cable in" if hdmi else "")
    if not any(all(holds(r, look_blocker_val(x, r)) for r in all_rules) and x["drawn"] == "grey" and cond_ok(x)
               for x in set_looks):
        out.append(f"{prefix}: no look reads it grey when every condition holds, set by the kit{cond}")
    for j, r in enumerate(all_rules):
        if not any(
            not holds(r, look_blocker_val(x, r))
            and all(holds(o, look_blocker_val(x, o)) for o in all_rules if o is not r)
            and not other_clause_holds(x)
            and x["drawn"] == "white" and cond_ok(x)
            for x in set_looks
        ):
            out.append(f"{prefix}: no look reads it white when {r.get('name') or slot_key(r)} (all[{j}]) is lifted, "
                       f"set by the kit{cond}")
    if family is not None and not any(
        all(holds(r, look_blocker_val(x, r)) for r in all_rules)
        and not other_clause_holds(x)
        and x["drawn"] == "white" and cond_ok(x, in_family=False)
        for x in subset_looks
    ):
        out.append(f"{prefix}: no look reads it white in a mode its family leaves out while conditions hold")
    if hdmi and not any(
        all(holds(r, look_blocker_val(x, r)) for r in all_rules)
        and not other_clause_holds(x)
        and x["drawn"] == "white" and cond_ok(x, cable="out")
        for x in set_looks
    ):
        out.append(f"{prefix}: no look reads it white with the HDMI cable out, set by the kit")
    return out


def look_problems(fix: dict, looks, names: list = ()) -> list:
    """The sides of a GREY_RULES entry's grey_in, inactive_if, inactive_rules or option_inactive (`fix`) its looks
    (the hand evidence's, `looks`) do not prove, one line each, never a value."""
    if not any(k in fix for k in FIELDS):
        return []
    if looks is None:
        return ["the hand evidence gives no looks"]
    bad = shape_problems(looks, names)
    if bad:
        return bad
    out = []
    grey = fix.get("grey_in")
    if isinstance(grey, list):
        for m in grey:
            if not any(x["mode"] == m and x["drawn"] == "grey" and x.get("help") == "shoot mode" for x in looks):
                out.append(f"grey_in: no look reads the row grey in {m} with Help naming the shoot mode")
        if not any(x["mode"] not in grey and x["drawn"] == "white" for x in looks):
            out.append("grey_in: no look reads the row white in a mode grey_in leaves out")
    rule = fix.get("inactive_if")
    if isinstance(rule, dict):
        family = rule.get("family") if isinstance(rule.get("family"), list) else None
        hdmi = rule.get("hdmi_device") is True

        def where(x, in_family=True, cable="in"):
            return ((family is None or (x["mode"] in family) == in_family)
                    and (not hdmi or x.get("hdmi") == cable))
        set_value = [x for x in looks if kit_set_blocker(x) and _is_int(look_blocker_val(x, rule))]
        cond = (f" in {', '.join(family)}" if family else "") + (" with the HDMI cable in" if hdmi else "")
        if not any(holds(rule, look_blocker_val(x, rule)) and x["drawn"] == "grey" and where(x) for x in set_value):
            out.append(f"inactive_if: no look reads the row grey at a value that greys it, set by the kit{cond}")
        if not any(not holds(rule, look_blocker_val(x, rule)) and x["drawn"] == "white" and where(x) for x in set_value):
            out.append(f"inactive_if: no look reads the row white at a value that does not grey it, set by the kit{cond}")
        if family is not None and not any(holds(rule, look_blocker_val(x, rule)) and x["drawn"] == "white"
                                          and where(x, in_family=False) for x in looks):
            out.append("inactive_if: no look reads the row white at a value that greys it in a mode its family leaves out")
        if hdmi and not any(holds(rule, look_blocker_val(x, rule)) and x["drawn"] == "white" and where(x, cable="out")
                            for x in set_value):
            out.append("inactive_if: no look reads the row white at a value that greys it, set by the kit, with the "
                       "HDMI cable out")
    rules = fix.get("inactive_rules")
    if isinstance(rules, list):
        for i, clause in enumerate(rules):
            if isinstance(clause, dict):
                out += _clause_look_problems(clause, rules, looks, f"inactive_rules[{i}]")
    opt_rules = fix.get("option_inactive")
    if isinstance(opt_rules, list):
        for i, entry in enumerate(opt_rules):
            if isinstance(entry, dict):
                for ov in entry.get("option_values") or ():
                    ov_looks = [x for x in looks if x.get("option") == ov]
                    same_opt_clauses = [e for e in opt_rules if isinstance(e, dict) and ov in (e.get("option_values") or ())]
                    out += _clause_look_problems(entry, same_opt_clauses, ov_looks, f"option_inactive[{i}](option {ov})")
    return out
