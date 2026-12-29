function shownNumber(r, v) {
  const a = r && r.shown_as;
  if (!a || !(a.divide > 0)) return String(v);
  let d = Math.min(a.decimals || 0, 9);
  if (Number.isInteger(v) && Number.isInteger(a.divide)) {
    const bv = BigInt(v), bd = BigInt(a.divide);
    while (d < 9 && (bv * (10n ** BigInt(d))) % bd !== 0n) d += 1;
  } else {
    while (d < 9 && (v * 10 ** d) % a.divide !== 0) d += 1;
  }
  return (v / a.divide).toFixed(d);
}

/** The number stored for a shown one ("75", "0,3"): multiplied back by `shown_as`'s divide and rounded; null when it
 *  is no number. */
function storedNumber(r, text) {
  const x = Number(String(text).trim().replace(",", "."));
  if (String(text).trim() === "" || !Number.isFinite(x)) return null;
  const a = r && r.shown_as;
  return Math.round(x * (a && a.divide > 0 ? a.divide : 1));
}

/** A number's range in the terms it is shown in, as the window's: "%, 0 to 100 in steps of 5". */
function rangeWords(r) {
  const steps = r.step > 1 || r.shown_as ? " in steps of " + shownNumber(r, r.step) : "";
  return `${r.unit ? r.unit + ", " : ""}${shownNumber(r, r.lo)} to ${shownNumber(r, r.hi)}${steps}`;
}

/** A typed number put on the setting's steps and into its range, as the window's number box does (`snap_to_step`):
 *  the nearest step from the bottom of the range, at most the last step under its top. */
function snapToStep(v, lo, hi, step) {
  step = Math.max(1, step || 1);
  const top = Math.max(lo, hi - (hi - lo) % step);
  return Math.min(top, Math.max(lo, lo + Math.round((v - lo) / step) * step));
}

/** Whether a range setting should render a visual scale bar (bounded scales: Creative Look, Picture Profile, etc.). */
function gaugeGeometry(r) {
  if (!r || r.lo === undefined || r.hi === undefined) return null;
  const step = Math.max(1, r.step || 1);
  const span = r.hi - r.lo;
  if (span <= 0 || span / step > 64) return null;
  if (r.lo < 0 && r.hi === -r.lo) return { bipolar: true };
  if (r.lo >= 0) return { bipolar: false };
  return null;
}

/** Pure DOM (no extra <input>) horizontal gauge bar for bounded scales, supporting click/drag when editable. */
function makeRangeGauge(r, geom, set, compact = false) {
  const span = Math.max(1, r.hi - r.lo);
  const step = Math.max(1, r.step || 1);
  const pct = (v) => `${Math.max(0, Math.min(100, ((v - r.lo) / span) * 100))}%`;
  const curPct = Math.max(0, Math.min(100, ((r.value - r.lo) / span) * 100));
  const fillLeft = geom.bipolar ? `${Math.min(50, curPct)}%` : "0%";
  const fillWidth = geom.bipolar ? `${Math.abs(curPct - 50)}%` : `${curPct}%`;
  const ticks = (!compact && span / step <= 18)
    ? Array.from({ length: Math.floor(span / step) - 1 }, (_, i) => el("span", { class: "range-gauge-tick", style: { left: pct(r.lo + (i + 1) * step) } }))
    : [];
  const track = el("div", { class: "range-gauge-track" },
    ...ticks,
    geom.bipolar ? el("span", { class: "range-gauge-zero" }) : null,
    el("span", { class: "range-gauge-fill" + (r.changed ? " changed" : ""), style: { left: fillLeft, width: fillWidth } }),
    el("span", { class: "range-gauge-thumb" + (r.changed ? " changed" : ""), style: { left: `${curPct}%` } }));
  const wrap = el("div", {
    class: "range-gauge" + (compact ? " compact" : "") + (r.editable ? "" : " off"),
    title: rangeWords(r),
  }, track);
  if (r.editable) {
    const pick = (ev) => {
      const box = track.getBoundingClientRect ? track.getBoundingClientRect() : null;
      if (!box || box.width <= 0) return;
      const t = Math.max(0, Math.min(1, (ev.clientX - box.left) / box.width));
      const v = snapToStep(Math.round(r.lo + span * t), r.lo, r.hi, step);
      if (v !== r.value) set(v);
    };
    wrap.addEventListener("pointerdown", (e) => {
      if (e.button && e.button !== 0) return;
      pick(e);
    });
  }
  return wrap;
}

/** A number box for a range row, shown and typed in the terms `shown_as` gives. What is typed is put on the
 *  setting's steps and into its range before it is sent, as the window does (else the editor would refuse it); a
 *  box left empty, or holding no number, shows the value again. */
function numberInput(r, label, set) {
  const s = (v) => shownNumber(r, v);
  const input = el("input", { type: "number", min: s(r.lo), max: s(r.hi), step: s(r.step), value: s(r.value), disabled: !r.editable, "aria-label": label, "data-ctl": "value" });
  input.addEventListener("change", () => {
    const typed = storedNumber(r, input.value);
    const v = typed === null ? r.value : snapToStep(typed, r.lo, r.hi, r.step);
    input.value = s(v);
    if (v !== r.value) set(v);
  });
  return input;
}

/** An option of a row's list in words, and its hover: "(not checked)" after a value not checked on the camera yet
 *  (`unseen`, the window's italics; the callers leave the value held now unmarked, as the window draws it as the
 *  current value), "(refused by the camera)" after one the camera refuses (`refused`, with the window's hover); its
 *  help on hover, which says why for either. A value the menus never offer (seen null: listed only while the file
 *  holds it) has no mark, its help saying why, as the window draws it. */
function optionWords(r, v, label, unseen, help) {
  const refused = !!r.refused && r.refused.includes(v);
  const grey = r.option_grey && r.option_grey[String(v)];
  // an option that opens a whole page of rows on the camera (`pages`: Picture Profile's PP1), marked "›" as in the window
  const page = (r.pages || []).find((p) => p.option === label);
  const named = label + (page ? "  ›" : "");
  const base = grey ? `${named} (greyed)` : named;
  const text = refused ? `${base} (refused by the camera)` : unseen ? `${base} (not checked)` : base;
  const title = [help, grey ? grey.text : null, refused ? r.refused_why : null, page ? `Opens a page of ${page.count} settings on the camera (Right on it).` : null].filter(Boolean).join("\n\n") || undefined;
  return [text, title];
}

/** A row's list of values as options of a list box, in words (`optionWords`). */
function optionList(r, options) {
  return options.map(([v, label, seen, help]) => {
    const [text, title] = optionWords(r, v, label, seen === false && v !== r.value, help);
    return el("option", { value: String(v), title }, text);
  });
}

/** The main option of a row's option tree that holds its value, or -1 (then the row shows its flat list). */
function treeAt(r) {
  return (r.tree || []).findIndex((n) => n.value === r.value || (n.options || []).some(([v]) => v === r.value));
}

/** What choosing a main option of the tree stores, as the window's detail panel: the value held now when it is one
 *  of the option's, else its one value, else its first choice. */
function treePick(node, value) {
  if (node.options) return node.options.some(([v]) => v === value) ? value : node.options[0][0];
  return node.value;
}

/** A setting's options as the camera lays them out (`tree`, from the definition's option_tree): a list of its main
 *  options, and under it, when the value belongs to an option with a choice of its own, the list of that choice. The
 *  stored value is still one of the flat list's; each option's help and "not checked" come with it. */
function treeControls(r, set) {
  const at = treeAt(r);
  const flat = new Map(r.options.map((o) => [o[0], o]));
  const main = el("select", { disabled: !r.editable, "aria-label": r.name, "data-ctl": "value", onchange: () => {
    const v = treePick(r.tree[Number(main.value)], r.value);
    if (v !== r.value) set({ value: v });
  } }, ...r.tree.map((n, i) => {
    if (n.options) return el("option", { value: String(i), title: `Has a choice of its own: ${n.options.map(([, l]) => l).join(", ")}` }, n.label);
    const [, , seen, help] = flat.get(n.value) || [];
    const [text, title] = optionWords(r, n.value, n.label, seen === false && n.value !== r.value, help);
    return el("option", { value: String(i), title }, text);
  }));
  main.value = String(at);
  const out = [el("span", { class: "combo" + (r.editable ? "" : " off") }, main)];
  const node = r.tree[at];
  if (node.options) {
    const sub = el("select", { disabled: !r.editable, "aria-label": `${r.name}: ${node.label}`, onchange: () => set({ value: Number(sub.value) }) },
      ...optionList(r, node.options));
    sub.value = String(r.value);
    out.push(el("span", { class: "combo sub" + (r.editable ? "" : " off") }, sub));
  }
  return out;
}

/** Open either the categorized 2-column function picker (when `categories` exist or `options.length >= 25`) or a
 *  compact quick option picker anchored near `tile` / `chip`. */
function openRowChoiceOrPicker(r, anchor) {
  if (anchor && typeof anchor.closest === "function" && anchor.closest("#detail .d-custom-panel")) {
    openInlineDetailPicker(r, anchor);
    return;
  }
  openFuncPicker(r, anchor);
}

let activeDetailInlinePickKey = null;
let inlineDetailPickState = { key: null, query: "", activeCat: null, scrollTop: 0 };
let lastCustomDetailPanelMeta = null;

function buildCustomPanelPinnedHead(panelMeta, activeRow = null) {
  const h = (state && state.row_hovers) || {};
  const hMode = typeof aiHelpMode === "function" ? aiHelpMode() : "brief";
  const expert = !!(state && state.prefs && state.prefs.expert);
  const tech = expOpt(state && state.prefs, "expert_tech_details");
  const crumbParts = [
    (panelMeta && panelMeta.tab) || view.tab,
    (panelMeta && panelMeta.group) || view.group,
  ].filter(Boolean);
  if (activeRow) {
    const metaChipNodes = [];
    if (hMode !== "off" && activeRow.affects) {
      metaChipNodes.push(el("span", { class: "affects-badge" }, `Affects: ${activeRow.affects}`));
    }
    const modesChip = humanizeModesChip(activeRow.modes);
    if (modesChip && modesChip.toLowerCase() !== String(activeRow.affects || "").trim().toLowerCase()) {
      metaChipNodes.push(el("span", { class: "modes", title: h.modes }, modesChip));
    }
    if (activeRow.grey_in) metaChipNodes.push(el("span", { class: "modes", "data-grey-in": "" }, activeRow.grey_in));
    const memChip = webMemoryStorageChip(activeRow);
    if (memChip) metaChipNodes.push(memChip);
    if (activeRow.record && tech) metaChipNodes.push(el("span", { class: "weak", title: h.record }, activeRow.record));
    if (activeRow.not_on_camera && !(expert && state.prefs.show_proof)) metaChipNodes.push(el("span", { class: "weak" }, "Not on this camera's menu"));

    const hasCamHelp = !!(activeRow.help_from_file && activeRow.help);
    const aiBrief = activeRow.ai_brief || (!activeRow.help_from_file ? activeRow.help : "") || "";
    const guideKids = [];
    if (hasCamHelp) {
      guideKids.push(el("div", { class: "d-guide-text cam-help", title: h.help }, activeRow.help));
      if (hMode === "detailed" && activeRow.guide) {
        guideKids.push(el("div", { class: "d-guide-tip ai-guide", title: "Extended photographer tip (Camset AI-assisted guide)" }, activeRow.guide));
      }
    } else if (hMode !== "off") {
      const lead = aiBrief || activeRow.guide || "";
      if (lead) guideKids.push(el("div", { class: "d-guide-text ai-guide", title: h.help_own }, lead));
      if (hMode === "detailed" && activeRow.guide && aiBrief) {
        guideKids.push(el("div", { class: "d-guide-tip ai-guide", title: "Extended photographer tip (Camset AI-assisted guide)" }, activeRow.guide));
      }
    }
    const headKids = [
      el("div", { class: "d-crumb" }, el("span", {}, crumbParts.join(" › ") || "Camera menu"), makeDetailGuideTabs()),
      el("div", { class: "d-head" },
        el("h2", { class: "d-title" }, humanizeDisplayTitle(activeRow.full_name || activeRow.name)),
        expert && activeRow.record_id ? el("span", { class: "d-rec" }, activeRow.record_id) : null),
    ];
    if (activeRow.iq_role_note) headKids.push(el("div", { class: "small weak", "data-iq-role": "" }, activeRow.iq_role_note));
    if (metaChipNodes.length) headKids.push(el("div", { class: "d-meta-chips" }, ...metaChipNodes));
    headKids.push(...guideKids);
    if (activeRow.changed) {
      headKids.push(el("div", { class: "d-orig-bar" },
        el("span", { class: "small weak" }, `Original: ${activeRow.original || "(empty)"}`),
        el("button", {
          class: "small",
          type: "button",
          "data-ctl": "detail-revert",
          onclick: async () => {
            await act("revert", { target: rowTarget(activeRow), key: activeRow.key });
            if (activeDetailInlinePickKey === activeRow.key) {
              const pEl = $("detail") && $("detail").querySelector(".d-custom-panel");
              const mEl = pEl && pEl.querySelector(`[data-key="${CSS.escape(activeRow.key)}"]`);
              const fresh = (typeof knownRowsByKey !== "undefined" && knownRowsByKey.get(activeRow.key)) || (mEl && mEl._row);
              if (mEl && fresh) openInlineDetailPicker(fresh, mEl, { preserveState: true, focusSearch: false });
            }
          },
        }, "Revert")));
    }
    return el("div", { class: "d-pinned-head" }, ...headKids);
  }
  const gInfo = normalizeGuideInfo(panelMeta && panelMeta.guide, panelMeta ? panelMeta.label : "", (panelMeta && panelMeta.group) || view.group);
  return el("div", { class: "d-pinned-head" },
    el("div", { class: "d-crumb" }, el("span", {}, crumbParts.join(" › ") || "Camera menu"), makeDetailGuideTabs()),
    el("div", { class: "d-head" }, el("h2", { class: "d-title" }, panelMeta ? panelMeta.label : "")),
    (hMode !== "off" && gInfo && gInfo[0])
      ? el("div", { class: "d-meta-chips" }, el("span", { class: "affects-badge" }, `Affects: ${gInfo[0]}`))
      : null,
    makeGuideBoxNode(gInfo),
    panelMeta && panelMeta.summary && panelMeta.summary.text
      ? el("div", { class: "d-orig-bar" },
          el("span", { class: "small weak" }, "Summary:"),
          el("span", { class: "d-cur-val" + (panelMeta.changed ? " changed" : "") }, panelMeta.summary.text))
      : null);
}

function closeInlineDetailPicker(restoreFocus = false) {
  const pane = $("detail");
  const prevKey = activeDetailInlinePickKey;
  activeDetailInlinePickKey = null;
  inlineDetailPickState = { key: null, query: "", activeCat: null, scrollTop: 0 };
  if (!pane) return;
  pane.classList.remove("has-inline-picker");
  const old = pane.querySelector(".d-inline-picker");
  if (old) old.remove();
  const pinnedHead = pane.querySelector(".d-pinned-head");
  if (pinnedHead && lastCustomDetailPanelMeta && pane.querySelector(".d-custom-panel")) {
    pinnedHead.replaceWith(buildCustomPanelPinnedHead(lastCustomDetailPanelMeta, null));
    if (typeof syncHelpTabs === "function") syncHelpTabs();
  }
  let anchor = null;
  for (const elNode of pane.querySelectorAll(".d-custom-panel .picking")) {
    elNode.classList.remove("picking");
    if (!anchor && prevKey && elNode.dataset && elNode.dataset.key === prevKey) anchor = elNode;
  }
  if (!anchor && prevKey) {
    anchor = pane.querySelector(`.d-custom-panel [data-key="${CSS.escape(prevKey)}"]`);
  }
  if (restoreFocus && anchor && anchor.isConnected) anchor.focus();
}

