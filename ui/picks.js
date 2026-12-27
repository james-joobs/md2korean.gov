// Recommendations never edit the Markdown or replace the active preview cache.
window.picks = (() => {
  const strip = $("picks"),
    list = $("pickList"),
    dialog = $("pickDialog"),
    peek = $("pickPeek");
  let ticket = 0,
    timer,
    snapshot,
    corrections,
    undo,
    items = [],
    ready = false;
  const hide = () => {
    peek.hidden = true;
  };
  function reset() {
    clearTimeout(timer);
    ticket++;
    snapshot = corrections = undo = undefined;
    ready = false;
    items = [];
    list.replaceChildren();
    strip.hidden = true;
    $("pickUndo").hidden = true;
    hide();
    $("peekImage").removeAttribute?.("src");
    if (dialog.open) dialog.close();
  }
  function apply(id, automatic = false) {
    hide();
    if (dialog.open) dialog.close();
    auto(automatic);
    page = 0;
    $("canvas").scrollTop = $("canvas").scrollLeft = 0;
    selectStyle(id);
  }
  function node(tag, cls, text) {
    const n = document.createElement(tag);
    n.className = cls;
    if (text) n.textContent = text;
    return n;
  }
  function card(item, large = false) {
    const r = rules.find((r) => r.id === item.id),
      selected = r.id === rule.value;
    const img = node("img", "pickThumb"),
      box = node("button", "pickCard"),
      info = node("span", "pickInfo");
    const url = "data:image/svg+xml;base64," + item.svg,
      version = ticket;
    img.src = url;
    img.alt = "";
    const detail =
      item.filled == null
        ? "본문 전체"
        : `입력 ${item.filled}/${r.sections.length}칸`;
    const legal = r.origin?.category === "law";
    const name = legal ? r.name + " · " + r.origin.number : r.name;
    const duplicate =
      legal &&
      items.some(
        (other) =>
          other.id !== r.id &&
          rules.some(
            (t) =>
              t.id === other.id && t.name === r.name && t.agency === r.agency,
          ),
      );
    const evidence = duplicate
      ? r.origin.statute
      : item.reasons.slice(0, 2).join(" · ");
    info.append(
      node("span", "pickMeta", r.agency + "  ·  " + detail),
      node("strong", "", name),
      node("span", "pickEvidence", evidence),
    );
    const action = node("span", "pickAction", selected ? "적용 중" : "적용");
    box.setAttribute("aria-pressed", String(selected));
    box.setAttribute(
      "aria-label",
      [name, r.agency, detail, evidence, action.textContent].join(", "),
    );
    if (large) box.title = legal ? name + "\n" + r.origin.statute : name;
    if (large) {
      const top = node("span", "pickTop");
      top.append(info, action);
      box.append(top, img);
    } else {
      box.append(img, info, action);
      const show = () => {
        if (!ready || version !== ticket || dialog.open || selected) return;
        $("peekTitle").textContent =
          "미리보기  ·  " + name + "  ·  클릭하면 적용";
        $("peekImage").src = url;
        peek.hidden = false;
      };
      box.onmouseenter = show;
      box.onfocus = show;
      box.onmouseleave = box.onblur = hide;
    }
    box.onclick = () => {
      if (!ready || version !== ticket) return;
      if (selected) {
        if (dialog.open) dialog.close();
        return;
      }
      undo = { id: rule.value, automatic: autoStyle, target: r.id };
      apply(r.id);
    };
    return box;
  }
  function draw() {
    if (undo?.target !== rule.value) undo = undefined;
    $("pickUndo").hidden = !undo;
    list.replaceChildren(...items.map((item) => card(item)));
    strip.hidden = !items.length;
    strip.setAttribute("aria-busy", "false");
    $("pickCompare").setAttribute("aria-disabled", "false");
    $("pickCompare").textContent =
      items.length === 1 ? "크게 보기 ›" : "크게 비교 ›";
    $("pickTitle").textContent =
      items.length === 1 ? "추천 서식 미리보기" : "추천 서식 비교";
  }
  function invalidate() {
    hide();
    const edits = window.formMapper.all(),
      key = JSON.stringify(edits);
    if (!composing && snapshot === source.value && corrections === key) {
      if (ready) draw();
      return;
    }
    clearTimeout(timer);
    ticket++;
    ready = false;
    snapshot = undefined;
    strip.setAttribute("aria-busy", "true");
    $("pickCompare").setAttribute("aria-disabled", "true");
    if (composing) return;
    if (!source.value.trim()) return reset();
    snapshot = source.value;
    corrections = key;
    const request = { ticket, text: snapshot, edits };
    timer = setTimeout(() => send("suggest", { request }), 520);
  }
  $("pickUndo").onclick = () => {
    const prev = undo;
    undo = undefined;
    $("pickUndo").hidden = true;
    if (prev?.target === rule.value) apply(prev.id, prev.automatic);
  };
  $("pickFold").onclick = () => {
    list.hidden = !list.hidden;
    const b = $("pickFold");
    b.setAttribute("aria-expanded", String(!list.hidden));
    b.title = list.hidden ? "추천 서식 펼치기" : "추천 서식 접기";
    b.setAttribute("aria-label", b.title);
    hide();
  };
  $("pickCompare").onclick = () => {
    if (!ready) return;
    hide();
    $("pickPages").replaceChildren(...items.map((item) => card(item, true)));
    dialog.showModal();
  };
  $("pickClose").onclick = () => dialog.close();
  dialog.onclose = () => $("pickPages").replaceChildren();
  return {
    invalidate,
    reset,
    receive(m) {
      if (m.ticket !== ticket || snapshot !== source.value || composing) return;
      items = m.items.filter((item) => rules.some((r) => r.id === item.id));
      ready = true;
      draw();
    },
  };
})();
