// --- Memories ---

/** The Memories item: the page opens with the rows the search box matches, as the window's does
 *  (typing in the box again shows the search's results, as there). */
function memOpen() {
  clearTimeout(searchTimer);
  memView.q = $("search").value.trim();
  view.q = "";
  hits = null;
  view.page = "memories";
  drawn = null;
  drawSide();
  redraw();
}

/** "Only the rows shown" beside Recall, Register and Whole sets: off unless ticked, so a whole set copies the whole set. */
const wholeSets = { onlyShown: false };

/** The box saying whether Recall and Register copy only the rows a search or a tab leaves (`n` of them, when known). */
function onlyShownBox(n) {
  const box = el("input", { type: "checkbox", checked: wholeSets.onlyShown, onchange: () => { wholeSets.onlyShown = box.checked; redraw(); } });
  return el("label", { class: "check", title: "Off: the whole set is copied. On: only the settings the search or the tab leaves" }, box,
    n === undefined ? " Only the rows shown" : ` Only the ${n} row(s) shown`);
}

/** A dial memory's Recall and Register buttons (the Whole sets of Compare and of the Memories page), in the window's
 *  words and with its hover texts. */
function wholeSetButtons(b, filter, disabled = false) {
  return [el("button", { disabled, title: b.recall_tip, onclick: () => copySet("recall", b.section, b.recall, filter) }, plain(b.recall)),
    el("button", { disabled, title: b.register_tip, onclick: () => copySet("register", b.section, b.register, filter) }, plain(b.register))];
}

/** Recall a memory into the live settings, or register them into it; then say what was copied, with Undo. */
async function copySet(what, memory, label, filter) {
  const only = wholeSets.onlyShown && !!filter;
  // `shown` narrows the copy to the search and tab given
  const j = await act(what, { memory, ...(only ? { ...filter, shown: true } : {}) });
  if (!j) return;
  const n = typeof j.n === "number" ? `${j.n} value(s) copied` : "copied";
  // and the settings a file here holds in another shape, which the copy left alone (the editor's `message`)
  toast(`${label}: ${n}${only ? ", only the rows shown" : ", the whole set"}.${j.message ? " " + j.message : ""}`, true);
}

/** Open a cell picker on Memories for any editable cell (`Live` or memory slot), reusing Compare's picker UI. */
async function memPickCell(r, section, colName, td) {
  cmpHideMenu();
  const was = cmp.pick;
  cmpPickClose();
  if (was && was.key === r.key && was.col[0] === "a" && was.col[1] === section) return;
  const rect = td ? td.getBoundingClientRect() : { left: 8, bottom: 80 };
  const box = el("div", { class: "cmp-picker", role: "dialog", "aria-label": `${r.name}, ${colName}` });
  document.body.append(box);
  cmp.pick = { box, key: r.key, col: ["a", section], name: colName, x: rect.left, y: rect.bottom + 2, keys: keyboardFocus(), from: td, focused: false };
  placeAt(box, cmp.pick.x, cmp.pick.y);
  memView.kept = r.key;
  await cmpPickRefresh();
}

/** Open a setting from Memories directly in Edit in its section's menu. */
async function memOpenInEdit(r, section, tab, group) {
  cmpHideMenu();
  const liveOk = section === 0 && r.live && r.live.stored !== false;
  const memOk = section >= 1 && r.in_sets !== false;
  view.target = (liveOk || memOk) ? section : 0;
  await openSetting({ tab, group, key: r.key });
}

/** Right-click context menu for a Memories table cell (`Change…`, `Copy to …`, `Open in Edit`, `Revert`). */
function memCellMenu(j, r, cell, section, colName, tab, group, td) {
  if (!cell || cell.stored === false) return [];
  const items = [];
  if (cell.text_full && cell.text_full !== cell.text) {
    items.push(cell.text_full, "-");
  }
  if (j.editable && cell.editable) {
    items.push(["Change…", "Choose another value here", () => memPickCell(r, section, colName, td)]);
  }
  if (j.editable) {
    const isCompare = j.mode === "compare";
    const others = (isCompare ? [] : [[0, "Live settings"]]).concat(j.cols || []).filter(([sec]) => sec !== section);
    for (const [dst, dstName] of others) {
      if (dst === 0 && r.live && r.live.stored === false) continue;
      if (dst !== 0 && r.in_sets === false) continue;
      items.push([`Copy to ${dstName}`, `Put value from ${colName} into ${dstName}`, () => {
        if (section === 0 || dst === 0) return act("memory_copy", { key: r.key, from: section, to: dst });
        return act("memory_copy", { key: r.key, from: section, to: dst, pair: true });
      }]);
    }
  }
  items.push([`Open in Edit: ${colName}`, "Open this setting in Edit, in this column's set", () => memOpenInEdit(r, section, tab, group)]);
  if (j.editable && cell.edited) {
    items.push(["Revert", null, () => act("revert", { target: section, key: r.key, src: "a" })]);
  }
  return items;
}

/** Execute whole-slot recall (`sec -> Live`) or register (`Live -> sec`), supporting both dial and non-dial banks. */
async function slotWholeAction(sec, name, isRecall, dialList, filter) {
  const isDial = Array.isArray(dialList) && dialList.some(([s]) => s === sec);
  const label = isRecall ? `Recall ${name} → Live` : `Save Live → ${name}`;
  const what = isRecall ? "recall" : "register";
  if (isDial && wholeSets.onlyShown && filter) {
    return copySet(what, sec, label, filter);
  }
  const j = await act(what, { memory: sec, ...(isDial ? {} : { slot_any: true }) });
  if (!j) return;
  const n = typeof j.n === "number" ? `${j.n} value(s) copied` : "copied";
  toast(`${label}: ${n}, the whole set.${j.message ? " " + j.message : ""}`, true);
}

/** The Memories page: mode banks, selectable preset slot cards (`Live (Reference)` + per-slot actions),
 *  focused 2-column `Live` vs. selected slot inspector with unambiguous `⇄` gutter, and `Compare ↗` handoff. */
