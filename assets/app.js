(() => {
  "use strict";

  const OVERFLOW_OVER = 5;
  const SHOWN = 4;
  const HUES = 6;
  const STALE_MS = 30000;
  const RETRY_MS = 3000;
  const CHECK_MS = 5000;
  const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
  const SOURCE_NAMES = { local: "Run records", github: "GitHub", schedule: "Schedule", scope: "Scope" };
  const CI_TEXT = { pending: "CI running", success: "CI passed", failure: "CI failed", none: "no checks", unknown: "CI ?" };

  const root = document.querySelector(".app");
  const $ = (selector, scope = document) => scope.querySelector(selector);
  const station = (name) => $(`[data-station="${name}"]`);

  const state = { model: null, receivedAt: 0, frozenAt: 0, conn: "connecting", fault: null, why: "" };

  function el(tag, className, text) {
    const node = document.createElement(tag);
    if (className) node.className = className;
    if (text !== undefined) node.textContent = text;
    return node;
  }

  const jobKey = (job) => `${job.repo.toLowerCase()}#${job.issue}`;
  const clockMs = () => (state.conn === "live" || state.conn === "connecting" ? Date.now() : state.frozenAt);
  const nowMs = () => Date.parse(state.model.now) + (clockMs() - state.receivedAt);
  const pad = (n) => String(n).padStart(2, "0");

  function formatClock(seconds) {
    const s = Math.max(0, Math.round(seconds));
    const h = Math.floor(s / 3600);
    const m = Math.floor((s % 3600) / 60);
    return h > 0 ? `${h}:${pad(m)}:${pad(s % 60)}` : `${m}:${pad(s % 60)}`;
  }

  function formatElapsed(seconds) {
    const s = Math.max(0, Math.floor(seconds));
    if (s < 60) return `${s}s`;
    if (s < 3600) return `${Math.floor(s / 60)}m`;
    return `${Math.floor(s / 3600)}h ${Math.floor((s % 3600) / 60)}m`;
  }

  function formatAgo(seconds) {
    const s = Math.max(0, Math.floor(seconds));
    if (s < 60) return `${s}s ago`;
    if (s < 3600) return `${Math.floor(s / 60)}m ago`;
    return `${Math.floor(s / 3600)}h ago`;
  }

  function formatDay(iso) {
    const match = /^\d{4}-(\d{2})-(\d{2})/.exec(iso);
    const month = match ? MONTHS[Number(match[1]) - 1] : undefined;
    return month ? `${Number(match[2])} ${month}` : String(iso);
  }

  function formatTime(ms) {
    const d = new Date(ms);
    const time = `${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
    return d.toDateString() === new Date().toDateString() ? time : `${d.getDate()} ${MONTHS[d.getMonth()]} ${time}`;
  }

  function repoOf(name) {
    const repos = state.model.repos;
    return repos.find((r) => r.name.toLowerCase() === name.toLowerCase());
  }

  const shortName = (name) => repoOf(name)?.short ?? name.split("/").pop();

  function dot(name) {
    const repo = repoOf(name);
    return el("span", repo ? `dot c${repo.colour % HUES}` : "dot");
  }

  function pill(job) {
    const button = el("button", "pill");
    button.type = "button";
    button.dataset.job = jobKey(job);
    button.dataset.repo = job.repo;
    button.title = [`${job.repo}#${job.issue}`, job.title].filter(Boolean).join(" ");
    button.append(dot(job.repo), el("span", "ref", `#${job.issue}`), el("span", "short", shortName(job.repo)));
    return button;
  }

  function reviewCaption(job) {
    const review = job.reviewed === true ? "REVIEWED" : job.reviewed === false ? "not reviewed" : "review ?";
    return el("span", "caption", `${CI_TEXT[job.ci] ?? CI_TEXT.unknown} · ${review}`);
  }

  function engineerCard(slot) {
    const job = slot.job;
    const card = el("button", "card");
    card.type = "button";
    card.dataset.job = jobKey(job);
    card.dataset.repo = job.repo;
    card.title = [`${job.repo}#${job.issue}`, job.title].filter(Boolean).join(" ");
    const who = el("span", "who");
    who.append(dot(job.repo), el("span", "ref", `#${job.issue} ${shortName(job.repo)}`));
    const run = el("span", "run");
    if (slot.alive === false) {
      run.append(el("span", "gone", "process gone"));
    } else {
      if (typeof slot.step === "string") run.append(el("span", "step", `${slot.step} · `));
      const elapsed = el("span", "elapsed");
      if (typeof slot.elapsed_s === "number") elapsed.dataset.elapsed = String(slot.elapsed_s);
      else elapsed.textContent = "?";
      run.append(elapsed);
    }
    card.append(who, run);
    return card;
  }

  function moreButton(name, hidden) {
    const button = el("button", "more", `+${hidden}`);
    button.type = "button";
    button.dataset.more = name;
    button.title = `${hidden} more at ${name}`;
    return button;
  }

  function resetHead(section, st) {
    const head = $(".head", section);
    head.querySelectorAll(".unknown-mark, .count").forEach((n) => n.remove());
    section.dataset.state = st.state;
    return head;
  }

  function markUnknown(head, st, count) {
    if (st.state === "ok") return;
    const mark = el("span", "unknown-mark", "?");
    mark.title = st.error ?? "unknown";
    mark.setAttribute("role", "img");
    mark.setAttribute("aria-label", `unknown: ${st.error ?? "no reason given"}`);
    head.append(mark);
    if (count > 0) head.append(el("span", "count", `≥${count}`));
  }

  function paintStation(name, st, build) {
    const section = station(name);
    const head = resetHead(section, st);
    const jobs = $(".jobs", section);
    const list = st.jobs;
    markUnknown(head, st, list.length);
    const shown = list.length > OVERFLOW_OVER ? list.slice(0, SHOWN) : list;
    const nodes = shown.map(build);
    if (list.length > OVERFLOW_OVER) nodes.push(moreButton(name, list.length - SHOWN));
    if (st.state !== "ok" && list.length === 0) nodes.push(el("span", "empty-mark", "?"));
    jobs.replaceChildren(...nodes);
    return { section, head, jobs, list };
  }

  const unit = (job, caption) => {
    const wrap = el("div", "unit");
    wrap.append(pill(job));
    if (caption) wrap.append(caption);
    return wrap;
  };

  function paintDispatch(st, header, sources) {
    const { jobs } = paintStation("dispatch", st, (job) =>
      unit(job, job.flag ? el("span", "caption", job.flag) : null),
    );
    const tick = el("div", "tick");
    const clock = el("span", "clock");
    if (header.next_tick) clock.dataset.countdown = header.next_tick;
    else clock.textContent = "?";
    const reason = header.next_tick_reason ?? sources.schedule.error ?? "tick time unknown";
    tick.append(clock, el("span", "caption", header.next_tick ? "to next claim" : reason));
    jobs.append(tick);
  }

  function paintEngineers(st) {
    const section = station("engineers");
    const head = resetHead(section, st);
    const live = st.slots.filter((s) => s.job).length;
    markUnknown(head, st, live);
    const nodes = st.slots
      .filter((slot) => slot.job || st.state === "ok")
      .map((slot) => (slot.job ? engineerCard(slot) : el("div", "idle", `slot ${slot.slot} idle`)));
    if (st.state !== "ok" && live === 0) nodes.push(el("span", "empty-mark", "?"));
    $(".jobs", section).replaceChildren(...nodes);
  }

  function paintHandoff(st) {
    const { head, list } = paintStation("handoff", st, pill);
    if (st.state === "ok") head.append(el("span", "count", list.length ? String(list.length) : "none"));
    return list.length > 0;
  }

  function paintChief(st, today) {
    const { section, list } = paintStation("chief_answer", st, pill);
    const answered = today.answered === null ? "?" : String(today.answered);
    $(".note", section).textContent = `${answered} answered today`;
    return list.length > 0;
  }

  function paintNeeds(st) {
    const section = station("needs_you");
    const head = resetHead(section, st);
    const list = st.jobs;
    markUnknown(head, st, list.length);
    if (st.state === "ok") head.append(el("span", "count", String(list.length)));
    const shown = list.length > OVERFLOW_OVER ? list.slice(0, SHOWN) : list;
    const nodes = shown.map((job) => {
      const item = el("div", "need");
      item.append(pill(job));
      if (job.reason) item.append(el("span", "reason", job.reason));
      return item;
    });
    if (list.length > OVERFLOW_OVER) nodes.push(moreButton("needs_you", list.length - SHOWN));
    if (st.state !== "ok" && list.length === 0) nodes.push(el("span", "empty-mark", "?"));
    if (st.state === "ok" && list.length === 0) nodes.push(el("span", "empty", "Nothing waiting"));
    $(".jobs", section).replaceChildren(...nodes);
    section.dataset.hot = String(list.length > 0 || st.state !== "ok");
    return list.length > 0;
  }

  function paintAux(name, st, label) {
    const section = station(name);
    const head = resetHead(section, st);
    markUnknown(head, st, 0);
    const note = $(".note", section);
    if (st.state === "ok" && st.last === null) note.textContent = `${label} · not run yet`;
    else note.textContent = `${label} · last ${st.state === "ok" ? formatDay(st.last) : "?"}`;
  }

  function setOccupied(path, occupied) {
    const node = $(`[data-return="${path}"]`);
    node.dataset.occupied = String(occupied);
  }

  function paintHeader(model) {
    const { header, sources } = model;
    const value = (v) => (v === null || v === undefined ? "?" : String(v));
    const engineers = $('[data-meta="engineers"]');
    engineers.replaceChildren("engineers ", el("span", "v", `${value(header.engineers.busy)} of ${value(header.engineers.slots)}`));
    const tick = $('[data-meta="tick"]');
    const clock = el("span", "v mono");
    if (header.next_tick) clock.dataset.countdown = header.next_tick;
    else clock.textContent = "?";
    tick.replaceChildren("next tick ", clock);
    const github = $('[data-meta="github"]');
    if (header.github_at) {
      const ago = el("span", "v");
      ago.dataset.ago = header.github_at;
      github.replaceChildren("GitHub ", ago, sources.github.ok ? "" : " · failing");
    } else {
      github.replaceChildren("GitHub ", el("span", "v", "?"));
    }
    const conn = $('[data-meta="conn"]');
    const text = state.conn === "snapshot" ? `snapshot ${formatTime(Date.parse(model.now))}` : state.conn;
    conn.replaceChildren(el("span", "pip"), text);
  }

  function paintNotes(model) {
    const notes = [];
    if (state.conn === "disconnected") {
      notes.push(["conn", `Disconnected. ${state.why} Showing the model from ${formatTime(state.receivedAt)}. Retrying.`]);
    }
    if (state.fault) notes.push(["fault", `Unreadable update: ${state.fault}`]);
    for (const [key, name] of Object.entries(SOURCE_NAMES)) {
      const source = model.sources[key];
      if (!source.ok) notes.push(["source", `${name}: ${source.error}`]);
    }
    if (model.header.truncated) {
      const owners = model.sources.scope.incomplete_owners;
      const who = owners && owners.length ? ` for ${owners.join(", ")}` : "";
      notes.push(["cut", `The list may be cut off${who}: a search or the repo scope hit its limit.`]);
    }
    const box = $("#notes");
    const key = JSON.stringify(notes);
    if (box.dataset.key === key) return;
    box.dataset.key = key;
    box.replaceChildren(...notes.map(([kind, text]) => el("p", `note-line ${kind}`, text)));
  }

  function paintFooter(model) {
    const needs = model.stations.needs_you;
    const unknown = needs.state !== "ok";
    const count = `${unknown ? "≥" : ""}${needs.jobs.length}${unknown ? " ?" : ""}`;
    const left = $('[data-foot="needs"]');
    const lead = el("span", "lead", `Needs you ${count}`);
    left.replaceChildren(lead);
    left.dataset.hot = String(unknown || needs.jobs.length > 0);
    const first = model.needs_you_first;
    if (first) {
      const job = needs.jobs.find((j) => jobKey(j) === first.ref.toLowerCase());
      const failed = job && (job.status === "failed" || job.status === "blocked");
      const [repo, issue] = first.ref.split("#");
      const what = failed ? ` ${job.status}` : "";
      const why = first.reason ? `${failed ? ": " : " · "}${first.reason}` : "";
      left.append(el("span", "why", ` · ${shortName(repo)} #${issue}${what}${why}`));
    }
    const value = (v) => el("b", "", v === null ? "?" : String(v));
    const { shipped, failed, answered } = model.today;
    $('[data-foot="today"]').replaceChildren(
      "Today ",
      value(shipped),
      " shipped · ",
      value(failed),
      " failed · ",
      value(answered),
      " answered",
    );
  }

  function paintStrip(model) {
    const { miner } = model.stations;
    const last = miner.state !== "ok" ? "last ?" : miner.last === null ? "not run yet" : `last ${formatDay(miner.last)}`;
    const section = station("miner");
    $(".note", section).textContent = `Miner · weekly · ${last} · drafts go back to intake`;
    section.dataset.state = miner.state;
    $("#legend").replaceChildren(
      ...model.repos.map((repo) => {
        const item = el("li");
        item.append(el("span", `dot c${repo.colour % HUES}`), repo.short);
        return item;
      }),
    );
  }

  function paintPanel(model) {
    const panel = $("#panel");
    const list = el("dl", "facts");
    for (const [key, name] of Object.entries(SOURCE_NAMES)) {
      const source = model.sources[key];
      list.append(el("dt", "", name), el("dd", source.ok ? "" : "bad", source.ok ? "ok" : source.error));
    }
    const warnings = model.sources.local.warnings ?? [];
    panel.replaceChildren(el("h2", "panel-title", "Sources"), list);
    if (warnings.length) {
      const items = warnings.map((w) => el("li", "", w));
      const warn = el("ul", "warnings");
      warn.append(...items);
      panel.append(el("h3", "panel-sub", `${warnings.length} warning${warnings.length === 1 ? "" : "s"}`), warn);
    }
  }

  function paintAll() {
    const model = state.model;
    root.dataset.conn = state.conn;
    const { stations } = model;
    paintStation("intake", stations.intake, pill);
    paintDispatch(stations.dispatch, model.header, model.sources);
    paintEngineers(stations.engineers);
    paintStation("review", stations.review, (job) => unit(job, reviewCaption(job)));
    paintStation("shipped", stations.shipped, pill);
    setOccupied("handoff", paintHandoff(stations.handoff));
    const chief = paintChief(stations.chief_answer, model.today);
    setOccupied("question", chief);
    setOccupied("escalated", paintNeeds(stations.needs_you));
    paintAux("librarian", stations.librarian, "nightly");
    paintHeader(model);
    paintNotes(model);
    paintFooter(model);
    paintStrip(model);
    paintPanel(model);
    const busy = stations.engineers.slots.some((s) => s.job);
    root.dataset.active = busy ? "engineers" : "";
    paintTicks();
  }

  function paintTicks() {
    if (!state.model) return;
    const sinceReceipt = (clockMs() - state.receivedAt) / 1000;
    document.querySelectorAll("[data-elapsed]").forEach((n) => {
      n.textContent = formatElapsed(Number(n.dataset.elapsed) + sinceReceipt);
    });
    document.querySelectorAll("[data-countdown]").forEach((n) => {
      n.textContent = formatClock((Date.parse(n.dataset.countdown) - nowMs()) / 1000);
    });
    document.querySelectorAll("[data-ago]").forEach((n) => {
      n.textContent = formatAgo((nowMs() - Date.parse(n.dataset.ago)) / 1000);
    });
  }

  function setConn(conn, why = "") {
    const changed = conn !== state.conn;
    if (conn === "disconnected" && state.conn !== "disconnected") state.frozenAt = Date.now();
    state.conn = conn;
    state.why = why;
    if (state.model) paintAll();
    else if (changed || why) {
      root.dataset.conn = conn;
      const text = conn === "disconnected" ? `Disconnected. ${why} Waiting for team-watch.` : "";
      $("#notes").replaceChildren(...(text ? [el("p", "note-line conn", text)] : []));
    }
  }

  function ingest(model) {
    state.model = model;
    state.receivedAt = Date.now();
    state.fault = null;
    paintAll();
  }

  function startSnapshot(data) {
    const model = JSON.parse(data.textContent);
    state.conn = "snapshot";
    ingest(model);
    state.frozenAt = state.receivedAt;
    paintTicks();
  }

  const link = { events: null, attemptedAt: 0, checking: false };

  function connect() {
    if (link.events) link.events.close();
    const events = new EventSource("/events");
    link.events = events;
    link.attemptedAt = Date.now();
    events.addEventListener("model", (event) => {
      try {
        const model = JSON.parse(event.data);
        state.conn = "live";
        state.why = "";
        ingest(model);
      } catch (error) {
        state.fault = error.message;
        if (state.model) paintAll();
      }
    });
    events.addEventListener("error", () => {
      const known = state.conn === "disconnected" ? state.why : "";
      setConn("disconnected", known || "The event stream was lost.");
      if (events.readyState === EventSource.CLOSED) setTimeout(connect, RETRY_MS);
    });
  }

  async function confirmSilence() {
    link.checking = true;
    const startedAt = Date.now();
    let why;
    try {
      const reply = await fetch("/model", { cache: "no-store", signal: AbortSignal.timeout(CHECK_MS) });
      why = reply.ok ? "The event stream went silent." : `team-watch answered ${reply.status}.`;
    } catch (error) {
      why = `team-watch cannot be reached (${error.message}).`;
    }
    link.checking = false;
    if (state.receivedAt > startedAt) return;
    setConn("disconnected", why);
    connect();
  }

  function watchLink() {
    const heard = state.conn === "live" ? state.receivedAt : link.attemptedAt;
    if (Date.now() - heard > STALE_MS && !link.checking) {
      if (state.conn === "disconnected") connect();
      else confirmSilence();
    }
    paintTicks();
  }

  function startLive() {
    connect();
    setInterval(watchLink, 1000);
  }

  const data = document.getElementById("model-data");
  if (data) startSnapshot(data);
  else startLive();
})();
