"use strict";
const $ = (id) => document.getElementById(id);
const source = $("source"),
  agency = $("agency"),
  rule = $("rule");
let openingText,
  plannedSections,
  autoStyle = true,
  suggested = "report";
const imports = [];
let measured;
function auto(on) {
  autoStyle = on;
  $("autoStyle").setAttribute("aria-pressed", String(on));
  $("autoStyle").textContent = on ? "자동 서식" : "수동 서식";
}
function selectStyle(id) {
  const selectedRule = rules.find((r) => r.id === id) || rules[0];
  agency.value = selectedRule.agency;
  choose(selectedRule.id);
}
$("autoStyle").onclick = () => {
  auto(!autoStyle);
  if (autoStyle) selectStyle(suggested);
};
$("dropFile").onclick = () => $("open").click();
function recommended() {
  return plannedSections?.id === rule.value
    ? plannedSections.sections
    : active().sections;
}
const send = (action, values = {}) => {
  if (action === "open") openingText = source.value;
  window.ipc.postMessage(JSON.stringify({ action, ...values }));
};
let road = [],
  rules = [],
  catalog = [],
  rev = 0,
  timer,
  page = 0,
  pages = 0,
  scale = 100,
  dirty = false,
  timeout;
let missing = [],
  warnings = [];
const active = () => rules.find((r) => r.id === rule.value);

const families = {
  notice: "공고문",
  press: "보도자료",
  blank: "기관 양식",
  law: "법정서식",
  general: "일반 문서",
};
const family = (r) => r.origin?.category || "general";
function provenance(r) {
  const o = r.origin;
  return (
    r.agency +
    " · " +
    o.number +
    " · " +
    o.stamp +
    (o.category === "law" ? " 시행" : " 게시") +
    " · " +
    o.format.toUpperCase() +
    " · " +
    o.pages +
    "쪽 · 입력 " +
    r.sections.length +
    "개"
  );
}
function starterDocument() {
  const r = active();
  setDocument(r.name + " · 예시", example(r));
}