function drawMemories(j) {
  const kids = [el("div", { class: "head" }, el("h1", {}, j.title)), el("p", { class: "small weak" }, j.intro)];
  const filter = memView.q ? { q: memView.q } : null;
  const isCompare = j.mode === "compare";
  const allCols = j.cols || [];
  const selectedSec = !isCompare
    ? ((j.selected && allCols.some(([s]) => s === j.selected))
      ? j.selected
      : (memView.selected && allCols.some(([s]) => s === memView.selected))
        ? memView.selected
        : (allCols[0] ? allCols[0][0] : null))
    : null;
  const activeBankObj = Array.isArray(j.banks) ? (j.banks.find((b) => b.active) || j.banks[0]) : null;
  const bankSecs = (activeBankObj && Array.isArray(activeBankObj.sections) && activeBankObj.sections.length)
    ? activeBankObj.sections
    : allCols.map(([s]) => s);

  // 1. Mode Bank Switcher + Compare handoff
  if (Array.isArray(j.banks) && j.banks.length) {
    const bankBar = el("div", { class: "mem-banks" }, el("strong", {}, "Bank:"));
    for (const b of j.banks) {
      bankBar.append(selButton(!!b.active, b.label, () => {
        memView.bank = b.id;
        memView.slot = null;
        memView.selected = (b.sections && b.sections[0]) || null;
        memView.kept = null;
        redraw();
      }));
    }
    if (bankSecs.length) {
      bankBar.append(el("span", { class: "vsep" }));
      bankBar.append(el("button", {
        title: "Open Live and every slot in this bank side by side in Compare",
        onclick: () => {
          cmp.cols = [["a", 0], ...bankSecs.map((s) => ["a", s])];
          cmp.cursor = null;
          cmpSetMode("compare");
        },
      }, "Compare all slots in Compare ↗"));
    }
    kids.push(bankBar);
  }

  // 2. Top Preset Slot Cards Strip (`Live (Reference)` + selectable bank slot cards; empty overview omitted)
  const hasCardItems = Array.isArray(j.summary) && j.summary.some((card) => (card.items || []).length > 0);
  if (hasCardItems) {
    const cardEls = [];
    if (!isCompare && j.live_summary && (j.live_summary.items || []).length > 0) {
      const live = j.live_summary;
      cardEls.push(el("div", { class: "mem-card live-ref" + (live.edited_count ? " edited" : "") },
        el("div", { class: "mem-card-head" },
          el("span", {}, live.name || "Live"),
          el("span", { class: "mem-card-badges" },
            el("span", { class: "mem-card-ref" }, "Reference"),
            live.edited_count ? el("span", { class: "mem-card-ed" }, plain(`✏ ${live.edited_count}`)) : null)),
        ...live.items.map((it) => el("div", { class: "mem-card-row" },
          el("span", { class: "mem-card-cap" }, it.caption),
          el("span", { class: "mem-card-val" + (it.edited ? " edited" : ""), title: it.text }, it.edited ? plain("✏ " + it.text) : it.text)))));
    }
    for (const card of j.summary) {
      const isSel = card.section === selectedSec;
      const selectCard = () => {
        if (isCompare || memView.selected === card.section) return;
        memView.selected = card.section;
        memView.kept = null;
        redraw();
      };
      const diffTxt = card.diff_count > 0 ? `${card.diff_count} differ` : (card.diff_count === 0 ? "Same" : "");
      const bodyRows = (card.items || []).map((it) => el("div", { class: "mem-card-row" },
        el("span", { class: "mem-card-cap" }, it.caption),
        el("span", { class: "mem-card-val" + (it.edited ? " edited" : it.differs ? " diff" : ""), title: it.text }, it.edited ? plain("✏ " + it.text) : it.text)));
      const recallBtn = el("button", {
        class: "small",
        disabled: !j.editable,
        title: `Recall all settings stored in ${card.name} into Live settings`,
        onclick: (e) => { e.stopPropagation(); slotWholeAction(card.section, card.name, true, j.dial, filter); },
      }, "Recall → Live");
      const saveBtn = el("button", {
        class: "small",
        disabled: !j.editable,
        title: `Store current Live settings into ${card.name}`,
        onclick: (e) => { e.stopPropagation(); slotWholeAction(card.section, card.name, false, j.dial, filter); },
      }, "Save Live Here");
      const cardEl = el("div", {
        class: "mem-card slot" + (isSel ? " selected" : "") + (card.edited_count ? " edited" : ""),
        role: isCompare ? undefined : "button",
        tabindex: isCompare ? undefined : "0",
        "aria-pressed": isCompare ? undefined : String(isSel),
        title: isCompare ? undefined : `Click to inspect ${card.name} beside Live`,
        onclick: isCompare ? undefined : selectCard,
        onkeydown: isCompare ? undefined : (e) => {
          if (e.target && e.target.tagName === "BUTTON") return;
          if (e.key === "Enter" || e.key === " ") { e.preventDefault(); selectCard(); }
        },
      },
        el("div", { class: "mem-card-head" },
          el("span", {}, card.name),
          el("span", { class: "mem-card-badges" },
            isSel ? el("span", { class: "mem-card-sel" }, "● Selected") : null,
            diffTxt ? el("span", { class: "mem-card-diff" }, diffTxt) : null,
            card.edited_count ? el("span", { class: "mem-card-ed" }, plain(`✏ ${card.edited_count}`)) : null)),
        ...bodyRows,
        !isCompare ? el("div", { class: "mem-card-actions" }, recallBtn, saveBtn) : null);
      cardEls.push(cardEl);
    }
    kids.push(el("details", { open: true, class: "mem-overview" },
      el("summary", { class: "small strong" }, "Slot overview — pick a memory slot to inspect against Live"),
      el("div", { class: "mem-summary" }, ...cardEls)));
  } else if (!isCompare && allCols.length > 0) {
    const slotBar = el("div", { class: "mem-slot-bar" }, el("strong", {}, "Inspect slot:"));
    for (const [sec, name] of allCols) {
      slotBar.append(selButton(sec === selectedSec, name, () => {
        memView.selected = sec;
        memView.kept = null;
        redraw();
      }));
    }
    const selCol = allCols.find(([s]) => s === selectedSec) || allCols[0];
    if (selCol) {
      const [sSec, sName] = selCol;
      slotBar.append(el("span", { class: "vsep" }),
        el("button", { class: "small", disabled: !j.editable, onclick: () => slotWholeAction(sSec, sName, true, j.dial, filter) }, "Recall → Live"),
        el("button", { class: "small", disabled: !j.editable, onclick: () => slotWholeAction(sSec, sName, false, j.dial, filter) }, "Save Live Here"));
    }
    kids.push(slotBar);
  }

  // 3. Diff toggle + Category filter chips
  if (typeof j.only_diff === "boolean") {
    const only = el("input", { type: "checkbox", checked: j.only_diff, onchange: () => { memView.only = only.checked; memView.kept = null; redraw(); } });
    const diffTitle = isCompare ? "Show only settings where the paired shooting-mode slots differ" : "Show only the settings where a memory holds another value than the live settings";
    const diffText = isCompare ? " Only rows that differ between modes" : " Only rows that differ from Live";
    kids.push(el("div", { class: "mem-actions" }, el("label", { class: "check", title: diffTitle }, only, diffText)));
  }
  if (Array.isArray(j.tabs) && j.tabs.length > 1) {
    const tabBar = el("div", { class: "mem-tabs" },
      el("span", { class: "small weak" }, "Category:"),
      selButton(!j.tab, `All (${j.total_rows || 0})`, () => { memView.tab = null; redraw(); }));
    for (const t of j.tabs) {
      const on = j.tab === t.name;
      tabBar.append(el("button", {
        class: "small mem-tab-btn" + (on ? " on" : ""),
        "aria-pressed": String(on),
        onclick: () => { memView.tab = on ? null : t.name; redraw(); },
      }, el("span", { class: "mem-tab-dot", style: { "--c": t.color } }), `${t.name} (${t.count})`));
    }
    kids.push(tabBar);
  }
  if (memView.q) {
    kids.push(el("p", { class: "small weak" }, `The settings that match "${memView.q}". `,
      el("button", { class: "small", onclick: () => $("b-clear").click() }, "Show all")));
  }
  if (!j.groups.length) return [...kids, el("p", {}, j.only_diff ? (isCompare ? "These shooting-mode memory slots agree on all shown settings." : "No memory holds another value than the live settings here.") : "No settings match.")];
  kids[0].append(foldButtons("Fold every group", "Open every group"));
  if (memView.q !== memView.seenQ) {
    if (memView.q) for (const g of j.groups) memView.closed.delete(`${g.tab} > ${g.group}`);
    memView.seenQ = memView.q;
  }

  const focusCol = !isCompare ? (allCols.find(([s]) => s === selectedSec) || allCols[0] || null) : null;
  const visibleCols = !isCompare ? (focusCol ? [focusCol] : []) : allCols;
  const names = new Map(visibleCols);
  const cellTitle = (c) => [c.text_full, c.why, c.was !== undefined ? `was ${c.was || "(empty)"}` : null, c.editable ? "Click to change this value; right-click for more" : null].filter(Boolean).join("\n\n") || null;
  const makeCellTd = (r, c, sec, colName, differs, tab, group) => {
    const td = el("td", {
      class: "mem-td" + (c.editable ? " take" : ""),
      title: cellTitle(c),
    }, el("span", { class: "mem-cell" }, memValue(c, differs)));
    if (j.editable && c.editable) {
      pressable(td, () => memPickCell(r, sec, colName, td));
      td.setAttribute("aria-label", `${r.name}, ${colName}: ${c.text}. Change`);
    }
    td.addEventListener("contextmenu", (e) => {
      e.preventDefault();
      const items = memCellMenu({ ...j, cols: visibleCols }, r, c, sec, colName, tab, group, td);
      if (items.length) cmpShowMenu(e.clientX, e.clientY, items, false, td);
    });
    return td;
  };
  const gapTd = (differs, canL, canR, tipL, tipR, onL, onR) => {
    const td = el("td", { class: "cmp-gap" });
    const inner = el("div", { class: "cmp-gap-inner" });
    inner.append(differs && canL
      ? el("button", { class: "cmp-arrow to-a", title: tipL, "aria-label": tipL, onclick: onL }, "←")
      : el("span", { class: "cmp-arrow empty" }));
    inner.append(differs && canR
      ? el("button", { class: "cmp-arrow to-a", title: tipR, "aria-label": tipR, onclick: onR }, "→")
      : el("span", { class: "cmp-arrow empty" }));
    td.append(inner);
    return td;
  };

  let headCols, defaults, totalSpan;
  if (isCompare) {
    const pairCount = (j.groups[0] && j.groups[0].rows[0] && j.groups[0].rows[0].pairs) ? j.groups[0].rows[0].pairs.length : Math.floor(j.cols.length / 2);
    headCols = [];
    defaults = [200];
    for (let pi = 0; pi < pairCount; pi++) {
      const [ls, ln] = j.cols[2 * pi] || [0, ""];
      const [rs, rn] = j.cols[2 * pi + 1] || [0, ""];
      headCols.push(el("th", {}, ln));
      defaults.push(150);
      if (j.editable) {
        headCols.push(el("th", { class: "cmp-gap", title: `Copy between ${ln} and ${rn}` }, "⇄"));
        defaults.push(48);
      }
      headCols.push(el("th", {}, rn));
      defaults.push(150);
    }
    totalSpan = 1 + headCols.length;
  } else {
    headCols = [el("th", {}, "Live"), ...visibleCols.flatMap(([, n]) => [
      j.editable ? el("th", { class: "cmp-gap", title: `Copy between Live settings and ${n}` }, "⇄") : null,
      el("th", {}, n),
    ]).filter(Boolean)];
    defaults = [200, 120, ...visibleCols.flatMap(() => (j.editable ? [48, 160] : [160]))];
    totalSpan = 1 + headCols.length;
  }

  const body = el("tbody");
  for (const g of j.groups) {
    const key = `${g.tab} > ${g.group}`;
    const name = el("span", { class: "mem-fold", title: "Click to fold or show this group's settings" }, "");
    const head = el("tr", { class: "mem-head", "data-fold": key }, el("td", { colspan: totalSpan, class: "strong", style: { color: g.color } }, name));
    const rows = [];
    head._show = () => {
      const closed = memView.closed.has(key);
      name.textContent = `${closed ? "⏵" : "⏷"} ${key}`;
      name.setAttribute("aria-expanded", String(!closed));
      for (const tr of rows) tr.hidden = closed;
    };
    pressable(name, () => {
      if (memView.closed.has(key)) memView.closed.delete(key); else memView.closed.add(key);
      head._show();
    });
    body.append(head);
    for (const r of g.rows) {
      const nameSpan = el("span", { class: "cmp-link", title: "Click to open in Edit" }, r.name);
      const firstSec = (visibleCols[0] && visibleCols[0][0]) || 0;
      pressable(nameSpan, () => memOpenInEdit(r, r.in_sets !== false ? firstSec : 0, g.tab, g.group));
      const tds = [el("td", {}, nameSpan)];
      if (isCompare && Array.isArray(r.pairs)) {
        for (const p of r.pairs) {
          const lc = r.cells[p.li], rc = r.cells[p.ri];
          const lName = names.get(p.left_sec) || `Set ${p.left_sec}`;
          const rName = names.get(p.right_sec) || `Set ${p.right_sec}`;
          tds.push(makeCellTd(r, lc, p.left_sec, lName, lc.differs, g.tab, g.group));
          if (j.editable) {
            tds.push(gapTd(
              p.differs,
              !p.takes || p.takes[0],
              !p.takes || p.takes[1],
              withNote(p.into_left || `Put the value from ${rName} into ${lName}`, lc.copies),
              withNote(p.into_right || `Put the value from ${lName} into ${rName}`, rc.copies),
              () => act("memory_copy", { key: r.key, from: p.right_sec, to: p.left_sec, pair: true }),
              () => act("memory_copy", { key: r.key, from: p.left_sec, to: p.right_sec, pair: true }),
            ));
          }
          tds.push(makeCellTd(r, rc, p.right_sec, rName, rc.differs, g.tab, g.group));
        }
      } else {
        tds.push(makeCellTd(r, r.live, 0, "Live settings", false, g.tab, g.group));
        const slotCell = focusCol ? ((r.cells || []).find((c) => c.section === focusCol[0]) || (r.cells && r.cells[0])) : null;
        if (slotCell) {
          const c = slotCell;
          const colName = names.get(c.section) || `Set ${c.section}`;
          if (j.editable) {
            tds.push(gapTd(
              c.differs,
              !c.takes || c.takes[0],
              !c.takes || c.takes[1],
              withNote(c.into_live || "Put this value into the live settings", r.live && r.live.copies),
              withNote(c.from_live || `Put the live value into ${colName}`, c.copies),
              () => act("memory_copy", { key: r.key, from: c.section, to: 0 }),
              () => act("memory_copy", { key: r.key, from: 0, to: c.section }),
            ));
          }
          tds.push(makeCellTd(r, c, c.section, colName, c.differs, g.tab, g.group));
        }
      }
      const tr = el("tr", {}, ...tds);
      rows.push(tr);
      body.append(tr);
    }
    head._show();
  }
  const memTable = el("table", { class: "egrid mem" },
    el("thead", {}, el("tr", {}, el("th", {}, "Setting"), ...headCols)),
    body);
  wireTableGrips(memTable, isCompare ? "memories_cmp" : "memories", defaults, "cmp-gap");
  kids.push(el("div", { class: "scrollx mem-scroll" }, memTable));
  return kids;
}