function openInlineDetailPicker(r, anchor, opts = {}) {
  const pane = $("detail");
  if (!pane || !r) return;
  const panelEl = pane.querySelector(".d-custom-panel");
  if (!panelEl) {
    openFuncPicker(r, anchor);
    return;
  }
  const sameKey = opts.preserveState && inlineDetailPickState.key === r.key;
  const activeBefore = document.activeElement;
  const oldBox = pane.querySelector(".d-inline-picker");
  const wasInPicker = !!(oldBox && activeBefore && oldBox.contains(activeBefore));
  const prevVal = (wasInPicker && activeBefore.dataset) ? activeBefore.dataset.val : null;
  const prevSearch = wasInPicker && activeBefore.classList && activeBefore.classList.contains("fp-search-in");
  const prevScroll = sameKey
    ? ((oldBox && oldBox.querySelector(".fp-list") && oldBox.querySelector(".fp-list").scrollTop) || inlineDetailPickState.scrollTop || 0)
    : 0;

  let activeCat = sameKey ? inlineDetailPickState.activeCat : null;
  let query = sameKey ? inlineDetailPickState.query : "";
  if (oldBox) oldBox.remove();
  for (const n of panelEl.querySelectorAll(".picking")) n.classList.remove("picking");

  activeDetailInlinePickKey = r.key;
  inlineDetailPickState = { key: r.key, query, activeCat, scrollTop: prevScroll };
  pane.classList.add("has-inline-picker");

  const markEl = (anchor && anchor.isConnected && panelEl.contains(anchor))
    ? anchor
    : panelEl.querySelector(`[data-key="${CSS.escape(r.key)}"]`);
  if (markEl) {
    markEl.classList.add("picking");
    if (!sameKey && typeof markEl.scrollIntoView === "function") {
      markEl.scrollIntoView({ block: "nearest" });
    }
  }

  const options = r.options || [];
  const cats = Array.isArray(r.categories) && r.categories.length ? r.categories : [];
  if (activeCat && !cats.some((c) => c.name === activeCat)) activeCat = null;

  const searchIn = el("input", {
    type: "search",
    class: "fp-search-in",
    placeholder: "Filter options…",
    "aria-label": "Filter options",
    value: query,
  });
  const countEl = el("span", { class: "small weak fp-count" }, "");
  const railEl = el("div", { class: "fp-rail" });
  const listEl = el("div", { class: "fp-list" });
  const revertBtn = r.changed
    ? el("button", {
        class: "small",
        type: "button",
        onclick: async () => {
          await act("revert", { target: rowTarget(r), key: r.key });
          if (activeDetailInlinePickKey === r.key) {
            const pEl = $("detail") && $("detail").querySelector(".d-custom-panel");
            const mEl = pEl && pEl.querySelector(`[data-key="${CSS.escape(r.key)}"]`);
            const fresh = (typeof knownRowsByKey !== "undefined" && knownRowsByKey.get(r.key)) || (mEl && mEl._row);
            if (mEl && fresh) openInlineDetailPicker(fresh, mEl, { preserveState: true, focusSearch: false });
          }
        },
      }, "Revert")
    : null;
  const closeBtn = el("button", {
    class: "small",
    type: "button",
    "aria-label": "Close options",
    onclick: () => closeInlineDetailPicker(true),
  }, "Close options ×");

  const hasPinnedHead = !!(pane.querySelector(".d-pinned-head") && lastCustomDetailPanelMeta);
  const box = el("div", {
    class: "d-sec d-inline-picker",
    role: "region",
    "aria-label": humanizeDisplayTitle(r.full_name || r.name),
  },
    el("div", { class: "fp-head" },
      el("div", {},
        el("div", { class: "strong" }, humanizeDisplayTitle(r.full_name || r.name)),
        (!hasPinnedHead && r.changed)
          ? el("div", { class: "small weak", style: { display: "flex", alignItems: "center", flexWrap: "wrap", gap: "6px" } },
              el("span", {}, `Original: ${r.original || "(empty)"}`),
              revertBtn)
          : null),
      closeBtn),
    el("div", { class: "fp-search" }, searchIn, countEl),
    cats.length >= 2
      ? el("div", { class: "fp-body" }, railEl, listEl)
      : el("div", { class: "fp-body single" }, listEl));

  const renderRail = () => {
    if (cats.length < 2) return;
    const wasInRail = !!(document.activeElement && railEl.contains(document.activeElement));
    const mkBtn = (catName, color, labelTxt, count, hasCur) => {
      const on = activeCat === catName;
      return el("button", {
        class: "small fp-cat-btn" + (on ? " on" : ""),
        type: "button",
        "aria-pressed": String(on),
        onclick: () => {
          activeCat = catName;
          inlineDetailPickState.activeCat = activeCat;
          renderRail();
          renderList(true);
        },
      },
        color ? el("span", { class: "mem-tab-dot", style: { "--c": color } }) : null,
        el("span", { class: "fp-cat-name" }, `${labelTxt} (${count})`),
        hasCur ? el("span", { class: "fp-cat-cur", title: "Contains current value" }, "●") : null);
    };
    railEl.replaceChildren(
      mkBtn(null, null, "All", options.length, false),
      ...cats.map((c) => mkBtn(c.name, c.color, c.name, c.values.length, c.values.includes(r.value))));
    if (wasInRail) {
      const onBtn = railEl.querySelector(".fp-cat-btn.on");
      if (onBtn) onBtn.focus({ preventScroll: true });
    }
  };

  const renderList = (resetScroll = false) => {
    const allowed = activeCat ? new Set((cats.find((c) => c.name === activeCat) || {}).values || []) : null;
    const q = query.trim().toLowerCase();
    const matched = options.filter(([v, lbl]) => {
      if (allowed && !allowed.has(v)) return false;
      return !q || String(lbl || "").toLowerCase().includes(q);
    });
    setText(countEl, `${matched.length} of ${options.length}`);
    if (!matched.length) {
      listEl.replaceChildren(el("div", { class: "small weak", style: { padding: "8px" } }, "No matching options."));
      return;
    }
    const btns = matched.map(([v, label, seen, help]) => {
      const isCur = v === r.value;
      const [text, title] = optionWords(r, v, label, seen === false && !isCur, help);
      return el("button", {
        class: "fp-opt" + (isCur ? " current" : "") + (seen === false && !isCur ? " unseen" : ""),
        type: "button",
        "data-val": String(v),
        disabled: !r.editable,
        title,
        onclick: async () => {
          if (!r.editable || v === r.value) return;
          inlineDetailPickState.scrollTop = listEl.scrollTop;
          await setSetting(r, { value: v });
          if (activeDetailInlinePickKey === r.key) {
            const pEl = $("detail") && $("detail").querySelector(".d-custom-panel");
            const mEl = pEl && pEl.querySelector(`[data-key="${CSS.escape(r.key)}"]`);
            const fresh = (typeof knownRowsByKey !== "undefined" && knownRowsByKey.get(r.key)) || (mEl && mEl._row) || { ...r, value: v, label };
            if (mEl && fresh) {
              openInlineDetailPicker(fresh, mEl, { preserveState: true, focusSearch: false });
            }
          }
        },
      }, text);
    });
    listEl.replaceChildren(...btns);
    if (resetScroll) {
      listEl.scrollTop = 0;
      inlineDetailPickState.scrollTop = 0;
    } else if (sameKey) {
      listEl.scrollTop = prevScroll;
    } else {
      const curBtn = listEl.querySelector(".fp-opt.current");
      if (curBtn && typeof curBtn.scrollIntoView === "function") curBtn.scrollIntoView({ block: "center" });
    }
  };

  searchIn.addEventListener("input", () => {
    query = searchIn.value;
    inlineDetailPickState.query = query;
    renderList(true);
  });
  listEl.addEventListener("scroll", () => {
    if (activeDetailInlinePickKey === r.key) inlineDetailPickState.scrollTop = listEl.scrollTop;
  });
  box.addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      e.preventDefault();
      if (e.stopPropagation) e.stopPropagation();
      closeInlineDetailPicker(true);
      return;
    }
    if (e.key === "Enter" && e.target === searchIn) {
      const firstOpt = listEl.querySelector("button.fp-opt:not(:disabled)");
      if (firstOpt) {
        e.preventDefault();
        if (e.stopPropagation) e.stopPropagation();
        firstOpt.click();
      }
      return;
    }
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      const optEls = [...listEl.querySelectorAll("button.fp-opt:not(:disabled)")];
      if (!optEls.length) return;
      e.preventDefault();
      const i = optEls.indexOf(document.activeElement);
      const next = e.key === "ArrowDown" ? (i < 0 ? 0 : (i + 1) % optEls.length) : (i <= 0 ? optEls.length - 1 : i - 1);
      optEls[next].focus();
    }
  });

  renderRail();
  renderList(false);
  panelEl.after(box);
  const pinnedHead = pane.querySelector(".d-pinned-head");
  if (pinnedHead && lastCustomDetailPanelMeta) {
    pinnedHead.replaceWith(buildCustomPanelPinnedHead(lastCustomDetailPanelMeta, r));
    if (typeof syncHelpTabs === "function") syncHelpTabs();
  }

  if (opts.focusSearch !== false) {
    searchIn.focus();
  } else if (prevSearch) {
    searchIn.focus();
    const pos = searchIn.value.length;
    if (typeof searchIn.setSelectionRange === "function") searchIn.setSelectionRange(pos, pos);
  } else if (prevVal !== null) {
    const againOpt = listEl.querySelector(`button.fp-opt[data-val="${CSS.escape(prevVal)}"]`);
    if (againOpt && !againOpt.disabled) againOpt.focus();
  }
}

let activeFuncPicker = null;
function closeFuncPicker(restoreFocus = false) {
  if (!activeFuncPicker) return;
  const { box, anchor, onDown, onKey } = activeFuncPicker;
  document.removeEventListener("pointerdown", onDown, true);
  document.removeEventListener("keydown", onKey, true);
  box.remove();
  activeFuncPicker = null;
  if (restoreFocus && anchor && anchor.isConnected) anchor.focus();
}

/** 2-column Categorized Function Picker dialog for high-option Custom Key / Fn Menu controls and flat choice rows. */
function openFuncPicker(r, anchor) {
  closeFuncPicker(false);
  const options = r.options || [];
  const cats = Array.isArray(r.categories) && r.categories.length ? r.categories : [];
  let activeCat = null;
  let query = "";

  const searchIn = el("input", {
    type: "search",
    class: "fp-search-in",
    placeholder: "Filter functions…",
    "aria-label": "Filter functions",
  });
  const countEl = el("span", { class: "small weak fp-count" }, "");
  const railEl = el("div", { class: "fp-rail" });
  const listEl = el("div", { class: "fp-list" });
  const closeBtn = el("button", {
    class: "small",
    type: "button",
    "aria-label": "Close picker",
    onclick: () => closeFuncPicker(true),
  }, "×");

  const box = el("div", {
    class: "func-picker",
    role: "dialog",
    "aria-label": r.full_name || r.name,
  },
    el("div", { class: "fp-head" },
      el("div", {},
        el("div", { class: "strong" }, r.full_name || r.name),
        el("div", { class: "small weak" }, `Current: ${r.label || "—"}`)),
      closeBtn),
    el("div", { class: "fp-search" }, searchIn, countEl),
    cats.length >= 2
      ? el("div", { class: "fp-body" }, railEl, listEl)
      : el("div", { class: "fp-body single" }, listEl));

  const renderRail = () => {
    if (cats.length < 2) return;
    const wasInRail = !!(document.activeElement && railEl.contains(document.activeElement));
    const mkBtn = (catName, color, labelTxt, count, hasCur) => {
      const on = activeCat === catName;
      return el("button", {
        class: "small fp-cat-btn" + (on ? " on" : ""),
        type: "button",
        "aria-pressed": String(on),
        onclick: () => { activeCat = catName; renderRail(); renderList(); },
      },
        color ? el("span", { class: "mem-tab-dot", style: { "--c": color } }) : null,
        el("span", { class: "fp-cat-name" }, `${labelTxt} (${count})`),
        hasCur ? el("span", { class: "fp-cat-cur", title: "Contains current value" }, "●") : null);
    };
    railEl.replaceChildren(
      mkBtn(null, null, "All", options.length, false),
      ...cats.map((c) => mkBtn(c.name, c.color, c.name, c.values.length, c.values.includes(r.value))));
    if (wasInRail) {
      const onBtn = railEl.querySelector(".fp-cat-btn.on");
      if (onBtn) onBtn.focus({ preventScroll: true });
    }
  };

  const renderList = () => {
    const allowed = activeCat ? new Set((cats.find((c) => c.name === activeCat) || {}).values || []) : null;
    const q = query.trim().toLowerCase();
    const matched = options.filter(([v, lbl]) => {
      if (allowed && !allowed.has(v)) return false;
      return !q || String(lbl || "").toLowerCase().includes(q);
    });
    setText(countEl, `${matched.length} of ${options.length}`);
    if (!matched.length) {
      listEl.replaceChildren(el("div", { class: "small weak", style: { padding: "8px" } }, "No matching options."));
      return;
    }
    const btns = matched.map(([v, label, seen, help]) => {
      const isCur = v === r.value;
      const [text, title] = optionWords(r, v, label, seen === false && !isCur, help);
      return el("button", {
        class: "fp-opt" + (isCur ? " current" : "") + (seen === false && !isCur ? " unseen" : ""),
        type: "button",
        disabled: !r.editable,
        title,
        onclick: async () => {
          closeFuncPicker(true);
          if (r.editable && v !== r.value) await setSetting(r, { value: v });
        },
      }, text);
    });
    listEl.replaceChildren(...btns);
    const curBtn = listEl.querySelector(".fp-opt.current");
    if (curBtn && typeof curBtn.scrollIntoView === "function") curBtn.scrollIntoView({ block: "center" });
  };

  searchIn.addEventListener("input", () => { query = searchIn.value; renderList(); });
  renderRail();
  renderList();

  document.body.append(box);
  const vw = window.innerWidth || 960;
  const vh = window.innerHeight || 720;
  const x = Math.max(12, Math.min(vw - box.offsetWidth - 12, (vw - box.offsetWidth) / 2));
  const y = Math.max(12, Math.min(vh - box.offsetHeight - 12, (vh - box.offsetHeight) / 2));
  placeAt(box, x, y);
  searchIn.focus();

  const onDown = (e) => {
    if (!box.contains(e.target) && e.target !== anchor) closeFuncPicker(false);
  };
  const onKey = (e) => {
    if (e.key === "Escape") { e.preventDefault(); if (e.stopPropagation) e.stopPropagation(); closeFuncPicker(true); return; }
    if (e.key === "Enter" && e.target === searchIn) {
      const firstOpt = listEl.querySelector("button.fp-opt:not(:disabled)");
      if (firstOpt) { e.preventDefault(); if (e.stopPropagation) e.stopPropagation(); firstOpt.click(); }
      return;
    }
    if (e.key === "Tab") {
      const all = [...box.querySelectorAll(FOCUSABLE)].filter((x) => !x.hidden && (!x.getClientRects || x.getClientRects().length > 0));
      if (!all.length) { e.preventDefault(); return; }
      const i = all.indexOf(document.activeElement);
      if (e.shiftKey && i <= 0) { e.preventDefault(); all[all.length - 1].focus(); }
      else if (!e.shiftKey && (i === all.length - 1 || i < 0)) { e.preventDefault(); all[0].focus(); }
      return;
    }
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      const opts = [...listEl.querySelectorAll("button.fp-opt:not(:disabled)")];
      if (!opts.length) return;
      e.preventDefault();
      const i = opts.indexOf(document.activeElement);
      const next = e.key === "ArrowDown" ? (i < 0 ? 0 : (i + 1) % opts.length) : (i <= 0 ? opts.length - 1 : i - 1);
      opts[next].focus();
    }
  };
  document.addEventListener("pointerdown", onDown, true);
  document.addEventListener("keydown", onKey, true);
  activeFuncPicker = { box, anchor, onDown, onKey };
}

function formatMmSs(totalSec) {
  const s = Math.max(0, Math.round(totalSec || 0));
  return `${String(Math.floor(s / 60)).padStart(2, "0")}:${String(s % 60).padStart(2, "0")}`;
}

function formatCameraShootingTime(totalSec) {
  const s = Math.max(0, Math.round(totalSec || 0));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const rem = s % 60;
  return `${h}h ${String(m).padStart(2, "0")}min ${String(rem).padStart(2, "0")}sec`;
}

function intervalDurationSummary(startSec, intervalSec, shots) {
  if (typeof intervalSec !== "number" || typeof shots !== "number" || intervalSec < 1 || shots < 1) return null;
  const span = Math.max(0, shots - 1) * intervalSec;
  const startTail = typeof startSec === "number" && startSec > 0 ? `, + ${formatMmSs(startSec)} start` : "";
  return `Shooting Time: ${formatCameraShootingTime(span)}  (${shots} shots × ${formatMmSs(intervalSec)}${startTail})`;
}

function zebraBandSummary(isLowerLimit, stdVal, rangeVal, lowerVal) {
  if (isLowerLimit) {
    const lo = Math.max(0, Math.min(109, lowerVal || 0));
    return { summary: `${lo}+ IRE (${lo}% – 109%+)`, tLo: lo / 110, tHi: 1 };
  }
  const lo = Math.max(0, Math.min(109, (stdVal || 0) - (rangeVal || 0)));
  const hi = Math.max(0, Math.min(109, (stdVal || 0) + (rangeVal || 0)));
  return { summary: `${lo}% – ${hi}% IRE (${stdVal}% ± ${rangeVal}%)`, tLo: lo / 110, tHi: Math.min(110, hi + 1) / 110 };
}

function extractZebraRows(rowList) {
  const list = (rowList || []).filter(Boolean);
  const typeRow = list.find((r) => Array.isArray(r.options) && r.options.length === 2
    && /\btype$/i.test(String(r.name || "").trim())
    && r.options.some(([, l]) => /lower/i.test(String(l || "")))
    && r.options.some(([, l]) => /standard/i.test(String(l || ""))));
  if (!typeRow) return null;
  const stdRow = list.find((r) => /\bstandard$/i.test(String(r.name || "").trim())) || null;
  const rangeRow = list.find((r) => /\brange$/i.test(String(r.name || "").trim())) || null;
  const lowerRow = list.find((r) => /\blower limit$/i.test(String(r.name || "").trim())) || null;
  if (!stdRow && !lowerRow) return null;
  const isLower = String(typeRow.label || "").toLowerCase().includes("lower");
  const sv = stdRow && typeof stdRow.value === "number" ? stdRow.value : 70;
  const rv = rangeRow && typeof rangeRow.value === "number" ? rangeRow.value : 5;
  const lv = lowerRow && typeof lowerRow.value === "number" ? lowerRow.value : 100;
  const { summary, tLo, tHi } = zebraBandSummary(isLower, sv, rv, lv);
  return { typeRow, stdRow, rangeRow, lowerRow, isLower, sv, rv, lv, summary, tLo, tHi };
}