function switchRule() {
  if (
    !dirty &&
    !window.formMapper.pending() &&
    $("filename").textContent.endsWith(" · 예시")
  )
    starterDocument();
  else refresh();
}
function toast(text) {
  clearTimeout(timeout);
  $("toast").textContent = text;
  $("toast").hidden = false;
  timeout = setTimeout(() => ($("toast").hidden = true), 4800);
}
function paging() {
  $("pages").textContent = pages ? page + 1 + " / " + pages : "– / –";
  const busy = displayed !== rev || navigating;
  $("prev").disabled = busy || page <= 0;
  $("next").disabled = busy || page + 1 >= pages;
}
// Scan bracketed input prompts, excluding commands, links and fenced code.
function fields() {
  const prompts = [];
  let fence = "",
    offset = 0;
  for (const line of source.value.split("\n")) {
    const mark = line.trimStart().match(/^(`{3,}|~{3,})/);
    if (mark) {
      if (!fence) fence = mark[1];
      else if (mark[1].startsWith(fence)) fence = "";
    }
    if (!mark && !fence && !/^ {4}/.test(line)) {
      for (const m of line.matchAll(/\[([^\[\]]{1,45})\](?![(:\[])/gu)) {
        if (
          ["목차", "순서표", "x", "X", ""].includes(m[1].trim()) ||
          ["!", "\\", "]"].includes(line[m.index - 1])
        )
          continue;
        prompts.push({
          start: offset + m.index,
          label: m[1],
          len: m[0].length,
        });
        if (prompts.length === 100) return prompts;
      }
    }
    offset += line.length + 1;
  }
  return prompts;
}
$("fill").onclick = () => {
  const prompts = fields(),
    before = source.value;
  const body = modal(
    "빈칸 채우기",
    "작성할 항목만 입력하세요. 비운 곳은 그대로 두며, 한 번에 최대 100개를 표시합니다.",
  );
  const inputsByLabel = new Map();
  const inputs = prompts.map(({ label }) => {
    if (plannedSections && inputsByLabel.has(label))
      return inputsByLabel.get(label);

    const line = document.createElement("label"),
      input = document.createElement("input");
    const copies = plannedSections
      ? prompts.filter((p) => p.label === label).length
      : 1;
    line.textContent =
      copies > 1 ? label + " · " + copies + "곳에 함께 반영" : label;
    inputsByLabel.set(label, input);
    line.append(input);
    body.append(line);
    return input;
  });
  button(body, "원고에 반영", () => {
    if (before !== source.value)
      return toast("원고가 변경되었습니다. 빈칸 목록을 다시 여세요.");
    let text = before;
    for (let i = prompts.length - 1; i >= 0; --i) {
      const p = prompts[i],
        raw = inputs[i].value.trim();
      const lineStart = before.lastIndexOf("\n", p.start - 1) + 1;
      const value =
        !active().origin &&
        before.slice(lineStart, p.start).trimStart().startsWith("|")
          ? raw.replaceAll("|", "\\|")
          : raw;
      if (value)
        text = text.slice(0, p.start) + value + text.slice(p.start + p.len);
    }
    if (text !== before) {
      source.value = text;
      dirty = true;
      refresh();
    }
  });
  inputs[0]?.focus();
};
// Keep the displayed revision separate from the newest editor revision.
// At most one render is running and one (the latest) can be waiting.
let composing = false,
  running = null,
  queued = false,
  navigating = false,
  displayed = -1,
  lastSvg = null,
  startedAt = 0,
  latency = 0,
  slowTimer;
function showFieldCount() {
  const count =
    !active().origin && source.value.includes("[") ? fields().length : 0;
  $("fill").hidden = !count;
  $("fill").textContent = "빈칸 " + count + "개";
}
function requestPreview() {
  if (running !== null) {
    queued = true;
    return;
  }
  if (source.value.length >= 30000) showFieldCount();
  running = rev;
  startedAt = Date.now();
  send("preview", {
    rev,
    page,
    displayed: pages ? displayed : null,
    choice: window.advisor.choice(),
    overrides: window.formMapper.overrides(),
    id: rule.value,
    text: source.value,
  });
}
function refresh() {
  clearTimeout(timer);
  queued = false;
  rev++;
  window.advisor.invalidate();
  window.formMapper.invalidate();
  window.picks.invalidate();
  navigating = false;
  const r = active();
  document.body.classList.toggle("formMode", !!r.origin);
  $("originalBar").hidden = !r.origin;
  $("styleName").textContent = r.name;
  $("styleName").title = r.agency + " · " + r.name;
  const hasSource = source.value.length > 0;
  $("formatTools").hidden = !hasSource;
  if (!hasSource || r.origin) {
    $("insertRow").hidden = true;
    $("insertToggle").setAttribute("aria-expanded", "false");
  }
  $("dropFile").hidden = hasSource;

  $("blankPage").hidden = hasSource || !!r.origin;
  $("md").disabled = !hasSource;
  $("details").textContent = r.origin
    ? families[family(r)] + " · 입력 " + r.sections.length + "개"
    : "제목 " + r.title + " pt  ·  본문 " + r.body + " pt  ·  시범 서식";
  $("count").textContent = source.value.length.toLocaleString() + "자";
  $("canvas").setAttribute("aria-busy", "true");
  $("save").disabled = true;
  $("guide").disabled = !r.origin;
  if (r.origin) $("guide").textContent = "원본 정보 ›";
  paging();
  if (composing) return;
  const empty = !source.value.trim();
  if (source.value.length < 30000 || empty) showFieldCount();
  if ((empty && !r.origin) || !pages) {
    page = pages = 0;
    paging();
    lastSvg = null;
    $("paper").hidden = true;
    $("previewIssue").hidden = true;
    $("empty").hidden = !hasSource && !r.origin;
    $("status").textContent = empty ? "입력 대기" : "조판 중…";
    $("empty").textContent = empty
      ? "원고를 입력하면 여기에 한글 문서가 표시됩니다."
      : "서식을 적용하고 있습니다…";
  }
  if (empty && !r.origin) {
    $("canvas").setAttribute("aria-busy", "false");
    clearTimeout(slowTimer);
    slowTimer = null;
    missing = recommended();
    warnings = [];
    $("guide").disabled = false;
    $("guide").textContent = r.origin ? "원본 정보 ›" : "권장 항목 보기";
    return;
  }
  if (!slowTimer)
    slowTimer = setTimeout(() => {
      $("status").textContent = "미리보기 갱신 중…";
    }, 600);
  // Keep feedback quick for small files and avoid overloading slower machines.
  timer = setTimeout(
    requestPreview,
    pages ? Math.min(240, Math.max(85, latency)) : 0,
  );
}
function goToPage(target) {
  if (displayed !== rev || navigating || target < 0 || target >= pages) return;
  navigating = true;
  paging();
  send("page", { rev, page: target });
}
function previewFailed(message) {
  navigating = false;
  paging();
  if (displayed === rev) return toast(message);
  clearTimeout(slowTimer);
  slowTimer = null;
  $("canvas").setAttribute("aria-busy", "false");
  $("status").textContent = "조판 오류";
  if (!pages) {
    $("empty").textContent = message;
    return;
  }
  $("previewIssue").textContent = "이전 미리보기 표시 중 · " + message;
  $("previewIssue").hidden = false;
}
// WebKit suspends animation frames when the window is covered. Commit once
// even if it becomes hidden between decode and the requested frame.
function paintPreview(commit) {
  if (document.hidden) return commit();
  let pending = true;
  function once() {
    if (!pending) return;
    pending = false;
    clearTimeout(fallback);
    commit();
  }
  const fallback = setTimeout(once, 180);
  requestAnimationFrame(once);
}
async function showPage(m) {
  if (m.type === "preview" && m.review) window.advisor.update(m.review);
  // Decode off screen. A newer edit can arrive during load, decode or paint.
  const changed = !m.unchanged && m.svg !== lastSvg;
  let next;
  if (changed) {
    next = new Image();
    next.alt = $("paper").alt;
    try {
      await new Promise((resolve, reject) => {
        next.onload = resolve;
        next.onerror = reject;
        next.src = "data:image/svg+xml;base64," + m.svg;
      });
      if (m.rev !== rev) return;
      // Some WebKit versions reject decode() for an already loaded SVG.
      if (!document.hidden && next.decode) {
        let limit;
        await Promise.race([
          next.decode().catch(() => {}),
          new Promise((resolve) => {
            limit = setTimeout(resolve, 200);
          }),
        ]);
        clearTimeout(limit);
      }
    } catch {
      if (m.rev === rev)
        previewFailed("미리보기 이미지를 불러오지 못했습니다.");
      return;
    }
  }
  paintPreview(() => {
    if (m.rev !== rev) return;
    const canvas = $("canvas");
    const top = m.type === "page" || m.page !== page ? 0 : canvas.scrollTop;
    const left = canvas.scrollLeft;
    if (changed) {
      next.id = "paper";
      next.style.width = scale + "%";
      $("paper").replaceWith(next);
      lastSvg = m.svg;
    }
    $("empty").hidden = true;
    $("previewIssue").hidden = true;
    if (m.type === "preview") {
      clearTimeout(slowTimer);
      slowTimer = null;
      $("canvas").setAttribute("aria-busy", "false");
      pages = m.pages;
      displayed = rev;
      if (plannedSections?.id === rule.value) {
        const headings = new Set(
          [...source.value.matchAll(/^##[ \t]+(.+)$/gm)].map((m) =>
            m[1].trim(),
          ),
        );
        missing = recommended().filter((t) => !headings.has(t));
      } else missing = m.missing;
      warnings = m.warnings;
      if (!m.review || active().origin)
        $("guide").textContent = active().origin
          ? "원본 정보 ›"
          : missing.length
            ? "권장 항목 " + missing.length + "개 미입력 ›"
            : "권장 항목 확인 ›";
      $("guide").disabled = false;
      $("status").textContent =
        warnings.join(" ") || "표 " + m.tables + "개 · " + pages + "쪽";
      $("save").disabled = false;
    }
    navigating = false;
    page = m.page;
    paging();
    if (changed || top !== canvas.scrollTop) {
      canvas.scrollTop = top;
      canvas.scrollLeft = left;
    }
  });
}
function choose(id) {
  rule.replaceChildren(
    ...rules
      .filter((r) => r.agency === agency.value)
      .map(
        (r) =>
          new Option(
            r.name +
              (r.origin?.category === "law" ? " · " + r.origin.number : ""),
            r.id,
          ),
      ),
  );
  if (id) {
    rule.value = id;
    refresh();
  } else switchRule();
}
function modal(title, text) {
  $("heading").textContent = title;
  const body = $("content"),
    intro = document.createElement("p");
  intro.textContent = text;
  body.replaceChildren(intro);
  $("dialog").showModal();
  return body;
}
function row(parent, left, right) {
  const div = document.createElement("div"),
    value = document.createElement("span");
  div.className = "row";
  value.textContent = right;
  div.append(left, value);
  parent.append(div);
}
function button(parent, text, action) {
  const btn = document.createElement("button");
  btn.textContent = text;
  btn.className = "primary";
  btn.onclick = () => {
    $("dialog").close();
    action();
  };
  parent.append(btn);
}
function changeDocument(action) {
  if (!dirty && !window.formMapper.pending()) return action();
  const body = modal(
    "현재 원고를 닫을까요?",
    window.formMapper.pending()
      ? "직접 수정한 입력값과 저장하지 않은 원고가 사라집니다."
      : "편집한 Markdown을 저장하지 않으면 변경 내용이 사라집니다.",
  );
  button(body, "저장하지 않고 계속", action);
}
function setDocument(name, text, plan) {
  window.advisor.reset();
  window.formMapper.reset();
  window.picks.reset();
  plannedSections = plan;
  dirty = false;
  $("filename").textContent = name;
  source.value = text;
  source.scrollTop = 0;
  $("canvas").scrollTop = $("canvas").scrollLeft = 0;
  composing = false;
  page = pages = 0;
  refresh();
}
function insert(
  text,
  start = source.selectionStart,
  end = source.selectionEnd,
) {
  source.focus();
  source.setRangeText(text, start, end, "end");
  dirty = true;
  refresh();
}
function zoom(delta) {
  scale = delta === 0 ? 100 : Math.min(220, Math.max(60, scale + delta));
  $("paper").style.width = scale + "%";
  $("zoom").textContent = scale + "%";
  $("minus").disabled = scale <= 60;
  $("plus").disabled = scale >= 220;
}
window.requestClose = () => {
  if ($("pickDialog").open) return $("pickDialog").close();
  if ($("mapDialog").open) return $("mapDialog").close();
  if ($("adviceDialog").open) return $("adviceDialog").close();
  if ($("dialog").open) $("dialog").close();
  if ($("sectionsDialog").open) return $("sectionsDialog").close();
  if ($("quick").open) return $("quick").close();
  if ($("studio").open) return $("studio").close();
  if (window.quickWriter?.pending()) {
    const body = modal(
      "문서로를 종료할까요?",
      (dirty ? "저장하지 않은 원고와 " : "") +
        "편집기로 가져오지 않은 간편 작성 입력값이 사라집니다.",
    );
    button(body, "저장하지 않고 종료", () => send("exit"));
  } else changeDocument(() => send("exit"));
};
$("pack").onclick = () => send("pack");
$("open").onclick = () => changeDocument(() => send("open"));
$("extract").onclick = () =>
  changeDocument(() => send("open", { hangul: true }));
$("md").onclick = () => send("markdown", { text: source.value });
$("save").onclick = () => send("save", { rev });
$("clear").onclick = () =>
  changeDocument(() => {
    if (active().origin) starterDocument();
    else {
      suggested = "report";
      setDocument("새 문서.md", "");
    }
    source.focus();
  });
$("close").onclick = () => $("dialog").close();
$("prev").onclick = () => goToPage(page - 1);
$("next").onclick = () => goToPage(page + 1);
$("minus").onclick = () => zoom(-10);
$("plus").onclick = () => zoom(10);
$("zoom").onclick = () => zoom(0);
$("table").onclick = () =>
  insert(
    "\n\n| 구분 | 내용 | 비고 |\n| --- | --- | --- |\n| 항목 | 내용 |  |\n\n",
  );
document.querySelectorAll("[data-prefix]").forEach(
  (btn) =>
    (btn.onclick = () => {
      const start =
        source.value.slice(0, source.selectionStart).lastIndexOf("\n") + 1;
      const old = source.value.slice(start).match(/^(#{1,6} |[-*>] |\d+\. )/);
      insert(btn.dataset.prefix, start, start + (old ? old[0].length : 0));
    }),
);
$("guide").onclick = () => {
  const r = active();
  if (r.origin) {
    const body = modal(
      r.name,
      provenance(r) +
        "\n" +
        r.origin.statute +
        "\n\n" +
        r.origin.source +
        "\nSHA-256  " +
        r.origin.sha256 +
        "\n\n입력란은 원본의 일부입니다. 긴 내용, 체크 표시와 서명은 저장한 문서에서 확인해 주세요.",
    );
    for (const t of r.sections) row(body, t, window.formMapper.status(t));
    return;
  }
  if (window.advisor.open()) return;
  const body = modal(
    active().name,
    "소제목을 기준으로 확인합니다. 공식 배포 서식과 차이가 있을 수 있습니다.\n" +
      warnings.join("\n"),
  );
  recommended().forEach((t) =>
    row(body, t, missing.includes(t) ? "미입력" : "확인됨"),
  );
  if (missing.length)
    button(body, "빠진 소제목 " + missing.length + "개 추가", () => {
      const text =
        (source.value.trim() ? "\n\n" : "# " + active().name + "\n\n") +
        missing.map((t) => "## " + t).join("\n\n") +
        "\n";
      insert(text, source.value.length, source.value.length);
      source.scrollTop = source.scrollHeight;
    });
};
$("library").onclick = () => {
  const n = catalog.reduce((s, a) => s + a.total, 0);
  const body = modal(
    "수집 현황",
    "문구 분석 · 보관 원문 " +
      measured["전체"]["전체"].toLocaleString() +
      "개 · 기관명 " +
      (Object.keys(measured).length - 1) +
      "개\n문단 추가에서 기관별 표현 빈도를 확인할 수 있습니다.\n\n초기 서식 조사 · 게시물 및 법정서식 " +
      n.toLocaleString() +
      "건 · 기관명 " +
      catalog.length +
      "개\n제목 기준 분류이며 같은 공고가 여러 곳에 게시될 수 있습니다. 한글 파일 분석은 일부 표본에 한합니다.",
  );
  const list = document.createElement("details"),
    label = document.createElement("summary");
  label.textContent =
    "한국도로공사 기술자료 · 별도 " + road.length.toLocaleString() + "건";
  list.append(label);
  const search = document.createElement("input");
  search.placeholder = "자료명 또는 분류 검색";
  const results = document.createElement("div");
  list.append(search, results);
  body.append(list);
  search.oninput = () => {
    results.replaceChildren();
    const matches = road.filter((x) =>
      (x.kind + " " + x.title).includes(search.value.trim()),
    );
    row(
      results,
      "일치 " + matches.length + "건",
      "자료를 열어 관련 서식을 선택하세요",
    );
    let offset = 0;
    function show() {
      for (const x of matches.slice(offset, offset + 40)) {
        const item = document.createElement("details"),
          title = document.createElement("summary");
        title.textContent = x.title;
        item.append(title);
        row(item, x.kind, x.code);
        row(
          item,
          "공개 상세",
          x.fields?.length
            ? x.fields.join(" · ")
            : x.fields
              ? "일치 항목 없음"
              : "목록만 수집",
        );
        const choices = [
          [/표지/, "ex-sign"],
          [/에너지/, "ex-energy"],
          [/기준/, "ex-criteria"],
          [/유지관리/, "ex-maintenance"],
          [/점검|안전/, "ex-safety"],
          [/계획/, "ex-plan"],
        ];
        const id = choices.find(([p]) => p.test(x.title))?.[1] || "ex-review";
        const related = rules.find((r) => r.id === id);
        if (related)
          button(item, related.name + " 서식 보기", () => openGallery(id));
        results.append(item);
      }
      offset += 40;
      if (offset < matches.length) {
        const next = document.createElement("button");
        next.textContent = "더 보기";
        next.onclick = () => {
          next.remove();
          show();
        };
        results.append(next);
      }
    }
    show();
  };
  search.oninput();
  for (const a of catalog) {
    const entry = document.createElement("details");
    const title = document.createElement("summary");
    title.textContent = a.agency + "  ·  " + a.total.toLocaleString() + "건";
    entry.append(title);
    for (const k of a.kinds) {
      const words = Object.keys(k.labels).slice(0, 4);
      row(
        entry,
        k.kind + " " + k.count + "건",
        k.files
          ? "분석 " + k.files + "개 · " + words.join(", ")
          : "목록만 수집",
      );
    }
    body.append(entry);
  }
};
source.oncompositionstart = () => {
  composing = true;
  refresh();
};
source.oncompositionend = () => {
  composing = false;
  refresh();
};
source.oninput = (event) => {
  dirty = true;
  if (autoStyle && event?.inputType === "insertFromPaste" && !composing) {
    const matched = window.formMapper.identify(source.value);
    if (matched && matched !== rule.value) {
      suggested = matched;
      selectStyle(matched);
      return;
    }
  }
  refresh();
};
agency.onchange = () => {
  auto(false);
  choose();
};
rule.onchange = () => {
  auto(false);
  switchRule();
};
window.addEventListener("keydown", (e) => {
  if (
    !(e.metaKey || e.ctrlKey) ||
    $("dialog").open ||
    $("studio").open ||
    $("quick").open ||
    $("pickDialog").open ||
    $("mapDialog").open ||
    $("adviceDialog").open ||
    $("sectionsDialog").open
  )
    return;
  const id = { o: "open", s: e.shiftKey ? "md" : "save" }[e.key.toLowerCase()];
  if (id) {
    e.preventDefault();
    $(id).click();
  }
});
window.receive = (m) => {
  if (
    running !== null &&
    m.rev === running &&
    (m.type === "preview" || m.type === "error")
  ) {
    latency = Math.round(0.6 * latency + 0.4 * (Date.now() - startedAt));
    running = null;
    if (queued) {
      queued = false;
      requestPreview();
    }
  }
  if (m.rev != null && m.rev !== rev) return;
  if (m.mapping) window.formMapper.update(m.mapping);
  switch (m.type) {
    case "suggestions":
      window.picks.receive(m);
      break;
    case "command":
      if (
        !document.querySelector?.("dialog[open]") &&
        $(m.id) &&
        !$(m.id).disabled
      )
        $(m.id).click();
      break;
    case "init":
      rules = m.rules;
      window.quickWriter?.init(m.workflows);
      measured = m.language.agencies;
      window.advisor.init(m.workflows, measured);
      window.sectionsInit?.(m.workflows, m.language);
      catalog = m.catalog;
      road = m.road;
      agency.replaceChildren(
        ...[...new Set(rules.map((r) => r.agency))].map(
          (a) => new Option(a, a),
        ),
      );
      source.value = "";
      selectStyle("report");
      break;
    case "draft":
      window.quickWriter.receive(m);
      break;
    case "sample":
      sampleResult(m);
      break;
    case "registered":
    case "pack":
      if ($("studio").open) $("studio").close();
      cache.clear();
      rules = m.rules;
      agency.replaceChildren(
        ...[...new Set(rules.map((r) => r.agency))].map(
          (a) => new Option(a, a),
        ),
      );
      agency.value = rules.find((r) => r.id === m.id).agency;
      auto(false);
      choose(m.id);
      toast(
        m.saved
          ? "서식을 파일에 저장하고 등록했습니다."
          : "현재 세션에 서식을 등록했습니다.",
      );
      if (m.type === "registered") openGallery(m.id);
      break;
    case "drag":
      $("dropOverlay").hidden = !m.active;
      break;
    case "dropError":
      $("dropOverlay").hidden = true;
      toast(m.text);
      break;
    case "reading":
      $("dropOverlay").hidden = true;
      imports.push({ dropped: m.dropped, rev });
      $("status").textContent = "원본 읽는 중…";
      break;
    case "openError":
      imports.shift();
      $("status").textContent = "파일 열기 실패";
      toast(m.text);
      break;
    case "opened":
      {
        const request = imports.shift();
        if (
          $("quick").open ||
          $("studio").open ||
          $("pickDialog").open ||
          $("mapDialog").open ||
          $("adviceDialog").open ||
          $("sectionsDialog").open ||
          $("dialog").open
        ) {
          $("status").textContent = "창을 닫은 후 다시 열어 주세요.";
          break;
        }
        const load = () => {
          const lines = m.text
            .trim()
            .split(/\r?\n/)
            .filter((t) => t.trim());
          const candidates = rules.filter(
            (r) =>
              r.origin &&
              lines[0] === "# " + r.name &&
              lines.length === 1 + r.sections.length &&
              r.sections.every((key, i) =>
                lines[i + 1].startsWith("- " + key + ":"),
              ),
          );
          const matched = window.formMapper.identify(m.text, m.name);
          suggested =
            candidates.length === 1
              ? candidates[0].id
              : matched || m.style || "report";
          if (autoStyle) selectStyle(suggested);
          setDocument(m.name, m.text);
          if (m.imported) {
            toast("변환 완료 · MD 저장으로 내보내세요.");
            if (m.warnings.length)
              modal("한글 문서 가져오기", m.warnings.join("\n"));
          }
        };
        if (
          (dirty || window.formMapper.pending()) &&
          (request?.dropped ||
            request?.rev !== rev ||
            source.value !== openingText)
        )
          changeDocument(load);
        else load();
      }
      break;
    case "preview":
    case "page":
      showPage(m);
      break;
    case "saved":
      window.formMapper.saved(m);
      if (m.markdown && source.value === m.text) dirty = false;
      toast("저장 완료 · " + m.path);
      break;
    case "error":
      if (m.rev == null && $("studio").open)
        return modal("서식을 확인하세요", m.text);
      if (m.rev != null) previewFailed(m.text);
      else toast(m.text);
  }
};

// The worker renders one gallery sample at a time. Its HWPX never replaces
// the editor's cached export, even when a card is selected during typing.
const studio = $("studio"),
  cache = new Map(),
  starter = $("starter");
let selected,
  ticket = 0,
  job,
  draftTimer,
  draftVersion = 0,
  pending,
  draftId;
const controls = [
  "org",
  "label",
  "layout",
  "number",
  "titlePt",
  "bodyPt",
  "bullet",
  "accent",
  "sections",
  "starter",
];
const example = (r) =>
  r.starter ||
  "# " +
    r.name +
    "\n\n" +
    r.sections.map((t) => "## " + t + "\n\n- 내용을 입력하세요.").join("\n\n") +
    "\n";
const snippets = {
  요약: "요약: 핵심 내용을 입력하세요.",
  목차: "[목차]",
  결재: "| 담당 | 검토 | 결재 |\n| --- | --- | --- |\n|  |  |  |",
  붙임: "붙임: 자료명",
  별첨: "별첨: 자료명",
  글상자: "글상자: 안내 사항<br>세부 사항",
  꺾쇠박스: "꺾쇠박스: 추진 경과 | 3월 계획 수립<br>6월 현장 점검",
  "3단": 3,
  "4단": 4,
  "5단": 5,
};
for (const [name, item] of Object.entries(snippets)) {
  for (const target of [source, starter]) {
    const b = document.createElement("button");
    b.textContent = name;
    b.title = name + (typeof item === "number" ? " 순서표" : "") + " 삽입";
    b.onclick = () => {
      const text =
        "\n\n" +
        (typeof item === "string"
          ? item
          : "[순서표]\n" +
            Array.from(
              { length: item },
              (_, i) =>
                "|" +
                (i + 1) +
                "단계|세부 내용<br>담당 부서|" +
                ["계획", "준비", "실행", "점검", "평가"][i] +
                "|",
            ).join("\n")) +
        "\n\n";
      if (target === source) return insert(text);
      target.focus();
      target.setRangeText(
        text,
        target.selectionStart,
        target.selectionEnd,
        "end",
      );
      draftChanged();
    };
    $(target === source ? "shortcuts" : "buildTools").append(b);
  }
}
function showSample(result) {
  $("sample").hidden = !result?.svg;
  $("wait").hidden = !!result?.svg;
  $("wait").textContent = result?.error || "한글로 조판 중…";
  if (result?.svg) $("sample").src = result.svg;
  $("use").disabled = $("download").disabled = !result?.svg;
}
function pump() {
  if (!studio.open || job) return;
  if (!$("builder").hidden) {
    if (!pending) return;
    job = pending;
    pending = null;
  } else {
    const next = [...$("cards").children].find(
      (el) => el.dataset.id && !el.dataset.done,
    );
    const r =
      selected && !cache.has(selected.id)
        ? selected
        : rules.find((r) => r.id === next?.dataset.id);
    if (!r) return;
    job = { rule: r, text: example(r) };
  }
  job.ticket = ++ticket;
  send("sample", job);
}
function paintCard(el, result) {
  if (!result) return;
  el.dataset.done = "1";
  const thumb = el.querySelector("div");
  if (result.error) {
    thumb.textContent = "원고 확인 필요";
    return;
  }
  const img = document.createElement("img");
  img.alt = "";
  img.src = result.svg;
  thumb.replaceChildren(img);
}
function sampleResult(m) {
  if (job?.ticket !== m.ticket) return;
  const done = job;
  job = null;
  if (m.svg) m.svg = "data:image/svg+xml;base64," + m.svg;
  if (done.version != null) {
    if (done.version === draftVersion && !$("builder").hidden) showSample(m);
  } else if (rules.includes(done.rule)) {
    const id = done.rule.id;
    cache.set(id, m);
    if (cache.size > 60) {
      const old = cache.keys().next().value;
      cache.delete(old);
    }
    if ($("builder").hidden) {
      const card = [...$("cards").children].find((el) => el.dataset.id === id);
      if (card) paintCard(card, m);
      if (selected?.id === id) showSample(m);
    }
  }
  pump();
}
function highlight(r) {
  selected = r;
  $("chosen").textContent = r?.name || "서식을 선택하세요";
  $("apply").disabled = $("start").disabled = !r;
  $("customize").hidden = !!r?.origin;
  $("customize").disabled = !r || !!r.origin;
  $("originInfo").hidden = !r?.origin;
  $("originInfo").textContent = r?.origin
    ? provenance(r) +
      "\n" +
      r.origin.statute +
      (family(r) === "press"
        ? "\n발표 당시의 로고와 표어가 포함될 수 있습니다."
        : "")
    : "";
  $("apply").textContent = r?.origin ? "원고로 자동 입력" : "내 원고에 적용";
  for (const c of $("cards").children)
    c.setAttribute("aria-pressed", String(c.dataset.id === r?.id));
  $("sheet").scrollTop = 0;
  showSample(cache.get(r?.id));
  if (!r) $("wait").textContent = "검색 조건을 변경해 주세요.";
  pump();
}
function filterCards() {
  const q = $("search").value.toLowerCase().replace(/\s/g, "");
  const items = rules
    .filter(
      (r) =>
        (!$("filter").value || r.agency === $("filter").value) &&
        (!$("family").value || family(r) === $("family").value) &&
        [r.agency, r.name, r.origin?.statute, r.origin?.number, ...r.sections]
          .join("")
          .toLowerCase()
          .replace(/\s/g, "")
          .includes(q),
    )
    .sort(
      (a, b) =>
        Object.keys(families).indexOf(family(a)) -
        Object.keys(families).indexOf(family(b)),
    );
  $("total").textContent = items.length + "종";
  const cards = $("cards");
  cards.replaceChildren();
  // Limit concurrent DOM images for large external packs.
  let offset = 0;
  function more() {
    const batch = items.slice(offset, offset + 24);
    offset += batch.length;
    for (const r of batch) {
      const c = document.createElement("button"),
        thumb = document.createElement("div"),
        name = document.createElement("b"),
        org = document.createElement("small");
      c.dataset.id = r.id;
      thumb.textContent = "조판 대기";
      name.textContent = r.name;
      org.textContent = r.agency + (r.origin ? " · " + r.origin.number : "");
      c.title = r.name + (r.origin ? " · " + r.origin.statute : "");
      c.append(thumb, name, org);
      c.onclick = () => highlight(r);
      cards.append(c);
      paintCard(c, cache.get(r.id));
    }
    if (offset < items.length) {
      const b = document.createElement("button");
      b.textContent = "더 보기";
      b.onclick = () => {
        b.remove();
        more();
        pump();
      };
      cards.append(b);
    }
  }
  if (selected && items.indexOf(selected) >= 24) {
    items.splice(items.indexOf(selected), 1);
    items.unshift(selected);
  }
  more();
  cards.scrollTop = 0;
  highlight(items.includes(selected) ? selected : items[0]);
}
function mode(edit) {
  clearTimeout(draftTimer);
  draftVersion++;
  pending = null;
  for (const id of ["browse", "customize", "pickActions", "total"])
    $(id).hidden = edit;
  for (const id of ["builder", "buildActions", "back"]) $(id).hidden = !edit;
  $("studioTitle").textContent = edit ? "새 서식 만들기" : "서식 갤러리";
  if (!studio.open) studio.showModal();
}
function openGallery(id) {
  mode(false);
  $("search").value = "";
  $("family").value = "";
  $("filter").replaceChildren(
    new Option("전체 기관", ""),
    ...[...new Set(rules.map((r) => r.agency))].map((a) => new Option(a, a)),
  );
  selected = rules.find((r) => r.id === id);
  filterCards();
  const c = [...$("cards").children].find((c) => c.dataset.id === id);
  if (c) c.scrollIntoView({ block: "nearest" });
}
function editRule(r) {
  mode(true);
  $("originInfo").hidden = true;
  draftId = "custom-" + Date.now();
  const values = [
    r.agency,
    r.name + " 사본",
    r.layout,
    r.number,
    r.title,
    r.body,
    r.bullet,
    r.color,
    r.sections.join(", "),
    example(r),
  ];
  controls.forEach((id, i) => ($(id).value = values[i]));
  $("builder").scrollTop = starter.scrollTop = 0;
  showSample();
  draftChanged();
}
function draft() {
  const [
    agency,
    name,
    layout,
    number,
    title,
    body,
    bullet,
    color,
    sections,
    text,
  ] = controls.map((id) => $(id).value.trim());
  return {
    agency,
    name,
    layout,
    number,
    title: +title,
    body: +body,
    bullet,
    color,
    sections: sections
      .split(/[,，]/)
      .map((t) => t.trim())
      .filter(Boolean),
    starter: text,
    id: draftId,
  };
}
function draftChanged() {
  pending = null;
  clearTimeout(draftTimer);
  draftVersion++;
  $("use").disabled = $("download").disabled = true;
  $("chosen").textContent = $("label").value;
  draftTimer = setTimeout(() => {
    const rule = draft();
    pending = { rule, text: rule.starter, version: draftVersion };
    pump();
  }, 300);
}
$("builder").oninput = draftChanged;
$("skeleton").onclick = () => {
  const titles = draft().sections.filter(
    (t) => !starter.value.includes("## " + t),
  );
  if (!starter.value.trim()) starter.value = "# " + draft().name;
  starter.value += titles.map((t) => "\n\n## " + t + "\n").join("");
  starter.scrollTop = starter.scrollHeight;
  draftChanged();
};
$("use").onclick = () => send("register", { rule: draft(), save: false });
$("download").onclick = () => send("register", { rule: draft(), save: true });
$("gallery").onclick = () =>
  openGallery(active().origin ? active().id : undefined);
$("design").onclick = () => editRule(active().origin ? rules[0] : active());
$("back").onclick = () => openGallery(selected?.id || active().id);
$("customize").onclick = () => editRule(selected);
$("family").onchange = $("filter").onchange = $("search").oninput = filterCards;
$("exitStudio").onclick = () => studio.close();
function applyRule(r, start) {
  studio.close();
  auto(false);
  agency.value = r.agency;
  if (start) setDocument(r.name + ".md · 예시", example(r));
  choose(r.id);
}
$("start").onclick = () => {
  const r = selected;
  changeDocument(() => applyRule(r, true));
};
$("apply").onclick = () => applyRule(selected, false);
/*FORMS*/
/*PICKS*/
/*ADVICE*/
/*SECTIONS*/
/*QUICK*/
send("init");