/** An arrow's words, with what the copy changes where the camera keeps the value in more than one record (the
 *  editor's `copy_note` for the set it goes into), as the window's arrow says on hover. */
function withNote(words, note) {
  return note ? `${words}\n\n${note}` : words;
}

/** One value on the Memories page, as the window draws it: a pale fill where it differs from the live settings,
 *  orange with a pencil and an orange outline where it is an edit. */
function memValue(c, differs) {
  // a number with no name yet says why on hover
  return el("span", { class: "mem-v" + (differs ? " diff" : "") + (c.edited ? " edited" : ""), title: c.why || null }, c.edited ? plain("✏ " + c.text) : c.text);
}

// --- Exposure ---

const EX_SVG_NS = "http://www.w3.org/2000/svg";
/** An SVG element with attributes and children. */
function exSvg(tag, attrs = {}, ...kids) {
  const e = document.createElementNS(EX_SVG_NS, tag);
  for (const [k, v] of Object.entries(attrs)) if (v !== null && v !== undefined) e.setAttribute(k, String(v));
  for (const k of kids) if (k !== null && k !== undefined) e.append(k);
  return e;
}

/** One side on its stop scale, as the window draws it (210 × 30, 7 at each end): a tick per whole
 *  stop, the band the limits leave the camera, a bar at a one-sided limit, and the value (a filled
 *  dot: you set it; a ring: the camera does). */
