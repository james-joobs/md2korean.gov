// Exercise the shipped editor's IPC and rendering callbacks without a native window.
// Control image loads and animation frames separately to reproduce stale completions.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";
import test from "node:test";

function editor(blank = false, hidden = false) {
  const elements = {},
    jobs = [],
    images = [],
    frames = [],
    timers = new Map();
  class Element {
    textContent = "";
    value = "";
    hidden = false;
    style = {};
    scrollTop = 0;
    scrollLeft = 0;
    children = [];
    events = {};
    append(...nodes) {
      this.children.push(...nodes);
    }
    prepend(...nodes) {
      this.children.unshift(...nodes);
    }
    replaceChildren(...nodes) {
      this.children = nodes;
    }
    addEventListener(key, fn) {
      this.events[key] = fn;
    }
    hasAttribute(key) {
      return key === "src" ? !!this.url : key in this;
    }
    showModal() {
      this.open = true;
    }
    close() {
      this.open = false;
      this.onclose?.();
    }
    focus() {}
    setSelectionRange() {}
    setRangeText(value, start, end) {
      this.value = this.value.slice(0, start) + value + this.value.slice(end);
    }
    click() {
      this.onclick?.();
    }
    setAttribute(name, value) {
      this[name] = value;
    }
    replaceWith(element) {
      elements[element.id] = element;
    }
  }
  const get = (id) => (elements[id] ??= new Element());
  const window = {
    addEventListener() {},
    ipc: {
      postMessage(data) {
        jobs.push(JSON.parse(data));
      },
    },
  };
  const workflows = JSON.parse(readFileSync("catalog/workflows.json", "utf8"));
  get("qSteps").replaceChildren(new Element(), new Element(), new Element());
  runInNewContext(
    readFileSync("ui/app.js", "utf8")
      .replace("/*PICKS*/", () => readFileSync("ui/picks.js", "utf8"))
      .replace("/*FORMS*/", () => readFileSync("ui/forms.js", "utf8"))
      .replace("/*ADVICE*/", () => readFileSync("ui/advice.js", "utf8"))
      .replace("/*SECTIONS*/", () => readFileSync("ui/sections.js", "utf8"))
      .replace("/*QUICK*/", () => readFileSync("ui/quick.js", "utf8")),
    {
      window,
      document: {
        hidden,
        body: { classList: { toggle() {} } },
        getElementById: get,
        createElement: () => new Element(),
        createElementNS: () => new Element(),
        querySelectorAll: () => [],
      },
      Option: class {},
      Image: class extends Element {
        set src(data) {
          this.url = data;
          images.push(this);
        }
        async decode() {}
      },
      setTimeout(f, ms) {
        timers.set(f, ms);
        return f;
      },
      clearTimeout: (f) => timers.delete(f),
      requestAnimationFrame: (f) => frames.push(f),
    },
  );
  function fire(suggestions = false) {
    for (const [f, ms] of timers)
      if (ms < 500 || (suggestions && ms === 520)) {
        timers.delete(f);
        f();
      }
  }
  function edit(value) {
    get("source").value = value;
    get("source").oninput();
    fire();
  }
  function reply(job, svg = "one", review) {
    window.receive({
      type: job.action,
      rev: job.rev,
      page: job.page,
      pages: 3,
      tables: 1,
      svg,
      warnings: [],
      missing: [],
      review,
    });
  }
  async function load() {
    images.shift().onload();
    await new Promise((resolve) => setImmediate(resolve));
  }
  async function paint() {
    if (images.length) await load();
    frames.shift()();
  }
  assert.equal(jobs.shift().action, "init");
  window.receive({
    type: "init",
    workflows,
    language: JSON.parse(readFileSync("catalog/language.json", "utf8")),
    rules: [
      {
        id: "ex-plan",
        agency: "한국도로공사",
        name: "문서",
        starter: "# 제목",
        sections: [],
      },
      {
        id: "ex-training",
        agency: "한국도로공사",
        name: "직원 교육계획",
        sections: ["일정"],
      },
      JSON.parse(readFileSync("catalog/originals.json", "utf8")).find(
        (r) => r.id === "form-ca6b5598c9b81e11",
      ),
    ],
  });
  if (!blank) {
    window.receive({
      type: "opened",
      text: "# 제목",
      name: "시작.md",
      style: "ex-plan",
    });
    fire();
    reply(jobs.shift());
  }
  return { get, jobs, images, frames, window, fire, edit, reply, load, paint };
}
test("retain page, scroll and zoom through Korean composition and repaint", async () => {
  const { get, jobs, edit, fire, reply, paint, load } = editor();
  await paint();
  get("next").onclick();
  reply(jobs.shift(), "two");
  await paint();
  get("plus").onclick();
  get("canvas").scrollTop = 314;
  get("canvas").scrollLeft = 21;
  const before = get("paper");
  get("source").oncompositionstart();
  for (const value of ["ㅎ", "하", "한"]) {
    edit(value);
    assert.equal(get("paper").hidden, false);
  }
  assert.equal(jobs.length, 0);
  get("source").oncompositionend();
  fire();
  assert.equal(jobs[0].page, 1);
  reply(jobs.shift(), "updated");
  await load();
  assert.equal(get("paper"), before);
  assert.equal(get("empty").hidden, true);
  assert.equal(get("save").disabled, true);
  assert.equal(get("pages").textContent, "2 / 3");
  await paint();
  assert.notEqual(get("paper"), before);
  assert.equal(get("save").disabled, false);
  assert.equal(get("canvas").scrollTop, 314);
  assert.equal(get("canvas").scrollLeft, 21);
  assert.equal(get("paper").style.width, "110%");
});
test("discard stale responses, coalesce pending renders, skip identical SVG", async () => {
  const { get, jobs, images, edit, reply, load, paint } = editor();
  await paint();
  const before = get("paper");
  edit("first");
  edit("second");
  edit("third");
  assert.equal(jobs.length, 1);
  reply(jobs.shift(), "stale");
  assert.equal(images.length, 0);
  const third = jobs.shift();
  assert.equal(third.text, "third");
  // Editor revisions are sequential. A loaded response may lose the race to the next keystroke.
  reply(third, "third");
  await load();
  edit("fourth");
  await paint();
  assert.equal(get("paper"), before);
  reply(jobs.shift(), "one");
  assert.equal(images.length, 0);
  await paint();
  assert.equal(get("paper"), before);
  assert.equal(get("save").disabled, false);
});
test("retain paper on error, block stale save, recover, and clear deliberately", async () => {
  const { get, jobs, window, edit, reply, paint } = editor();
  await paint();
  const before = get("paper");
  edit("invalid");
  window.receive({ type: "error", rev: jobs.shift().rev, text: "입력 오류" });
  assert.equal(get("paper"), before);
  assert.equal(before.hidden, false);
  assert.equal(get("save").disabled, true);
  assert.equal(get("previewIssue").hidden, false);
  edit("valid");
  reply(jobs.shift(), "two");
  await paint();
  assert.equal(get("previewIssue").hidden, true);
  assert.equal(get("save").disabled, false);
  edit("");
  assert.equal(get("paper").hidden, true);
  assert.equal(get("blankPage").hidden, false);
  assert.equal(get("dropFile").hidden, false);
});
test("unchanged page response commits the new document without an image transfer", async () => {
  const { get, jobs, edit, window, images, paint } = editor();
  await paint();
  const paper = get("paper");
  get("canvas").scrollTop = 173;
  edit("긴 문서".repeat(10000) + " [담당자]");
  assert.equal(get("fill").textContent, "빈칸 1개");
  const update = jobs.shift();
  assert.equal(update.displayed, update.rev - 1);
  window.receive({
    type: "preview",
    rev: update.rev,
    page: 0,
    pages: 4,
    unchanged: true,
    missing: [],
    warnings: [],
    tables: 2,
  });
  await paint();
  assert.equal(images.length, 0);
  assert.equal(get("paper"), paper);
  assert.equal(get("canvas").scrollTop, 173);
  assert.equal(get("pages").textContent, "1 / 4");
  get("save").onclick();
  assert.deepEqual(jobs.shift(), { action: "save", rev: update.rev });
});

