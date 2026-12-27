// Manual corrections stay scoped to one document and form, including recommendation previews.
window.formMapper = (() => {
  const dialog = $("mapDialog"),
    edits = new Map(),
    unsaved = new Set();
  let current,
    version,
    rows = [],
    staged;
  const node = (tag, text, cls = "") => {
    const n = document.createElement(tag);
    n.textContent = text;
    n.className = cls;
    return n;
  };
  const overrides = () => edits.get(rule.value) || {};
  const key = (s) =>
    s
      .normalize("NFC")
      .toLowerCase()
      .replace(/[^가-힣a-z0-9]/gu, "");
  function identify(text, name) {
    const title = text.trimStart().match(/^#\s+([^\r\n]+)/)?.[1];
    for (const query of [title, name?.replace(/\.[^.]+$/, "")]) {
      if (!query) continue;
      const q = key(query);
      if (q.length < 4) continue;
      const matches = rules.filter(
        (r) => r.origin && (q === key(r.name) || q === key(r.agency + r.name)),
      );
      if (matches.length === 1) return matches[0].id;
    }
  }
  function invalidate() {
    version = null;
    $("mapOpen").disabled = true;
    if (!active().origin) {
      current = null;
      return;
    }
    if (!current || current.id !== rule.value) {
      current = null;
      $("matchInfo").textContent = "입력란 확인 중…";
    }
  }
  function update(data) {
    if (!active().origin) return;
    current = { ...data, id: rule.value };
    version = rev;
    const manual = Object.keys(overrides()).length;
    $("mapOpen").disabled = false;
    $("matchInfo").textContent =
      "입력 " +
      data.filled +
      " / " +
      data.fields.length +
      (data.conflicts ? "   ·   검토 " + data.conflicts + "개" : "") +
      (manual ? "   ·   직접 수정 " + manual + "개" : "");
    $("matchInfo").title =
      "원고에서 찾은 내용만 표시합니다. 원고에 없는 값은 검토 창에서 입력하세요.";
  }
  const filter = () => {
    for (const { row, input } of rows)
      row.hidden = $("onlyMissing").checked && !!input.value.trim();
    $("mapNone").hidden = rows.some((r) => !r.row.hidden);
  };
  function show() {
    if (version !== rev || !current) return;
    staged = { ...overrides() };
    $("mapName").textContent = active().name;
    $("mapSummary").textContent =
      "총 " +
      current.fields.length +
      "개 중 " +
      current.filled +
      "개 입력" +
      (current.conflicts ? " · " + current.conflicts + "개 확인 필요" : "");
    $("onlyMissing").checked = false;
    const list = $("mapRows");
    list.replaceChildren();
    rows = current.fields.map((f, i) => {
      const row = node("div", "", "mapRow");
      const label = node("label", f.label);
      label.htmlFor = "mapped" + i;
      if (f.role) label.append(node("small", f.role));
      const entry = node("div", ""),
        input = node("input", "");
      input.id = label.htmlFor;
      input.type = "text";
      input.autocomplete = "off";
      input.spellcheck = false;
      input.maxLength = 200;
      input.value = f.value;
      input.placeholder =
        f.status === "길이 확인" ? "200자 이내로 줄여 주세요" : "직접 입력";
      entry.append(input);
      const tag = node("span", f.status, "mapState");
      if (f.source) {
        tag.title = "원고 항목 · " + f.source;
        tag.append(node("small", f.source));
      }
      input.oninput = () => {
        staged[f.label] = input.value.trim();
        tag.textContent = "직접 수정";
      };
      if (f.status === "선택 필요" && f.candidates.length) {
        const choices = node("select", "");
        choices.setAttribute("aria-label", f.label + " 후보");
        choices.append(
          new Option("원고에서 찾은 값 선택…", ""),
          ...f.candidates.map((v) => new Option(v, v)),
        );
        choices.onchange = () => {
          if (choices.value) {
            input.value = choices.value;
            input.oninput();
          }
        };
        entry.append(choices);
      }
      row.append(label, entry, tag);
      list.append(row);
      return { input, row, f, tag };
    });
    const none = node("p", "미입력 항목이 없습니다.");
    none.id = "mapNone";
    none.hidden = true;
    list.append(none);
    dialog.showModal();
    list.scrollTop = 0;
  }
  function apply(save) {
    if (version !== rev || current?.id !== rule.value) return;
    const id = rule.value;
    if (save) {
      let text = "# " + active().name + "\n\n";
      for (const { f, input } of rows)
        text +=
          "- " +
          f.label +
          ": " +
          (input.value.trim() || "[" + f.label + "]") +
          "\n";
      send("markdown", { text });
      return;
    }
    if (JSON.stringify(overrides()) !== JSON.stringify(staged)) {
      if (Object.keys(staged).length) {
        edits.set(id, staged);
        unsaved.add(id);
      } else {
        edits.delete(id);
        unsaved.delete(id);
      }
    }
    dialog.close();
    refresh();
  }
  $("mapOpen").onclick = show;
  $("mapClose").onclick = () => dialog.close();
  dialog.onclose = () => {
    rows = [];
    staged = null;
    $("mapRows").replaceChildren();
  };
  $("onlyMissing").onchange = filter;
  $("mapApply").onclick = () => apply(false);
  $("mapExport").onclick = () => apply(true);
  $("resetFields").onclick = () => {
    if (version !== rev) return;
    edits.delete(rule.value);
    unsaved.delete(rule.value);
    dialog.close();
    refresh();
  };
  return {
    update,
    identify,
    invalidate,
    overrides,
    all: () => Object.fromEntries(edits),
    reset() {
      edits.clear();
      unsaved.clear();
      current = null;
      version = null;
    },
    pending: () => unsaved.size > 0,
    saved(m) {
      if (
        version === rev &&
        (m.rev === rev || (m.markdown && m.text === current?.text))
      )
        unsaved.delete(rule.value);
    },
    status: (t) => current?.fields.find((f) => f.label === t)?.status || "",
  };
})();
$("insertToggle").onclick = () => {
  const row = $("insertRow");
  row.hidden = !row.hidden;
  $("insertToggle").setAttribute("aria-expanded", String(!row.hidden));
};
function toggleCommands(on) {
  $("extras").hidden = !on;
  $("moreCommands").setAttribute("aria-expanded", String(on));
}
$("moreCommands").onclick = () => toggleCommands($("extras").hidden);
window.addEventListener("click", (e) => {
  if (e.target !== $("moreCommands")) toggleCommands(false);
});
window.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && !$("extras").hidden) {
    toggleCommands(false);
    $("moreCommands").focus();
  }
});