function exStrip(cell, scale) {
  const [w, pad, y] = [210, 7, 15];
  const span = scale.hi - scale.lo || 1;   // a scale of a single stop draws everything at its left end, not nowhere
  const x = (s) => pad + Math.min(1, Math.max(0, (s - scale.lo) / span)) * (w - 2 * pad);
  const out = exSvg("svg", { class: "ex-strip", viewBox: "0 0 210 30", role: "img", "aria-label": cell.hover }, exSvg("title", {}, cell.hover));
  if (cell.band) {
    const [a, b] = cell.band.map(x);
    out.append(exSvg("rect", { class: "ex-band", x: a, y: y - 7, width: Math.max(b, a + 2) - a, height: 14, rx: 3 }));
  }
  out.append(exSvg("line", { class: "ex-axis", x1: pad, y1: y, x2: w - pad, y2: y }));
  for (const t of scale.ticks) out.append(exSvg("line", { class: "ex-axis", x1: x(t), y1: y - 3, x2: x(t), y2: y + 3 }));
  if (cell.bound) out.append(exSvg("line", { class: "ex-bound", x1: x(cell.bound[0]), y1: y - 9, x2: x(cell.bound[0]), y2: y + 9 }));
  if (cell.at !== null && cell.at !== undefined) out.append(exSvg("circle", { class: "ex-at ex-" + cell.who, cx: x(cell.at), cy: y, r: 5 }));
  return out;
}

/** "Show in menu": the setting's tab with its group open and its row in view and marked, as the window's button
 *  selects it there (found by its key, as `openSetting` finds it). A setting only the memory sets keep is in the menu
 *  while a memory is edited. */
async function exShowInMenu(s) {
  const target = view.target;
  if (!s.live && view.target === 0) {
    const m = state.targets.find(([i, , own]) => i !== 0 && own !== false);
    if (m) view.target = m[0];
  }
  const at = await openSetting(s);
  if (view.target !== target) {
    const name = (state.targets.find(([i]) => i === view.target) || [])[1];
    toast(`${s.name} is kept in the memory sets only: now editing ${name}. Live settings are one tap away on the Editing row.`);
    refresh();
  }
  const row = at && at.closest(".row");
  if (row) row.classList.add("focus");
}

/** The Exposure page, as the window's: per column (the live settings and each dial memory) the
 *  exposure mode, the three sides on aligned stop scales, compensation and the EV they expose for;
 *  then what decides each side. On a phone the columns stack, each cell named. */
