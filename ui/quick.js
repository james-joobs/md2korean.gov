// Independent from the editor until the user accepts the preview.
(() => {
  const dialog = $("quick"),
    sessions = new Map();
  const icons = {
    support: "M3 20h18M5 16v-5m6 5V8m6 8V4M3 8l6-4 5 1 6-3",
    hiring: "M4 4h16v16H4zM8 8h8M8 12h3M12 16l2 2 4-5",
    award: "M18 9a6 6 0 1 1-12 0 6 6 0 1 1 12 0M8 14l-2 8 6-3 6 3-2-8",
    legislation: "M3 6h18M12 3v17M7 21h10M6 6l-4 9h8zM18 6l-4 9h8z",
    bid: "M4 17h16v5H4zM9 17l-5-7 10-7 6 8-8 6M9 10l3 1 2-5",
    education: "M2 9l10-5 10 5-10 5zM6 12v5q6 5 12 0v-5M22 9v7",
    meeting:
      "M15 8a3 3 0 1 1-6 0 3 3 0 0 1 6 0zM6 20v-1a6 6 0 0 1 12 0v1M5 6a3 3 0 0 0 0 6M19 6a3 3 0 0 1 0 6M1 19q0-4 4-4M23 19q0-4-4-4",
    travel: "M3 7h18v13H3zM9 7V4h6v3M7 7v13M17 7v13",
    recruit:
      "M12 8a4 4 0 1 1-8 0 4 4 0 1 1 8 0zM1 21a7 7 0 0 1 14 0M18 8v8M14 12h8",
    contract: "M19 18v3H4V3h12M8 8h4M8 12h2M12 16l1-4 7-7 3 3-7 7z",
    purchase:
      "M2 4h3l3 12h11l3-9H6M11 20a1 1 0 1 1-2 0 1 1 0 1 1 2 0M19 20a1 1 0 1 1-2 0 1 1 0 1 1 2 0",
    event: "M3 5h18v16H3zM8 3v4M16 3v4M3 10h18M9 15l2 2 4-4",
    inspection: "M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0M15 15l6 6M7 10l2 2 4-4",
    report: "M5 3h14v18H5zM9 8h6M9 16v-3M12 16v-5M15 16v-2",
    notice: "M3 10h5l11-5v14L8 14H3zM8 10v4l2 6H7l-2-6M22 10v4",
  };
  const labels = {
    background: "추진 배경",
    purpose: "추진 목적",
    basis: "추진 근거",
    overview: "",
    detail: "",
    budget: "소요 예산",
    effect: "기대 효과",
    admin: "행정 사항",
    follow: "",
    attachment: "붙임",
  };
  const defaults = () => new Set(w.defaults);
  function order() {
    const ids = [...w.defaults];
    for (const key of Object.keys(labels)) {
      if (ids.includes(key)) continue;
      const before = {
        background: "purpose",
        basis: "overview",
        budget: "follow",
        effect: "follow",
        admin: "follow",
      }[key];
      const pos = ids.indexOf(before);
      ids.splice(pos < 0 ? ids.length : pos, 0, key);
    }
    ids.splice(
      ids.indexOf("attachment"),
      0,
      ...w.blocks.map((b) => b.id).filter((id) => !ids.includes(id)),
    );
    return ids;
  }
  const fields = {
    title: "qTitle",
    date: "qDate",
    time: "qTime",
    place: "qPlace",
    owner: "qOwner",
    custom_target: "qCustom",
    notes: "qNotes",
    basis: "qBasis",
    attachment: "qAttachment",
  };
  const linked = {
    date: "overview",
    time: "overview",
    place: "overview",
    custom_target: "overview",
    notes: "detail",
    basis: "basis",
    attachment: "attachment",
  };
  const cost = () => ({ name: "", price: "", quantity: "1" });
  let jobs,
    w,
    state,
    step = 0,
    plain = false;
  function btn(text, fn, title) {
    const el = document.createElement("button");
    el.textContent = text;
    el.onclick = fn;
    if (title) {
      el.title = title;
      el.setAttribute("aria-label", title);
    }
    return el;
  }
  function go(n) {
    step = n;
    [...$("qSteps").children].forEach((el, i) =>
      el.setAttribute("aria-current", i === n ? "step" : "false"),
    );
    ["qPick", "qData", "qCompose"].forEach((id, i) => ($(id).hidden = i !== n));
    $("qForm").scrollTop = 0;
    $("qBack").hidden = n === 0;
    $("qNext").hidden = n === 2;
    $("qNext").textContent = n === 0 ? "세부 정보 →" : "문서 구성 →";
    if (n === 2) drawBlocks();
  }
  [...$("qSteps").children].forEach((el, i) => (el.onclick = () => go(i)));
  $("qNext").onclick = () => go(step + 1);
  $("qBack").onclick = () => go(step - 1);
  function select(container, items, selected, fn) {
    const mark = (index) =>
      [...container.children].forEach((el, i) =>
        el.setAttribute("aria-pressed", String(index === i)),
      );
    container.replaceChildren(
      ...items.map(([name, icon], i) => {
        const el = btn(name, () => {
          mark(i);
          fn(i);
        });
        if (icon) {
          const ns = "http://www.w3.org/2000/svg";
          const svg = document.createElementNS(ns, "svg"),
            path = document.createElementNS(ns, "path");
          svg.setAttribute("viewBox", "0 0 24 24");
          svg.setAttribute("aria-hidden", "true");
          path.setAttribute("d", icon);
          svg.append(path);
          el.prepend(svg);
        }
        return el;
      }),
    );
    mark(selected);
  }
  function syncChoices() {
    $("qTitle").placeholder = w.topics[state.input.topic][0] + " " + w.suffix;
    $("qCustom").hidden = state.input.target !== w.targets.length;
  }
  function pick(index) {
    if (w !== jobs[index]) readyPage = -1;
    w = jobs[index];
    if (!sessions.has(w.id))
      sessions.set(w.id, {
        input: { job: w.id, topic: 0, target: 0, mode: 0, costs: [cost()] },
        order: order(),
        enabled: defaults(),
        style: w.style,
      });
    state = sessions.get(w.id);
    const [, , , when, where, who, how] = w.labels;
    $("qTopicLabel").textContent = w.name + " 유형";
    $("qTargetLabel").textContent = who;
    $("qModeLabel").textContent = how;
    $("qDetailHeading").textContent = w.name + " 세부 정보";
    $("qWhen").textContent = when;
    $("qWhere").textContent = where;
    $("qAttachment").placeholder = w.attachment;
    for (const [key, id] of Object.entries(fields))
      $(id).value = state.input[key] || "";
    for (const [key, id, items] of [
      ["topic", "qTopics", w.topics],
      ["target", "qTargets", [...w.targets, ["직접 입력"]]],
      ["mode", "qModes", w.modes],
    ]) {
      select(
        $(id),
        items.map(([name]) => [name]),
        state.input[key],
        (i) => {
          state.input[key] = i;
          syncChoices();
          if (key === "target" && !$("qCustom").hidden) $("qCustom").focus();
          request();
        },
      );
    }
    $("qStyle").value = state.style;
    syncChoices();
    syncBudget();
    rows();
    request();
  }
  function syncBudget() {
    const enabled = state.enabled.has("budget");
    $("qBudget").checked = enabled;
    $("qCosts").hidden = !enabled;
    if (!enabled) $("qSum").textContent = "";
  }
  function toggle(key, on) {
    if (on) state.enabled.add(key);
    else state.enabled.delete(key);
    syncBudget();
    request();
  }
  $("qBudget").onchange = (e) => toggle("budget", e.target.checked);
  $("qStyle").onchange = (e) => {
    state.style = e.target.value;
    request();
  };
  $("qReset").onclick = () => {
    state.order = order();
    state.enabled = defaults();
    state.style = $("qStyle").value = w.style;
    syncBudget();
    drawBlocks();
    request();
  };
  function drawBlocks() {
    const [overview, detail, follow] = w.labels;
    const names = { ...labels, overview, detail, follow };
    names.purpose = w.purpose;
    for (const block of w.blocks) names[block.id] = block.heading;
    const count = () =>
      ($("qCount").textContent =
        "선택한 항목 " + state.enabled.size + " / " + state.order.length);
    count();
    $("qBlocks").replaceChildren(
      ...state.order.map((key, i) => {
        const row = document.createElement("div"),
          label = document.createElement("label"),
          cb = document.createElement("input");
        cb.type = "checkbox";
        cb.checked = state.enabled.has(key);
        label.className = "qCheck";
        cb.onchange = () => {
          toggle(key, cb.checked);
          count();
        };
        label.append(cb, names[key]);
        row.append(label);
        for (const d of [-1, 1]) {
          const j = i + d;
          const move = btn(
            d < 0 ? "↑" : "↓",
            () => {
              [state.order[i], state.order[j]] = [
                state.order[j],
                state.order[i],
              ];
              drawBlocks();
              request();
              const buttons =
                $("qBlocks").children[j].querySelectorAll("button");
              (buttons[d < 0 ? 0 : 1].disabled
                ? buttons[d < 0 ? 1 : 0]
                : buttons[d < 0 ? 0 : 1]
              ).focus();
            },
            names[key] + (d < 0 ? " 위로" : " 아래로"),
          );
          move.className = "small";
          move.disabled = j < 0 || j >= state.order.length;
          row.append(move);
        }
        return row;
      }),
    );
  }
  function rows() {
    const costs = state.input.costs;
    $("qAdd").disabled = costs.length >= 20;
    $("qRows").replaceChildren(
      ...costs.map((entry, i) => {
        const row = document.createElement("div");
        row.className = "qCost";
        for (const [key, label] of [
          ["name", "항목"],
          ["price", "단가"],
          ["quantity", "수량"],
        ]) {
          const input = document.createElement("input");
          input.setAttribute("aria-label", "예산 " + (i + 1) + "행 " + label);
          input.value = entry[key];
          if (key === "name") {
            input.placeholder = w.cost;
            input.maxLength = 180;
          } else {
            input.inputMode = "numeric";
            input.maxLength = 22;
          }
          input.oninput = () => {
            entry[key] = input.value;
            request(130);
          };
          row.append(input);
        }
        const remove = btn(
          "×",
          () => {
            costs.splice(i, 1);
            if (!costs.length) costs.push(cost());
            rows();
            request();
          },
          "예산 " + (i + 1) + "행 삭제",
        );
        remove.className = "small";
        row.append(remove);
        return row;
      }),
    );
  }
  $("qAdd").onclick = () => {
    state.input.costs.push(cost());
    rows();
    $("qRows").lastElementChild.firstElementChild.focus();
  };
  for (const [key, id] of Object.entries(fields)) {
    $(id).oninput = (e) => {
      state.input[key] = e.target.value;
      if (e.target.value.trim() && linked[key]) state.enabled.add(linked[key]);
      request(110);
    };
  }
  // At most one compose operation in flight, and one replaceable pending request.
  let serial = 0,
    inflight = null,
    waiting = false,
    delay,
    ime = false,
    ready = null,
    current = 0;
  function pump() {
    if (!waiting || inflight !== null || !dialog.open || ime) return;
    waiting = false;
    inflight = serial;
    const input = {
      ...state.input,
      blocks: state.order.filter((k) => state.enabled.has(k)),
    };
    send("draft", { input, ticket: serial, id: state.style, page: current });
  }
  // Preserve the current page and scroll when editing the same workflow.
  function request(ms = 0, p = readyPage < 0 ? 0 : current) {
    clearTimeout(delay);
    serial++;
    current = p;
    waiting = false;
    ready = null;
    $("qUse").disabled = $("qPrev").disabled = $("qForward").disabled = true;
    $("qSheet").setAttribute("aria-busy", "true");
    delay = setTimeout(() => {
      waiting = true;
      pump();
    }, ms);
  }
  $("qForm").addEventListener("input", () => {
    state.pending = true;
  });
  $("qForm").addEventListener("compositionstart", () => {
    ime = true;
    request();
  });
  $("qForm").addEventListener("compositionend", () => {
    ime = false;
    request(110);
  });
  function view(scroll) {
    $("qText").hidden = !plain;
    $("qImage").hidden = plain || !$("qImage").hasAttribute("src");
    $("qView").textContent = plain ? "한글 보기" : "원고 보기";
    if (scroll) $("qSheet").scrollTop = 0;
  }
  function error(message) {
    $("qSheet").setAttribute("aria-busy", "false");
    $("qError").textContent = message;
    $("qError").hidden = false;
    $("qStatus").textContent = $("qImage").hasAttribute("src")
      ? "마지막 정상 미리보기"
      : "입력 확인";
    $("qSum").textContent = "";
  }
  function receive(m) {
    if (inflight !== m.ticket) return;
    inflight = null;
    pump();
    const valid = () => dialog.open && serial === m.ticket;
    if (!valid()) return;
    if (m.error) return error(m.error);
    const next = new Image();
    next.alt = "조립한 문서의 한글 미리보기";
    next.id = "qImage";
    next.onerror = () => {
      if (valid()) error("미리보기를 열 수 없습니다.");
    };
    next.onload = async () => {
      try {
        await next.decode?.();
      } catch {
        /* Some SVG decoders only support onload. */
      }
      requestAnimationFrame(() => {
        if (!valid()) return;
        const { draft } = m;
        const scroll = readyPage !== m.page;
        readyPage = current = m.page;
        $("qImage").replaceWith(next);
        $("qText").textContent = draft.text;
        view(scroll);
        $("qSheet").setAttribute("aria-busy", "false");
        $("qPages").textContent = m.page + 1 + " / " + m.pages;
        $("qPrev").disabled = !m.page;
        $("qForward").disabled = m.page + 1 >= m.pages;
        $("qError").hidden = true;
        $("qSum").textContent = draft.total || "";
        $("qStatus").textContent = [
          draft.sections.length + "개 문단",
          draft.total,
          draft.prompts.length
            ? "빈칸 " + draft.prompts.length + "개"
            : "빈칸 없음",
        ]
          .filter(Boolean)
          .join("  ·  ");
        ready = m;
        $("qUse").disabled = false;
      });
    };
    next.src = "data:image/svg+xml;base64," + m.svg;
  }
  let readyPage = -1;
  $("qView").onclick = () => {
    plain = !plain;
    view(true);
  };
  $("qPrev").onclick = () => request(0, current - 1);
  $("qForward").onclick = () => request(0, current + 1);
  $("qClose").onclick = () => dialog.close();
  dialog.onclose = () => {
    serial++;
    ready = null;
    waiting = ime = false;
    clearTimeout(delay);
  };
  $("qUse").onclick = () => {
    if (!ready) return;
    const { id, draft } = ready;
    changeDocument(() => {
      dialog.close();
      agency.value = rules.find((r) => r.id === id).agency;
      suggested = id;
      auto(true);
      choose(id);
      setDocument(draft.title + ".md", draft.text, {
        id,
        sections: draft.sections,
      });
      state.pending = false;
      dirty = true;
      source.focus();
      source.setSelectionRange(0, 0);
    });
  };
  $("quickOpen").onclick = () => {
    $("qStyle").replaceChildren(
      ...rules
        .filter((r) => !r.origin)
        .map((r) => new Option(r.agency + " · " + r.name, r.id)),
    );
    const index = Math.max(0, jobs.indexOf(w));
    select(
      $("qJobs"),
      jobs.map((j) => [j.name, icons[j.id]]),
      index,
      pick,
    );
    dialog.showModal();
    go(0);
    pick(index);
  };
  window.quickWriter = {
    pending: () => [...sessions.values()].some((s) => s.pending),
    init(data) {
      jobs = data;
      $("quickOpen").disabled = !jobs?.length;
    },
    receive,
  };
})();