function makeZebraBandCard(zr, depth = null) {
  const fillLeft = `${(zr.tLo * 100).toFixed(2)}%`;
  const fillW = `${Math.max(2, (zr.tHi - zr.tLo) * 100).toFixed(2)}%`;
  const stdPct = `${((Math.max(0, Math.min(109, zr.sv)) / 110) * 100).toFixed(2)}%`;
  const track = el("div", { class: "zebra-ire-track" },
    el("div", { class: "zebra-ire-fill", style: { left: fillLeft, width: fillW } }),
    !zr.isLower ? el("div", { class: "zebra-ire-std", style: { left: stdPct }, title: `Standard ${zr.sv}%` }) : null,
    el("div", { class: "zebra-ire-100", title: "100% IRE reference" }));
  const card = el("div", { class: "zebra-band-card" },
    el("div", { class: "zebra-band-head" },
      el("span", { class: "small weak" }, "IRE Band:"),
      el("strong", {}, zr.summary)),
    track,
    el("div", { class: "zebra-ire-ticks" },
      el("span", {}, "0%"),
      el("span", {}, "50%"),
      el("span", {}, "70%"),
      el("span", {}, "109%+")));
  return el("div", {
    class: "zebra-band-wrap",
    ...(depth !== null ? { "data-depth": String(depth), style: { "--depth": String(depth) } } : {}),
  }, card);
}

function stillsFilePreview(prefix, folderLabel, numberLabel) {
  const cleaned = String(prefix || "").trim().replace(/\0/g, "");
  const pfx = cleaned || "DSC";
  const folder = String(folderLabel || "").toLowerCase().includes("date") ? "100YMMDD" : "100MSDCF";
  const numTag = String(numberLabel || "").trim().toLowerCase() === "reset" ? "Reset → 00001" : "Series";
  return `DCIM/${folder}/${pfx}00001.ARW  (${numTag})`;
}

function movieFilePreview(fmtLabel, title, camId, reel, camPos) {
  const t = String(title || "").trim() || "C";
  const low = String(fmtLabel || "").toLowerCase();
  if (low.includes("cam id")) {
    const cid = String(camId || "").trim() || "A";
    const r = String(Math.max(1, Math.min(999, Math.round(Number(reel) || 1)))).padStart(3, "0");
    const pos = String(camPos || "").trim() || "C";
    return `${cid}${r}${pos}0001_YYMMDD_0000.MP4`;
  }
  if (low.includes("date + title")) return `YYYYMMDD_${t}0001.MP4`;
  if (low.includes("title + date")) return `${t}_YYYYMMDD_0001.MP4`;
  if (low.includes("title")) return `${t}0001.MP4`;
  return "C0001.MP4";
}

function parseBracketLabel(label) {
  const stripped = String(label || "").replace(/\s+\[-?\d+\]$/, "").trim();
  const idx = stripped.lastIndexOf(": ");
  const body = (idx >= 0 ? stripped.slice(idx + 2) : stripped).trim().replace(/\s*\((?:HW|old)\)$/i, "").trim();
  const m = /^([0-9]+(?:\.[0-9]+)?)\s*EV\s+(\d+)(.*)$/i.exec(body);
  if (!m) return null;
  const evStep = `${m[1]} EV`;
  const count = m[2];
  const rest = (m[3] || "").trim().toLowerCase();
  let col = count;
  if (count === "2") {
    if (rest.endsWith("+") || rest.includes("plus")) col = "2+";
    else if (rest.endsWith("-") || rest.endsWith("−") || rest.includes("minus")) col = "2−";
    else return null;
  }
  return { evStep, col };
}

function makeTouchPadAreaPicker(r, set) {
  if (r.kind !== "choice" || !Array.isArray(r.options) || r.options.length !== 9) return null;
  const zoneMap = {
    "whole screen": [0, 0, 1, 1],
    "right 1/2": [0.5, 0, 1, 1],
    "right 1/4": [0.75, 0, 1, 1],
    "upper right": [0.5, 0, 1, 0.5],
    "lower right": [0.5, 0.5, 1, 1],
    "left 1/2": [0, 0, 0.5, 1],
    "left 1/4": [0, 0, 0.25, 1],
    "upper left": [0, 0, 0.5, 0.5],
    "lower left": [0, 0.5, 0.5, 1],
  };
  const cleanOpts = r.options.map(([v, l]) => [v, String(l || "").replace(/\s+\[-?\d+\]$/, "").trim()]);
  if (!cleanOpts.every(([, l]) => Object.prototype.hasOwnProperty.call(zoneMap, l.toLowerCase()))) return null;
  const curOpt = cleanOpts.find(([v]) => v === r.value);
  const curRect = (curOpt && zoneMap[curOpt[1].toLowerCase()]) || [0, 0, 1, 1];
  const zoneBox = el("div", {
    class: "tpad-zone",
    style: {
      left: `${curRect[0] * 100}%`,
      top: `${curRect[1] * 100}%`,
      width: `${(curRect[2] - curRect[0]) * 100}%`,
      height: `${(curRect[3] - curRect[1]) * 100}%`,
    },
  });
  const btnFor = (want, short) => {
    const found = cleanOpts.find(([, l]) => l.toLowerCase() === want);
    if (!found) return null;
    const on = found[0] === r.value;
    return el("button", {
      class: "small tpad-btn" + (on ? " on" : ""),
      type: "button",
      disabled: !r.editable,
      "aria-pressed": String(on),
      title: found[1],
      onclick: () => { if (!on) set({ value: found[0] }); },
    }, short);
  };
  return el("div", { class: "tpad-wrap" },
    el("div", { class: "small weak" }, "Rear screen active touch area:"),
    el("div", { class: "tpad-body" },
      el("div", { class: "tpad-lcd", title: curOpt ? curOpt[1] : undefined }, zoneBox),
      el("div", { class: "tpad-btns" },
        el("div", { class: "tpad-row" }, btnFor("whole screen", "Whole Screen")),
        el("div", { class: "tpad-row" }, el("span", { class: "small weak" }, "Left:"), btnFor("left 1/2", "1/2"), btnFor("left 1/4", "1/4"), btnFor("upper left", "Upper"), btnFor("lower left", "Lower")),
        el("div", { class: "tpad-row" }, el("span", { class: "small weak" }, "Right:"), btnFor("right 1/2", "1/2"), btnFor("right 1/4", "1/4"), btnFor("upper right", "Upper"), btnFor("lower right", "Lower")))));
}

function makeBracket2dMatrix(r, set) {
  if (r.kind !== "choice" || !Array.isArray(r.options) || r.options.length < 12) return null;
  const evSteps = [];
  const colsSeen = [];
  const cells = new Map();
  let parsed = 0;
  for (const [val, lbl] of r.options) {
    const p = parseBracketLabel(lbl);
    if (!p) continue;
    parsed += 1;
    if (!evSteps.includes(p.evStep)) evSteps.push(p.evStep);
    if (!colsSeen.includes(p.col)) colsSeen.push(p.col);
    const ck = `${p.evStep}|${p.col}`;
    const isLegacy = /\((?:HW|old)\)\s*$/i.test(String(lbl || "").replace(/\s+\[-?\d+\]$/, ""));
    const prev = cells.get(ck);
    if (!prev || val === r.value || (!isLegacy && /\((?:HW|old)\)/i.test(prev[1]))) cells.set(ck, [val, lbl]);
  }
  if (parsed < 12 || evSteps.length < 2 || colsSeen.length < 2) return null;
  evSteps.sort((a, b) => (parseFloat(a) || 99) - (parseFloat(b) || 99));
  const colOrder = ["3", "5", "7", "9", "2+", "2−"];
  const cols = [...colOrder.filter((c) => colsSeen.includes(c)), ...colsSeen.filter((c) => !colOrder.includes(c))];
  const tbl = el("table", { class: "egrid brk-tbl" },
    el("thead", {}, el("tr", {}, el("th", {}, "Step"), ...cols.map((c) => el("th", {}, c)))),
    el("tbody", {}, ...evSteps.map((ev) => el("tr", {},
      el("th", { scope: "row" }, ev),
      ...cols.map((c) => {
        const hit = cells.get(`${ev}|${c}`);
        if (!hit) return el("td", {});
        const [val, fullLbl] = hit;
        const on = val === r.value;
        return el("td", {}, el("button", {
          class: "small brk-cell" + (on ? " on" : ""),
          type: "button",
          disabled: !r.editable,
          "aria-pressed": String(on),
          title: fullLbl,
          onclick: () => { if (!on) set({ value: val }); },
        }, on ? "✔" : "·"));
      })))));
  return el("div", { class: "brk-grid-wrap" },
    el("div", { class: "small weak" }, "EV step × frames grid"),
    el("div", { class: "scrollx" }, tbl));
}

function makeAfFrameCanvas(r) {
  const af = r && r.af_frame;
  if (!af || typeof af !== "object") return null;
  const cx = Math.max(af.x_lo, Math.min(af.x_hi, 320));
  const cy = Math.max(af.y_lo, Math.min(af.y_hi, 240));
  const atCenter = af.x === cx && af.y === cy;
  const commitCoords = async (nx, ny) => {
    if (!af.editable) return;
    if (nx !== af.x) await setSetting({ ...r, key: af.x_key }, { value: nx });
    if (ny !== af.y) await setSetting({ ...r, key: af.y_key }, { value: ny });
  };
  const info = (af.box_w > 0 && af.box_h > 0)
    ? `640×480 viewfinder frame — (${af.x}, ${af.y}) · box ${af.box_w}×${af.box_h}`
    : `640×480 viewfinder frame — (${af.x}, ${af.y})`;
  const coordsEl = el("span", { class: "small weak" }, info);
  const dotEl = el("div", {
    class: "af-dot",
    style: { left: `${(Math.max(0, Math.min(639, af.x)) / 639) * 100}%`, top: `${(Math.max(0, Math.min(479, af.y)) / 479) * 100}%` },
  });
  const hasBounds = af.x_lo > 0 || af.x_hi < 639 || af.y_lo > 0 || af.y_hi < 479;
  const boundsEl = hasBounds ? el("div", {
    class: "af-bounds",
    style: {
      left: `${(af.x_lo / 639) * 100}%`,
      top: `${(af.y_lo / 479) * 100}%`,
      width: `${((af.x_hi - af.x_lo) / 639) * 100}%`,
      height: `${((af.y_hi - af.y_lo) / 479) * 100}%`,
    },
  }) : null;
  const boxEl = (af.box_w > 0 && af.box_h > 0) ? el("div", {
    class: "af-box",
    style: {
      left: `${(Math.max(0, af.x - af.box_w / 2) / 639) * 100}%`,
      top: `${(Math.max(0, af.y - af.box_h / 2) / 479) * 100}%`,
      width: `${Math.min(100, (af.box_w / 639) * 100)}%`,
      height: `${Math.min(100, (af.box_h / 479) * 100)}%`,
    },
  }) : null;
  const canvas = el("div", { class: "af-canvas" + (af.editable ? "" : " ro") },
    el("div", { class: "af-third v1" }), el("div", { class: "af-third v2" }),
    el("div", { class: "af-third h1" }), el("div", { class: "af-third h2" }),
    boundsEl, boxEl, dotEl);
  if (af.editable) {
    let dragging = false;
    let lastPt = null;
    const atEv = (ev) => {
      const rect = canvas.getBoundingClientRect ? canvas.getBoundingClientRect() : null;
      if (!rect || !rect.width || !rect.height) return null;
      const u = Math.max(0, Math.min(1, (ev.clientX - rect.left) / rect.width));
      const v = Math.max(0, Math.min(1, (ev.clientY - rect.top) / rect.height));
      const nx = Math.max(af.x_lo, Math.min(af.x_hi, Math.round(u * 639)));
      const ny = Math.max(af.y_lo, Math.min(af.y_hi, Math.round(v * 479)));
      dotEl.style.left = `${(nx / 639) * 100}%`;
      dotEl.style.top = `${(ny / 479) * 100}%`;
      coordsEl.textContent = (af.box_w > 0 && af.box_h > 0)
        ? `640×480 viewfinder frame — (${nx}, ${ny}) · box ${af.box_w}×${af.box_h}`
        : `640×480 viewfinder frame — (${nx}, ${ny})`;
      return [nx, ny];
    };
    canvas.addEventListener("pointerdown", (ev) => {
      if (ev.button && ev.button !== 0) return;
      dragging = true;
      if (typeof canvas.setPointerCapture === "function") canvas.setPointerCapture(ev.pointerId);
      lastPt = atEv(ev);
    });
    canvas.addEventListener("pointermove", (ev) => { if (dragging) lastPt = atEv(ev); });
    const finish = () => {
      if (!dragging) return;
      dragging = false;
      if (lastPt) commitCoords(lastPt[0], lastPt[1]);
      lastPt = null;
    };
    canvas.addEventListener("pointerup", finish);
    canvas.addEventListener("pointercancel", finish);
  }
  return el("div", { class: "af-canvas-wrap" },
    el("div", { class: "af-canvas-head" },
      coordsEl,
      el("button", {
        class: "small af-center-btn",
        type: "button",
        disabled: !af.editable || atCenter,
        onclick: () => commitCoords(cx, cy),
      }, "Center (320, 240)")),
    canvas);
}

/** Shared multi-item controls for `r.kind === "slots"` rows (used by both `drawRow` and 4-pane `drawDetailPane`). */
function makeSlotControls(r, set) {
  const nodes = [];
  const slots = r.slots || [];
  const showAll = xp.slotsAll.has(r.key);
  const visSlots = slots.length > 12 && !showAll ? slots.slice(0, 12) : slots;
  const grid = el("div", { class: "slot-list" });
  for (const sl of visSlots) {
    grid.append(el("span", { class: sl.changed ? "edit strong" : "weak" }, sl.label));
    if (Array.isArray(r.options) && r.options.length >= 2) {
      const sel = el("select", { disabled: !r.editable, "aria-label": `${r.name} ${sl.label}`, onchange: () => set({ index: sl.index, value: Number(sel.value) }) },
        ...optionList(r, r.options));
      sel.value = String(sl.value);
      grid.append(el("span", { class: "combo" + (r.editable ? "" : " off") }, sel));
    } else if (typeof r.lo === "number" && typeof r.hi === "number") {
      const num = numberInput({ ...r, value: sl.value }, `${r.name} ${sl.label}`, (v) => set({ index: sl.index, value: v }));
      grid.append(el("div", { class: "drag" }, num));
    } else {
      grid.append(el("span", { class: "shown" }, sl.value_label || "—"));
    }
    grid.append(sl.changed && r.editable && sl.original !== null && sl.original !== undefined
      ? el("span", { class: "small" },
          el("span", { class: "weak" }, `was ${sl.original_label} `),
          el("button", { class: "small", type: "button", title: `Revert ${sl.label} to ${sl.original_label}`, onclick: () => set({ index: sl.index, value: sl.original }) }, "↺"))
      : el("span", {}));
  }
  nodes.push(grid);
  if (slots.length > 12) {
    nodes.push(el("div", {}, el("button", {
      class: "small",
      type: "button",
      onclick: () => {
        if (xp.slotsAll.has(r.key)) xp.slotsAll.delete(r.key); else xp.slotsAll.add(r.key);
        redraw();
      },
    }, showAll ? "Show first 12 slots" : `Show all ${slots.length} slots`)));
  }
  return nodes;
}

/** One setting: its name (the record id beside it when Settings asks; a click unfolds the window's detail panel), its
 *  control, what it was, the proof line, the raw value, its notes, and why it is greyed out on the camera. */
