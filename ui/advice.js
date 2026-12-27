window.advisor = (() => {
  const bar = $("adviceBar"),
    dialog = $("adviceDialog"),
    org = $("adviceAgency"),
    job = $("adviceJob");
  let review, undo, version;
  const make = (tag, text, cls = "") => {
    const el = document.createElement(tag);
    el.textContent = text;
    el.className = cls;
    return el;
  };
  function available() {
    return review && version === rev && !active().origin;
  }
  function apply(items) {
    if (
      !available() ||
      !items.length ||
      !items.every((x) => review.items.includes(x))
    )
      return;
    const before = source.value,
      start = source.selectionStart,
      end = source.selectionEnd,
      top = source.scrollTop;
    let result = "",
      last = 0,
      caret = start;
    for (const item of [...items].sort((a, b) => a.at - b.at)) {
      if (
        !Number.isInteger(item.at) ||
        item.at < last ||
        item.at > before.length
      )
        return;
      result += before.slice(last, item.at) + item.text;
      last = item.at;
      if (item.at <= start) caret += item.text.length;
    }
    result += before.slice(last);
    if (dialog.open) dialog.close();
    undo = { before, result, start, end, top, dirty, id: rule.value };
    source.value = result;
    source.setSelectionRange(caret, caret);
    source.scrollTop = top;
    dirty = true;
    refresh();
    toast(items.length + "개 문단 반영 · 빈칸과 세부 요건을 확인하세요.");
  }
  $("adviceUndo").onclick = () => {
    if (!undo || undo.result !== source.value || undo.id !== rule.value) return;
    source.value = undo.before;
    dirty = undo.dirty;
    source.setSelectionRange(undo.start, undo.end);
    source.scrollTop = undo.top;
    undo = null;
    refresh();
    toast("채우기 전 원고로 되돌렸습니다.");
  };
  $("adviceAll").onclick = $("adviceApply").onclick = () => {
    if (available()) apply(review.items);
  };
  $("adviceClose").onclick = () => dialog.close();
  org.onchange = job.onchange = () => {
    $("adviceList").scrollTop = 0;
    refresh();
  };
  function details() {
    const { items, sample, reference, name, found, agency } = review;
    $("adviceSummary").textContent =
      agency +
      " · " +
      name +
      "  /  " +
      (sample
        ? reference +
          " 자료 " +
          sample +
          "개의 표현 빈도입니다. 필수 요건은 별도로 확인하세요."
        : "기관별 통계가 없어 문서 작성 규칙을 사용합니다.") +
      (found.length ? "\n원고에서 확인한 항목  " + found.join(" · ") : "");
    const list = $("adviceList");
    list.replaceChildren();
    if (!items.length)
      list.append(make("p", "현재 기준에서 추가로 추천할 문단이 없습니다."));
    for (const x of items) {
      const section = make("section", ""),
        heading = make("div", "", "adviceLine"),
        add = make("button", x.existing ? "본문 채우기" : "＋ 문단 추가");
      add.onclick = () => apply([x]);
      heading.append(make("strong", x.heading, "space"), add);
      section.append(
        heading,
        make(
          "small",
          x.reason +
            (x.hits
              ? " · ‘" + x.term + "’ " + x.hits + " / " + sample + "개 파일"
              : ""),
        ),
        make("pre", x.body),
      );
      list.append(section);
    }
    $("adviceApply").textContent = "모두 채우기 (" + items.length + ")";
  }
  function open() {
    if (!available()) return false;
    details();
    dialog.showModal();
    $("adviceList").scrollTop = 0;
    return true;
  }
  $("adviceOpen").onclick = open;
  function invalidate() {
    version = null;
    if (undo && (undo.id !== rule.value || undo.result !== source.value))
      undo = null;
    $("adviceUndo").hidden = !undo;
    if (!source.value.trim() || active().origin) bar.hidden = true;
    bar.setAttribute("aria-busy", "true");
    $("adviceApply").disabled = true;
    if (dialog.open) {
      $("adviceSummary").textContent = "원고 분석 중…";
      $("adviceList").replaceChildren();
    }
  }
  function update(data) {
    if (!data || !source.value.trim() || active().origin) {
      bar.hidden = true;
      return;
    }
    review = data;
    version = rev;
    const n = data.items.length;
    bar.hidden = false;
    bar.setAttribute("aria-busy", "false");
    $("guide").textContent = n ? "빠진 문단 " + n + "개 검토 ›" : "문단 검토 ›";
    $("adviceOpen").textContent = n
      ? "문단 추천 " + n + "개 ›"
      : "추가 추천 없음 ›";
    $("adviceContext").textContent = data.agency + " · " + data.name;
    $("adviceContext").title = $("adviceContext").textContent;
    $("adviceAll").hidden = $("adviceApply").disabled = !n;
    const chips = $("adviceChips");
    chips.replaceChildren();
    chips.hidden = !n;
    for (const item of [...data.items]
      .sort(
        (a, b) => Number(b.existing) - Number(a.existing) || b.hits - a.hits,
      )
      .slice(0, 2)) {
      const chip = make(
        "button",
        (item.existing ? "채우기  " : "＋ ") + item.heading,
      );
      chip.title = item.body;
      chip.onclick = () => apply([item]);
      chips.append(chip);
    }
    const more = make(
      "button",
      n > 2 ? "모두 검토 (+" + (n - 2) + ")" : "내용 검토",
      "plain",
    );
    more.onclick = open;
    chips.append(more);
    if (dialog.open) details();
  }
  return {
    init(workflows, agencies) {
      org.replaceChildren(
        new Option("원고와 서식에서 자동 감지", ""),
        ...Object.keys(agencies)
          .filter((a) => a !== "전체")
          .map((a) => new Option(a, a)),
      );
      job.replaceChildren(
        new Option("업무 자동 감지", ""),
        ...workflows.map((w) => new Option(w.name, w.id)),
      );
    },
    choice: () => ({ job: job.value, agency: org.value, manual: !autoStyle }),
    reset() {
      org.value = job.value = "";
      undo = review = null;
      bar.hidden = true;
    },
    invalidate,
    update,
    open,
  };
})();