function drawExposure(j) {
  const n = j.columns.length;
  const grid = el("div", { class: "ex-grid" });
  const at = (row, col) => ({ "grid-row": String(row), "grid-column": String(col) });
  const rowNames = ["", "Exposure mode", ...j.sides.map(([, name]) => name), "Exposure comp.", "Exposes for"];
  const range = (side) => { const sc = j.scales[side]; return sc ? `${sc.lo_label} to ${sc.hi_label}` : ""; };
  // egui's striped grid: every other row shaded, the header row not
  for (let r = 2; r <= rowNames.length; r += 2) grid.append(el("div", { class: "ex-stripe", style: { "grid-row": String(r) } }));
  rowNames.forEach((name, i) => {
    const side = j.sides[i - 2];
    if (name) grid.append(el("div", { class: "ex-head", style: at(i + 1, 1) }, el("div", { class: "strong" }, name),
      side && range(side[0]) ? el("div", { class: "small weak" }, range(side[0])) : null));
  });
  // a cell's own name, shown only where the columns stack (a phone)
  const lab = (name, sub) => el("div", { class: "ex-lab" }, el("span", { class: "strong" }, name), sub ? el("span", { class: "small weak" }, "  " + sub) : null);
  const chip = (who) => el("div", { class: "ex-chip ex-" + who }, el("span", { class: "ex-dot" }),
    who === "you" ? "you set it" : who === "camera" ? "the camera sets it" : "not known");
  j.columns.forEach((c, i) => {
    const col = i + 2;
    grid.append(el("div", { class: "ex-colname strong", style: at(1, col) }, c.name));
    grid.append(el("div", { class: "ex-cell", style: at(2, col) }, lab("Exposure mode"),
      el("div", { class: "strong" }, c.mode ?? "—"),
      c.control ? el("div", { class: "small" }, c.control) : null,
      c.mode_note ? el("div", { class: "small weak" }, c.mode_note) : null));
    j.sides.forEach(([side, name], k) => {
      const cell = c.cells[side];
      const scale = j.scales[side];
      grid.append(el("div", { class: "ex-cell", style: at(3 + k, col) }, lab(name, range(side)),
        el("div", { class: "strong" }, cell.text),
        chip(cell.who),
        scale ? exStrip(cell, scale) : null,
        ...cell.notes.map((t) => el("div", { class: "small weak" }, t)),
        ...(cell.odd || []).map((t) => el("div", { class: "small warn", "data-odd": "" }, t))));
    });
    grid.append(el("div", { class: "ex-cell", style: at(3 + j.sides.length, col) }, lab("Exposure comp."),
      el("div", { class: "strong" }, c.comp.text),
      el("div", { class: "small weak" }, c.comp.note)));
    grid.append(el("div", { class: "ex-cell", style: at(4 + j.sides.length, col) }, lab("Exposes for"),
      c.exposes ? el("div", { title: c.exposes_hover }, c.exposes) : el("div", { class: "small weak" }, "the camera meters the scene")));
  });
  const decides = j.decides.map((d) => {
    const det = el("details", { class: "grp ex", open: exOpen.has(d.side) },
      el("summary", {}, `What decides ${d.name}`),
      el("div", { class: "ex-decides" },
        el("div", { class: "small" }, d.effect),
        ...d.settings.map((s) => el("div", { class: "ex-set" },
          el("span", {}, s.name),
          el("span", { class: "small weak" }, `${s.tab} > ${s.group}`),
          // the proof only while Settings shows the proof lines (null otherwise), in the window's words (`proved_words`:
          // a list proved partly on another setting says so)
          typeof s.proved === "boolean" ? el("span", { class: "small " + (s.proved ? "ex-proved" : "weak") }, s.proved_words || (s.proved ? "proved on the camera" : "not proved on the camera yet")) : null,
          el("button", { class: "small", onclick: () => exShowInMenu(s) }, "Show in menu")))));
    det.addEventListener("toggle", () => { if (det.open) exOpen.add(d.side); else exOpen.delete(d.side); });
    det._side = d.side;
    return det;
  });
  wireGridGrips(grid, "exposure", 240);
  return [el("div", { class: "head" }, el("h1", {}, j.title)),
    el("p", { class: "small weak" }, j.intro),
    el("div", { class: "scrollx ex-wrap" }, grid),
    el("div", { class: "ex-whats" }, decides.length ? foldButtons("Fold every \"What decides\" section", "Open every \"What decides\" section") : null, ...decides)];
}

// --- My Menu ---

/** A My Menu request, its answer's words (`message`: what moved where) said in the toast. */
async function actAndSay(name, body) {
  const j = await act(name, body);
  if (j && j.message) toast(j.message);
  return j;
}

/** My Menu for a row, as the window's right-click menu: where it is and Remove, or Add, or why it cannot be; My Menu
 *  by the camera's name for it (`my_menu`). */
function myMenuItems(r, done = () => {}) {
  const editable = !!(state.file && state.file.editable);
  const name = (state.my_menu && state.my_menu.name) || "My Menu";
  const go = (add) => () => {
    done();
    actAndSay("mymenu", { key: r.key, add });
  };
  if (!r.menu_code) return [el("span", { title: r.mymenu_why }, el("button", { class: "small", disabled: true }, `Add to ${name}`))];
  if (r.mymenu) {
    return [el("span", { class: "weak" }, `In ${name}: page ${r.mymenu.page}, item ${r.mymenu.item}`),
      el("button", { class: "small", disabled: !editable, onclick: go(false) }, `Remove from ${name}`)];
  }
  return [el("button", { class: "small", disabled: !editable, onclick: go(true) }, `Add to ${name}`)];
}

/** The My Menu page, as the window's: each page's places in order, an item by the camera's name for it, as a link
 *  that opens the setting it opens (with that setting's value), Remove and Move up / Move down; then the settings of
 *  My Menu's own tab by group, as rows. Always the live settings, which a note says while a memory is edited. */
function drawMyMenu(j) {
  const out = [el("div", { class: "head" }, el("h1", {}, j.name), j.groups.length ? groupFolds("below") : null)];
  if (j.memory) out.push(el("p", {}, j.memory));
  if (!j.pages) out.push(el("p", {}, j.missing));
  else {
    out.push(el("p", { class: "small weak" }, j.lead));
    j.pages.forEach((pg, p) => out.push(el("div", { class: "strong mm-page" }, `${pg.name}  (${pg.held})`),
      el("div", { class: "scrollx" }, el("table", { class: "egrid mm" }, el("tbody", {}, ...pg.places.map((x, i) => myMenuPlace(j, p, i, x)))))));
  }
  if (j.groups.length) out.push(...drawGroups(j.groups, "mymenu", false));
  return out;
}