function drawRow(r) {
  const set = (body) => setSetting(r, body);
  const ctl = el("div", { class: "ctl" });
  const more = [];
  const slotNodes = [];
  if (r.kind === "choice" && treeAt(r) >= 0) {
    ctl.append(...treeControls(r, set));
  } else if (r.kind === "choice") {
    const sel = el("select", { disabled: !r.editable, "aria-label": r.name, "data-ctl": "value", onchange: () => set({ value: Number(sel.value) }) }, ...optionList(r, r.options));
    sel.value = String(r.value);
    ctl.append(el("span", { class: "combo" + (r.editable ? "" : " off") }, sel));
    if (r.wb_ctemp_summary) ctl.append(el("span", { class: "small weak wb-ctemp-pill" }, `(${r.wb_ctemp_summary})`));
    if (Array.isArray(r.categories) && r.categories.length >= 2) {
      const browse = el("button", {
        class: "small fp-browse-btn",
        type: "button",
        title: "Browse options by camera category",
        onclick: () => openFuncPicker(r, browse),
      }, "Browse…");
      ctl.append(browse);
    }
  } else if (r.kind === "slots") {
    ctl.append(el("span", { class: "shown" }, r.label || `${(r.slots || []).length} slots`));
    slotNodes.push(...makeSlotControls(r, set));
  } else if (r.kind === "range") {
    const setVal = (v) => set({ value: v });
    const input = numberInput(r, r.name, setVal);
    const nudge = (d) => () => set({ value: r.value + d * r.step });
    ctl.append(el("div", { class: "drag" },
      el("button", { class: "small", disabled: !r.editable || r.value - r.step < r.lo, onclick: nudge(-1), "aria-label": `${r.name}: one step down` }, "−"),
      input,
      r.unit ? el("span", { class: "drag-unit" }, r.unit) : null,
      el("button", { class: "small", disabled: !r.editable || r.value + r.step > r.hi, onclick: nudge(1), "aria-label": `${r.name}: one step up` }, "+")));
    const geom = gaugeGeometry(r);
    if (geom) ctl.append(makeRangeGauge(r, geom, setVal, false));
    more.push(el("span", { class: "weak" }, rangeWords(r)));
  } else if (r.kind === "text") {
    const input = el("input", { type: "text", maxlength: r.max_len, value: r.label, disabled: !r.editable, spellcheck: "false", autocomplete: "off", "aria-label": r.name, "data-ctl": "value" });
    const apply = () => set({ text: input.value });
    input.addEventListener("keydown", (e) => { if (e.key === "Enter") apply(); });
    ctl.append(el("div", { class: "textset" }, input, el("button", { class: "small", disabled: !r.editable, onclick: apply }, "Apply")));
  } else {
    ctl.append(el("span", { class: "shown" }, r.label));
  }
  // a number with no name yet says why on hover (the row's details say it too)
  if (r.unnamed) ctl.title = r.unnamed;
  const drillPages = (r.pages || []).filter((p) => p.drill);
  if (drillPages.length && !r.col) {
    const active = drillPages.find((p) => p.option === r.label) || drillPages[0];
    const edSum = drillPages.reduce((n, p) => n + (p.edited || 0), 0);
    more.push(el("button", {
      class: "small",
      title: `Edit ${active.option} parameters (${active.count} settings) without changing the active selection`,
      onclick: () => openSubOption(active),
    }, edSum ? `Edit ${active.option} › (${edSum})` : `Edit ${active.option} ›`));
  }
  if (r.changed) {
    // a copy in step with its setting takes the setting back along, as its note says (the editor's Revert)
    more.push(el("span", { class: "weak" }, "was " + (r.original || "(empty)")),
      el("button", { class: "small", onclick: () => act("revert", { target: rowTarget(r), key: r.key, ...(r.col ? { src: r.col[0] } : {}) }) }, "Revert"));
  }
  // where the plain Revert changes nothing: a value a Save As kept put back to what the camera wrote, or a copy put back
  // in step with its setting (`put_back`, in the editor's words, with what it does on hover)
  if (r.put_back) more.push(el("button", { class: "small", "data-put-back": "", title: r.put_back_why || undefined, onclick: () => act("restore", { target: rowTarget(r), key: r.key, ...(r.col ? { src: r.col[0] } : {}) }) }, r.put_back));
  const expert = !!(state.prefs && state.prefs.expert);
  const tech = expOpt(state.prefs, "expert_tech_details");
  // a setting whose proofs disagree says so in place of the proof line (the editor sends it in Expert mode only)
  if (r.disputed && expert && tech) more.push(el("span", { class: "proof no", title: "The proofs of this setting disagree: what the editor shows is not counted as proved" }, r.disputed));
  else if (r.proof && expert) more.push(el("span", { class: "proof " + (r.proof_kind || "no"), title: r.proof_why || undefined }, r.proof));
  if (r.raw !== undefined && r.raw !== null) more.push(el("span", { class: "weak mono" }, r.kind === "text" ? `raw bytes: ${r.raw}` : `raw value: ${r.raw}`));
  const under = [...slotNodes];
  const afNode = makeAfFrameCanvas(r);
  if (afNode) under.push(afNode);
  const tpadNode = makeTouchPadAreaPicker(r, set);
  if (tpadNode) under.push(tpadNode);
  const brkNode = makeBracket2dMatrix(r, set);
  if (brkNode) under.push(brkNode);
  if (r.mr_recall && Array.isArray(r.mr_recall.slots) && r.mr_recall.slots.length) {
    const mr = r.mr_recall;
    const curTarget = Number.isInteger(mr.target) ? mr.target : view.target;
    const pickTarget = (sec) => {
      if (sec === view.target) return;
      view.target = sec;
      if (typeof drawTargets === "function") drawTargets();
      if (typeof refresh === "function") refresh();
      else if (typeof maybeDraw === "function") maybeDraw();
    };
    const pills = [
      el("button", {
        type: "button",
        class: "small sel" + (curTarget === 0 ? " on" : ""),
        "aria-pressed": String(curTarget === 0),
        title: "View and edit Live camera settings on Main",
        onclick: () => pickTarget(0),
      }, "Live"),
      ...mr.slots.map((sl) => {
        const isEmpty = sl.registered === false;
        const text = isEmpty ? `${sl.mr} ${sl.badge} (empty)` : (!sl.badge || sl.badge === "—" ? sl.mr : `${sl.mr} ${sl.badge}`);
        const tipLines = [
          `${sl.name} (${sl.mr})` + (sl.registered === true ? " — registered on body" : isEmpty ? " — slot empty on body" : ""),
          sl.summary || null,
          "Click to view or edit this memory slot on Main.",
        ].filter(Boolean);
        const active = curTarget === sl.section;
        return el("button", {
          type: "button",
          class: "small sel" + (active ? " on" : ""),
          "aria-pressed": String(active),
          title: tipLines.join("\n"),
          onclick: () => pickTarget(sl.section),
        }, text);
      }),
    ];
    if (mr.has_memories) {
      pills.push(el("button", {
        type: "button",
        class: "small",
        title: "Compare and copy Live and MR1–MR3 memory slots side by side",
        onclick: () => {
          if (typeof memView !== "undefined" && memView) {
            memView.bank = mr.dedicated ? `mode:${mr.bank}` : "dial";
          }
          if (typeof memOpen === "function") memOpen();
          else { view.page = "memories"; if (typeof maybeDraw === "function") maybeDraw(); }
        },
      }, "Memories ›"));
    }
    const curSlot = mr.slots.find((sl) => sl.section === curTarget);
    const stateWord = curSlot ? (curSlot.registered === true ? "registered" : curSlot.registered === false ? "empty on body" : "saved slot") : "";
    const subText = curSlot
      ? (curSlot.summary
          ? `${curSlot.name} (${stateWord}): ${curSlot.summary} · card M1–M4 are separate CAMSET01–04.DAT files`
          : `${curSlot.name} (${stateWord}) · card M1–M4 are stored as separate CAMSET01–04.DAT files`)
      : `${mr.dedicated ? `${mr.bank} MR1–MR3` : (mr.has_dial === false ? "Memories MR1–MR3" : "Dial MR1–MR3")} presets in this file · card M1–M4 live as separate CAMSET01–04.DAT files`;
    under.push(el("div", { class: "mr-recall-strip", "data-mr-recall": "" },
      el("div", { class: "mr-recall-pills" }, ...pills),
      el("div", { class: "small weak mr-recall-sub" }, subText)));
  }
  if (r.warn) under.push(el("div", { class: "warn" }, plain("⚠ " + r.warn)));
  // view only outside Expert mode (a copy the camera keeps of another setting, or a setting no menu writes): why, in
  // the window's words, the definition's own reason on hover
  if (r.locked) {
    under.push(el("div", { class: "note", "data-locked": "", title: r.locked_why || undefined }, plain(r.locked)));
    if (!r.editable && typeof state !== "undefined" && state && state.file && state.file.editable
      && !state.file.edit_draft && !String(r.locked).includes("does not name")) {
      under.push(el("div", { class: "small" }, el("button", {
        class: "small",
        type: "button",
        title: "Allow editing settings not yet verified on a camera body (Save and Write to camera still flag unchecked values)",
        onclick: () => act("unlock_unproved", { on: true }),
      }, "Unlock unverified settings")));
    }
  }
  // a value the camera keeps in more than one record: compact badge + ℹ full details + optional inline share toggle
  if (r.copy_badge && r.copy_badge.kind !== "out_of_step") {
    let infoOpen = false;
    const fullNote = el("div", { class: "note copy-full", "data-copy-note": "", hidden: true, title: r.copy_note_why || undefined }, plain(r.copy_note || ""));
    const infoBtn = el("button", {
      class: "small copy-info-btn",
      "aria-expanded": "false",
      title: r.copy_note || r.copy_note_why || "Details",
      onclick: () => {
        infoOpen = !infoOpen;
        fullNote.hidden = !infoOpen;
        infoBtn.setAttribute("aria-expanded", String(infoOpen));
      },
    }, plain("ℹ"));
    let swEl = null;
    if (r.share_switch) {
      const sw = r.share_switch;
      const box = el("input", {
        type: "checkbox",
        checked: !!sw.separate,
        disabled: !sw.editable,
        onchange: () => act("set", { target: rowTarget(r), key: sw.key, ...(r.col ? { src: r.col[0], col: r.col } : {}), value: box.checked ? sw.separate_val : sw.shared_val }, null, {
          undo: () => { box.checked = !!sw.separate; },
        }),
      });
      swEl = el("label", {
        class: "check share-toggle",
        title: sw.editable ? `${sw.name}: ${sw.now_label} (click to set ${sw.next_label})` : `${sw.name}: view only outside Expert mode`,
      }, box, " Separate per mode");
    }
    under.push(el("div", { class: "copy-bar" },
      el("span", { class: "copy-chip", title: r.copy_note ? `${r.copy_note}${r.copy_note_why ? `\n\n${r.copy_note_why}` : ""}` : (r.copy_note_why || undefined) }, plain(r.copy_badge.short)),
      infoBtn,
      swEl));
    if (r.copy_note) under.push(fullNote);
  } else {
    if (r.copy_note) under.push(el("div", { class: "note" + (r.copy_badge && r.copy_badge.kind === "out_of_step" ? " warn" : ""), "data-copy-note": "", title: r.copy_note_why || undefined }, plain(r.copy_note)));
    if (r.share_switch) {
      const sw = r.share_switch;
      const box = el("input", {
        type: "checkbox",
        checked: !!sw.separate,
        disabled: !sw.editable,
        onchange: () => act("set", { target: rowTarget(r), key: sw.key, ...(r.col ? { src: r.col[0], col: r.col } : {}), value: box.checked ? sw.separate_val : sw.shared_val }, null, {
          undo: () => { box.checked = !!sw.separate; },
        }),
      });
      under.push(el("div", { class: "copy-bar" }, el("label", {
        class: "check share-toggle",
        title: sw.editable ? `${sw.name}: ${sw.now_label} (click to set ${sw.next_label})` : `${sw.name}: view only outside Expert mode`,
      }, box, " Separate per mode")));
    }
  }
  for (const inact of [r.inactive, ...(r.inactive_extra || [])].filter(Boolean)) {
    under.push(el("div", { class: "weak" }, inact.text, " ",
      inact.unlock ? offButton({ class: "small" }, inact.unlock, () => act("activate", {
        target: rowTarget(r), key: r.key, ...(r.col ? { src: r.col[0], col: r.col } : {}),
        ...(inact.menu ? { menu: inact.menu } : {}),
        ...(typeof inact.clause === "number" ? { clause: inact.clause } : {}),
      }), inact.unlock_why) : null,
      // a rule of modes none of this menu's: no Activate, and why
      inact.muted ? el("span", { class: "small", "data-muted": "" }, " " + inact.muted) : null,
      // a rule that needs a device on the HDMI socket: the cable is the owner's
      inact.cable ? el("span", { class: "small" }, " " + inact.cable) : null));
  }
  // greyed on the camera in only some of the modes this menu stands for; Column-3 HDMI hints live in detail only
  if (r.grey_note && !String(r.grey_note).includes("HDMI device")) more.push(el("span", { class: "weak", "data-grey": "" }, r.grey_note));
  // the record id beside the name, as Settings asks (the Main page's rows keep their tile's caption)
  const rowLabel = (!expert && typeof humanizeDisplayTitle === "function")
    ? humanizeDisplayTitle((r.depth === undefined && !r.col && r.flat_name) ? r.flat_name : r.name)
    : ((r.depth === undefined && !r.col && r.flat_name) ? r.flat_name : r.name);
  const name = el("div", { class: "name", "data-ctl": "name" }, rowLabel, expert && r.record_id && !r.caption ? `\u00a0\u00a0${r.record_id}` : null);
  // dimmed where the camera greys it in every mode the menu stands for (`dim`; an older answer: where it is greyed)
  const dim = "dim" in r ? r.dim : !!r.inactive;
  const row = el("div", { class: "row" + (r.changed ? " changed" : "") + (dim ? " inactive" : "") + (r.caption && r.caption === view.focus ? " focus" : ""),
    "data-caption": r.caption, "data-key": r.key, "data-depth": r.depth, style: r.depth ? { "--depth": String(r.depth) } : undefined },
  name, ctl, el("div", { class: "more" }, ...more),
  under.length ? el("div", { class: "under" }, ...under) : null);
  const lines = rowDetail(r);
  if (lines.length) {
    const box = el("div", { class: "detail" }, ...lines);
    const show = (on) => {
      row.classList.toggle("open", on);
      box.hidden = !on;
      name.setAttribute("aria-expanded", String(on));
      if (on) {
        const wrap = box.querySelector(".page-drill-wrap");
        if (wrap && wrap._loadInline) wrap._loadInline(false);
      }
    };
    name.classList.add("dt");
    name.title = "Click for more about this setting";
    pressable(name, () => {
      if (typeof isWebDetailActive === "function" && isWebDetailActive() && !r.col) {
        if (typeof selectWebDetailRow === "function") selectWebDetailRow(row, r);
        return;
      }
      const on = !xp.detail.has(r.key);
      if (on) xp.detail.add(r.key); else xp.detail.delete(r.key);
      show(on);
    });
    show(xp.detail.has(r.key));
    row._show = show;
    row.append(box);
  }
  if (!r.col) {
    const highlightRow = () => {
      if (typeof clearWebRowFocus === "function") clearWebRowFocus();
      row.classList.add("kbd-focus");
      if (typeof isWebDetailActive === "function" && isWebDetailActive() && typeof selectWebDetailRow === "function") {
        selectWebDetailRow(row, r);
      }
    };
    row.addEventListener("click", highlightRow);
    row.addEventListener("focusin", highlightRow);
  }
  // where it sits on the camera, as the window's hover says
  if (r.place) name.title = [r.place, name.title || null].filter(Boolean).join("\n");
  if (r.mymenu_on && !r.col) name.addEventListener("contextmenu", (e) => { e.preventDefault(); showMyMenu(r, e.clientX, e.clientY); });
  row._row = r;
  return row;
}

/** The links to the pages a row's options open on the camera (`pages`), as the window's option list has them: the
 *  chosen option's ("Open the PP1 page"), then the others, each opening its page's group where it is shown. */
function pageLinks(r) {
  const drill = (r.pages || []).filter((p) => p.drill);
  if (drill.length) {
    const saved = xp.inspectOpt.get(r.key);
    let inspected = drill.find((p) => p.option === saved) || drill.find((p) => p.option === r.label) || drill[0];
    const famTitle = inspected.family_title || drill[0].family_title;
    const tab = inspected.open_tab || view.tab;
    const group = inspected.open_group || inspected.group;

    const pillBtns = drill.map((p) => {
      const b = el("button", {
        class: "small page-pill" + (p.option === r.label ? " cur" : "") + (p.option === inspected.option ? " inspecting" : "") + (p.edited ? " edited" : ""),
        title: `Inspect ${p.option} parameters (${p.count} settings) below without changing the active selection`,
        onclick: () => {
          xp.inspectOpt.set(r.key, p.option);
          sel.value = p.option;
          syncPills(p.option);
          loadInline(p.option, false);
        },
      }, p.edited ? `${p.option} › (${p.edited})` : `${p.option} ›`);
      b._opt = p.option;
      return b;
    });
    const pillsEl = el("div", { class: "page-pills" }, ...pillBtns);
    const syncPills = (opt) => {
      for (const b of pillBtns) b.classList.toggle("inspecting", b._opt === opt);
      const chosen = drill.find((p) => p.option === opt);
      if (chosen) inspected = chosen;
    };

    const sel = el("select", {
      "aria-label": `${r.name} inspected parameters`,
      onchange: () => {
        xp.inspectOpt.set(r.key, sel.value);
        syncPills(sel.value);
        loadInline(sel.value, false);
      },
    }, ...drill.map((p) => el("option", { value: p.option }, p.edited ? `${p.option} (${p.edited} edited)` : p.option)));
    sel.value = inspected.option;

    const paramsBox = el("div", { class: "grid inline-params" });
    let loadedKey = null;
    let reqSeq = 0;
    const loadInline = async (opt, force = false) => {
      if (r.col) return;
      const key = `${state ? state.rev : 0}|${view.target}|${curMenu() || ""}|${r.key}|${opt}`;
      if (!force && loadedKey === key) return;
      const seq = ++reqSeq;
      let j = !force ? xp.inlineCache.get(key) : null;
      if (!j) {
        if (!paramsBox.childElementCount) {
          paramsBox.replaceChildren(el("div", { class: "small weak", style: { gridColumn: "1 / -1" } }, "Loading parameters…"));
        }
        try {
          j = await api("option_page", {
            target: view.target,
            tab,
            group,
            owner_key: r.key,
            owner_name: r.name,
            option: opt,
          });
        } catch {
          if (seq === reqSeq) paramsBox.replaceChildren();
          return;
        }
      }
      if (seq !== reqSeq || !j || !Array.isArray(j.rows)) return;
      xp.inlineCache.set(key, j);
      loadedKey = key;
      paramsBox.replaceChildren(
        ...groupRows({ name: j.group || group, rows: j.rows, layout: j.layout }, `inline:${tab}:${group}:${opt}`),
        ...(j.pp_actions ? [renderPpActionsBar(j.pp_actions, () => { xp.inlineCache.clear(); loadInline(opt, true); })] : []),
      );
      foldRows(paramsBox);
    };

    const inspectorEl = el("div", { class: "inline-inspector" },
      el("div", { class: "inline-inspector-head" },
        el("span", { class: "small weak" }, "Parameters:"),
        el("span", { class: "combo narrow" }, sel),
        el("button", {
          class: "small",
          title: "Expand all parameter sections below",
          onclick: () => {
            for (const h of paramsBox.querySelectorAll(".rowhead, .rowownfold")) {
              if (h.dataset.fold) xp.rowFolds.delete(h.dataset.fold);
              if (h._show) h._show();
            }
            foldRows(paramsBox);
          },
        }, "Expand all"),
        el("button", {
          class: "small",
          title: "Collapse all parameter sections below",
          onclick: () => {
            for (const h of paramsBox.querySelectorAll(".rowhead, .rowownfold")) {
              if (h.dataset.fold) xp.rowFolds.add(h.dataset.fold);
              if (h._show) h._show();
            }
            foldRows(paramsBox);
          },
        }, "Collapse all"),
        el("button", {
          class: "small",
          title: "Open all parameters in the center list with full help text",
          onclick: () => openSubOption(drill.find((p) => p.option === sel.value) || inspected),
        }, "Open in center pane"),
        famTitle ? el("button", {
          class: "small",
          title: `Compare all columns side by side in ${famTitle}`,
          onclick: () => openSubTable(tab, group, famTitle, r.key),
        }, "Compare all in table") : null),
      paramsBox);

    const grip = el("div", {
      class: "split-grip",
      role: "separator",
      "aria-orientation": "horizontal",
      tabindex: "0",
      "aria-label": "Resize options and parameters split",
      title: "Drag to resize; double-click to reset",
    });
    const setH = (next) => {
      const h = Math.max(36, Math.min(280, Math.round(next)));
      pillsEl.style.height = h + "px";
      pillsEl.classList.add("sized");
      store.set("drill_split", String(h));
    };
    const resetH = () => {
      pillsEl.style.height = "";
      pillsEl.classList.remove("sized");
      store.set("drill_split", "");
    };
    const savedH = Number(store.get("drill_split") || "");
    if (Number.isFinite(savedH) && savedH >= 36) setH(savedH);
    const curHeight = () => parseInt(pillsEl.style.height, 10)
      || (pillsEl.getBoundingClientRect ? Math.round(pillsEl.getBoundingClientRect().height) : 0)
      || pillsEl.offsetHeight || 80;
    grip.addEventListener("pointerdown", (e) => {
      e.preventDefault();
      e.stopPropagation();
      const startY = e.clientY;
      const startH = curHeight();
      grip.classList.add("drag");
      if (grip.setPointerCapture) grip.setPointerCapture(e.pointerId);
      const onMove = (ev) => setH(startH + (ev.clientY - startY));
      const onUp = () => { grip.classList.remove("drag"); grip.removeEventListener("pointermove", onMove); };
      grip.addEventListener("pointermove", onMove);
      grip.addEventListener("pointerup", onUp, { once: true });
      grip.addEventListener("pointercancel", onUp, { once: true });
    });
    grip.addEventListener("dblclick", resetH);
    grip.addEventListener("keydown", (e) => {
      if (e.key === "ArrowDown") { e.preventDefault(); setH(curHeight() + 16); }
      else if (e.key === "ArrowUp") { e.preventDefault(); setH(curHeight() - 16); }
    });

    const wrap = el("div", { class: "page-drill-wrap" }, pillsEl, grip, inspectorEl);
    wrap._loadInline = (force) => loadInline(sel.value, force);
    return wrap;
  }
  const link = (p, words) => el("a", { href: "#", "data-page": p.option, title: `The ${p.count} settings the camera lists on the page ${p.option} opens`,
    onclick: (e) => { e.preventDefault(); openSetting({ ...p, tab: p.open_tab }); } }, words);
  const now = r.pages.find((p) => p.option === r.label);
  const others = r.pages.filter((p) => p !== now);
  return el("div", { class: "small pages" }, now ? link(now, now.words) : null,
    others.length ? el("span", { class: "weak" }, now ? "  · Other pages: " : "Pages: ") : null,
    ...others.flatMap((p, i) => [i ? " · " : "", link(p, p.option)]));
}

