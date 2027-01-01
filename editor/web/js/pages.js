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

/** Recall a memory into the live settings, or register them into it; then say what was copied, with Undo. */
async function copySet(what, memory, label, filter, slotAny = false) {
  const only = wholeSets.onlyShown && !!filter;
  // `shown` narrows the copy to the search and tab given
  const j = await act(what, { memory, ...(slotAny && !only ? { slot_any: true } : {}), ...(only ? { ...filter, shown: true } : {}) });
  if (!j) return;
  const n = typeof j.n === "number" ? `${j.n} value(s) copied` : "copied";
  // and the settings a file here holds in another shape, which the copy left alone (the editor's `message`)
  toast(`${label}: ${n}${only ? ", only the rows shown" : ", the whole set"}.${j.message ? " " + j.message : ""}`, true);
}

/** Open a cell picker on Memories for any editable cell (`Live` or memory slot), reusing Compare's picker UI. */
async function memPickCell(r, cell, section, colName, liveMenu, td) {
  cmpHideMenu();
  if (typeof hideMyMenu === "function") hideMyMenu(false);
  const was = cmp.pick;
  cmpPickClose();
  const pickKey = (cell && cell.key) || r.key;
  const colTuple = (section === 0 && liveMenu) ? ["a", 0, liveMenu] : ["a", section];
  if (was && was.key === pickKey && was.col[0] === "a" && was.col[1] === section && (was.col[2] || null) === (colTuple[2] || null)) return;
  const rect = td ? td.getBoundingClientRect() : { left: 8, bottom: 80 };
  const box = el("div", { class: "cmp-picker", role: "dialog", "aria-label": `${r.name}, ${colName}` });
  if (typeof wireCmpPickerTrap === "function") wireCmpPickerTrap(box);
  document.body.append(box);
  cmp.pick = { box, key: pickKey, mainKey: r.key, col: colTuple, colId: `a:${section}`, mem: true, name: colName, x: rect.left, y: rect.bottom + 2, keys: true, from: td, focused: false };
  placeAt(box, cmp.pick.x, cmp.pick.y);
  memView.kept = r.key;
  await cmpPickRefresh();
}

/** Open a setting from Memories directly in Edit in its section's menu. */
async function memOpenInEdit(r, section, tab, group) {
  cmpHideMenu();
  cmpPickClose();
  const liveOk = section === 0 && r.live && r.live.stored !== false;
  const memOk = section >= 1 && r.in_sets !== false;
  view.target = (liveOk || memOk) ? section : 0;
  await openSetting({ tab, group, key: r.key });
}

/** Right-click context menu for a Memories table cell (`Change…`, `Copy to …`, `Open in Edit`, `Revert`). */
function memCellMenu(j, r, cell, section, colName, tab, group, liveMenu, td) {
  if (!cell || cell.stored === false) return [];
  const items = [];
  if (cell.text_full && cell.text_full !== cell.text) {
    items.push(cell.text_full, "-");
  }
  if (j.editable && cell.editable) {
    items.push(["Change…", "Choose another value here", () => memPickCell(r, cell, section, colName, liveMenu, td)]);
  }
  if (j.editable) {
    const isCompare = j.mode === "compare";
    const baseOthers = isCompare ? (j.cols || []) : (j.visible_cols || [[0, "Live settings"], ...(j.cols || [])]);
    const others = baseOthers.filter(([sec]) => sec !== section);
    const modeExtra = liveMenu ? { mode: liveMenu } : {};
    for (const [dst, dstName] of others) {
      if (dst === 0 && r.live && r.live.stored === false) continue;
      if (dst !== 0 && r.in_sets === false) continue;
      items.push([`Copy to ${dstName}`, `Put value from ${colName} into ${dstName}`, () => {
        if (section === 0 || dst === 0) return act("memory_copy", { key: r.key, from: section, to: dst, ...modeExtra });
        return act("memory_copy", { key: r.key, from: section, to: dst, pair: true, ...modeExtra });
      }]);
    }
  }
  items.push([`Open in Edit: ${colName}`, "Open this setting in Edit, in this column's set", () => memOpenInEdit(r, section, tab, group)]);
  if (j.editable && cell.edited) {
    items.push(["Revert", null, () => act("revert", { target: section, key: (cell && cell.key) || r.key, src: "a" })]);
  }
  return items;
}

/** Execute whole-slot recall (`sec -> Live`) or register (`Live -> sec`), supporting both dial and non-dial banks. */
async function slotWholeAction(sec, name, isRecall, dialList) {
  const isDial = Array.isArray(dialList) && dialList.some(([s]) => s === sec);
  const label = isRecall ? `Recall ${name} → Live` : `Save Live → ${name}`;
  const what = isRecall ? "recall" : "register";
  const j = await act(what, { memory: sec, ...(isDial ? {} : { slot_any: true }) });
  if (!j) return;
  const n = typeof j.n === "number" ? `${j.n} value(s) copied` : "copied";
  toast(`${label}: ${n}, the whole set.${j.message ? " " + j.message : ""}`, true);
}

/** Copy a list of Memories rows between two sections on File A (`Live` or slot). */
async function memCopyRows(keys, fromSec, toSec, liveMenu, label) {
  const fromCol = (fromSec === 0 && liveMenu) ? ["a", 0, liveMenu] : ["a", fromSec];
  const toCol = (toSec === 0 && liveMenu) ? ["a", 0, liveMenu] : ["a", toSec];
  const j = await act("copy_rows", { from: fromCol, to: toCol, keys, ...(liveMenu ? { menu: liveMenu } : {}) });
  if (!j) return;
  const n = typeof j.n === "number" ? `${j.n} row(s) copied` : "copied";
  toast(`${label}: ${n}.${j.message ? " " + j.message : ""}`, true);
}

/** The Memories page: mode banks, selectable preset slot cards (`Live (Reference)` + per-slot actions),
 *  focused 2-column `Live` vs. selected slot inspector with unambiguous `⇄` gutter, and `Compare ↗` handoff. */