/** One place of a My Menu page: its number, its item (edited in the edit colour, what it held on hover), the value
 *  of the setting it opens, and its buttons; an empty place says so. The place a jump opened (Compare's Open in Edit:
 *  `openSetting`, by the place's key) is marked "▶ n", as the window marks it, and found by its key. */
function myMenuPlace(j, p, i, x) {
  const was = x.edited ? `\nWas: ${x.was}` : "";
  const mark = x.edited ? "✏ " : "";
  const here = x.key && xp.subFocus === x.key;
  const cls = [x.edited ? "mm-edited" : null, here ? "mm-here" : null].filter(Boolean).join(" ") || null;
  const tr = el("tr", { class: cls, "data-key": x.key || null },
    here ? el("td", { class: "strong", title: "The place opened from Compare" }, `▶ ${i + 1}`) : el("td", { class: "weak" }, String(i + 1)));
  const pick = (e) => showMyMenuPicker(j, p, i, x, e.currentTarget);
  if (x.empty) {
    tr.append(el("td", { class: "mm-item weak", colspan: "2", title: `An empty place${was}` }, el("i", {}, mark + x.name)),
      el("td", { class: "mm-do" }, x.pick ? el("button", { class: "small", disabled: !j.editable,
        title: `Add an item to this page of ${j.name}: it goes after the page's items, as on the camera`, onclick: pick }, "Add here…") : null));
    return tr;
  }
  const name = x.opens
    ? el("a", { href: "#", title: `Click to open ${x.opens.name} in its menu (${x.opens.where})${was}`, onclick: (e) => { e.preventDefault(); openSetting(x.opens); } }, mark + x.name)
    : el("span", { title: `No setting the editor knows belongs to this item, so it has no value to show${was}` }, mark + x.name);
  const more = x.more.length ? el("span", { class: "small weak", title: `The item holds these settings too:\n${x.more.join("\n")}` }, `  and ${x.more.length} more`) : null;
  const go = (what) => () => actAndSay("mymenu_slot", { page: p, item: i, code: x.code, do: what });
  tr.append(el("td", { class: "mm-item" }, name, more),
    el("td", { class: x.opens && !x.opens.held ? "weak" : null }, x.opens ? x.opens.value : ""),
    el("td", { class: "mm-do" },
      el("button", { class: "small", disabled: !j.editable, title: `Put another item in place of ${x.name}: any item ${j.name} can hold, not only the settings shown in the menus`, onclick: pick }, "Change…"),
      el("button", { class: "small", disabled: !j.editable, title: `Take ${x.name} out of ${j.name}`, onclick: go("remove") }, "Remove"),
      el("button", { class: "small", disabled: !j.editable || !x.up, title: "Move up", "aria-label": "Move up", onclick: go("up") }, plain("⬆")),
      el("button", { class: "small", disabled: !j.editable || !x.down, title: "Move down", "aria-label": "Move down", onclick: go("down") }, plain("⬇"))));
  return tr;
}

/** The item picker of place `i` of page `p` (`x`), as the window's: every item a place can hold (`j.items`), narrowed
 *  by the words typed into its filter box, each with the tab of the setting that carries it, the items already in
 *  My Menu greyed out with where they are, and what the camera keeps out; a click puts the item there
 *  (`mymenu_slot` "set"). In the My Menu pop-up, under the button that opened it. */
function showMyMenuPicker(j, p, i, x, button) {
  const list = el("div", { class: "mm-pick-list", role: "listbox", "aria-label": `Items for ${j.name} ${p + 1}, place ${i + 1}` });
  const choose = (code) => () => {
    hideMyMenu(true);
    actAndSay("mymenu_slot", { page: p, item: i, code: x.code, do: "set", to: code });
  };
  const fill = (q) => {
    q = q.trim().toLowerCase();
    const shown = j.items.filter((it) => !q || it.name.toLowerCase().includes(q) || (it.tab || "").toLowerCase().includes(q));
    list.replaceChildren(...shown.map((it) => el("button", { class: "small mm-pick", role: "option", disabled: !!it.in, onclick: choose(it.code),
      title: it.in ? `Already in ${j.name} ${it.in.page}, item ${it.in.item}` : null },
      it.name, it.in ? el("span", { class: "weak" }, `   (in ${j.name} ${it.in.page}, item ${it.in.item})`) : it.tab ? el("span", { class: "weak" }, `   (${it.tab})`) : null)));
    if (!shown.length) list.append(el("span", { class: "weak" }, "No item matches."));
  };
  const filter = el("input", { type: "search", placeholder: "Type to filter the items", "aria-label": "Filter the items", oninput: (e) => fill(e.target.value) });
  fill("");
  const at = button.getBoundingClientRect();
  showMyMenuPopup(`Items for ${j.name} ${p + 1}, place ${i + 1}`,
    [el("div", { class: "strong" }, x.empty ? `Add to ${j.name} ${p + 1}` : `In place of ${x.name}`), filter, j.excluded ? el("div", { class: "small weak" }, j.excluded) : null, list],
    at.left, at.bottom + 2, button);
  filter.focus();
}

/** A row's My Menu items in the pop-up, as the window's right-click menu (or the keyboard's context-menu key) has
 *  them, the focus on the first that can be used. */
function showMyMenu(r, x, y) {
  const from = document.activeElement;
  const name = (state.my_menu && state.my_menu.name) || "My Menu";
  showMyMenuPopup(`${name}: ${r.name}`, myMenuItems(r, () => hideMyMenu(true)), x, y, from);
  const first = $("mymenu").querySelector("button:not(:disabled)");
  if (first) first.focus({ preventScroll: true });
}

/** The control the My Menu pop-up was opened from, to give the focus back to, and where it was opened (to place it
 *  again when the window's size changes). */
let myMenuFrom = null;
let myMenuAt = null;

/** The My Menu pop-up (a row's items, or a place's item picker) at (x, y), named for a screen reader by `label`; it
 *  stays until a choice, a tap elsewhere or Escape. */
function showMyMenuPopup(label, kids, x, y, from) {
  const pop = $("mymenu");
  pop.setAttribute("aria-label", label);
  pop.replaceChildren(...kids.filter(Boolean));
  pop.hidden = false;
  placeAt(pop, x, y);
  myMenuFrom = from || null;
  myMenuAt = { x, y };
}