function formatWbOffset(v, negCh, posCh, hi) {
  if (!v) return "0";
  const ch = v < 0 ? negCh : posCh;
  const mag = Math.abs(v);
  if (Math.abs(hi) >= 1000) {
    const whole = Math.floor(mag / 1000);
    const rem = mag % 1000;
    if (!rem) return `${ch}${whole}`;
    const frac = String(rem).padStart(3, "0").replace(/0+$/, "");
    return `${ch}${whole}.${frac}`;
  }
  return `${ch}${mag}`;
}

function wbFineTuneAxis(name) {
  const s = String(name || "");
  if (!/(wb fine-tune|white balance adjustment|white balance:)/i.test(s)) return null;
  if (s.includes("A-B")) return "A-B";
  if (s.includes("G-M")) return "G-M";
  return null;
}

function wbPadBounds(lo, hi, val) {
  if (lo === -14000 && hi === 14000 && Math.abs(val) <= 7000) return [-7000, 7000];
  return [lo, hi];
}

function isWbKelvinSub(s) {
  if (!s || s.kind !== "choice" || !Array.isArray(s.options) || s.options.length < 50) return false;
  const rx = /^\d{4}\s*K(?:\s+\[-?\d+\])?$/i;
  const first = String(s.options[0][1] || "").trim();
  const last = String(s.options[s.options.length - 1][1] || "").trim();
  return rx.test(first) && rx.test(last);
}

function drawWbFineTuneGrid(abSub, gmSub, option, kelvinSub = null) {
  const hasAb = !!abSub;
  const abVal = hasAb && typeof abSub.value === "number" ? abSub.value : 0;
  const gmVal = typeof gmSub.value === "number" ? gmSub.value : 0;
  const [abLo, abHi] = hasAb ? wbPadBounds(typeof abSub.lo === "number" ? abSub.lo : -7000, typeof abSub.hi === "number" ? abSub.hi : 7000, abVal) : [-7000, 7000];
  const abStep = hasAb ? Math.max(1, abSub.step || 500) : 500;
  const [gmLo, gmHi] = wbPadBounds(typeof gmSub.lo === "number" ? gmSub.lo : -7000, typeof gmSub.hi === "number" ? gmSub.hi : 7000, gmVal);
  const gmStep = Math.max(1, gmSub.step || 250);
  const editable = hasAb ? !!(abSub.editable && gmSub.editable) : !!gmSub.editable;
  const kelvinOpts = (kelvinSub && kelvinSub.kind === "choice" && Array.isArray(kelvinSub.options)) ? kelvinSub.options : null;
  const kelvinIdx = kelvinOpts ? kelvinOpts.findIndex(([v]) => v === kelvinSub.value) : -1;
  const kelvinLbl = kelvinOpts ? ((kelvinIdx >= 0 ? String(kelvinOpts[kelvinIdx][1] || "") : String(kelvinSub.label || "")).replace(/\s+\[-?\d+\]$/, "")) : "";
  const coordsText = (curAb, curGm) => {
    const base = hasAb
      ? `(${formatWbOffset(curAb, "B", "A", abHi)}, ${formatWbOffset(curGm, "M", "G", gmHi)})`
      : `(G-M: ${formatWbOffset(curGm, "M", "G", gmHi)}; A-B kept on camera)`;
    return kelvinLbl ? `${kelvinLbl} · ${base}` : base;
  };
  const badgeTxt = coordsText(abVal, gmVal);
  const coordsEl = el("span", { class: "wb-pad-coords" }, badgeTxt);
  const W = 180, H = 180;
  const canvas = el("canvas", {
    class: "wb-canvas" + (editable ? "" : " ro"),
    width: String(W),
    height: String(H),
    role: "img",
    "aria-label": `${option} White Balance Fine-Tune Grid ${badgeTxt}`,
  });
const _wbBgCache = new Map();

function getWbBgCanvas(W, H, hasAb) {
  const key = `${W}x${H}:${hasAb ? 1 : 0}`;
  const hit = _wbBgCache.get(key);
  if (hit) return hit;
  const off = el("canvas", { width: String(W), height: String(H) });
  const ctx = typeof off.getContext === "function" ? off.getContext("2d") : null;
  if (!ctx || typeof ctx.createImageData !== "function" || typeof ctx.putImageData !== "function") return null;
  paintWbBackground(ctx, W, H, hasAb);
  _wbBgCache.set(key, off);
  return off;
}

function paintWbBackground(ctx, W, H, hasAb) {
  if (typeof ctx.createImageData === "function") {
    const img = ctx.createImageData(W, H);
    const data = img.data;
    const C = [0xC4, 0xCC, 0xCC];
    const TL = [0x00, 0xBB, 0x44], TR = [0xCC, 0xBB, 0x00], BL = [0x22, 0x44, 0xBB], BR = [0xCC, 0x00, 0x88];
    for (let py = 0; py < H; py++) {
      const v = py / (H - 1), dv = v - 0.5;
      for (let px = 0; px < W; px++) {
        const u = px / (W - 1), du = u - 0.5;
        let wc, wA, wB, cA, cB;
        if (dv <= 0 && -dv >= Math.abs(du)) { wc = 1 + 2 * dv; wA = -dv - du; wB = -dv + du; cA = TL; cB = TR; }
        else if (du >= 0 && du >= Math.abs(dv)) { wc = 1 - 2 * du; wA = du - dv; wB = du + dv; cA = TR; cB = BR; }
        else if (dv >= 0 && dv >= Math.abs(du)) { wc = 1 - 2 * dv; wA = dv + du; wB = dv - du; cA = BR; cB = BL; }
        else { wc = 1 + 2 * du; wA = -du + dv; wB = -du - dv; cA = BL; cB = TL; }
        const off = (py * W + px) * 4;
        data[off] = Math.round(wc * C[0] + wA * cA[0] + wB * cB[0]);
        data[off + 1] = Math.round(wc * C[1] + wA * cA[1] + wB * cB[1]);
        data[off + 2] = Math.round(wc * C[2] + wA * cA[2] + wB * cB[2]);
        data[off + 3] = 255;
      }
    }
    ctx.putImageData(img, 0, 0);
  }
  ctx.strokeStyle = "rgba(0,0,0,0.18)";
  ctx.lineWidth = 1;
  for (let k = 1; k < 14; k++) {
    const p = (k / 14) * W;
    ctx.beginPath(); ctx.moveTo(p, 0); ctx.lineTo(p, H); ctx.stroke();
    ctx.beginPath(); ctx.moveTo(0, p); ctx.lineTo(W, p); ctx.stroke();
  }
  if (!hasAb) {
    ctx.strokeStyle = "rgba(255,255,255,0.5)";
    ctx.lineWidth = 3.2;
    ctx.beginPath(); ctx.moveTo(W / 2, 0); ctx.lineTo(W / 2, H); ctx.stroke();
  }
  ctx.strokeStyle = "rgba(20,20,20,0.55)";
  ctx.lineWidth = hasAb ? 1.2 : 1.8;
  ctx.beginPath(); ctx.moveTo(W / 2, 0); ctx.lineTo(W / 2, H); ctx.stroke();
  ctx.lineWidth = 1.2;
  ctx.beginPath(); ctx.moveTo(0, H / 2); ctx.lineTo(W, H / 2); ctx.stroke();
}

  let shownAb = null, shownGm = null;
  const paintPad = (curAb, curGm) => {
    if (curAb === shownAb && curGm === shownGm) return;
    shownAb = curAb;
    shownGm = curGm;
    coordsEl.textContent = coordsText(curAb, curGm);
    const ctx = typeof canvas.getContext === "function" ? canvas.getContext("2d") : null;
    if (!ctx) return;
    const bg = typeof ctx.drawImage === "function" ? getWbBgCanvas(W, H, hasAb) : null;
    if (bg) ctx.drawImage(bg, 0, 0);
    else paintWbBackground(ctx, W, H, hasAb);
    const nx = hasAb ? Math.max(0, Math.min(1, (curAb - abLo) / (abHi - abLo))) : 0.5;
    const ny = Math.max(0, Math.min(1, 1 - (curGm - gmLo) / (gmHi - gmLo)));
    const x = nx * W, y = ny * H;
    ctx.strokeStyle = "#ffffff";
    ctx.lineWidth = 2;
    ctx.beginPath(); ctx.moveTo(x - 7, y); ctx.lineTo(x + 7, y); ctx.stroke();
    ctx.beginPath(); ctx.moveTo(x, y - 7); ctx.lineTo(x, y + 7); ctx.stroke();
    ctx.fillStyle = "#dd5533";
    ctx.beginPath(); ctx.arc(x, y, 5, 0, Math.PI * 2); ctx.fill();
    ctx.strokeStyle = "#ffffff"; ctx.lineWidth = 1.5; ctx.stroke();
  };
  paintPad(abVal, gmVal);

  const commitPair = async (nextAb, nextGm) => {
    if (!editable) return;
    if (hasAb && nextAb !== abVal) await setSetting(abSub, { value: nextAb });
    if (nextGm !== gmVal) {
      await setSetting(gmSub, { value: nextGm });
      if (gmSub.mirror_gm_key && gmSub.mirror_gm_key !== gmSub.key) {
        await setSetting({ ...gmSub, key: gmSub.mirror_gm_key }, { value: nextGm });
      }
    }
  };
  const pickAt = (ev, dragRect) => {
    const rect = dragRect || canvas.getBoundingClientRect();
    if (!rect || !rect.width || !rect.height) return null;
    const nx = hasAb ? Math.max(0, Math.min(1, (ev.clientX - rect.left) / rect.width)) : 0.5;
    const ny = Math.max(0, Math.min(1, 1 - (ev.clientY - rect.top) / rect.height));
    const nextAb = hasAb ? snapToStep(Math.round(abLo + nx * (abHi - abLo)), abLo, abHi, abStep) : 0;
    const nextGm = snapToStep(Math.round(gmLo + ny * (gmHi - gmLo)), gmLo, gmHi, gmStep);
    return [nextAb, nextGm];
  };
  if (editable) {
    let dragging = false;
    let dragRect = null;
    let lastPick = null;
    let rafId = 0;
    const schedulePaint = () => {
      if (rafId) return;
      const run = () => {
        rafId = 0;
        if (lastPick) paintPad(lastPick[0], lastPick[1]);
      };
      if (typeof requestAnimationFrame === "function") rafId = requestAnimationFrame(run);
      else run();
    };
    canvas.addEventListener("pointerdown", (ev) => {
      dragging = true;
      dragRect = canvas.getBoundingClientRect();
      if (typeof canvas.setPointerCapture === "function") canvas.setPointerCapture(ev.pointerId);
      const pick = pickAt(ev, dragRect);
      if (pick) {
        lastPick = pick;
        paintPad(pick[0], pick[1]);
      }
    });
    canvas.addEventListener("pointermove", (ev) => {
      if (!dragging) return;
      const pick = pickAt(ev, dragRect);
      if (pick && (!lastPick || pick[0] !== lastPick[0] || pick[1] !== lastPick[1])) {
        lastPick = pick;
        schedulePaint();
      }
    });
    const finish = () => {
      if (!dragging) return;
      dragging = false;
      dragRect = null;
      if (rafId && typeof cancelAnimationFrame === "function") {
        cancelAnimationFrame(rafId);
        rafId = 0;
      }
      if (lastPick) {
        paintPad(lastPick[0], lastPick[1]);
        commitPair(lastPick[0], lastPick[1]);
      }
      lastPick = null;
    };
    canvas.addEventListener("pointerup", finish);
    canvas.addEventListener("pointercancel", finish);
  }
  const resetBtn = el("button", {
    class: "small",
    type: "button",
    disabled: !editable || ((hasAb ? abVal === 0 : true) && gmVal === 0),
    onclick: () => commitPair(0, 0),
  }, "Pos. Reset");
  let kelvinNode = null;
  if (kelvinOpts && kelvinOpts.length >= 2) {
    const kCan = !!kelvinSub.editable;
    const kSel = el("select", {
      disabled: !kCan,
      "aria-label": `${option} Color Temp.`,
      onchange: () => setSetting(kelvinSub, { value: Number(kSel.value) }),
    }, ...optionList(kelvinSub, kelvinOpts));
    kSel.value = String(kelvinSub.value);
    const kRange = el("input", {
      type: "range",
      class: "wb-kelvin-range",
      min: "0",
      max: String(kelvinOpts.length - 1),
      step: "1",
      value: String(Math.max(0, kelvinIdx)),
      disabled: !kCan,
      "aria-label": `${option} Color Temp. slider`,
      onchange: () => {
        const opt = kelvinOpts[Number(kRange.value)];
        if (opt && opt[0] !== kelvinSub.value) setSetting(kelvinSub, { value: opt[0] });
      },
    });
    const stepK = (d) => () => {
      const ni = kelvinIdx + d;
      if (ni >= 0 && ni < kelvinOpts.length) setSetting(kelvinSub, { value: kelvinOpts[ni][0] });
    };
    kelvinNode = el("div", { class: "wb-kelvin-box" },
      el("div", { class: "wb-kelvin-row" },
        el("span", { class: "wb-kelvin-lbl" }, "Color Temp."),
        el("button", { class: "small", type: "button", disabled: !kCan || kelvinIdx <= 0, "aria-label": `${option} Color Temp. down`, onclick: stepK(-1) }, "−"),
        el("span", { class: "combo narrow" + (kCan ? "" : " off") }, kSel),
        el("button", { class: "small", type: "button", disabled: !kCan || kelvinIdx < 0 || kelvinIdx >= kelvinOpts.length - 1, "aria-label": `${option} Color Temp. up`, onclick: stepK(1) }, "+")),
      kRange);
  }
  return el("div", { class: "wb-pad-box" },
    el("div", { class: "wb-pad-head" },
      el("div", { class: "wb-pad-title" }, `For ${option}: White Balance Fine-Tune Grid`),
      el("div", { class: "wb-pad-toolbar" }, coordsEl, resetBtn)),
    kelvinNode,
    el("div", { class: "wb-pad-grid" },
      el("span", {}), el("span", { class: "wb-axis wb-axis-g" }, "G"), el("span", {}),
      el("span", { class: "wb-axis wb-axis-b" }, "B"), canvas, el("span", { class: "wb-axis wb-axis-a" }, "A"),
      el("span", {}), el("span", { class: "wb-axis wb-axis-m" }, "M"), el("span", {})),
    !hasAb ? el("div", { class: "wb-pad-note" }, "For Custom WB 1–3, Live settings in a settings file store only the G–M shift (the A–B shift stays with the custom WB reading on the camera body; Memory slots store both axes). Base Kelvin (K) is captured optically via [Custom Setup] — choose C.Temp./Filter to dial a K value.") : null);
}