function drawMemories(j) {
  const kids = [el("div", { class: "head" }, el("h1", {}, j.title)), el("p", { class: "small weak" }, j.intro)];
  const filter = memView.q ? { q: memView.q } : null;
  const isCompare = j.mode === "compare";
  const allCols = j.cols || [];
  const activeBankObj = Array.isArray(j.banks) ? (j.banks.find((b) => b.active) || j.banks[0]) : null;
  const bankSecs = (activeBankObj && Array.isArray(activeBankObj.sections) && activeBankObj.sections.length)
    ? activeBankObj.sections
    : allCols.map(([s]) => s);
  const allBankCols = [0, ...bankSecs];
  const selectedSec = !isCompare
    ? ((j.selected && allCols.some(([s]) => s === j.selected))
      ? j.selected
      : (!Array.isArray(memView.slots) && memView.selected && allCols.some(([s]) => s === memView.selected))
        ? memView.selected
        : null)
    : null;
  const activeCols = !isCompare
    ? (Array.isArray(j.active_cols)
      ? j.active_cols
      : (Array.isArray(memView.slots)
        ? allBankCols.filter((s) => memView.slots.includes(s))
        : (selectedSec ? [0, selectedSec] : allBankCols)))
    : allCols.map(([s]) => s);
  const setBankColumns = (bankId, secs, nextCols) => {
    const full = [0, ...secs];
    memView.bank = bankId;
    memView.kept = null;
    if (!nextCols) {
      memView.slots = null;
      memView.selected = null;
    } else {
      const norm = full.filter((s) => nextCols.includes(s));
      const mems = norm.filter((s) => s > 0);
      if (norm.length === full.length && norm.every((s, idx) => s === full[idx])) {
        memView.slots = null;
        memView.selected = null;
      } else {
        memView.slots = norm;
        memView.selected = (mems.length === 1 && norm.includes(0)) ? mems[0] : null;
      }
    }
    redraw();
  };

  // 1. Compare-style Shooting Mode bar (`Stills: | Live | 1 | 2 | 3`, `Movie: | Live | 1 | 2 | 3`, …) + Compare handoff
  if (Array.isArray(j.banks) && j.banks.length) {
    const liveShort = j.live_only_label || "Live";
    const emptySecs = new Set((j.summary || []).filter((c) => c.empty && !c.edited_count).map((c) => c.section));
    const allKnownSecs = [0, ...j.banks.flatMap((b) => Array.isArray(b.sections) ? b.sections : [])];
    const applyCrossCols = (nextRaw) => {
      const norm = allKnownSecs.filter((s, idx) => allKnownSecs.indexOf(s) === idx && nextRaw.includes(s));
      if (!norm.length) {
        memView.selected = null;
        memView.slots = [];
        memView.kept = null;
        redraw();
        return;
      }
      const mems = norm.filter((s) => s > 0);
      const singleBank = mems.length ? j.banks.find((b) => mems.every((s) => (b.sections || []).includes(s))) : null;
      if (singleBank) {
        setBankColumns(singleBank.id, singleBank.sections || [], norm);
      } else {
        memView.bank = "dial";
        memView.selected = null;
        memView.slots = norm;
        memView.kept = null;
        redraw();
      }
    };
    const bankBar = el("div", { class: "mem-banks" }, el("strong", {}, "Shooting Mode:"));
    for (const b of j.banks) {
      const bSecs = Array.isArray(b.sections) ? b.sections : [];
      const bFull = [0, ...bSecs];
      const allOn = bFull.every((s) => activeCols.includes(s));
      const modeTitle = `${b.mode || b.label}:`;
      const modeBtn = el("button", {
        type: "button",
        class: "sel cmp-pick-mode" + (allOn ? " on" : ""),
        "data-ctl": `mem-bank:${b.id}`,
        "aria-pressed": String(allOn),
        title: `Toggle all ${b.mode || b.label} columns (Alt-click: solo ${b.mode || b.label})`,
        onclick: (e) => {
          if (e && e.altKey) {
            setBankColumns(b.id, bSecs, null);
            return;
          }
          if (allOn) {
            const without = activeCols.filter((s) => !bSecs.includes(s) && (s !== 0 || activeCols.some((o) => o > 0 && !bSecs.includes(o))));
            applyCrossCols(without);
          } else {
            applyCrossCols([0, ...activeCols, ...bSecs]);
          }
        },
      }, modeTitle);

      const liveOn = bSecs.some((s) => activeCols.includes(s)) ? activeCols.includes(0) : (activeCols.length === 1 && activeCols[0] === 0 && b.id === (j.bank || "dial"));
      const liveBtn = el("button", {
        type: "button",
        class: "sel" + (liveOn ? " on" : ""),
        "data-ctl": `mem-col:${b.id}:0`,
        "aria-pressed": String(liveOn),
        title: `Toggle ${liveShort} column`,
        onclick: () => {
          if (activeCols.includes(0)) {
            applyCrossCols(activeCols.filter((s) => s !== 0));
          } else {
            applyCrossCols([0, ...activeCols]);
          }
        },
      }, liveShort);

      const slotMeta = Array.isArray(b.slot_labels) && b.slot_labels.length === bSecs.length
        ? b.slot_labels
        : bSecs.map((s, idx) => {
            const found = allCols.find(([cs]) => cs === s);
            return [s, String(idx + 1), found ? found[1] : `Memory ${idx + 1}`];
          });
      const slotBtns = slotMeta.map(([sec, shortLbl, longName]) => {
        const on = activeCols.includes(sec);
        const isEmpty = emptySecs.has(sec);
        const tip = `Toggle ${longName} column (Alt-click: solo)` + (isEmpty ? `\n\n${emptySlotTip()}` : "");
        return el("button", {
          type: "button",
          class: "sel" + (on ? " on" : "") + (isEmpty ? " cmp-slot-empty" : ""),
          "data-ctl": `mem-col:${b.id}:${sec}`,
          "aria-pressed": String(on),
          title: tip,
          onclick: (e) => {
            if (e && e.altKey) {
              applyCrossCols([sec]);
              return;
            }
            if (activeCols.includes(sec)) {
              applyCrossCols(activeCols.filter((s) => s !== sec));
            } else {
              applyCrossCols([...activeCols, sec]);
            }
          },
        }, shortLbl);
      });

      bankBar.append(el("span", { class: "cmp-pick-grp" }, modeBtn, liveBtn, ...slotBtns));
    }
    if (bankSecs.length) {
      const liveMenu = activeBankObj && activeBankObj.menu ? activeBankObj.menu : null;
      bankBar.append(el("span", { class: "vsep" }));
      bankBar.append(el("button", {
        "data-ctl": "mem-compare-all",
        title: "Open Live and every slot in this bank side by side in Compare",
        onclick: () => {
          cmp.cols = [liveMenu ? ["a", 0, liveMenu] : ["a", 0], ...bankSecs.map((s) => ["a", s])];
          cmp.cursor = null;
          cmpSetMode("compare");
        },
      }, "Compare all slots in Compare ↗"));
    }
    kids.push(bankBar);
  }

  // 2. Top Preset Slot Cards Strip (`Live (Reference)` + selectable bank slot cards; empty overview omitted)
  const renderCardBody = (card) => {
    const out = [];
    const dimEmpty = !!(card.empty && !card.edited_count);
    if (card.shoot_mode || (card.exposure && card.exposure.length)) {
      const hero = el("div", { class: "mem-hud-hero" });
      if (card.shoot_mode) {
        const sm = card.shoot_mode;
        hero.append(el("span", {
          class: "mem-mode-box" + (sm.edited ? " edited" : (!dimEmpty && sm.differs) ? " diff" : ""),
          title: `Shoot Mode: ${sm.text}`,
        }, sm.caption));
      }
      if (card.exposure && card.exposure.length) {
        const expStrip = el("div", { class: "mem-exp-strip" });
        for (const it of card.exposure) {
          expStrip.append(el("span", {
            class: "mem-exp-cell" + (it.edited ? " edited" : (!dimEmpty && it.differs) ? " diff" : "") + (dimEmpty || it.text === "—" ? " weak" : ""),
            title: `${it.caption}: ${it.text}`,
          }, it.edited ? plain("✏ " + it.text) : it.text));
        }
        hero.append(expStrip);
      }
      out.push(hero);
    }
    const topTraits = (card.hud || []).slice(0, 4);
    if (topTraits.length) {
      const grid = el("div", { class: "mem-hud-grid" });
      for (const it of topTraits) {
        grid.append(el("div", { class: "mem-hud-cell", title: `${it.caption}: ${it.text}` },
          el("span", { class: "mem-card-cap" }, it.caption),
          el("span", { class: "mem-card-val" + (it.edited ? " edited" : dimEmpty ? " inactive" : it.differs ? " diff" : "") }, it.edited ? plain("✏ " + it.text) : it.text)));
      }
      out.push(grid);
    }
    return out;
  };
  const hasCardItems = Array.isArray(j.summary) && j.summary.some((card) =>
    !!card.shoot_mode || (card.hud && card.hud.length > 0) || (card.exposure && card.exposure.length > 0));
  if (hasCardItems) {
    const cardEls = [];
    if (!isCompare && j.live_summary && (j.live_summary.shoot_mode || (j.live_summary.hud || []).length > 0 || (j.live_summary.exposure || []).length > 0)) {
      const live = j.live_summary;
      const liveOff = !activeCols.includes(0);
      cardEls.push(el("div", { class: "mem-card live-ref" + (live.edited_count ? " edited" : "") + (liveOff ? " dim-off" : "") },
        el("div", { class: "mem-card-head" },
          el("span", {}, (!live.name || live.name === "Live settings") ? "Live Settings (Baseline)" : live.name),
          el("span", { class: "mem-card-badges" },
            el("span", { class: "mem-empty-badge" }, "Baseline"),
            live.edited_count ? el("span", { class: "mem-card-ed" }, plain(`✏ ${live.edited_count}`)) : null)),
        ...renderCardBody(live),
        el("div", { class: "mem-card-actions live-foot" }, el("span", { class: "small weak" }, "Active camera baseline"))));
    }
    for (const card of j.summary) {
      const isSel = selectedSec === card.section;
      const slotOff = !isCompare && !activeCols.includes(card.section);
      const selectCard = () => {
        if (isCompare) return;
        const isAlreadySolo = activeCols.length === 2 && activeCols[0] === 0 && activeCols[1] === card.section;
        setBankColumns(j.bank || (activeBankObj && activeBankObj.id) || "dial", bankSecs, (isAlreadySolo && allCols.length > 1) ? null : [0, card.section]);
      };
      const emptyUnedited = !!(card.empty && !card.edited_count);
      const diffTxt = emptyUnedited ? "" : (card.diff_count > 0 ? `${card.diff_count} differ` : (card.diff_count === 0 ? "Same" : ""));
      const bodyRows = renderCardBody(card);
      const recallBtn = el("button", {
        class: "small",
        "data-ctl": `mem-recall:${card.section}`,
        disabled: !j.editable || emptyUnedited,
        title: emptyUnedited ? emptySlotTip() : `Recall all settings stored in ${card.name} into Live settings`,
        onclick: (e) => { e.stopPropagation(); slotWholeAction(card.section, card.name, true, j.dial); },
      }, "Load into Live");
      const saveBtn = el("button", {
        class: "small",
        "data-ctl": `mem-save:${card.section}`,
        disabled: !j.editable,
        title: `Store current Live settings into ${card.name}`,
        onclick: (e) => { e.stopPropagation(); slotWholeAction(card.section, card.name, false, j.dial); },
      }, "Save Live Here");
      const cardEl = el("div", {
        class: "mem-card slot" + (isSel ? " selected" : "") + (card.edited_count ? " edited" : "") + (slotOff ? " dim-off" : ""),
        "data-ctl": `mem-slot:${card.section}`,
        role: isCompare ? undefined : "button",
        tabindex: isCompare ? undefined : "0",
        "aria-pressed": isCompare ? undefined : String(isSel),
        title: isCompare ? undefined : (isSel && allCols.length > 1 ? "Click to show all slots side by side again" : `Click to solo ${card.name} beside Live`),
        onclick: isCompare ? undefined : selectCard,
        onkeydown: isCompare ? undefined : (e) => {
          if (e.target && e.target.tagName === "BUTTON") return;
          if (e.key === "Enter" || e.key === " ") { e.preventDefault(); selectCard(); }
        },
      },
        el("div", { class: "mem-card-head" },
          el("span", {}, card.name),
          el("span", { class: "mem-card-badges" },
            isSel ? el("span", { class: "mem-card-sel" }, allCols.length > 1 ? "● Selected (click to show all)" : "● Selected") : null,
            card.empty ? el("span", { class: "mem-empty-badge", title: emptySlotTip() }, "Not set up on camera") : null,
            diffTxt ? el("span", { class: "mem-card-diff" }, diffTxt) : null,
            card.edited_count ? el("span", { class: "mem-card-ed" }, plain(`✏ ${card.edited_count}`)) : null)),
        ...bodyRows,
        emptyUnedited ? el("p", { class: "mem-empty-note" }, `Save to this slot once on the camera${(state && state.memory_register_path) ? ` (${state.memory_register_path})` : ""} to turn it on.`) : null,
        !isCompare ? el("div", { class: "mem-card-actions", onclick: (e) => e.stopPropagation() }, recallBtn, saveBtn) : null);
      cardEls.push(cardEl);
    }
    kids.push(el("details", { open: true, class: "mem-overview" },
      el("summary", { class: "small strong" }, selectedSec && allCols.length > 1
        ? "Slot overview — soloing selected slot (click card again to show all)"
        : "Slot overview — all slots shown side by side below (click a card to solo one)"),
      el("div", { class: "mem-summary" }, ...cardEls)));
  } else if (!isCompare && allCols.length > 0) {
    const slotBar = el("div", { class: "mem-slot-bar" }, el("strong", {}, "Slots:"));
    if (allCols.length > 1) {
      const allBtn = selButton(selectedSec === null, "All", () => {
        memView.selected = null;
        memView.kept = null;
        redraw();
      });
      slotBar.append(allBtn);
    }
    for (const [sec, name] of allCols) {
      const slotBtn = selButton(sec === selectedSec, name, () => {
        memView.selected = (selectedSec === sec && allCols.length > 1) ? null : sec;
        memView.kept = null;
        redraw();
      });
      slotBtn.dataset.ctl = `mem-slot:${sec}`;
      slotBar.append(slotBtn);
    }
    const selCol = selectedSec ? allCols.find(([s]) => s === selectedSec) : null;
    if (selCol) {
      const [sSec, sName] = selCol;
      slotBar.append(el("span", { class: "vsep" }),
        el("button", { class: "small", disabled: !j.editable, onclick: () => slotWholeAction(sSec, sName, true, j.dial) }, "Load into Live"),
        el("button", { class: "small", disabled: !j.editable, onclick: () => slotWholeAction(sSec, sName, false, j.dial) }, "Save Live Here"));
    }
    kids.push(slotBar);
  }

  // 3. All | Diffs | Same filter pills + Category filter chips
  const curDf = j.diff_filter || (j.only_diff ? "diffs" : "all");
  const dfBar = el("div", { class: "mem-actions mem-diff-bar" });
  for (const [fKey, fLbl, fTip] of [
    ["all", "All", "Show every stored setting (both differing and matching)"],
    ["diffs", "Diffs", "Show only settings that differ across the shown columns"],
    ["same", "Same", "Show only settings that match across the shown columns"],
  ]) {
    const on = curDf === fKey;
    dfBar.append(el("button", {
      type: "button",
      class: "sel" + (on ? " on" : ""),
      "data-ctl": `mem-df:${fKey}`,
      "aria-pressed": String(on),
      title: fTip,
      onclick: () => {
        memView.diffFilter = fKey;
        memView.only = fKey === "diffs" ? true : (fKey === "all" ? false : null);
        memView.kept = null;
        redraw();
      },
    }, fLbl));
  }
  kids.push(dfBar);
  if (Array.isArray(j.tabs) && j.tabs.length > 1) {
    const allTabNames = j.tabs.map((t) => t.name);
    const activeTabSet = Array.isArray(j.tabs_active)
      ? new Set(j.tabs_active)
      : (j.tab ? new Set([j.tab]) : new Set(allTabNames));
    const allTabsOn = activeTabSet.size === allTabNames.length;
    const allTabBtn = el("button", {
      type: "button",
      class: "sel" + (allTabsOn ? " on" : ""),
      "data-ctl": "mem-tab:all",
      "aria-pressed": String(allTabsOn),
      title: allTabsOn ? "Toggle all categories off" : "Toggle all categories on",
      onclick: () => { memView.tab = null; memView.tabs = allTabsOn ? [] : null; redraw(); },
    }, `All (${j.total_rows || 0})`);
    const tabBar = el("div", { class: "mem-tabs" },
      el("span", { class: "small weak" }, "Category:"),
      allTabBtn);
    for (const t of j.tabs) {
      const on = activeTabSet.has(t.name);
      tabBar.append(el("button", {
        type: "button",
        class: "small mem-tab-btn" + (on ? " on" : ""),
        "data-ctl": `mem-tab:${t.name}`,
        "aria-pressed": String(on),
        title: `Toggle ${t.name} category (Alt-click: solo ${t.name})`,
        onclick: (e) => {
          memView.tab = null;
          if (e && e.altKey) {
            memView.tabs = [t.name];
          } else if (on) {
            memView.tabs = allTabNames.filter((nm) => activeTabSet.has(nm) && nm !== t.name);
          } else {
            const next = allTabNames.filter((nm) => activeTabSet.has(nm) || nm === t.name);
            memView.tabs = next.length === allTabNames.length ? null : next;
          }
          redraw();
        },
      }, el("span", { class: "mem-tab-dot", style: { "--c": t.color } }), `${t.name} (${t.count})`));
    }
    kids.push(tabBar);
  }
  if (memView.q) {
    kids.push(el("p", { class: "small weak" }, `The settings that match "${memView.q}". `,
      el("button", { class: "small", onclick: () => $("b-clear").click() }, "Show all")));
  }
  if (!activeCols.length) return [kids[0], el("p", {}, "Pick at least one column above.")];
  if (!j.groups.length) {
    const emptyMsg = (Array.isArray(j.tabs_active) && j.tabs_active.length === 0)
      ? "Pick at least one category above."
      : curDf === "same"
        ? "No settings hold the same value across all shown columns here."
        : (j.only_diff ? (isCompare ? "These shooting-mode memory slots agree on all shown settings." : "No memory holds another value than the live settings here.") : "No settings match.");
    return [...kids, el("p", {}, emptyMsg)];
  }
  kids[0].append(foldButtons("Fold every group", "Open every group"));
  if (memView.q !== memView.seenQ) {
    if (memView.q) for (const g of j.groups) memView.closed.delete(`${g.tab} > ${g.group}`);
    memView.seenQ = memView.q;
  }

  const liveMenu = !isCompare ? (j.live_menu || (activeBankObj && !j.all && activeBankObj.menu) || null) : null;
  const allColsMap = new Map([[0, "Live settings"], ...allCols]);
  const shownSectionList = !isCompare ? activeCols : allCols.map(([s]) => s);
  const baseSec = shownSectionList[0] ?? 0;
  const baseColName = baseSec === 0 ? "Live settings" : (allColsMap.get(baseSec) || `Set ${baseSec}`);
  const rhsCols = !isCompare ? shownSectionList.slice(1).map((s) => [s, allColsMap.get(s) || `Set ${s}`]) : allCols;
  const visibleCols = !isCompare ? shownSectionList.map((s) => [s, allColsMap.get(s) || `Set ${s}`]) : allCols;
  const buildCopyMenuItems = (rowKeys, prefixLabel) => {
    const out = [];
    for (const [fromSec, fromName] of visibleCols) {
      for (const [toSec, toName] of visibleCols) {
        if (fromSec === toSec) continue;
        const shortFrom = fromSec === 0 ? "Live" : fromName;
        const shortTo = toSec === 0 ? "Live" : toName;
        const msg = prefixLabel ? `${prefixLabel}: ${shortFrom} → ${shortTo}` : `${shortFrom} → ${shortTo}`;
        out.push([`${fromName} → ${toName}`, null, () => memCopyRows(rowKeys, fromSec, toSec, liveMenu, msg)]);
      }
    }
    return out;
  };
  const names = new Map(visibleCols);
  const cellTitle = (c) => [c.text_full, c.inactive_why, c.why, c.was !== undefined ? `was ${c.was || "(empty)"}` : null, c.editable ? "Click to change this value; right-click for more" : null].filter(Boolean).join("\n\n") || null;
  const makeCellTd = (r, c, sec, colName, differs, tab, group) => {
    const td = el("td", {
      class: "mem-td" + (c.editable ? " take" : ""),
      "data-cell-key": r.key,
      "data-col": `a:${sec}`,
      title: cellTitle(c),
    }, el("span", { class: "mem-cell" }, memValue(c, differs)));
    if (j.editable && c.editable) {
      pressable(td, () => memPickCell(r, c, sec, colName, liveMenu, td));
      td.setAttribute("aria-label", `${r.name}, ${colName}: ${c.text}. Change`);
    }
    td.addEventListener("contextmenu", (e) => {
      e.preventDefault();
      const items = memCellMenu({ ...j, visible_cols: visibleCols }, r, c, sec, colName, tab, group, liveMenu, td);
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
    const baseHeadLbl = baseSec === 0 ? "Live" : (allColsMap.get(baseSec) || `Set ${baseSec}`);
    headCols = [el("th", {}, baseHeadLbl), ...rhsCols.flatMap(([, n], idx) => {
      const leftName = idx === 0 ? baseColName : rhsCols[idx - 1][1];
      return [
        j.editable ? el("th", { class: "cmp-gap", title: `Copy between ${leftName} and ${n}` }, "⇄") : null,
        el("th", {}, n),
      ];
    }).filter(Boolean)];
    const colDefW = rhsCols.length > 1 ? 136 : 160;
    const gapDefW = rhsCols.length > 1 ? 42 : 48;
    defaults = [200, 120, ...rhsCols.flatMap(() => (j.editable ? [gapDefW, colDefW] : [colDefW]))];
    totalSpan = 1 + headCols.length;
  }

  const memCopyCols = visibleCols.map(([sec, nm]) => ({ sec, name: nm, editable: true }));
  const openMemCopyMenu = (btn, rowKeys, prefixLabel) => {
    openCopyPairMenu(btn, memCopyCols, (fromCol, toCols) => {
      const shortFrom = fromCol.sec === 0 ? "Live" : fromCol.name;
      for (const toCol of toCols) {
        const shortTo = toCol.sec === 0 ? "Live" : toCol.name;
        const msg = prefixLabel ? `${prefixLabel}: ${shortFrom} → ${shortTo}` : `${shortFrom} → ${shortTo}`;
        memCopyRows(rowKeys, fromCol.sec, toCol.sec, liveMenu, msg);
      }
    });
  };
  const allShownKeys = j.groups.flatMap((g) => g.rows.map((r) => r.key));
  const canCopyShown = j.editable && !isCompare && visibleCols.length >= 2 && allShownKeys.length > 0;
  const cardTargets = Array.isArray(j.card_preset_targets) ? j.card_preset_targets : [];
  const canExportCard = j.editable && cardTargets.length > 0;
  if (canCopyShown || canExportCard) {
    const actRow = el("div", { class: "mem-actions" });
    if (canCopyShown) {
      actRow.append(el("button", {
        class: "small",
        type: "button",
        "aria-haspopup": "menu",
        title: `Copy only the ${allShownKeys.length} shown rows between Live and shown memory slots`,
        onclick: (e) => {
          e.stopPropagation();
          openMemCopyMenu(e.currentTarget, allShownKeys, "");
        },
      }, `Copy shown rows (${allShownKeys.length}) ▾`));
    }
    if (canExportCard) {
      const secModeMap = new Map();
      if (Array.isArray(j.banks)) {
        for (const b of j.banks) {
          for (const s of (b.sections || [])) {
            if (b.mode) secModeMap.set(s, b.mode);
          }
        }
      }
      const exportSources = [[0, "Live settings"], ...allCols];
      const openExportPresetMenu = (btn) => {
        if (cmpMenuBox && cmpMenuFrom === btn) { cmpHideMenu(true); return; }
        cmpHideMenu();
        let fromIdx = 0;
        const box = el("div", { class: "cmp-menu copy-split-menu", role: "menu" });
        const renderExport = (focusCol = null) => {
          const fromList = el("div", { class: "copy-split-list", "data-split-col": "from" });
          exportSources.forEach(([sec, nm], fi) => {
            const active = fi === fromIdx;
            fromList.append(el("button", {
              type: "button",
              role: "menuitemradio",
              class: active ? "on" : null,
              "aria-checked": String(active),
              onclick: (ev) => { ev.stopPropagation(); fromIdx = fi; renderExport("from"); },
            }, el("span", { class: "menu-lbl" }, `${active ? "●" : "○"} ${nm}`)));
          });
          const toList = el("div", { class: "copy-split-list", "data-split-col": "to" });
          const [fromSec] = exportSources[fromIdx] || [0];
          const fromMode = fromSec > 0 ? (secModeMap.get(fromSec) || null) : null;
          const matchingTargets = fromMode ? cardTargets.filter((t) => !t.mode || t.mode === fromMode) : cardTargets;
          for (const t of (matchingTargets.length ? matchingTargets : cardTargets)) {
            toList.append(el("button", {
              type: "button",
              role: "menuitem",
              title: `Download ${t.name} (${t.file})`,
              onclick: () => {
                cmpHideMenu(true);
                downloadAnswer("export_card_preset", { from: fromSec, slot: t.slot }, t.file);
              },
            }, el("span", { class: "menu-lbl" }, `→ ${t.name} (${t.file})`)));
          }
          box.replaceChildren(el("div", { class: "copy-split-cols" },
            el("div", { class: "copy-split-col" }, el("div", { class: "small weak strong" }, "From"), fromList),
            el("div", { class: "copy-split-sep" }),
            el("div", { class: "copy-split-col" }, el("div", { class: "small weak strong" }, "Export as"), toList)));
          if (focusCol === "from") {
            const fb = fromList.querySelector('button[aria-checked="true"]') || fromList.querySelector("button:not(:disabled)");
            if (fb) fb.focus({ preventScroll: true });
          } else if (focusCol === "to") {
            const tb = toList.querySelector("button:not(:disabled)");
            if (tb) tb.focus({ preventScroll: true });
          }
        };
        renderExport();
        document.body.append(box);
        const r = btn.getBoundingClientRect();
        placeAt(box, r.left, r.bottom + 2);
        const firstTo = box.querySelector('[data-split-col="to"] button:not(:disabled)');
        if (firstTo) firstTo.focus({ preventScroll: true });
        cmpMenuBox = box;
        cmpMenuAt = Date.now();
        cmpMenuFrom = btn;
        btn.setAttribute("aria-expanded", "true");
        syncWebPopupOpenClass();
      };
      actRow.append(el("button", {
        class: "small",
        type: "button",
        "data-ctl": "mem-export-card-preset",
        "aria-haspopup": "menu",
        title: "Download Live or any memory slot as a standalone memory-card preset file",
        onclick: (e) => {
          e.stopPropagation();
          openExportPresetMenu(e.currentTarget);
        },
      }, "Export card preset ▾"));
    }
    kids.push(actRow);
  }
  const body = el("tbody");
  for (const g of j.groups) {
    const key = `${g.tab} > ${g.group}`;
    const name = el("span", { class: "mem-fold", title: "Click to fold or show this group's settings" }, "");
    const grpKeys = g.rows.map((r) => r.key);
    const grpCopyBtn = (j.editable && !isCompare && visibleCols.length >= 2 && grpKeys.length) ? el("button", {
      class: "small cmp-group-copy",
      type: "button",
      "aria-haspopup": "menu",
      title: `Copy shown rows in ${g.group} between Live and shown memory slots`,
      onclick: (e) => {
        e.stopPropagation();
        openMemCopyMenu(e.currentTarget, grpKeys, g.group);
      },
    }, "Copy group ▾") : null;
    const head = el("tr", { class: "mem-head", "data-fold": key }, el("td", { colspan: totalSpan, class: "strong", style: { color: g.color } }, name, grpCopyBtn ? "   " : null, grpCopyBtn));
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
        const baseCell = baseSec === 0 ? r.live : ((r.cells || []).find((cell) => cell.section === baseSec) || r.live);
        tds.push(makeCellTd(r, baseCell, baseSec, baseColName, !!(baseCell && baseCell.differs), g.tab, g.group));
        const modeExtra = liveMenu ? { mode: liveMenu } : {};
        for (let idx = 0; idx < rhsCols.length; idx++) {
          const [sec, colName] = rhsCols[idx];
          const c = (r.cells || []).find((cell) => cell.section === sec);
          if (!c) continue;
          const adjPair = Array.isArray(r.arrows) && Array.isArray(r.arrows[idx]) ? r.arrows[idx] : null;
          if (j.editable) {
            if (adjPair) {
              const leftSec = idx === 0 ? baseSec : rhsCols[idx - 1][0];
              const leftColName = idx === 0 ? baseColName : rhsCols[idx - 1][1];
              const leftCell = leftSec === 0 ? r.live : (r.cells || []).find((cell) => cell.section === leftSec);
              const isPairCopy = leftSec !== 0 && c.section !== 0;
              const [canL, canR] = adjPair;
              tds.push(gapTd(
                canL || canR,
                canL,
                canR,
                withNote(`Put the value from ${colName} into ${leftColName}`, leftCell && leftCell.copies),
                withNote(`Put the value from ${leftColName} into ${colName}`, c.copies),
                () => act("memory_copy", { key: r.key, from: c.section, to: leftSec, ...(isPairCopy ? { pair: true } : {}), ...modeExtra }),
                () => act("memory_copy", { key: r.key, from: leftSec, to: c.section, ...(isPairCopy ? { pair: true } : {}), ...modeExtra }),
              ));
            } else {
              const isPairCopy = baseSec !== 0 && sec !== 0;
              tds.push(gapTd(
                c.differs,
                !c.takes || c.takes[0],
                !c.takes || c.takes[1],
                withNote(c.into_live || `Put the value from ${colName} into ${baseColName}`, baseCell && baseCell.copies),
                withNote(c.from_live || `Put the value from ${baseColName} into ${colName}`, c.copies),
                () => act("memory_copy", { key: r.key, from: c.section, to: baseSec, ...(isPairCopy ? { pair: true } : {}), ...modeExtra }),
                () => act("memory_copy", { key: r.key, from: baseSec, to: c.section, ...(isPairCopy ? { pair: true } : {}), ...modeExtra }),
              ));
            }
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
  if (cmp.pick && cmp.pick.mem) cmpPickRefresh();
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
  // a number with no name yet says why on hover; inactive cells are muted without diff tint
  const cls = "mem-v" + (c.edited ? " edited" : c.inactive ? " inactive" : differs ? " diff" : "");
  return el("span", { class: cls, title: c.inactive_why || c.why || null }, c.edited ? plain("✏ " + c.text) : c.text);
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
  if (!pop._keysWired) {
    pop._keysWired = true;
    pop.addEventListener("keydown", (e) => {
      if (e.key === "Escape") { e.preventDefault(); if (e.stopPropagation) e.stopPropagation(); hideMyMenu(true); return; }
      if (e.key === "Tab") {
        const all = [...pop.querySelectorAll(FOCUSABLE)].filter((x) => !x.hidden && (!x.getClientRects || x.getClientRects().length > 0));
        if (!all.length) { e.preventDefault(); return; }
        const i = all.indexOf(document.activeElement);
        if (e.shiftKey && i <= 0) { e.preventDefault(); all[all.length - 1].focus(); }
        else if (!e.shiftKey && (i === all.length - 1 || i < 0)) { e.preventDefault(); all[0].focus(); }
        return;
      }
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        const opts = [...pop.querySelectorAll("button:not(:disabled)")];
        if (!opts.length) return;
        e.preventDefault();
        const i = opts.indexOf(document.activeElement);
        const next = e.key === "ArrowDown" ? (i < 0 ? 0 : (i + 1) % opts.length) : (i <= 0 ? opts.length - 1 : i - 1);
        opts[next].focus();
      }
    });
  }
  pop.setAttribute("aria-label", label);
  pop.replaceChildren(...kids.filter(Boolean));
  pop.hidden = false;
  placeAt(pop, x, y);
  myMenuFrom = from || null;
  myMenuAt = { x, y };
  if (typeof syncWebPopupOpenClass === "function") syncWebPopupOpenClass();
}

/** The My Menu pop-up closed; `focusBack`: the focus goes back where it was opened from (Escape, a choice). */
function hideMyMenu(focusBack) {
  const pop = $("mymenu");
  if (pop.hidden) return;
  pop.hidden = true;
  if (focusBack && myMenuFrom && document.contains(myMenuFrom)) myMenuFrom.focus({ preventScroll: true });
  myMenuFrom = null;
  if (typeof syncWebPopupOpenClass === "function") syncWebPopupOpenClass();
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
    const camLink = state && state.camera && state.camera.link;
    const hasHelper = !!((state && state.link && state.link.has_helper) ?? true);
    const blocked = (j && j.blocked_why) || (state && state.ftp_allowed === false ? state.ftp_disabled_why : "") || "";
    return [
      el("div", { class: "head" }, el("h1", {}, "FTP Transfer Settings")),
      el("p", { class: "weak" }, "Open an encrypted FTPSET.DAT file or read the camera's live internal FTP settings directly from camera memory (no file on the memory card needed)."),
      blocked ? el("p", { class: "warn" }, blocked) : null,
      el("div", { class: "buttons" },
        el("button", {
          disabled: !!blocked,
          title: blocked || "Open an encrypted Sony FTP settings file (FTPSET.DAT)",
          onclick: () => $("f-open").click(),
        }, "Open FTPSET.DAT…"),
        hasHelper ? el("button", {
          disabled: !!(blocked || (state && state.job)),
          title: blocked || (camLink ? "Download live internal FTP transfer settings from the connected camera" : "Connect to the camera first"),
          onclick: () => { if (state && state.camera && !state.camera.link) openWindow("connect"); else act("ftp_read"); },
        }, plain("⬇ Read FTP from camera")) : null),
    ].filter(Boolean);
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
      const count = el("span", { class: "small weak" }, `${enc.encode(inp.value).length}/${f.max_bytes} chars`);
      inp.addEventListener("input", () => {
        count.textContent = `${enc.encode(inp.value).length}/${f.max_bytes} chars`;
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
            "data-ctl": `ftp-reveal:${fk}`,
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
        const showRawFtp = !!(j.show_raw || (typeof state !== "undefined" && state && state.prefs && state.prefs.show_raw));
        const sel = el("select", { "aria-label": f.label },
          ...(hasCur ? [] : [el("option", { value: String(cur) }, `${cur} (current)`)]),
          ...choices.map(([v, lbl]) => el("option", { value: String(v) }, showRawFtp ? `${lbl}  [${v}]` : lbl)));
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
    if (f.kind === "encrypted") {
      return el("span", {
        class: "small weak",
        title: "Stored camera-encrypted inside FTPSET.DAT. Use Read FTP from camera to view and edit live server profiles.",
      }, f.populated ? "Camera-encrypted (set)" : "Camera-encrypted (empty)");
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

  const liveServerTable = (srv, serverSlot, choices) => {
    const changed = new Set(Array.isArray(srv.changed_fields) ? srv.changed_fields : []);
    const liveRow = (key, label, control) => el("tr", {},
      el("td", { class: changed.has(key) ? "edit" : undefined }, label),
      el("td", {}, control),
      el("td", {}, changed.has(key) ? el("button", {
        type: "button",
        class: "small",
        title: "Revert this field",
        onclick: () => act("ftp_revert_server", { slot: serverSlot, field: key }),
      }, plain("↩")) : null));

    const liveText = (key, label, value, maxBytes, sensitive, enabled, opts = {}) => {
      const isPw = key === "password";
      const fk = `live:${serverSlot}:${key}`;
      const shown = !sensitive || ftpView.revealAll || ftpView.revealed.has(fk);
      const inp = el("input", {
        type: shown ? "text" : "password",
        value: value || "",
        autocomplete: "off",
        spellcheck: "false",
        "aria-label": label,
        disabled: !enabled,
        ...(opts.placeholder ? { placeholder: opts.placeholder } : {}),
      });
      const countText = () => (isPw && !inp.value && srv.password_entered
        ? `${srv.password_len || 0}/${maxBytes} chars (staged)`
        : `${enc.encode(inp.value).length}/${maxBytes} chars`);
      const count = el("span", { class: "small weak" }, countText());
      inp.addEventListener("input", () => { count.textContent = countText(); });
      inp.addEventListener("change", () => {
        if (!enabled) return;
        if (isPw) {
          if (inp.value.length > 0) act("ftp_set_server", { slot: serverSlot, field: key, text: inp.value });
        } else if (inp.value !== (value || "")) {
          act("ftp_set_server", { slot: serverSlot, field: key, text: inp.value });
        }
      });
      inp.addEventListener("keydown", (e) => {
        if (e.key === "Enter") {
          e.preventDefault();
          inp.blur();
        }
      });
      const toggleBtn = sensitive
        ? el("button", {
            type: "button",
            class: "small",
            "data-ctl": `ftp-reveal:${fk}`,
            disabled: !enabled,
            title: "Toggle showing this masked field",
            onclick: () => {
              if (ftpView.revealed.has(fk)) ftpView.revealed.delete(fk);
              else ftpView.revealed.add(fk);
              redraw();
            },
          }, shown ? "Hide" : "Show")
        : null;
      const noteEl = opts.note ? el("span", { class: opts.noteWarn ? "small warn" : "small weak" }, opts.note) : null;
      return liveRow(key, label, el("div", { class: "ftp-field" }, inp, toggleBtn, count, noteEl));
    };

    const liveChoice = (key, label, curVal) => {
      const list = Array.isArray(choices && choices[key]) ? choices[key] : [];
      const cur = Number.isFinite(curVal) ? curVal : 0;
      const hasCur = list.some(([v]) => v === cur);
      const showRawFtp = !!(j.show_raw || (typeof state !== "undefined" && state && state.prefs && state.prefs.show_raw));
      const sel = el("select", { "aria-label": label },
        ...(hasCur ? [] : [el("option", { value: String(cur) }, `${cur} (current)`)]),
        ...list.map(([v, lbl]) => el("option", { value: String(v) }, showRawFtp ? `${lbl}  [${v}]` : lbl)));
      sel.value = String(cur);
      sel.addEventListener("change", () => {
        const v = Number(sel.value);
        if (Number.isInteger(v) && v >= 0) act("ftp_set_server", { slot: serverSlot, field: key, uint: v });
      });
      return liveRow(key, label, el("span", { class: "combo narrow" }, sel));
    };

    const portNum = el("input", {
      type: "number",
      min: "1",
      max: "65535",
      step: "1",
      value: String(srv.port || 21),
      "aria-label": "Port No",
    });
    portNum.addEventListener("change", () => {
      const v = Number(portNum.value);
      if (Number.isInteger(v) && v >= 1 && v <= 65535) {
        act("ftp_set_server", { slot: serverSlot, field: "port", uint: v });
      } else {
        portNum.value = String(srv.port || 21);
      }
    });

    const pwExists = el("input", { type: "checkbox", "aria-label": "Use Password" });
    pwExists.checked = !!srv.password_exists;
    pwExists.addEventListener("change", () => {
      act("ftp_set_server", { slot: serverSlot, field: "password_exists", flag: pwExists.checked });
    });

    const pwOpts = !srv.password_exists
      ? { placeholder: "Use Password is Off" }
      : srv.password_entered
        ? { placeholder: "Password staged in memory", note: "Staged in memory (cleared once written)", noteWarn: false }
        : {
            placeholder: "Not read from camera",
            note: changed.size > 0
              ? "Required before writing edits (camera omits saved passwords)"
              : "Not read from camera — enter if changing this server",
            noteWarn: changed.size > 0,
          };

    const header = el("div", { class: "head" },
      el("span", { class: "small weak" }, `Server ${serverSlot + 1} (ID ${srv.server_id || serverSlot + 1})`),
      changed.size > 0
        ? el("button", {
            type: "button",
            class: "small",
            onclick: () => act("ftp_revert_server", { slot: serverSlot }),
          }, plain(`↩ Revert server ${serverSlot + 1}`))
        : null);

    const lim = (j && j.limits) || {};
    const limOf = (k, def) => (typeof lim[k] === "number" && lim[k] > 0 ? lim[k] : def);
    const t = el("table", { class: "egrid" },
      el("thead", {}, el("tr", {}, ...["Field", "Value", ""].map((h) => el("th", {}, h)))),
      el("tbody", {},
        liveText("display_name", "Display Name", srv.display_name, limOf("display_name", 8), false, true),
        liveText("host_name", "Host Name", srv.host_name, limOf("host_name", 255), false, true),
        liveRow("port", "Port No", portNum),
        liveText("user_name", "User Name", srv.user_name, limOf("user_name", 64), true, true),
        liveRow("password_exists", "Use Password", el("label", { class: "check" }, pwExists, srv.password_exists ? "On" : "Off")),
        liveText("password", "Password", "", limOf("password", 64), true, !!srv.password_exists, pwOpts),
        liveChoice("passive_mode", "Passive Mode", srv.passive_mode),
        liveText("destination_dir", "Destination Directory", srv.destination_dir, limOf("destination_dir", 128), false, true),
        liveChoice("secure_protocol", "Secure Protocol", srv.secure_protocol),
        liveChoice("directory_hierarchy", "Directory Hierarchy", srv.directory_hierarchy),
        liveChoice("overwrite", "Same File Name", srv.overwrite),
        liveChoice("root_cert_error", "Root Certificate Error", srv.root_cert_error)));
    return [header, el("div", { class: "scrollx" }, t)];
  };

  const head = el("div", { class: "head" },
    el("h1", {}, "FTP Settings"),
    el("strong", {}, j.name || "FTPSET.DAT"),
    el("span", { class: "small weak" }, j.expert_tech
      ? `${j.model || ""} · firmware ${j.firmware || ""} · ${j.records || 0} record(s)`
      : `${j.model || ""} · firmware ${j.firmware || ""}`),
    j.edits ? el("span", { class: "edit" }, `${j.edits} unsaved edit(s)`) : null);

  const revealChk = el("input", { type: "checkbox" });
  revealChk.checked = !!ftpView.revealAll;
  revealChk.addEventListener("change", () => {
    ftpView.revealAll = revealChk.checked;
    redraw();
  });

  const liveBlocked = !!j.live_servers && (!!j.write_error || !(j.edits > 0));
  const writeTitle = j.write_error
    ? j.write_error
    : (j.live_servers && !(j.edits > 0))
      ? "Make an edit before writing live FTP settings to the camera"
      : "Send these FTP transfer settings to the connected camera (without rebooting)";
  const writePrompt = j.live_servers
    ? "Write the edited FTP server profiles and/or general FTP settings to the connected camera? It updates them in memory without rebooting."
    : "Write the current FTP transfer settings to the connected camera? It updates server profiles and settings in memory without rebooting.";

  const bar = el("div", { class: "ftp-bar" },
    el("button", { type: "button", onclick: () => askFtpDownload(j.name) }, "Download Encrypted…"),
    j.has_helper ? el("button", { type: "button", disabled: !!j.busy, title: "Download the camera's live internal FTP transfer settings directly from memory (no file on the memory card needed)", onclick: () => act("ftp_read") }, plain("⬇ Read FTP from camera")) : null,
    j.has_helper ? el("button", {
      type: "button",
      disabled: !!j.busy || liveBlocked,
      title: writeTitle,
      onclick: async () => {
        if (await ask("Write FTP settings to camera", writePrompt, "Write FTP to camera")) {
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
    j.write_error ? el("p", { class: "small bad" }, j.write_error) : null,
    el("hr"),
  ];

  const servers = Array.isArray(j.servers) ? j.servers : [];
  if (servers.length > 0) {
    out.push(el("div", { class: "strong" }, `FTP Server Profiles (${servers.length} slots)`));
    out.push(el("div", { class: "ftp-servers" }, ...servers.map((s) => el("button", {
      type: "button",
      class: "sel" + (s.index === slot ? " on" : "") + (s.edits > 0 ? " edit" : ""),
      "data-ctl": `ftp-slot:${s.index}`,
      onclick: () => {
        ftpView.slot = s.index;
        redraw();
      },
    }, s.edits > 0 ? `${s.label}: ${s.summary} (${s.edits})` : `${s.label}: ${s.summary}`))));
    if (j.live_servers && j.live_server) {
      out.push(...liveServerTable(j.live_server, slot, j.live_choices || {}));
    } else {
      out.push(el("p", { class: "small weak" }, "Encrypted server credentials in an FTPSET.DAT backup file cannot be viewed or edited directly. Use Read FTP from camera to view and edit live server profiles."));
      out.push(fieldsTable(j.server_fields || []));
    }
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