/** The My Menu pop-up closed; `focusBack`: the focus goes back where it was opened from (Escape, a choice). */
function hideMyMenu(focusBack) {
  const pop = $("mymenu");
  if (pop.hidden) return;
  pop.hidden = true;
  if (focusBack && myMenuFrom && document.contains(myMenuFrom)) myMenuFrom.focus({ preventScroll: true });
  myMenuFrom = null;
}

// --- the Expert pages: Unmapped records and the Record map; a search filters them, as in the window ---

function drawUnmapped(j) {
  const desk = deskOnly("allow_raw_edits");
  const allow = el("input", { type: "checkbox", disabled: desk, title: desk ? "Set in the desktop app" : undefined });
  allow.checked = !!j.allow_raw_edits;
  allow.addEventListener("change", () => act("prefs", { name: "allow_raw_edits", value: allow.checked }));
  const value = (r) => {
    if (!j.editable || r.int === null) return el("span", { class: "mono" + (r.changed ? " edit" : "") }, r.value);
    const input = el("input", { type: "number", step: 1, value: String(r.int), "aria-label": r.hex, class: r.changed ? "edit" : undefined });
    input.addEventListener("change", () => {
      const typed = input.value.trim(), v = Number(typed);
      // a box emptied, or holding no whole number, shows the value again: nothing is written (Number("") is 0)
      if (typed === "" || !Number.isInteger(v)) { input.value = String(r.int); return; }
      if (v === r.int) return;
      // the box may keep the keyboard, so the page is not drawn again under it: the value it compares with is brought
      // up to date at once, and the page drawn anew once the editor has taken it (the edit mark), the focus kept
      act("raw_set", { target: view.target, id: r.id, value: v }, null, { done: () => { r.int = v; }, undo: redraw }).then((done) => {
        // drawn anew only while the box still has the keyboard and holds what was sent (else `act`'s own poll has drawn
        // the page, or digits typed meanwhile would be wiped)
        if (done && document.activeElement === input && input.value === String(v)) redraw();
      });
    });
    return el("div", { class: "drag" }, input);
  };
  return [
    el("div", { class: "head" }, el("h1", {}, "Unmapped records")),
    el("div", { class: "head" }, el("label", { class: "check" }, allow, "Allow raw edits", desk ? el("span", { class: "small weak" }, " (set in the desktop app)") : null),
      // what "unmapped" means, in the editor's own words (`UNMAPPED_PAGE_WORDS`), as the window says it
      el("span", { class: "um-warn" }, j.about)),
    el("hr"),
    (() => { const t = el("table", { class: "egrid" },
      el("thead", {}, el("tr", {}, el("th", {}, "Record"), el("th", {}, "Shape"), el("th", {}, "Value"))),
      el("tbody", {}, ...j.rows.map((r) => el("tr", {}, el("td", { class: "mono" }, r.hex), el("td", {}, r.shape), el("td", {}, value(r))))));
      wireTableGrips(t, "unmapped", [120, 120, 200]); return el("div", { class: "scrollx" }, t); })(),
  ];
}

function drawRecords(j) {
  const filter = (key, label, title) => {
    const b = el("input", { type: "checkbox" });
    b.checked = xp.rm[key];
    b.addEventListener("change", () => { xp.rm[key] = b.checked; redraw(); });
    return el("label", { class: "check", title }, b, label);
  };
  const head = el("div", { class: "head" }, el("h1", {}, j.title), el("span", { class: "vsep" }),
    filter("unmapped", "Only unmapped"), filter("edited", "Only edited", "Records whose value differs from the file as it was opened"),
    el("span", { class: "small weak" }, "Search matches record ids (0x1234), setting names and values. Click a setting to open it; click the shape of a multi-byte record for its bytes."));
  if (!j.rows.length) return [head, el("hr"), el("p", {}, "No records match.")];
  // the records listed, whose bytes Expand all shows (`foldAll`), and its buttons where any has bytes to show
  xp.rm.rows = j.rows;
  if (j.rows.some((r) => r.big)) head.append(foldButtons("Fold every record's bytes", "Show the bytes of every multi-byte record listed"));
  const row = (r) => {
    const open = r.big && xp.rm.open.has(r.id);
    const toggle = () => { if (open) xp.rm.open.delete(r.id); else xp.rm.open.add(r.id); redraw(); };
    return el("tr", { class: r.edited ? "rm-edited" : !r.setting ? "rm-unmapped" : undefined },
      el("td", {}, r.offset), el("td", {}, r.hex),
      r.big ? pressable(el("td", { class: "rm-shape big", "aria-expanded": String(open), title: "Click to show the bytes" }, `${r.shape} ${open ? "▾" : "▸"}`), toggle)
        : el("td", {}, r.shape),
      r.setting
        ? pressable(el("td", { class: "rm-setting", title: `${r.setting.tab} > ${r.setting.group}\n${r.setting.note}` }, r.setting.title), () => openSetting(r.setting))
        : el("td", { class: "rm-setting rm-unmapped", title: j.unmapped_words }, "— unmapped —"),
      open && r.bytes ? el("td", {}, el("pre", { class: "rm-dump" }, r.bytes.dump)) : el("td", {}, r.value),
      el("td", { title: r.raw_full }, r.raw));
  };
  const rmTable = el("table", { class: "egrid rm" },
    el("thead", {}, el("tr", {}, ...["Offset", "Record", "Shape", "Setting", "Value", "Raw"].map((h) => el("th", {}, h)))),
    el("tbody", {}, ...j.rows.map(row)));
  wireTableGrips(rmTable, "records", [80, 100, 100, 200, 160, 160]);
  return [head, el("hr"), el("div", { class: "scrollx" }, rmTable)];
}