/** Trailing Copy and Reset rows at the bottom of a Picture Profile (PP*) parameter page. */
function renderPpActionsBar(pp, onDone) {
  const targets = Array.isArray(pp.targets) ? pp.targets : [];
  const sel = el("select", { "aria-label": `Copy ${pp.profile} destination` },
    ...targets.map((t) => el("option", { value: t }, t)));
  const copyBtn = el("button", {
    class: "small",
    type: "button",
    disabled: !pp.can_copy,
    title: pp.can_copy ? `Copy all parameters of ${pp.profile} into the chosen profile` : "View only: cannot copy parameters",
    onclick: async () => {
      if (!sel.value) return;
      try {
        await api("pp_copy", {
          target: view.target,
          tab: pp.tab,
          group: pp.group,
          owner_key: pp.owner_key,
          owner_name: pp.owner_name,
          profile: pp.profile,
          dst: sel.value,
        });
        xp.inlineCache.clear();
        if (onDone) onDone();
        refresh();
      } catch (e) {
        if (typeof toast === "function") toast(String(e.message || e));
      }
    },
  }, `Copy ${pp.profile} →`);
  const resetNode = pp.has_reset ? el("button", {
    class: "small",
    type: "button",
    disabled: !pp.can_reset,
    title: pp.at_default ? "Already at factory defaults" : `Reset all parameters of ${pp.profile} to factory defaults`,
    onclick: async () => {
      try {
        await api("pp_reset", {
          target: view.target,
          tab: pp.tab,
          group: pp.group,
          owner_key: pp.owner_key,
          owner_name: pp.owner_name,
          profile: pp.profile,
        });
        xp.inlineCache.clear();
        if (onDone) onDone();
        refresh();
      } catch (e) {
        if (typeof toast === "function") toast(String(e.message || e));
      }
    },
  }, `Reset ${pp.profile} to default`) : el("span", { class: "chip weak" }, "Camera only");
  return el("div", { class: "pp-actions-bar", style: { display: "flex", "flex-wrap": "wrap", gap: "8px 14px", "align-items": "center", "margin-top": "8px", "padding-top": "6px", "border-top": "1px solid var(--sep)" } },
    el("span", { class: "small" }, el("strong", {}, "Copy "), copyBtn, " ", targets.length ? el("span", { class: "combo narrow" }, sel) : null),
    el("span", { class: "small" }, el("strong", {}, "Reset "), resetNode));
}

/** Render Horizontal / Vertical (Grip Up) / Vertical (Grip Down) values side by side, editable when rows exist. */
function drawOrientationTable(orientations, switchVhNote, lookupFn, editable = true, switchesArea = true) {
  const cols = [
    ["Horizontal", "h", "h_key"],
    ["Vertical (Grip Up)", "up", "up_key"],
    ["Vertical (Grip Down)", "down", "down_key"],
  ];
  const unusedTip = "Stored in file, but unused on the camera until Switch V/H AF Area is set to AF Point + AF Area";
  const makeCell = (o, [colTitle, txtKey, rowKeyProp], ci) => {
    const dimVert = ci >= 1 && !switchesArea;
    const rowKey = o[rowKeyProp];
    const target = editable && rowKey && lookupFn ? lookupFn(rowKey) : null;
    if (target && target.kind === "choice" && Array.isArray(target.options) && target.options.length >= 2) {
      const off = !target.editable || dimVert;
      const sel = el("select", {
        disabled: off,
        title: dimVert ? unusedTip : undefined,
        "aria-label": `${o.name} ${colTitle}`,
        "data-key": target.key,
        onchange: () => {
          const nextV = Number(sel.value);
          setSetting(target, { value: nextV });
          if (ci === 0 && !switchesArea && lookupFn) {
            for (const vk of ["up_key", "down_key"]) {
              const vt = o[vk] && lookupFn(o[vk]);
              if (vt && vt.editable && vt.value !== nextV) setSetting(vt, { value: nextV });
            }
          }
        },
      }, ...optionList(target, target.options));
      sel.value = String(target.value);
      return el("td", { class: target.changed ? "now" : (dimVert ? "weak" : undefined) },
        el("span", { class: "combo narrow" + (off ? " off" : "") }, sel));
    }
    return el("td", { class: dimVert ? "weak" : undefined, title: dimVert ? unusedTip : undefined }, o[txtKey] || "—");
  };
  const canSync = editable && lookupFn && orientations.some((o) => {
    const h = o.h_key && lookupFn(o.h_key);
    return h && ["up_key", "down_key"].some((vk) => {
      const vt = o[vk] && lookupFn(o[vk]);
      return vt && vt.editable && vt.value !== h.value;
    });
  });
  const syncBtn = (editable && lookupFn) ? el("button", {
    class: "small",
    type: "button",
    disabled: !canSync,
    title: canSync ? "Copy each row's Horizontal value into Vertical (Grip Up) and Vertical (Grip Down)" : "Grip Up and Grip Down already match Horizontal",
    onclick: () => {
      for (const o of orientations) {
        const h = o.h_key && lookupFn(o.h_key);
        if (!h) continue;
        for (const vk of ["up_key", "down_key"]) {
          const vt = o[vk] && lookupFn(o[vk]);
          if (vt && vt.editable && vt.value !== h.value) setSetting(vt, { value: h.value });
        }
      }
    },
  }, "Copy Horizontal to Grip Up & Down") : null;
  const tbl = el("table", { class: "egrid af-orient-table" },
    el("thead", {}, el("tr", {}, ...["Setting", "Horizontal", "Vertical (Grip Up)", "Vertical (Grip Down)"].map((h, hi) =>
      el("th", { class: (hi >= 2 && !switchesArea) ? "weak" : undefined, title: (hi >= 2 && !switchesArea) ? unusedTip : undefined }, h)))),
    el("tbody", {}, ...orientations.map((o) => el("tr", {},
      el("td", { class: o.current ? "strong" : undefined }, o.name),
      ...cols.map((c, ci) => makeCell(o, c, ci))))));
  return el("div", { class: "af-orient-wrap" },
    switchVhNote ? el("div", { class: "small weak" }, switchVhNote) : null,
    syncBtn ? el("div", { style: { "margin": "4px 0" } }, syncBtn) : null,
    el("div", { class: "scrollx" }, tbl));
}

/** Shorten comma-separated camera mode strings (`still image, movie, S&Q` -> `Stills, Movie, S&Q`). */
function humanizeModesChip(modes) {
  return String(modes || "")
    .split(",")
    .map((p) => {
      const t = p.trim();
      if (t === "still image" || t === "still images" || t === "stills") return "Stills";
      if (t === "movie" || t === "movies") return "Movie";
      return t;
    })
    .filter(Boolean)
    .join(", ");
}

function webMemoryStorageChip(r) {
  if (r.stored === "sets") {
    const label = (state && Array.isArray(state.dial) && state.dial.length)
      ? (state.dial.length === 1 ? `M${state.dial[0]}` : `M${state.dial[0]}–${state.dial[state.dial.length - 1]}`)
      : "In memories";
    return el("span", { class: "weak", title: "Registering a memory (Camera Set. Memory) copies this setting into it. The Memories page shows them side by side." }, label);
  }
  if (r.stored === "live") {
    return el("span", { class: "weak", title: (state && state.row_hovers && state.row_hovers.live) || "The memories don't keep it" }, "Live only");
  }
  return null;
}

/** Leading description/guide/metadata lines shown above the value bar and selectable options (deduplicated). */
function rowLeadDetail(r) {
  const h = state.row_hovers || {};
  const expert = !!(state.prefs && state.prefs.expert);
  const tech = expOpt(state.prefs, "expert_tech_details");
  const out = [];
  // in a camera's menu a row is titled as the camera draws it there: the setting's full name heads its details
  if (r.full_name) out.push(el("div", { class: "strong", title: "The setting's full name" }, r.full_name));
  // a search's hit in a camera's menu: where it is, and a way there (that menu shown, its tab and group open)
  if (r.open && r.open.where && !r.col) {
    out.push(el("div", { class: "small" }, el("a", { href: "#", "data-open": "", title: "Show the camera menu that has this setting, with the setting open",
      onclick: (e) => { e.preventDefault(); openSetting(r.open); } }, `Open in ${r.open.where}`)));
  }
  const hasCamHelp = !!(r.help_from_file && r.help);
  // Layer 1: Camera's own In-Camera Guide text (from local private/help/), always first and untouched.
  if (hasCamHelp) out.push(el("div", { class: "help cam-help", title: h.help }, r.help));
  // Layer 2: Deduplicated AI-assisted Photographer guide controlled by sticky Brief / Detailed / Off tabs.
  const hMode = typeof aiHelpMode === "function" ? aiHelpMode() : "brief";
  const aiBrief = r.ai_brief || (!r.help_from_file ? r.help : "") || "";
  if (hMode !== "off" && (hasCamHelp ? (r.affects || (hMode === "detailed" && r.guide)) : (aiBrief || r.guide || r.affects))) {
    const metaNodes = [];
    if (hasCamHelp || r.affects || (hMode === "detailed" && r.guide)) {
      metaNodes.push(el("span", { class: "ai-guide-tag", title: "Camset's AI-assisted photography guide (separate from the camera's own guide)" }, "Photographer guide (AI)"));
    }
    if (r.affects) metaNodes.push(el("span", { class: "affects-badge" }, `Affects: ${r.affects}`));
    const lead = hasCamHelp ? "" : (aiBrief || r.guide || "");
    const tipNode = (hMode === "detailed" && r.guide && (hasCamHelp || aiBrief))
      ? el("div", { class: "ai-guide-tip", title: "Extended photographer tip (Camset AI-assisted guide)" }, r.guide)
      : null;
    out.push(el("div", { class: "ai-guide", title: h.help_own },
      metaNodes.length ? el("div", { class: "ai-guide-meta" }, ...metaNodes) : null,
      lead ? el("div", { class: "help", title: h.help_own }, lead) : null,
      tipNode));
  }
  // a setting this camera's menu does not have, said in plain words where the proof badge does not say it
  if (r.not_on_camera && !(expert && state.prefs.show_proof)) out.push(el("div", { class: "small weak" }, "Not on this camera's menu"));
  const meta = [];
  if (r.modes) meta.push(el("span", { class: "modes", title: h.modes }, `Applies in: ${r.modes}`));
  // where the camera greys it whatever the file holds (`grey_in`)
  if (r.grey_in) meta.push(el("span", { class: "modes", "data-grey-in": "" }, r.grey_in));
  if (r.stored === "sets") meta.push(el("span", { class: "weak", title: "Registering a memory (Camera Set. Memory) copies this setting into it. The Memories page shows them side by side." }, "Kept in the memories too"));
  if (r.stored === "live" && tech) meta.push(el("span", { class: "weak", title: h.live }, "Live settings only"));
  if (r.record && tech) meta.push(el("span", { class: "weak", title: h.record }, r.record));
  if (meta.length) out.push(el("div", { class: "meta" }, ...meta));
  if (r.camera_wide) out.push(el("div", { class: "weak wide-note" }, "Camera-wide setting: applies across Still, Movie, and S&Q modes."));
  return out;
}

/** Trailing companion/footer lines shown below the selectable options. */
function rowTailDetail(r) {
  const h = state.row_hovers || {};
  const tech = expOpt(state.prefs, "expert_tech_details");
  const recPages = expOpt(state.prefs, "expert_record_pages");
  const out = [];
  // as under the window's option list: the options with a choice of their own (named in Expert mode), and the choice
  // of the one chosen now, changed as on its own row
  if (r.subs) {
    const box = el("div", { class: "subs" },
      tech ? el("div", { class: "weak" }, `These options have a choice of their own on the camera: ${r.subs.options.join(", ")}`) : null);
    // every choice of the option chosen now, in the definition's order, and any other edited or opened from elsewhere
    const flat = !!(state.prefs && state.prefs.flat_list);
    const visSubs = (r.subs.rows || []).filter((x) => x.option === r.subs.now || x.changed || x.key === xp.subFocus);
    const drawnPads = new Set();
    const pairedOpts = new Set();
    for (const abSub of visSubs) {
      if (wbFineTuneAxis(abSub.name) !== "A-B") continue;
      const gmName = String(abSub.name).replace("A-B", "G-M");
      const gmSub = visSubs.find((g) => g.option === abSub.option && g.name === gmName)
        || visSubs.find((g) => g.option === abSub.option && wbFineTuneAxis(g.name) === "G-M");
      if (!gmSub) continue;
      const pid = `${abSub.option}::${abSub.name}`;
      if (drawnPads.has(pid)) continue;
      drawnPads.add(pid);
      pairedOpts.add(abSub.option);
      const kelvinSub = visSubs.find((k) => k.option === abSub.option && isWbKelvinSub(k)) || null;
      box.append(drawWbFineTuneGrid(abSub, gmSub, abSub.option, kelvinSub));
    }
    for (const gmSub of visSubs) {
      if (wbFineTuneAxis(gmSub.name) !== "G-M") continue;
      if (pairedOpts.has(gmSub.option)) continue;
      pairedOpts.add(gmSub.option);
      const kelvinSub = visSubs.find((k) => k.option === gmSub.option && isWbKelvinSub(k)) || null;
      box.append(drawWbFineTuneGrid(null, gmSub, gmSub.option, kelvinSub));
    }
    for (const s of visSubs) {
      const isActiveOpt = s.option === r.subs.now;
      const title = !isActiveOpt ? `The camera shows this choice beside ${s.option} when ${s.option} is chosen; it is shown here as it is edited or was opened.`
        : flat ? "The choice the camera shows beside this option. It is also a row of its own in this group." : "The choice the camera shows beside this option (Right opens it on the camera).";
      const subRow = r.col ? { ...s, col: r.col } : s;
      const one = el("div", { class: "grid subchoice" + (!isActiveOpt ? " off" : "") + (s.key === xp.subFocus ? " focus" : "") },
        drawRow(!isActiveOpt ? { ...subRow, editable: false } : subRow));
      const subName = String(s.name || "");
      const optPfx = `${s.option}:`;
      const cleanSub = subName.startsWith(optPfx) ? (subName.slice(optPfx.length).trim() || subName) : subName;
      box.append(el("div", { class: "strong", title }, `For ${s.option}: ${cleanSub}`), one);
    }
    out.push(box);
  }
  if (Array.isArray(r.preset_slots) && r.preset_slots.length) {
    const tbl = el("table", { class: "egrid preset-tbl" },
      el("thead", {}, el("tr", {}, ...["Slot", "Status", "Lens", "Serial", "Focal length", "Focus pos.", "Zoom pos."].map((h) => el("th", {}, h)))),
      el("tbody", {}, ...r.preset_slots.map((sl) => el("tr", {},
        el("td", {}, el("strong", {}, `Preset ${sl.slot}`)),
        el("td", {}, sl.status),
        el("td", {}, sl.lens),
        el("td", {}, sl.serial),
        el("td", {}, sl.focal_length),
        el("td", {}, sl.focus_pos),
        el("td", {}, sl.zoom_pos)))));
    out.push(el("div", { class: "scrollx" }, tbl));
  }
  if (Array.isArray(r.orientations) && r.orientations.length) {
    const hasCur = r.orientations.some((o) => o.current);
    const vhOff = /^switch v\/h af area/i.test(r.name || "") && /^off\b/i.test(String(r.label || "").replace(/\s+\[-?\d+\]$/, "").trim());
    const switchesArea = r.switch_vh_switches_area !== false && !vhOff;
    out.push(el("details", { class: "af-orient", open: hasCur },
      el("summary", { class: "strong" }, "Saved values by camera orientation"),
      drawOrientationTable(r.orientations, r.switch_vh_note, (k) => knownRowsByKey.get(k), !r.col, switchesArea)));
  }
  if (Array.isArray(r.hold_companions) && r.hold_companions.length) {
    const pName = String(r.full_name || r.name || "").replace(/: registered$/, "");
    const title = pName === "ISO" ? "ISO AUTO range saved per Custom Hold"
      : pName === "Metering Mode" ? "Spot Metering size saved per Custom Hold"
      : pName === "Drive Mode" ? "Bracket settings saved per Custom Hold"
      : "Exposure step saved per Custom Hold";
    const subNote = pName === "ISO" ? "Used when a Custom Hold's ISO is set to AUTO."
      : pName === "Metering Mode" ? "Used when a Custom Hold's Metering Mode is set to Spot."
      : pName === "Drive Mode" ? "Used when a Custom Hold's Drive Mode is set to a Bracket mode."
      : "Stored with each Custom Hold registration.";
    const regOff = r.kind === "choice" && Array.isArray(r.options) && r.options.length === 2
      && /^(not registered|unchecked|invalid|not ticked|off)$/i.test(String(r.label || "").replace(/\s+\[-?\d+\]$/, "").trim());
    out.push(el("div", { class: "subs hold-comp-detail" },
      el("div", { class: "strong" }, title),
      el("div", { class: "small weak" }, subNote),
      el("div", { class: "grid" }, ...r.hold_companions.map((c) => {
        const cr = r.col ? { ...c, col: r.col } : c;
        return drawRow(regOff ? { ...cr, editable: false } : cr);
      }))));
  }
  // the pages its options open (Picture Profile's PP1…): the chosen option's link first, the others after it
  if (r.pages && !r.col) out.push(pageLinks(r));
  // a sub-choice listed by a search: as on the camera it is beside its row's option, which this opens
  if (r.beside && !r.col) {
    out.push(el("div", { class: "small" }, el("a", { href: "#", title: `As on the camera it is beside ${r.beside.option} of ${r.beside.name}`,
      onclick: (e) => { e.preventDefault(); openSetting({ ...r.beside, key: r.key }); } }, `Open beside ${r.beside.name} > ${r.beside.option}`)));
  }
  // the mapping team's note, and the records and what is written with them: Expert tech details only
  if (tech && r.note) out.push(el("div", { class: "note" }, r.note));
  if (r.unnamed) out.push(el("div", { class: "note" }, r.unnamed));
  // the values its menus never offer, and a factory value the camera writes itself, in the window's words (not_offered_lines)
  for (const n of r.not_offered || []) out.push(el("div", { class: "note", title: n.title || undefined }, n.text));
  if (r.display_rule) out.push(el("div", { class: "weak" }, `Shown differently on the camera: ${r.display_rule}`));
  // the values the gate holds back, in the window's words (hidden_words), as its detail panel says them
  if (r.hidden_words && tech) out.push(el("div", { class: "weak" }, r.hidden_words));
  if (r.dial_control) {
    if (r.dial_control.locked) {
      out.push(el("div", { class: "small weak", "data-dial-control": "" }, "Controlled by the camera's physical Mode Dial (the camera applies the hardware dial position when a settings file is loaded)."));
      if (r.dial_control.setup_link) {
        const now = r.dial_control.now || "Set with Dial";
        out.push(el("div", { class: "small" }, `Software override: Shooting Mode Dial is currently '${now}'. Switch it to 'Set with Menu' to choose P / A / S / M in software.`));
        out.push(el("div", { class: "d-actions" }, el("button", {
          type: "button",
          class: "small",
          onclick: () => openSetting(r.dial_control.setup_link),
        }, "Open Shooting Mode Dial in Setup ›")));
      }
    } else {
      out.push(el("div", { class: "small weak", "data-dial-control": "" }, "Shooting Mode Dial is set to 'Set with Menu' — P / A / S / M is controlled in software."));
      if (r.dial_control.setup_link) {
        out.push(el("div", { class: "d-actions" }, el("button", {
          type: "button",
          class: "small",
          onclick: () => openSetting(r.dial_control.setup_link),
        }, "Shooting Mode Dial in Setup ›")));
      }
    }
  } else if (r.kind === "fixed") out.push(el("div", { class: "weak" }, "Only one value is known for this setting, so it cannot be changed here."));
  if (r.compare_text !== undefined) out.push(el("div", {}, el("span", { class: "weak" }, "Compare file: "), el("span", { class: "cmpval" }, r.compare_text)));
  if ((tech && r.records) || (recPages && !r.col && r.record_hex)) {
    out.push(el("div", { class: "meta" },
      tech && r.records ? el("span", { class: "weak" }, r.records) : null,
      recPages && !r.col && r.record_hex ? el("button", { class: "small", title: h.record_map, onclick: () => showInMap(r.record_hex) }, "Show in record map") : null));
  }
  if (r.mymenu_on && !r.col) out.push(el("div", { class: "meta" }, ...myMenuItems(r)));
  return out;
}