test("간편 작성 keeps jobs separate, rejects stale drafts and preserves editor until acceptance", async () => {
  const { get, jobs, images, frames, window, fire, paint, load } = editor();
  await paint();
  const reply = (req, title) =>
    window.receive({
      type: "draft",
      id: req.id,
      ticket: req.ticket,
      svg: title,
      page: 0,
      pages: 1,
      draft: {
        title,
        text: "# " + title + "\n\n## 교육 개요",
        sections: ["교육 개요"],
        prompts: [],
      },
    });
  get("quickOpen").onclick();
  fire();
  const first = jobs.shift();
  assert.equal(first.input.job, "education");
  get("qTargets").children[2].onclick();
  fire();
  get("qModes").children[2].onclick();
  fire();
  assert.equal(jobs.length, 0);
  reply(first, "stale");
  assert.equal(images.length, 0);
  const second = jobs.shift();
  assert.equal(second.input.target, 2);
  assert.equal(second.input.mode, 2);
  reply(second, "outdated");
  await load();
  get("qForm").events.compositionstart();
  get("qPlace").value = "본관";
  get("qPlace").oninput({ target: get("qPlace") });
  fire();
  assert.equal(jobs.length, 0);
  frames.shift()();
  assert.equal(get("qUse").disabled, true);
  get("qForm").events.compositionend();
  fire();
  const third = jobs.shift();
  assert.equal(third.input.place, "본관");
  reply(third, "교육");
  await paint();
  get("qJobs").children[1].onclick();
  fire();
  assert.equal(get("qPlace").value, "");
  const meeting = jobs.shift();
  assert.equal(meeting.input.job, "meeting");
  window.receive({ type: "draft", ticket: meeting.ticket, error: "입력 오류" });
  assert.equal(get("qImage").url, "data:image/svg+xml;base64,교육");
  assert.equal(get("qUse").disabled, true);
  get("qJobs").children[0].onclick();
  fire();
  assert.equal(get("qPlace").value, "본관");
  reply(jobs.shift(), "교육계획");
  await paint();
  assert.equal(get("source").value, "# 제목");
  get("qUse").onclick();
  fire();
  assert.equal(get("source").value, "# 교육계획\n\n## 교육 개요");
  assert.equal(get("quick").open, false);
  assert.equal(jobs.shift().id, "ex-training");
  window.requestClose();
  assert.equal(get("dialog").open, true);
  assert.equal(jobs.length, 0);
});
test("empty startup, file drop, automatic template, manual override and cancel", async () => {
  const { get, window, fire, jobs, reply, paint } = editor(true);
  assert.equal(get("dropFile").hidden, false);
  assert.equal(get("source").value, "");
  assert.equal(jobs.length, 0);
  window.receive({ type: "drag", active: true });
  assert.equal(get("dropOverlay").hidden, false);
  const load = () => {
    window.receive({ type: "reading", dropped: true });
    window.receive({
      type: "opened",
      text: "# 교육 계획\n## 교육 개요\n- 원문",
      style: "ex-training",
      name: "원본.md",
    });
    fire();
  };
  load();
  const render = jobs.shift();
  assert.equal(render.id, "ex-training");
  assert.equal(render.text, get("source").value);
  assert.equal(get("dropOverlay").hidden, true);
  assert.equal(get("dropFile").hidden, true);
  reply(render);
  await paint();
  get("rule").value = "ex-plan";
  get("rule").onchange();
  load();
  assert.equal(jobs.shift().id, "ex-plan");
  get("source").value = "편집한 원고";
  get("source").oninput();
  load();
  assert.equal(get("dialog").open, true);
  assert.equal(get("source").value, "편집한 원고");
});
test("catalog sections insert only on demand, preserve source and show evidence", () => {
  const { get, fire, jobs } = editor();
  get("sectionsOpen").onclick();
  get("sectionJob").value = "education";
  get("sectionAgency").value = "전체";
  get("sectionSearch").value = "교육 과정";
  get("sectionSearch").oninput();
  assert.match(get("sectionEvidence").textContent, /3,?377/);
  assert.equal(get("source").value, "# 제목");
  get("sectionAppend").onclick();
  fire();
  const data = jobs.shift().text;
  assert.match(data, /^# 제목\n\n## 교육 과정 및 운영 순서/);
  assert.match(data, /\[교육 주제\]/);
  assert(!data.includes("@subject"));
});

test("reuse labelled facts, skip fenced examples and conflicting values", () => {
  const { get, window, fire, jobs } = editor(true);
  window.receive({
    type: "opened",
    style: "ex-plan",
    name: "접수.md",
    text: "# 기간제 근로자 채용 공고\n담당: 운영팀\n- (원서 마감) 3월 15일\n~~~\n- (원서 마감) 예시\n~~~",
  });
  get("sectionsOpen").onclick();
  get("sectionSearch").value = "시험 일정";
  get("sectionSearch").oninput();
  get("sectionAppend").onclick();
  fire();
  assert.match(jobs.shift().text, /3월 15일까지/);
  get("source").value += "\n- (원서 마감) 3월 16일";
  get("sectionsOpen").onclick();
  get("sectionSearch").value = "시험 일정";
  get("sectionSearch").oninput();
  get("sectionAppend").onclick();
  assert.match(get("source").value, /\[원서 마감\]까지/);
});
test("내용 분석 결과를 한 번에 반영하고, 취소하거나 오래된 제안 무시", async () => {
  const { get, jobs, fire, reply, paint, edit } = editor();
  await paint();
  const text = "# 원고 🎉\n\n붙임: 신청서";
  edit(text);
  const at = text.indexOf("붙임");
  const review = {
    agency: "중소벤처기업부",
    name: "지원사업",
    sample: 200,
    reference: "중소벤처기업부",
    found: ["신청 기간"],
    items: ["제출 서류", "문의처"].map((heading) => ({
      heading,
      body: "내용",
      at,
      text: "## " + heading + "\n내용\n\n",
      hits: 10,
      term: heading,
      reason: "추천",
    })),
  };
  reply(jobs.shift(), "new", review);
  await paint();
  assert.equal(get("adviceBar").hidden, false);
  assert.equal(get("source").value, text);
  const first = get("adviceChips").children[0];
  get("adviceAll").click();
  assert.equal(
    get("source").value,
    text.slice(0, at) +
      review.items.map((x) => x.text).join("") +
      text.slice(at),
  );
  first.click();
  get("adviceUndo").click();
  assert.equal(get("source").value, text);
  fire();
  reply(jobs.shift(), "new", review);
  await paint();
  get("adviceOpen").click();
  assert.equal(get("adviceDialog").open, true);
  get("adviceJob").value = "meeting";
  get("adviceJob").onchange();
  fire();
  const changed = jobs.shift();
  assert.equal(changed.choice.job, "meeting");
  reply(changed, "new", review);
  await paint();
  get("adviceList").children[1].children[0].children[1].click();
  assert.match(get("source").value, /## 문의처/);
  assert.doesNotMatch(get("source").value, /제출 서류/);
  edit("변경");
  get("adviceUndo").click();
  get("adviceAll").click();
  first.click();
  assert.equal(get("source").value, "변경");
});

test("가려진 창에서도 추천과 저장 기능을 갱신한다", async () => {
  const { get, frames, load } = editor(false, true);
  await load();
  assert.equal(frames.length, 0);
  assert.equal(get("save").disabled, false);
});
test("다음 화면 갱신을 기다리지 않고 제안 표시, 지연된 화면은 한 번만 반영", async () => {
  const { get, fire, edit, jobs, reply, load, paint } = editor();
  await paint();
  edit("# 공고");
  reply(jobs.shift(), "changed", {
    agency: "공통",
    name: "공고",
    items: [],
    found: [],
  });
  assert.match(get("adviceOpen").textContent, /추가 추천 없음/);
  await load();
  fire();
  assert.equal(get("save").disabled, false);
  const current = get("paper");
  await paint();
  assert.equal(get("paper"), current);
});

test("원본 양식 자동 지정, 입력값 수정 및 원고 분리", async () => {
  const { get, fire, jobs, window, paint } = editor(true);
  const text = readFileSync("examples/양식자동입력-원고.md", "utf8");
  window.receive({ type: "opened", text, style: "report", name: "자료.md" });
  fire();
  const req = jobs.shift();
  assert.equal(req.id, "form-ca6b5598c9b81e11");
  assert.equal(get("originalBar").hidden, false);
  const mapping = {
    filled: 1,
    conflicts: 0,
    fields: [
      {
        label: "성명",
        value: "김예시",
        source: "이름",
        role: "신청인",
        status: "자동 입력",
        candidates: ["김예시"],
      },
      { label: "전화", value: "", status: "비어 있음", candidates: [] },
    ],
  };
  window.receive({
    type: "preview",
    rev: req.rev,
    page: 0,
    pages: 1,
    svg: "sample",
    tables: 1,
    missing: ["전화"],
    warnings: [],
    mapping,
  });
  await paint();
  assert.match(get("matchInfo").textContent, /1 \/ 2/);
  get("mapOpen").click();
  const row = get("mapRows").children[0],
    input = row.children[1].children[0];
  assert.equal(input.value, "김예시");
  input.value = "김수정";
  input.oninput();
  get("mapApply").click();
  fire();
  const next = jobs.shift();
  assert.deepEqual(next.overrides, { 성명: "김수정" });
  assert.equal(next.text, text);
  assert.equal(get("source").value, text);
  assert.equal(get("save").disabled, true);
  window.receive({ type: "error", rev: next.rev, text: "조판 실패", mapping });
  assert.equal(get("mapOpen").disabled, false);
  get("mapOpen").click();
  get("resetFields").click();
  fire();
  assert.deepEqual(jobs.shift().overrides, {});
});
test("직접 양식을 선택한 후 다른 제목의 새 원고를 열어도 같은 양식 유지", () => {
  const { get, window, fire, jobs } = editor(true);
  get("rule").value = "form-ca6b5598c9b81e11";
  get("rule").onchange();
  window.receive({
    type: "opened",
    text: "# 원고\n- 이름: 김예시",
    style: "report",
    name: "원고.md",
  });
  fire();
  assert.equal(jobs.shift().id, "form-ca6b5598c9b81e11");
});

test("본문 추천 비교와 한 번에 적용, 원고 유지 및 자동 선택 복구", async () => {
  const { get, window, jobs, edit, fire, paint } = editor();
  await paint();
  const text = "# 다른 제목\n\n교육 대상과 교육 일시";
  edit(text);
  fire(true);
  const job = jobs.find((j) => j.action === "suggest");
  assert.equal(job.request.text, text);
  const items = [
    { id: "ex-training", svg: "test", reasons: ["교육대상"], filled: null },
  ];
  window.receive({ type: "suggestions", ticket: job.request.ticket, items });
  const card = get("pickList").children[0];
  card.onmouseenter();
  assert.equal(get("pickPeek").hidden, false);
  card.onmouseleave();
  assert.equal(get("pickPeek").hidden, true);
  get("pickCompare").click();
  assert.equal(get("pickDialog").open, true);
  get("pickPages").children[0].click();
  assert.equal(get("pickDialog").open, false);
  assert.equal(get("rule").value, "ex-training");
  assert.equal(get("autoStyle")["aria-pressed"], "false");
  assert.equal(get("source").value, text);
  assert.ok(get("save").disabled);
  get("pickUndo").click();
  assert.equal(get("rule").value, "ex-plan");
  assert.equal(get("autoStyle")["aria-pressed"], "true");
  assert.equal(get("source").value, text);
});
test("이전 추천 응답 및 한글 조합 중 이전 카드 적용 방지", () => {
  const { get, window, jobs, edit, fire } = editor(true);
  edit("교육장소");
  fire(true);
  const request = jobs.find((j) => j.action === "suggest").request;
  const items = [{ id: "ex-training", svg: "test", reasons: ["교육장소"] }];
  window.receive({ type: "suggestions", ticket: request.ticket, items });
  const card = get("pickList").children[0];
  get("source").oncompositionstart();
  edit("교육장소 변경");
  fire(true);
  card.click();
  assert.equal(get("rule").value, "ex-plan");
  assert.equal(jobs.filter((j) => j.action === "suggest").length, 1);
  get("source").oncompositionend();
  fire(true);
  const next = jobs.filter((j) => j.action === "suggest")[1].request;
  window.receive({ type: "suggestions", ticket: next.ticket, items: [] });
  window.receive({ type: "suggestions", ticket: request.ticket, items });
  assert.equal(get("picks").hidden, true);
});