/** Render the encrypted Sony FTP transfer settings (`FTPSET.DAT`) page. */
function drawFtp(j) {
  if (!j || !j.open) {
    return [el("p", { class: "weak" }, "No FTP settings file is open.")];
  }
  const slot = j.slot || 0;
  const enc = new TextEncoder();
  const fieldControl = (f) => {
    const fk = `${f.record_id}:${f.slot}`;
    if (f.kind === "text") {
      const shown = !f.sensitive || ftpView.revealAll || ftpView.revealed.has(fk);
      const inp = el("input", {
        type: shown ? "text" : "password",
        value: f.text || "",
        autocomplete: "off",
        spellcheck: "false",
        "aria-label": f.label,
      });
      const count = el("span", { class: "small weak" }, `${enc.encode(inp.value).length}/${f.max_bytes} B`);
      inp.addEventListener("input", () => {
        count.textContent = `${enc.encode(inp.value).length}/${f.max_bytes} B`;
      });
      inp.addEventListener("change", () => {
        if (inp.value !== (f.text || "")) {
          act("ftp_set", { server: slot, record: f.record_id, slot: f.slot, text: inp.value });
        }
      });
      inp.addEventListener("keydown", (e) => {
        if (e.key === "Enter") {
          e.preventDefault();
          inp.blur();
        }
      });
      const toggleBtn = f.sensitive
        ? el("button", {
            type: "button",
            class: "small",
            title: "Toggle showing this masked field",
            onclick: () => {
              if (ftpView.revealed.has(fk)) ftpView.revealed.delete(fk);
              else ftpView.revealed.add(fk);
              redraw();
            },
          }, ftpView.revealAll || ftpView.revealed.has(fk) ? "Hide" : "Show")
        : null;
      return el("div", { class: "ftp-field" }, inp, toggleBtn, count);
    }
    if (f.kind === "uint" || f.kind === "flag") {
      const choices = Array.isArray(f.choices) ? f.choices : [];
      const cur = Number.isFinite(f.uint) ? f.uint : 0;
      if (choices.length > 0) {
        const hasCur = choices.some(([v]) => v === cur);
        const sel = el("select", { "aria-label": f.label },
          ...(hasCur ? [] : [el("option", { value: String(cur) }, `${cur} (current)`)]),
          ...choices.map(([v, lbl]) => el("option", { value: String(v) }, `${lbl} (${v})`)));
        sel.value = String(cur);
        sel.addEventListener("change", () => {
          const v = Number(sel.value);
          if (Number.isInteger(v) && v >= 0) {
            act("ftp_set", { server: slot, record: f.record_id, slot: f.slot, uint: v });
          }
        });
        return el("span", { class: "combo narrow" }, sel);
      }
      const bits = (f.bytes || 4) * 8;
      const maxVal = bits === 8 ? 255 : bits === 16 ? 65535 : 4294967295;
      const num = el("input", {
        type: "number",
        min: "0",
        max: String(maxVal),
        step: "1",
        value: String(cur),
        "aria-label": f.label,
      });
      num.addEventListener("change", () => {
        const v = Number(num.value);
        if (Number.isInteger(v) && v >= 0 && v <= maxVal) {
          act("ftp_set", { server: slot, record: f.record_id, slot: f.slot, uint: v });
        } else {
          num.value = String(cur);
        }
      });
      return num;
    }
    return el("span", { class: "mono small weak" }, f.raw_hex || "");
  };

  const fieldsTable = (fields) => {
    const showIds = !!j.record_ids;
    const cols = showIds ? ["Record", "Field", "Value", ""] : ["Field", "Value", ""];
    const t = el("table", { class: "egrid" },
      el("thead", {}, el("tr", {}, ...cols.map((h) => el("th", {}, h)))),
      el("tbody", {}, ...fields.map((f) => el("tr", {},
        showIds ? el("td", { class: "mono small" }, f.id_hex) : null,
        el("td", { class: f.changed ? "edit" : undefined }, f.label),
        el("td", {}, fieldControl(f)),
        el("td", {}, f.changed ? el("button", {
          type: "button",
          class: "small",
          title: "Revert this field",
          onclick: () => act("ftp_revert", { server: slot, record: f.record_id, slot: f.slot }),
        }, plain("↩")) : null)))));
    return el("div", { class: "scrollx" }, t);
  };

  const head = el("div", { class: "head" },
    el("h1", {}, "FTP Settings"),
    el("strong", {}, j.name || "FTPSET.DAT"),
    el("span", { class: "small weak" }, `${j.model || ""} · firmware ${j.firmware || ""} · ${j.records || 0} record(s)`),
    j.edits ? el("span", { class: "edit" }, `${j.edits} unsaved edit(s)`) : null);

  const revealChk = el("input", { type: "checkbox" });
  revealChk.checked = !!ftpView.revealAll;
  revealChk.addEventListener("change", () => {
    ftpView.revealAll = revealChk.checked;
    redraw();
  });

  const bar = el("div", { class: "ftp-bar" },
    el("button", { type: "button", onclick: () => askFtpDownload(j.name) }, "Download Encrypted…"),
    j.has_helper ? el("button", { type: "button", disabled: !!j.busy, onclick: () => act("ftp_read") }, plain("⬇ Read FTP from camera")) : null,
    j.has_helper ? el("button", {
      type: "button",
      disabled: !!j.busy,
      onclick: async () => {
        if (await ask("Write FTP settings to camera", "Write the current FTP transfer settings to the connected camera? It updates server profiles and settings in memory without rebooting.", "Write FTP to camera")) {
          act("ftp_write");
        }
      },
    }, plain("⬆ Write FTP to camera…")) : null,
    j.edits > 0 ? el("button", { type: "button", onclick: () => act("ftp_revert_all") }, plain("↩ Revert all")) : null,
    el("button", { type: "button", onclick: () => act("ftp_close") }, "Close FTP"),
    el("label", { class: "check", title: "Sensitive fields (credentials and long paths) are masked by default" }, revealChk, "Reveal masked fields"));

  const out = [
    head,
    bar,
    el("p", { class: "small weak" }, "CASE decryption keys and passwords stay in memory only and are never saved to disk or logs."),
    el("hr"),
  ];

  const servers = Array.isArray(j.servers) ? j.servers : [];
  if (servers.length > 0) {
    out.push(el("div", { class: "strong" }, `FTP Server Profiles (${servers.length} slots)`));
    out.push(el("div", { class: "ftp-servers" }, ...servers.map((s) => el("button", {
      type: "button",
      class: "sel" + (s.index === slot ? " on" : "") + (s.edits > 0 ? " edit" : ""),
      onclick: () => {
        ftpView.slot = s.index;
        redraw();
      },
    }, s.edits > 0 ? `${s.label}: ${s.summary} (${s.edits})` : `${s.label}: ${s.summary}`))));
    out.push(fieldsTable(j.server_fields || []));
  }

  const general = Array.isArray(j.general_fields) ? j.general_fields : [];
  if (general.length > 0) {
    const genDetails = el("details", { class: "grp", open: servers.length === 0 },
      el("summary", {}, `General FTP Settings (${general.length})`),
      fieldsTable(general));
    out.push(genDetails);
  }
  return out;
}