/** The detail panel's lines the row does not show already. */
function rowDetail(r) {
  return [...rowLeadDetail(r), ...rowTailDetail(r)];
}

/** Build the collapsible `▾ Guide: Brief | Detailed | Off` strip for the right `#detail` pane, synced with `#grid-head`. */
function makeDetailGuideTabs() {
  const mode = typeof aiHelpMode === "function" ? aiHelpMode() : "brief";
  const specs = [
    ["brief", "Brief", "Show concise 1-sentence AI summaries (camera help stays on top)"],
    ["detailed", "Detailed", "Show summary plus extended photographer tips"],
    ["off", "Off", "Hide AI photographer guide (keeps real camera help)"],
  ];
  return el("span", { class: "help-tabs", role: "tablist", "aria-label": "Photographer guide" },
    el("button", {
      type: "button",
      class: "help-fold",
      tabindex: "-1",
      "aria-expanded": String(mode !== "off"),
      title: "Collapse or expand Camset's AI-assisted Photographer guide",
      onclick: () => { if (typeof toggleAiHelpFold === "function") toggleAiHelpFold(); },
    }, mode === "off" ? "▸ Guide:" : "▾ Guide:"),
    ...specs.map(([id, lab, tip]) => el("button", {
      type: "button",
      role: "tab",
      tabindex: "-1",
      class: "help-tab" + (mode === id ? " on" : ""),
      "data-hmode": id,
      "data-ctl": `guide-${id}`,
      "aria-selected": String(mode === id),
      title: tip,
      onclick: () => { if (typeof setAiHelpMode === "function") setAiHelpMode(id); },
    }, lab)));
}

function humanizeDisplayTitle(name) {
  let s = String(name || "");
  if (s === "Exposure mode stored in the memory (P/A/S/M), the value the camera recalls") {
    return "Memory Recall Exposure Mode (P/A/S/M)";
  }
  if (s === "Exposure mode last registered to a memory slot (P/A/S/M)") {
    return "Last Registered Exposure Mode (P/A/S/M)";
  }
  if (s === "Finder Frame Rate (memory sets)") {
    return "Finder Frame Rate (Memory Recall)";
  }
  if (s.startsWith("IS Valid Copy Target Image Rating ")) {
    s = "Copy: Target Img (Rating) " + s.slice("IS Valid Copy Target Image Rating ".length);
  }
  if (s.startsWith("Focus Area remembered (")) {
    const rest = s.slice("Focus Area remembered (".length);
    if (rest) return "Focus Area (" + rest[0].toUpperCase() + rest.slice(1);
  }
  if (s.startsWith("Custom area remembered (")) {
    const rest = s.slice("Custom area remembered (".length);
    if (rest) return "Registered AF Area (" + rest[0].toUpperCase() + rest.slice(1);
  }
  if (s.endsWith(" (one slot)")) return s.slice(0, -11) + " (Single / Simult.)";
  if (s.endsWith(" (one slot, copy)")) return s.slice(0, -17) + " (Single / Simult.)";
  if (s.startsWith("Playback Filter Condition: ") && s.endsWith(" (box)")) {
    return s.slice(0, -6);
  }
  if (s.includes(" (vertical, orientation 1)")) {
    s = s.replaceAll(" (vertical, orientation 1)", " (vertical, grip up)");
  }
  if (s.includes(" (vertical, orientation 2)")) {
    s = s.replaceAll(" (vertical, orientation 2)", " (vertical, grip down)");
  }
  s = s.replaceAll("; grid index)", ")").replaceAll(", grid index)", ")").replaceAll(" (grid index)", "");
  if (s.endsWith(", copy)")) s = s.slice(0, -7) + ")";
  if (s.endsWith(" (copy)")) s = s.slice(0, -7);
  return s;
}

/** Render the right `#detail` inspector pane for setting `r` (4-pane / 3-pane desktop parity with Desktop Editor). */
function drawDetailPane(r) {
  const pane = $("detail");
  if (!pane) return;
  const inDet = !!(document.activeElement && pane.contains(document.activeElement));
  const mark = inDet && typeof focusMark === "function" ? focusMark(pane) : null;
  lastCustomDetailPanelMeta = null;
  closeInlineDetailPicker(false);
  if (!r) {
    pane.replaceChildren(
      el("div", { class: "d-pinned-head" },
        el("div", { class: "d-crumb" }, el("span", {}, "Setting details"), makeDetailGuideTabs())),
      el("div", { class: "d-scroll-body" },
        el("div", { class: "d-empty" }, "Select a setting row on the left to inspect its options, camera help, and notes.")));
    return;
  }
  const set = (body) => setSetting(r, body);
  const expert = !!(state && state.prefs && state.prefs.expert);
  const tech = expOpt(state && state.prefs, "expert_tech_details");
  const h = (state && state.row_hovers) || {};
  const hMode = typeof aiHelpMode === "function" ? aiHelpMode() : "brief";
  const crumbParts = [];
  if (view.page === "tab" && view.tab) crumbParts.push(view.tab);
  if (view.page === "tab" && view.group) crumbParts.push(view.group);
  else if (r.place) crumbParts.push(r.place);
  const crumbEl = el("div", { class: "d-crumb" },
    el("span", {}, crumbParts.join(" › ") || "Setting"),
    makeDetailGuideTabs());
  const headEl = el("div", { class: "d-head" },
    el("h2", { class: "d-title" }, humanizeDisplayTitle(r.full_name || r.name)),
    expert && r.record_id ? el("span", { class: "d-rec" }, r.record_id) : null);

  // Single compact inline metadata chip row (deduplicates Affects, Applies in, and memory storage)
  const metaChipNodes = [];
  if (hMode !== "off" && r.affects) {
    metaChipNodes.push(el("span", { class: "affects-badge" }, `Affects: ${r.affects}`));
  }
  const modesChip = humanizeModesChip(r.modes);
  if (modesChip && modesChip.toLowerCase() !== String(r.affects || "").trim().toLowerCase()) {
    metaChipNodes.push(el("span", { class: "modes", title: h.modes }, modesChip));
  }
  if (r.grey_in) metaChipNodes.push(el("span", { class: "modes", "data-grey-in": "" }, r.grey_in));
  const memChip = webMemoryStorageChip(r);
  if (memChip) metaChipNodes.push(memChip);
  if (r.record && tech) metaChipNodes.push(el("span", { class: "weak", title: h.record }, r.record));
  if (r.not_on_camera && !(expert && state.prefs.show_proof)) metaChipNodes.push(el("span", { class: "weak" }, "Not on this camera's menu"));

  // Deduplicated summary + optional Detailed tip
  const hasCamHelp = !!(r.help_from_file && r.help);
  const aiBrief = r.ai_brief || (!r.help_from_file ? r.help : "") || "";
  const guideKids = [];
  if (hasCamHelp) {
    guideKids.push(el("div", { class: "d-guide-text cam-help", title: h.help }, r.help));
    if (hMode === "detailed" && r.guide) {
      guideKids.push(el("div", { class: "d-guide-tip ai-guide", title: "Extended photographer tip (Camset AI-assisted guide)" }, r.guide));
    }
  } else if (hMode !== "off") {
    const lead = aiBrief || r.guide || "";
    if (lead) guideKids.push(el("div", { class: "d-guide-text ai-guide", title: h.help_own }, lead));
    if (hMode === "detailed" && r.guide && aiBrief) {
      guideKids.push(el("div", { class: "d-guide-tip ai-guide", title: "Extended photographer tip (Camset AI-assisted guide)" }, r.guide));
    }
  }

  const hasInteractiveCtl = (r.kind === "choice" && Array.isArray(r.options) && r.options.length > 0)
    || r.kind === "range"
    || r.kind === "text"
    || (r.kind === "slots" && Array.isArray(r.slots) && r.slots.length > 0);
  const headKids = [crumbEl, headEl];
  if (r.iq_role_note) headKids.push(el("div", { class: "small weak", "data-iq-role": "" }, r.iq_role_note));
  if (metaChipNodes.length) headKids.push(el("div", { class: "d-meta-chips" }, ...metaChipNodes));
  headKids.push(...guideKids);
  if (r.open && r.open.where && !r.col) {
    headKids.push(el("div", { class: "small" }, el("a", { href: "#", "data-open": "", title: "Show the camera menu that has this setting, with the setting open",
      onclick: (e) => { e.preventDefault(); openSetting(r.open); } }, `Open in ${r.open.where}`)));
  }
  if (!hasInteractiveCtl || r.changed || r.put_back) {
    headKids.push(el("div", { class: hasInteractiveCtl ? "d-orig-bar" : "d-cur" },
      !hasInteractiveCtl ? el("span", { class: "small weak" }, "Current:") : null,
      !hasInteractiveCtl ? el("span", { class: "d-cur-val" + (r.changed ? " changed" : "") }, r.label || "—") : null,
      r.wb_ctemp_summary && !hasInteractiveCtl ? el("span", { class: "small weak wb-ctemp-pill" }, `(${r.wb_ctemp_summary})`) : null,
      r.changed ? el("span", { class: "small weak" }, `Original: ${r.original || "(empty)"}`) : null,
      r.changed ? el("button", { class: "small", type: "button", "data-ctl": "detail-revert", onclick: () => act("revert", { target: rowTarget(r), key: r.key }) }, "Revert") : null,
      r.put_back ? el("button", { class: "small", type: "button", "data-ctl": "detail-put-back", "data-put-back": "", title: r.put_back_why || undefined, onclick: () => act("restore", { target: rowTarget(r), key: r.key }) }, r.put_back) : null));
  }
  const pinnedHead = el("div", { class: "d-pinned-head" }, ...headKids);
  const kids = [];

  // Warnings, locked notice, copy/share bar, inactive/activate banner above selectable options
  if (r.warn) kids.push(el("div", { class: "warn" }, plain("⚠ " + r.warn)));
  if (r.locked) {
    kids.push(el("div", { class: "note", "data-locked": "", title: r.locked_why || undefined }, plain(r.locked)));
    if (!r.editable && typeof state !== "undefined" && state && state.file && state.file.editable
      && !state.file.edit_draft && !String(r.locked).includes("does not name")) {
      kids.push(el("div", { class: "d-actions" }, el("button", {
        class: "small",
        type: "button",
        title: "Allow editing settings not yet verified on a camera body (Save and Write to camera still flag unchecked values)",
        onclick: () => act("unlock_unproved", { on: true }),
      }, "Unlock unverified settings")));
    }
  }
  if (r.copy_note || r.copy_badge || r.share_switch) {
    const copyKids = [];
    const collapsibleNote = !!(r.copy_badge && r.copy_badge.kind !== "out_of_step" && r.copy_note);
    let infoOpen = false;
    const fullNote = r.copy_note
      ? el("div", {
          class: "note" + (collapsibleNote ? " copy-full" : "") + (r.copy_badge && r.copy_badge.kind === "out_of_step" ? " warn" : ""),
          "data-copy-note": "",
          hidden: collapsibleNote,
          title: r.copy_note_why || undefined,
        }, plain(r.copy_note))
      : null;
    if (r.copy_badge) {
      copyKids.push(el("span", { class: "copy-chip", title: r.copy_note || undefined }, plain(r.copy_badge.short)));
    }
    if (collapsibleNote) {
      const infoBtn = el("button", {
        type: "button",
        class: "small copy-info-btn",
        "aria-expanded": "false",
        title: `${r.copy_note}\n\nClick to show/hide full details`,
        onclick: () => {
          infoOpen = !infoOpen;
          fullNote.hidden = !infoOpen;
          infoBtn.textContent = infoOpen ? "Hide" : "?";
          infoBtn.setAttribute("aria-expanded", String(infoOpen));
        },
      }, "?");
      copyKids.push(infoBtn);
    }
    if (r.share_switch) {
      const sw = r.share_switch;
      const box = el("input", {
        type: "checkbox",
        checked: !!sw.separate,
        disabled: !sw.editable,
        onchange: () => act("set", { target: rowTarget(r), key: sw.key, value: box.checked ? sw.separate_val : sw.shared_val }, null, {
          undo: () => { box.checked = !!sw.separate; },
        }),
      });
      copyKids.push(el("label", {
        class: "check share-toggle",
        title: sw.editable ? `${sw.name}: ${sw.now_label} (click to set ${sw.next_label})` : `${sw.name}: view only outside Expert mode`,
      }, box, " Separate per mode"));
    }
    if (copyKids.length) kids.push(el("div", { class: "copy-bar" }, ...copyKids));
    if (fullNote) kids.push(fullNote);
  }
  for (const inact of [r.inactive, ...(r.inactive_extra || [])].filter(Boolean)) {
    kids.push(el("div", { class: "weak d-sec" }, inact.text, " ",
      inact.unlock ? offButton({ class: "small" }, inact.unlock, () => act("activate", {
        target: rowTarget(r), key: r.key,
        ...(inact.menu ? { menu: inact.menu } : {}),
        ...(typeof inact.clause === "number" ? { clause: inact.clause } : {}),
      }), inact.unlock_why) : null,
      inact.muted ? el("span", { class: "small", "data-muted": "" }, " " + inact.muted) : null,
      inact.cable ? el("span", { class: "small" }, " " + inact.cable) : null));
  }
  if (r.grey_note) kids.push(el("div", { class: "small weak", "data-grey": "" }, r.grey_note));

  // Primary interactive control (scrollable option list for choices, +/- + gauge for range, input for text, slots)
  if (r.kind === "choice" && Array.isArray(r.options) && r.options.length) {
    const browseBtn = (Array.isArray(r.categories) && r.categories.length >= 2) ? el("button", {
      class: "small fp-browse-btn",
      type: "button",
      title: "Browse options by camera category",
      onclick: (ev) => openFuncPicker(r, ev.currentTarget),
    }, "Browse by category…") : null;
    const tAt = treeAt(r);
    if (tAt >= 0) {
      const flat = new Map(r.options.map((o) => [o[0], o]));
      const list = el("ul", { class: "dopts", role: "listbox", "aria-label": `${r.name} options` },
        ...r.tree.map((node, ni) => {
          const isOn = ni === tAt;
          const pickVal = treePick(node, r.value);
          const optRow = node.options ? null : flat.get(node.value);
          const seen = optRow ? optRow[2] : undefined;
          const help = optRow ? optRow[3] : undefined;
          const unseen = !node.options && seen === false && !isOn;
          const refused = !node.options && !!r.refused && r.refused.includes(node.value);
          const grey = !node.options && r.option_grey && r.option_grey[String(node.value)];
          const page = (r.pages || []).find((p) => p.option === node.label);
          const tag = refused ? "refused" : grey ? "greyed" : unseen ? "not checked" : page ? "›" : null;
          const tip = [help, grey ? grey.text : null, refused ? r.refused_why : null, page ? `Opens a page of ${page.count} settings on the camera.` : null].filter(Boolean).join("\n\n") || undefined;
          const btn = el("button", {
            type: "button",
            class: "dopt" + (isOn ? " on" : "") + (unseen ? " unseen" : "") + (grey || refused ? " greyed" : ""),
            role: "option",
            "aria-selected": String(isOn),
            "data-val": String(pickVal),
            "data-ctl": `dopt:${String(pickVal)}`,
            disabled: !r.editable,
            title: tip,
            onclick: () => { if (r.editable && !isOn) set({ value: pickVal }); },
          },
            el("span", { class: "ddot", "aria-hidden": "true" }, isOn ? "●" : ""),
            el("span", { class: "dlab" }, node.label),
            tag ? el("span", { class: "dtag" }, tag) : null);
          let subBox = null;
          if (node.options) {
            const subSel = el("select", {
              disabled: !r.editable || !isOn,
              "aria-label": `${r.name}: ${node.label}`,
              onchange: () => set({ value: Number(subSel.value) }),
            }, ...optionList(r, node.options));
            subSel.value = String(isOn ? r.value : node.options[0][0]);
            subBox = el("div", { class: "subchoice" + (isOn ? "" : " off"), hidden: !isOn },
              el("span", { class: "combo sub" + (r.editable && isOn ? "" : " off") }, subSel));
          }
          return el("li", {}, btn, subBox);
        }));
      kids.push(el("div", { class: "d-sec" },
        el("div", { class: "d-sec-head" }, el("span", {}, `Options (${r.tree.length})`), browseBtn),
        list));
    } else {
      const list = el("ul", { class: "dopts", role: "listbox", "aria-label": `${r.name} options` },
        ...r.options.map(([v, label, seen, help]) => {
          const isOn = v === r.value;
          const refused = !!r.refused && r.refused.includes(v);
          const grey = r.option_grey && r.option_grey[String(v)];
          const unseen = seen === false && !isOn;
          const page = (r.pages || []).find((p) => p.option === label);
          const tag = refused ? "refused" : grey ? "greyed" : unseen ? "not checked" : page ? "›" : null;
          const tip = [help, grey ? grey.text : null, refused ? r.refused_why : null, page ? `Opens a page of ${page.count} settings on the camera.` : null].filter(Boolean).join("\n\n") || undefined;
          const btn = el("button", {
            type: "button",
            class: "dopt" + (isOn ? " on" : "") + (unseen ? " unseen" : "") + (grey || refused ? " greyed" : ""),
            role: "option",
            "aria-selected": String(isOn),
            "data-val": String(v),
            "data-ctl": `dopt:${String(v)}`,
            disabled: !r.editable,
            title: tip,
            onclick: () => { if (r.editable && v !== r.value) set({ value: v }); },
          },
            el("span", { class: "ddot", "aria-hidden": "true" }, isOn ? "●" : ""),
            el("span", { class: "dlab" }, label),
            tag ? el("span", { class: "dtag" }, tag) : null);
          return el("li", {}, btn);
        }));
      kids.push(el("div", { class: "d-sec" },
        el("div", { class: "d-sec-head" }, el("span", {}, `Options (${r.options.length})`), browseBtn),
        list));
    }
  } else if (r.kind === "range") {
    const setVal = (v) => set({ value: v });
    const input = numberInput(r, r.name, setVal);
    const nudge = (d) => () => set({ value: r.value + d * r.step });
    const geom = gaugeGeometry(r);
    kids.push(el("div", { class: "d-sec" },
      el("div", { class: "d-sec-head" }, el("span", {}, "Value"), el("span", { class: "weak" }, rangeWords(r))),
      el("div", { class: "drag" },
        el("button", { class: "small", type: "button", "data-ctl": "detail-dec", disabled: !r.editable || r.value - r.step < r.lo, onclick: nudge(-1), "aria-label": `${r.name}: one step down` }, "−"),
        input,
        r.unit ? el("span", { class: "drag-unit" }, r.unit) : null,
        el("button", { class: "small", type: "button", "data-ctl": "detail-inc", disabled: !r.editable || r.value + r.step > r.hi, onclick: nudge(1), "aria-label": `${r.name}: one step up` }, "+")),
      geom ? makeRangeGauge(r, geom, setVal, false) : null));
  } else if (r.kind === "text") {
    const input = el("input", { type: "text", maxlength: r.max_len, value: r.label, disabled: !r.editable, spellcheck: "false", autocomplete: "off", "aria-label": r.name });
    const apply = () => set({ text: input.value });
    input.addEventListener("keydown", (e) => { if (e.key === "Enter") apply(); });
    kids.push(el("div", { class: "d-sec" },
      el("div", { class: "d-sec-head" }, el("span", {}, "Text value")),
      el("div", { class: "textset" }, input, el("button", { class: "small", type: "button", "data-ctl": "detail-apply", disabled: !r.editable, onclick: apply }, "Apply"))));
  } else if (r.kind === "slots") {
    const slots = r.slots || [];
    kids.push(el("div", { class: "d-sec" },
      el("div", { class: "d-sec-head" }, el("span", {}, `Items (${slots.length})`)),
      ...makeSlotControls(r, set)));
  }

  // Drill-in action button (e.g. Picture Profile / Creative Look parameter page)
  const drillPages = (r.pages || []).filter((p) => p.drill);
  if (drillPages.length) {
    const active = drillPages.find((p) => p.option === r.label) || drillPages[0];
    const edSum = drillPages.reduce((n, p) => n + (p.edited || 0), 0);
    kids.push(el("div", { class: "d-actions" }, el("button", {
      class: "small",
      type: "button",
      title: `Edit ${active.option} parameters (${active.count} settings) without changing the active selection`,
      onclick: () => openSubOption(active),
    }, edSum ? `Edit ${active.option} › (${edSum})` : `Edit ${active.option} ›`)));
  }

  // Visual photographer-friendly widgets (AF viewfinder frame, Touch Pad Area, Bracketing 2D matrix)
  const afNode = makeAfFrameCanvas(r);
  if (afNode) kids.push(el("div", { class: "d-sec" }, afNode));
  const tpadNode = makeTouchPadAreaPicker(r, set);
  if (tpadNode) kids.push(el("div", { class: "d-sec" }, tpadNode));
  const brkNode = makeBracket2dMatrix(r, set);
  if (brkNode) kids.push(el("div", { class: "d-sec" }, brkNode));

  const proofMeta = [];
  if (r.disputed && expert && tech) proofMeta.push(el("span", { class: "proof no", title: "The proofs of this setting disagree" }, r.disputed));
  else if (r.proof && expert) proofMeta.push(el("span", { class: "proof " + (r.proof_kind || "no"), title: r.proof_why || undefined }, r.proof));
  if (r.raw !== undefined && r.raw !== null) proofMeta.push(el("span", { class: "weak mono" }, r.kind === "text" ? `raw bytes: ${r.raw}` : `raw value: ${r.raw}`));
  if (proofMeta.length) kids.push(el("div", { class: "meta" }, ...proofMeta));

  if (r && !r.col && (!isWebDetailActive() || view.flat)) {
    if (r.image_quality_link && view.group !== "Image Quality/Rec") {
      kids.push(el("div", { class: "d-sec" }, el("button", {
        type: "button",
        class: "small rm-cross-link",
        title: "Open Shooting › Image Quality/Rec › Image Quality Settings",
        onclick: () => openCrossMenuLink(r.image_quality_link),
      }, "Image Quality Settings ›")));
    } else if (r.rec_media_link) {
      kids.push(el("div", { class: "d-sec" }, el("button", {
        type: "button",
        class: "small iq-cross-link",
        title: "Open Shooting › Media › Rec. Media Settings",
        onclick: () => openCrossMenuLink(r.rec_media_link),
      }, "Rec. Media Settings ›")));
    }
  }

  // Remaining companion/footer details: sub-choices, orientations, inline PP/CL inspector, My Menu
  const detailLines = rowTailDetail(r);
  if (detailLines.length) {
    const box = el("div", { class: "detail d-sec" }, ...detailLines);
    const wrap = box.querySelector(".page-drill-wrap");
    if (wrap && wrap._loadInline) wrap._loadInline(false);
    kids.push(box);
  }
  const scrollBody = el("div", { class: "d-scroll-body" }, ...kids);
  pane.replaceChildren(pinnedHead, scrollBody);
  if (typeof syncHelpTabs === "function") syncHelpTabs();
  if (inDet) {
    if (mark && typeof focusAgain === "function") focusAgain(pane, mark);
    const active = document.activeElement;
    if (!active || active === document.body || active === pane) {
      const fb = pane.querySelector(".dopt.on:not(:disabled)")
        || pane.querySelector('[data-ctl="value"]:not(:disabled)')
        || pane.querySelector("button:not(:disabled):not(.help-tab)");
      if (fb) fb.focus({ preventScroll: true });
      else if (pane.hasAttribute("tabindex")) pane.focus({ preventScroll: true });
    }
  }
}

