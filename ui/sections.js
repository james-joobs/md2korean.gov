// The association is a count of documents containing a term, not a claim
// that the institution approved this example or that it used the full clause.
(() => {
  const dialog = $("sectionsDialog"),
    job = $("sectionJob"),
    agencyFilter = $("sectionAgency"),
    search = $("sectionSearch"),
    list = $("sectionList");
  let jobs, agencies, chosen, content, anchor, snapshot;
  const placeholders = {
    date: "일시",
    audience: "대상",
    place: "제출처",
    owner: "담당 부서",
    mode: "진행 방식",
    subject: "교육 주제",
  };
  // Reuse explicitly labelled values, never guess from prose or examples.
  function facts(text) {
    const values = new Map();
    let fence = "";
    for (const row of text.split(/\r?\n/)) {
      const mark = row.trimStart().match(/^(`{3,}|~{3,})/);
      if (mark) {
        if (!fence) fence = mark[1];
        else if (mark[1].startsWith(fence)) fence = "";
        continue;
      }
      if (fence || /^ {4}|^\t/.test(row)) continue;
      const pair = row.match(
        /^\s*(?:[-*+]\s+)?(?:\(([^)]+)\)|([^:：]{1,30})\s*[:：])\s*(.+)$/,
      );
      if (!pair) continue;
      const key = (pair[1] || pair[2]).trim().replace(/\s/g, "");
      const val = pair[3].trim();
      if (!val || val.length > 180 || /[|\[\]<>\\`]/.test(val)) continue;
      values.set(key, values.has(key) && values.get(key) !== val ? "" : val);
    }
    return values;
  }
  let known;
  function literal(w, b) {
    const keys = {
      ...placeholders,
      date: w.labels[3],
      place: w.labels[4],
      audience: w.labels[5],
      mode: w.labels[6],
    };
    return b.body.replace(/@([a-z]+)/g, (_, key) => {
      const label = keys[key];
      const value =
        known.get(label.replace(/\s/g, "")) ||
        (key === "owner" && known.get("담당"));
      return value || "[" + label + "]";
    });
  }
  function show(item) {
    chosen = item;
    for (const btn of list.children)
      btn.setAttribute("aria-pressed", String(item?.btn === btn));
    $("sectionAppend").disabled = $("sectionInsert").disabled = !item;
    const body = $("sectionCopy");
    body.replaceChildren();
    $("sectionName").textContent = item
      ? item.b.heading
      : "검색 결과가 없습니다";
    $("sectionEvidence").textContent = "";
    $("sectionHint").textContent = "";
    if (!item) return;
    const { b, w, count, term } = item;
    const src = agencyFilter.value,
      c = agencies[src];
    $("sectionEvidence").textContent =
      (src === "전체" ? "전체 원문" : src) +
      " " +
      c["전체"].toLocaleString() +
      "개 중 " +
      (count ? "‘" + term + "’ 포함 " + count + "개" : "연관 표현 확인 안 됨") +
      " · 작성용 예시";
    const md = literal(w, b);
    content = "## " + b.heading + "\n\n" + md;
    for (const group of md.split("\n\n")) {
      if (group.startsWith("|")) {
        const table = document.createElement("table");
        group.split("\n").forEach((line, i) => {
          if (i === 1) return;
          const tr = document.createElement("tr");
          for (const value of line.slice(1, -1).split("|")) {
            const cell = document.createElement(i === 0 ? "th" : "td");
            cell.textContent = value.trim();
            tr.append(cell);
          }
          table.append(tr);
        });
        body.append(table);
      } else {
        const p = document.createElement("p");
        p.textContent = group.replace(/^- /, "○  ");
        body.append(p);
      }
    }
    $("sectionHint").textContent = snapshot
      .split(/\r?\n/)
      .some((line) => line.trim() === "## " + b.heading)
      ? "같은 소제목이 원고에 있습니다."
      : "추가한 문단과 빈칸은 원고에서 수정할 수 있습니다.";
    $("sectionPreview").scrollTop = 0;
  }
  function filter() {
    const stats = agencies[agencyFilter.value];
    const q = search.value.replace(/\s/g, "").toLowerCase();
    const result = [];
    for (const w of jobs) {
      if (job.value && job.value !== w.id) continue;
      for (const b of w.blocks) {
        if (
          ![w.name, b.heading, b.body, ...b.terms]
            .join("")
            .replace(/\s/g, "")
            .toLowerCase()
            .includes(q)
        )
          continue;
        const term = [...b.terms].sort(
          (a, b) => (stats[b] || 0) - (stats[a] || 0),
        )[0];
        const btn = document.createElement("button");
        const item = { b, w, term, count: stats[term] || 0, btn };
        btn.textContent = b.heading;
        const sub = document.createElement("span");
        sub.textContent =
          w.name +
          " · " +
          (item.count ? term + " " + item.count + "개" : "일반 예시");
        btn.append(sub);
        btn.onclick = () => show(item);
        result.push(item);
      }
    }
    // Put missing sections ahead of ones the author already wrote.
    const headings = new Set(
      snapshot.split(/\r?\n/).map((line) => line.trim()),
    );
    const present = (item) => headings.has("## " + item.b.heading);
    result.sort(
      (a, b) => Number(present(a)) - Number(present(b)) || b.count - a.count,
    );
    list.replaceChildren(...result.map((r) => r.btn));
    list.scrollTop = 0;
    show(result[0]);
  }
  function apply(end) {
    if (!chosen) return;
    dialog.close();
    if (source.value !== snapshot || active().origin)
      return toast("원고가 변경되었습니다. 문단을 다시 선택하세요.");
    const pos = end ? source.value.length : anchor;
    const before = source.value.slice(0, pos),
      after = source.value.slice(pos);
    const space = (s) =>
      s.endsWith("\n\n") || !s ? "" : s.endsWith("\n") ? "\n" : "\n\n";
    const prefix = source.value.trim() ? space(before) : "# [문서 제목]\n\n";
    insert(
      prefix +
        content +
        (after.startsWith("\n\n")
          ? ""
          : after.startsWith("\n")
            ? "\n"
            : "\n\n"),
      pos,
      pos,
    );
    if (end) source.scrollTop = source.scrollHeight;
  }
  job.onchange = agencyFilter.onchange = search.oninput = filter;
  $("sectionInsert").onclick = () => apply(false);
  $("sectionAppend").onclick = () => apply(true);
  $("sectionsClose").onclick = () => dialog.close();
  $("sectionsOpen").onclick = () => {
    if (!jobs || active().origin) return;
    snapshot = source.value;
    known = facts(snapshot);
    anchor = source.selectionEnd;
    const title = snapshot.split("\n").find((s) => s.startsWith("# ")) || "";
    const match =
      jobs.find((w) =>
        w.topics.some(([topic]) => title.includes(topic + " " + w.suffix)),
      ) || jobs.find((w) => w.style === rule.value && title.includes(w.name));
    job.value = match?.id || "";
    agencyFilter.value = Object.hasOwn(agencies, agency.value)
      ? agency.value
      : "전체";
    search.value = "";
    filter();
    dialog.showModal();
    search.focus();
  };
  window.sectionsInit = (data, language) => {
    jobs = data;
    agencies = language.agencies;
    job.replaceChildren(
      new Option("전체 업무", ""),
      ...jobs.map((w) => new Option(w.name, w.id)),
    );
    const names = Object.keys(agencies)
      .filter((a) => a !== "전체")
      .sort((a, b) => a.localeCompare(b, "ko"));
    agencyFilter.replaceChildren(
      new Option("전체 기관", "전체"),
      ...names.map((a) => new Option(a, a)),
    );
  };
})();