const HEADING_GUIDES = {
  "Image Quality Settings": ["RAW & JPEG/HEIF", "Sets still-image file format (RAW, JPEG, HEIF), compression, quality, and pixel dimensions—either shared across cards or split per slot.", "Use Slot 1, Slot 2, or Simult. Recording when shooting to a single card or mirroring backups, or switch Recording Media to Sort Recording to unlock separate Slot 1 and Slot 2 columns."],
  "Movie Settings": ["Movie", "Configures recording frame rate and bitrate/color sampling for the active Movie File Format.", "Pick frame rate first (24p/25p for cinema cadence, 30p for web, 60p/120p for smooth motion or slow-motion retiming), then choose 10-bit 4:2:2 when grading Log/HLG."],
  "S&Q Settings": ["S&Q", "Sets output playback frame rate and sensor capture rate for in-camera Slow & Quick motion video (recorded without audio).", "Capturing faster than the playback rate produces smooth slow motion, while slower capture produces time-compressed quick motion."],
  "Time-lapse Settings": ["Time-lapse", "Configures interval capture timing and output frame rate for in-camera time-lapse movies.", "Shorter intervals (1–2 s) smooth clouds and traffic; longer intervals (5–30 s) suit stars, shadows, and construction."],
  "Custom Key/Dial Set.": ["Controls & Dials", "Assigns physical buttons and dials separately for Stills, Movie/S&Q, and Playback.", "Keep critical actions (Tracking On, Eye AF, White Balance, Focus Magnifier) on identical buttons across Stills and Movie, or toggle Compare across modes to audit all modes side by side."],
  "Fn Menu Settings": ["Controls & Dials", "Configures the 12 quick-access Function (Fn) menu tiles for Stills and Movie/S&Q.", "Reserve Fn slots for settings you adjust between scenes—leaving moment-to-moment controls on physical buttons."],
  "My Dial Settings": ["Controls & Dials", "Registers up to three alternate dial-assignment banks recalled via a custom button.", "Handy for temporarily remapping control dials to Kelvin White Balance, ISO, or Audio Level without leaving the viewfinder."],
  "Rec. Media Settings": ["Cards & Files", "Configures dual-slot card selection, simultaneous backup, sort routing, and automatic card overflow.", "Pair matching speed-rated cards when using Simult. Recording so burst buffer clearing and high-bitrate video are not bottlenecked by a slower card."],
  "File/Folder Settings": ["Cards & Files", "Configures still-image file numbering (Series vs Reset), custom 3-character filename prefix, and Standard vs Date folder naming.", "Keep File Number on Series and assign each camera body a unique 3-character prefix so filenames from multi-body shoots never collide in post."],
  "File Settings": ["Movie & S&Q", "Configures movie clip numbering, filename format, and custom clip title prefix.", "Use Title + Date or Cam ID + Reel# on multi-camera productions so dailies sort chronologically and identify which body shot each clip."],
};

function normalizeGuideInfo(guide, label, group) {
  if (guide && guide.brief) return [guide.affects || group || "Camera menu", guide.brief, guide.detailed || ""];
  if (Array.isArray(guide) && guide.length >= 2) return [guide[0] || group || "Camera menu", guide[1], guide[2] || ""];
  if (HEADING_GUIDES[label]) return HEADING_GUIDES[label];
  return [group || "Camera menu", `Groups related ${label} settings in the camera menu.`, `Expand ${label} to inspect and edit the settings inside it.`];
}

function makeGuideBoxNode(gInfo) {
  const guideMode = typeof aiHelpMode === "function" ? aiHelpMode() : "brief";
  if (!gInfo || guideMode === "off") return null;
  return el("div", { class: "ai-guide" },
    el("div", { class: "d-guide-text" }, gInfo[1]),
    guideMode === "detailed" && gInfo[2] ? el("div", { class: "d-guide-tip" }, gInfo[2]) : null);
}

/** Render a Master–Detail custom panel (`CustomEntry`) inside the right `#detail` pane with pinned compact header. */
function drawCustomPanelDetailPane(panel) {
  const pane = $("detail");
  if (!pane || !panel) return;
  const oldPicker = pane.querySelector(".d-inline-picker");
  const activeBefore = document.activeElement;
  const wasInInlinePicker = !!(oldPicker && activeBefore && oldPicker.contains(activeBefore));
  const prevPickerVal = (wasInInlinePicker && activeBefore.dataset) ? activeBefore.dataset.val : null;
  const prevPickerSearch = !!(wasInInlinePicker && activeBefore.classList && activeBefore.classList.contains("fp-search-in"));
  const inDet = !!(activeBefore && pane.contains(activeBefore));
  const activeNavEl = inDet && !wasInInlinePicker ? activeBefore.closest("[data-nav-stop]") : null;
  const activeNavId = activeNavEl && activeNavEl.dataset ? activeNavEl.dataset.navId || null : null;
  const mark = (inDet && !wasInInlinePicker && !activeNavId && typeof focusMark === "function") ? focusMark(pane) : null;
  lastCustomDetailPanelMeta = {
    tab: view.tab || panel.tab,
    group: view.group || panel.group,
    label: panel.label,
    guide: panel.guide,
    summary: panel.summary,
    changed: panel.changed,
  };
  const pinnedHead = buildCustomPanelPinnedHead(lastCustomDetailPanelMeta, null);
  const scrollBody = el("div", { class: "d-scroll-body" },
    el("div", { class: "d-sec d-custom-panel" }, ...(panel.nodes || [])));
  pane.replaceChildren(pinnedHead, scrollBody);
  if (typeof syncHelpTabs === "function") syncHelpTabs();
  if (activeDetailInlinePickKey) {
    const matchEl = pane.querySelector(`.d-custom-panel [data-key="${CSS.escape(activeDetailInlinePickKey)}"]`);
    if (!matchEl) {
      closeInlineDetailPicker(false);
    } else {
      const freshRow = (typeof knownRowsByKey !== "undefined" && knownRowsByKey.get(activeDetailInlinePickKey)) || matchEl._row;
      if (freshRow) {
        openInlineDetailPicker(freshRow, matchEl, { preserveState: true, focusSearch: false });
        if (wasInInlinePicker) {
          const newPicker = pane.querySelector(".d-inline-picker");
          if (newPicker) {
            if (prevPickerSearch) {
              const sIn = newPicker.querySelector(".fp-search-in");
              if (sIn) sIn.focus();
            } else if (prevPickerVal !== null) {
              const optBtn = newPicker.querySelector(`button.fp-opt[data-val="${CSS.escape(prevPickerVal)}"]`);
              if (optBtn && !optBtn.disabled) optBtn.focus();
            }
          }
        }
      } else {
        closeInlineDetailPicker(false);
      }
    }
  } else {
    pane.classList.remove("has-inline-picker");
  }
  if (inDet && !wasInInlinePicker) {
    if (activeNavId) {
      const again = pane.querySelector(`[data-nav-id="${CSS.escape(activeNavId)}"]`);
      if (again) {
        if (typeof focusWebRow === "function") focusWebRow(again);
        else again.focus({ preventScroll: true });
      }
    } else if (mark && typeof focusAgain === "function") {
      focusAgain(pane, mark);
    }
  }
}

/** Render the right `#detail` pane for a Camera-only row (`Line::NoRecord`). */
function drawNoRecordDetailPane(label, guide = null) {
  const pane = $("detail");
  if (!pane) return;
  lastCustomDetailPanelMeta = null;
  closeInlineDetailPicker(false);
  view.selMdKey = null;
  const gInfo = guide && guide.brief
    ? [guide.affects || view.group || "Camera Body", guide.brief, guide.detailed || ""]
    : [view.group || "Camera Body", "Displayed in the camera's menu, but not stored as an editable record inside camera settings files.", "This row either opens a body-only status/pairing screen or executes an immediate action directly on the camera body."];
  const guideMode = typeof aiHelpMode === "function" ? aiHelpMode() : "brief";
  const pinnedHead = el("div", { class: "d-pinned-head" },
    el("div", { class: "d-crumb" }, el("span", {}, [view.tab, view.group].filter(Boolean).join(" › ") || "Camera menu"), makeDetailGuideTabs()),
    el("div", { class: "d-head" }, el("h2", { class: "d-title" }, label)),
    el("div", { class: "d-meta-chips" },
      el("span", { class: "weak" }, "Camera only"),
      (guideMode !== "off" && gInfo[0]) ? el("span", { class: "affects-badge" }, `Affects: ${gInfo[0]}`) : null),
    makeGuideBoxNode(gInfo));
  const scrollBody = el("div", { class: "d-scroll-body" },
    el("div", { class: "d-sec" }, ...noRecordDetailNodes(label)));
  pane.replaceChildren(pinnedHead, scrollBody);
  if (typeof syncHelpTabs === "function") syncHelpTabs();
}

