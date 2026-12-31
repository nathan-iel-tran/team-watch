(() => {
  "use strict";

  const OVERFLOW_OVER = 5;
  const SHOWN = 4;
  const HUES = 6;
  const STALE_MS = 30000;
  const RETRY_MS = 3000;
  const CHECK_MS = 5000;
  const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
  const CAUSE_TEXT = {
    records: "Run records failed, reason at the top",
    config: "config failed, reason at the top",
    scope: "Scope failed, reason at the top",
    github: "GitHub failed, reason at the top",
    truncated: "the list was cut off, see the note at the top",
    schedule: "Schedule failed, reason at the top",
  };
  const SOURCE_NAMES = { local: "Run records", github: "GitHub", schedule: "Schedule", scope: "Scope" };
  const ordinal = (n) => `${n}${n % 100 >= 11 && n % 100 <= 13 ? "th" : (["th", "st", "nd", "rd"][n % 10] ?? "th")}`;
  const CI_TEXT = { pending: "CI running", success: "CI passed", failure: "CI failed", none: "no checks", unknown: "CI ?" };

  const MOVE_MS = 400;
  const SHEET_GAP = 12;
  const LOOP = ["intake", "dispatch", "engineers", "review", "shipped", "chief_answer", "needs_you", "handoff"];
  const STATION_LABELS = {
    intake: "You + chief",
    dispatch: "Dispatch",
    engineers: "Engineers",
    review: "Review",
    shipped: "Shipped",
    chief_answer: "Chief answer",
    needs_you: "Needs you",
    handoff: "Handoff",
  };
  const KEYS = [
    ["← → ↑ ↓", "move the selection along the loop", false],
    ["Enter", "focus this panel", false],
    ["o", "open the PR, else the issue, in a new tab", true],
    ["/", "filter by repo; Esc in the box clears the filter first", true],
    ["Esc", "clear the selection and panel, then the filter", false],
    ["?", "show or hide these keys", true],
  ];
  const CHARACTER_KEYS = new Set(["o", "/", "?"]);
  const NON_TEXT_INPUT = new Set(["button", "checkbox", "color", "file", "image", "radio", "range", "reset", "submit"]);
  const STORE_KEY = "team-watch.shortcuts";
  const SHORTCUTS_HINT =
    "o, / and ? work from anywhere on the page, but not while you type in a field. Turn them off if voice or speech input sends those characters to the page; the Filter and Keys buttons in the footer do the same jobs. Arrows, Enter and Esc stay on.";
  const NO_TITLE = "Title unavailable";
  const TITLE = "team-watch";
  const BOARD_CONTROL =".board [data-job], .board [data-more]";
  const LINK = /^https:\/\/github\.com\/[A-Za-z0-9-]+\/(?!\.\.?\/)[A-Za-z0-9_.-]+\/(issues|pull)\/[0-9]+$/;

  const root = document.querySelector(".app");
  const $ = (selector, scope = document) => scope.querySelector(selector);
  const station = (name) => $(`[data-station="${name}"]`);
  const resting = (node) => node === document.body || node === $(".board");

  const state = {
    model: null,
    receivedAt: 0,
    frozenAt: 0,
    conn: "connecting",
    fault: null,
    why: "",
    sel: null,
    view: "overview",
    helpFrom: "overview",
    helpOpener: null,
    shortcuts: true,
    unsaved: null,
    list: null,
    filter: "",
    shown: null,
    filterReturn: null,
    placed: null,
    anchor: null,
  };

  const safeUrl = (url) => (typeof url === "string" && LINK.test(url) ? url : null);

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
    if (s < 86400) return `${Math.floor(s / 3600)}h ${Math.floor((s % 3600) / 60)}m`;
    return `${Math.floor(s / 86400)}d ${Math.floor((s % 86400) / 3600)}h`;
  }

  function formatSpan(seconds) {
    if (!Number.isFinite(seconds)) return "?";
    const s = Math.max(0, Math.floor(seconds));
    if (s < 60) return `${s}s`;
    if (s < 3600) return `${Math.floor(s / 60)}m`;
    if (s < 86400) return `${Math.floor(s / 3600)}h`;
    return `${Math.floor(s / 86400)}d`;
  }

  const formatAgo = (seconds) => (Number.isFinite(seconds) ? `${formatSpan(seconds)} ago` : "?");

  function formatDay(iso) {
    const match = /^\d{4}-(\d{2})-(\d{2})/.exec(iso);
    const month = match ? MONTHS[Number(match[1]) - 1] : undefined;
    return month ? `${Number(match[2])} ${month}` : String(iso);
  }

  function formatTime(ms, alwaysDay = false) {
    const d = new Date(ms);
    const time = `${pad(d.getHours())}:${pad(d.getMinutes())}`;
    const today = !alwaysDay && d.toDateString() === new Date(Date.parse(state.model.now)).toDateString();
    return today ? time : `${d.getDate()} ${MONTHS[d.getMonth()]} ${time}`;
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

  const matchesFilter = (job) => !state.filter || job.repo.toLowerCase().includes(state.filter);

  function jobButton(className, job) {
    const button = el("button", className);
    button.type = "button";
    button.dataset.job = jobKey(job);
    button.dataset.repo = job.repo;
    button.title = [`${job.repo}#${job.issue}`, job.title].filter(Boolean).join(" ");
    const selected = jobKey(job) === state.sel;
    button.setAttribute("aria-pressed", String(selected));
    if (selected) button.dataset.selected = "true";
    if (!matchesFilter(job)) button.dataset.dim = "true";
    return button;
  }

  function pill(job) {
    const button = jobButton("pill", job);
    if (job.stale_since) button.dataset.stale = "true";
    button.append(dot(job.repo), el("span", "ref", `#${job.issue}`), el("span", "short", shortName(job.repo)));
    return button;
  }

  function agoSpan(since) {
    const age = el("span");
    age.dataset.ago = since;
    return age;
  }

  function waitSpan(since) {
    const wait = el("span");
    wait.dataset.since = since;
    return wait;
  }

  function staleNote(job) {
    const note = el("span", "caption stale-note", "stale ");
    note.append(agoSpan(job.stale_since));
    return note;
  }

  const liveCount = (jobs) => jobs.filter((j) => !j.stale_since).length;

  const stalePill = (job) => (job.stale_since ? unit(job, staleNote(job)) : pill(job));

  const FINISHED_TEXT = "finished, waiting for the next tick";

  const stuckTag = () => el("span", "stuck-tag", "Stuck");

  function reviewCaption(job) {
    const review = job.reviewed === true ? "REVIEWED" : job.reviewed === false ? "not reviewed" : "review ?";
    const words = `${CI_TEXT[job.ci] ?? CI_TEXT.unknown} · ${review}`;
    if (!job.stuck) return el("span", "caption", words);
    const caption = el("span", "caption stuck");
    caption.append(stuckTag(), ` ${words}`);
    if (job.stuck.since) caption.append(" · ", agoSpan(job.stuck.since));
    return caption;
  }

  function elapsedOf(slot) {
    const elapsed = el("span", "elapsed");
    if (typeof slot.elapsed_s === "number") elapsed.dataset.elapsed = String(slot.elapsed_s);
    else elapsed.textContent = "?";
    return elapsed;
  }

  function engineerCard(slot) {
    const job = slot.job;
    const card = jobButton("card", job);
    const who = el("span", "who");
    who.append(dot(job.repo), el("span", "ref", `#${job.issue} ${shortName(job.repo)}`));
    const run = el("span", "run");
    const stuck = job.stuck;
    if (stuck) {
      card.dataset.stuck = stuck.kind;
      run.append(stuckTag(), " ");
    }
    const words = el("span", stuck ? "stuck-text" : "");
    if (slot.alive === false && job.finished) {
      card.dataset.finished = "";
      words.append(FINISHED_TEXT);
    } else if (slot.alive === false) {
      words.append(el("span", "gone", "process gone"));
      if (stuck?.since) words.append(" · started ", agoSpan(stuck.since));
    } else {
      if (typeof slot.step === "string") words.append(el("span", "step", `${slot.step} · `));
      words.append(elapsedOf(slot));
      if (stuck?.kind === "overrun") words.append(` · over ${stuck.limit_minutes}m limit`);
    }
    run.append(words);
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
    mark.title = "unknown, reason at the top";
    mark.setAttribute("role", "img");
    mark.setAttribute("aria-label", "unknown, reason at the top");
    head.append(mark);
    if (count > 0) head.append(el("span", "count", `≥${count}`));
  }

  function paintStation(name, st, build, quietWhenEmpty = false) {
    const section = station(name);
    const head = resetHead(section, st);
    const jobs = $(".jobs", section);
    const list = st.jobs;
    markUnknown(head, st, liveCount(list));
    const shown = list.length > OVERFLOW_OVER ? list.slice(0, SHOWN) : list;
    const nodes = shown.map(build);
    if (list.length > OVERFLOW_OVER) nodes.push(moreButton(name, list.length - SHOWN));
    if (st.state !== "ok" && list.length === 0) nodes.push(el("span", "empty-mark", "?"));
    if (st.state === "ok" && list.length === 0 && quietWhenEmpty) nodes.push(el("span", "empty", "none"));
    jobs.replaceChildren(...nodes);
    return { section, head, jobs, list };
  }

  const unit = (job, caption) => {
    const wrap = el("div", "unit");
    wrap.append(pill(job));
    if (caption) wrap.append(caption);
    return wrap;
  };

  function paintDispatch(st) {
    paintStation("dispatch", st, (job) => unit(job, job.flag ? el("span", "caption", job.flag) : null), true);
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

  const missingTitle = (job) => (job.closed ? "closed" : "title unavailable");

  function titleLine(job) {
    return job.title ? el("span", "need-title", job.title) : el("span", "need-title missing", missingTitle(job));
  }

  const NEED_KIND = { failed: "Failed", blocked: "Blocked", question: "Needs your answer" };

  function waitingSince(job) {
    return [job.ended, job.started].find((t) => typeof t === "string" && !Number.isNaN(Date.parse(t))) ?? null;
  }

  function metaLine(job) {
    const meta = el("span", "need-meta", NEED_KIND[job.status] ?? "Needs a human");
    const since = waitingSince(job);
    if (since) meta.append(" · waiting ", waitSpan(since));
    if (job.pr_url) meta.append(` · PR ${CI_TEXT[job.ci] ?? CI_TEXT.unknown}`);
    return meta;
  }

  function paintNeeds(st) {
    const section = station("needs_you");
    const head = resetHead(section, st);
    const list = st.jobs;
    markUnknown(head, st, liveCount(list));
    if (st.state === "ok") head.append(el("span", "count", String(list.length)));
    const nodes = list.map((job) => {
      const item = el("div", "need");
      item.append(pill(job));
      if (job.stale_since) item.append(staleNote(job));
      item.append(titleLine(job), metaLine(job));
      const why = job.question ?? job.reason;
      if (why) item.append(el("span", "reason", why));
      return item;
    });
    if (st.state !== "ok" && list.length === 0) nodes.push(el("span", "empty-mark", "?"));
    if (st.state === "ok" && list.length === 0) nodes.push(el("span", "empty", "Nothing waiting"));
    $(".jobs", section).replaceChildren(...nodes);
    section.dataset.hot = String(list.length > 0 || st.state !== "ok");
    placeNeeds();
    return liveCount(list) > 0;
  }

  const PHONE = window.matchMedia("(max-width: 599.98px)");

  function placeNeeds() {
    const section = station("needs_you");
    const first = PHONE.matches && section.dataset.hot === "true";
    const target = first ? $("#open-prs") : station("review");
    if (section.nextElementSibling === target) return;
    target.before(section);
  }
  PHONE.addEventListener("change", () => repaint());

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

  function needsCount(needs) {
    const unknown = needs.state !== "ok";
    return `${unknown ? "≥" : ""}${liveCount(needs.jobs)}${unknown ? " ?" : ""}`;
  }

  function paintNeedsCount(needs) {
    const waiting = liveCount(needs.jobs);
    const unknown = needs.state !== "ok";
    const bar = $('[data-meta="needs"]');
    bar.dataset.hot = String(unknown || waiting > 0);
    bar.textContent = `Needs you ${needsCount(needs)}`;
    if (unknown) document.title = waiting > 0 ? `(≥${waiting}) ${TITLE}` : `(?) ${TITLE}`;
    else document.title = waiting > 0 ? `(${waiting}) ${TITLE}` : TITLE;
  }

  function paintHeader(model) {
    const { header, sources } = model;
    paintNeedsCount(model.stations.needs_you);
    const stuck = $('[data-meta="stuck"]');
    stuck.hidden = !(header.stuck > 0);
    stuck.textContent = stuck.hidden ? "" : `Stuck ${header.stuck}`;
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
    const text = state.conn === "snapshot" ? `snapshot ${formatTime(Date.parse(model.now), true)}` : state.conn;
    conn.replaceChildren(el("span", "pip"), text);
  }

  function paintNotes(model) {
    const notes = [];
    if (state.conn === "disconnected") {
      notes.push(["conn", `Disconnected. ${state.why} Showing the model from ${formatTime(state.receivedAt, true)}. Retrying.`]);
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
    const left = $('[data-foot="needs"]');
    const lead = el("span", "lead", `Needs you ${needsCount(needs)}`);
    left.replaceChildren(lead);
    left.dataset.hot = String(unknown || needs.jobs.length > 0);
    const first = model.needs_you_first;
    if (first) {
      const job = needs.jobs.find((j) => jobKey(j) === first.ref.toLowerCase());
      const failed = job && (job.status === "failed" || job.status === "blocked");
      const [repo, issue] = first.ref.split("#");
      const what = failed ? ` ${job.status}` : "";
      const title = failed ? "" : ` · ${first.title ?? (job ? missingTitle(job) : "title unavailable")}`;
      left.append(el("span", "why", ` · ${shortName(repo)} #${issue}${what}${title}`));
    }
    const value = (v) => el("b", "", v === null ? "?" : String(v));
    const { shipped, by_hand: byHand, failed, answered } = model.today;
    $('[data-foot="today"]').replaceChildren(
      "Today ",
      value(shipped),
      " shipped · ",
      el("span", "by-hand", `${byHand === null ? "?" : byHand} merged by hand`),
      " · ",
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

  const ROLES = ["chief", "eng", "designer", "reviewer", "security", "mechanic", "librarian", "miner"];
  const ROLE_NAMES = {
    chief: "Chief",
    eng: "Eng",
    designer: "Designer",
    reviewer: "Reviewer",
    security: "Security",
    mechanic: "Mechanic",
    librarian: "Librarian",
    miner: "Miner",
  };
  const ROLE_LABELS = { "role:design": "designer", "role:security": "security", "role:mechanic": "mechanic" };
  const SPRITE_STATES = ["idle", "working", "blocked", "done"];
  const SHEET_URL = /^(data:image\/png;base64,[A-Za-z0-9+/=]+|\/sprites\/([0-9a-f]+|default)\.png)$/;
  const MARKS = { blocked: "!", done: "✓" };

  const captains = { cards: new Map(), sheet: new CSSStyleSheet(), key: null, undecodable: false };
  document.adoptedStyleSheets = [...document.adoptedStyleSheets, captains.sheet];

  function roleOf(job) {
    const label = (job.labels ?? []).find((name) => ROLE_LABELS[name]);
    return label ? ROLE_LABELS[label] : "eng";
  }

  function captainFacts(model) {
    const { stations, today } = model;
    const facts = new Map(ROLES.map((role) => [role, { jobs: 0, blocked: false, done: false, unknown: [] }]));
    const hold = (role, job, blocked) => {
      if (job.stale_since) return;
      const fact = facts.get(role);
      fact.jobs += 1;
      if (blocked || job.stuck) fact.blocked = true;
    };
    const feed = (roles, name) => {
      const st = stations[name];
      if (st.state === "ok") return;
      for (const role of roles) facts.get(role).unknown.push(`${STATION_LABELS[name] ?? name}: reason at the top`);
    };
    const makers = ["eng", "designer", "security", "mechanic"];
    for (const job of stations.intake.jobs) hold("chief", job, false);
    for (const job of stations.chief_answer.jobs) hold("chief", job, false);
    for (const slot of stations.engineers.slots) if (slot.job) hold(roleOf(slot.job), slot.job, false);
    for (const job of stations.needs_you.jobs) hold(roleOf(job), job, true);
    for (const job of stations.review.jobs) hold("reviewer", job, false);
    feed(["chief"], "intake");
    feed(["chief"], "chief_answer");
    feed(makers, "engineers");
    feed(makers, "needs_you");
    feed(["reviewer"], "review");
    for (const job of stations.shipped.jobs) {
      facts.get(roleOf(job)).done = true;
      facts.get("reviewer").done = true;
    }
    if (today.answered > 0) facts.get("chief").done = true;
    for (const name of ["librarian", "miner"]) {
      const report = stations[name];
      const fact = facts.get(name);
      if (report.state !== "ok") fact.unknown.push(`${STATION_LABELS[name] ?? name}: reason at the top`);
      else if (report.today) fact.done = true;
    }
    return facts;
  }

  function captainRules(sprites) {
    const url = SHEET_URL.test(sprites.sheet) ? sprites.sheet : null;
    const rules = [`.captains { --sheet: ${url ? `url("${url}")` : "none"}; --cols: ${Number(sprites.cols) || 1}; }`];
    ROLES.forEach((role, row) => {
      let from = 0;
      for (const name of SPRITE_STATES) {
        const n = Number(sprites.frames?.[role]?.[name]);
        const count = Number.isInteger(n) && n > 0 ? n : 1;
        rules.push(
          `.captain[data-role="${role}"][data-state="${name}"] .sprite { --row: ${row}; --from: ${from}; --n: ${count}; }`,
        );
        from += count;
      }
    });
    return rules.join("\n");
  }

  function sheetUndecodable(sprites, key) {
    if (captains.key !== key) return;
    captains.undecodable = true;
    if (sprites.fallback) captains.sheet.replaceSync(captainRules(sprites.fallback));
    if (state.model) paintCaptains(state.model);
  }

  function probeSheet(sprites, key) {
    if (!SHEET_URL.test(sprites.sheet)) {
      sheetUndecodable(sprites, key);
      return;
    }
    const image = new Image();
    image.src = sprites.sheet;
    image.decode().catch(() => sheetUndecodable(sprites, key));
  }

  function captainCard(role) {
    const card = el("div", "captain");
    card.dataset.role = role;
    const sprite = el("span", "sprite");
    sprite.setAttribute("role", "img");
    sprite.append(el("span", "cell"));
    card.append(sprite, el("span", "mark"), el("span", "badge"), el("span", "name", ROLE_NAMES[role]));
    card.querySelector(".mark").setAttribute("aria-hidden", "true");
    return card;
  }

  function paintCaptains(model) {
    const section = $("#captains");
    const key = JSON.stringify([model.sprites.sheet, model.sprites.cols, model.sprites.frames]);
    if (key !== captains.key) {
      captains.key = key;
      captains.undecodable = false;
      captains.sheet.replaceSync(captainRules(model.sprites));
      probeSheet(model.sprites, key);
    }
    if (!captains.cards.size) {
      for (const role of ROLES) captains.cards.set(role, captainCard(role));
      section.append(...captains.cards.values());
    }
    const facts = captainFacts(model);
    for (const role of ROLES) {
      const fact = facts.get(role);
      const card = captains.cards.get(role);
      const name = fact.blocked ? "blocked" : fact.jobs > 0 ? "working" : fact.done ? "done" : "idle";
      if (card.dataset.state !== name) card.dataset.state = name;
      const unknown = fact.unknown.length > 0;
      const badge = $(".badge", card);
      badge.textContent = unknown ? "?" : String(fact.jobs);
      badge.title = unknown ? fact.unknown.join("; ") : `${fact.jobs} in hand`;
      $(".mark", card).textContent = MARKS[name] ?? "";
      const sprite = $(".sprite", card);
      const label = `${ROLE_NAMES[role]}, ${name}, ${unknown ? "unknown count" : `${fact.jobs} in hand`}`;
      if (sprite.getAttribute("aria-label") !== label) sprite.setAttribute("aria-label", label);
    }
    let note = $(".captains-note", section);
    const failed =
      model.sprites.error ?? (captains.undecodable ? "sprites.path: sheet.png could not be decoded by the browser." : null);
    if (!failed) note?.remove();
    else {
      note ??= section.insertBefore(el("p", "captains-note"), section.firstChild);
      const shown = model.sprites.error || model.sprites.fallback ? " Showing the default sprites." : "";
      note.replaceChildren(el("span", "unknown-mark", "?"), ` ${failed}${shown}`);
    }
  }

  function entries(model) {
    const found = [];
    for (const name of LOOP) {
      const st = model.stations[name];
      if (name === "engineers") {
        for (const slot of st.slots) if (slot.job) found.push({ station: name, job: slot.job, slot });
      } else {
        for (const job of st.jobs) found.push({ station: name, job });
      }
    }
    return found.map((e) => ({ ...e, key: jobKey(e.job) }));
  }

  function fact(list, name, value) {
    const dd = el("dd");
    if (value instanceof Node) dd.append(value);
    else dd.textContent = value;
    list.append(el("dt", "", name), dd);
  }

  function linkOrText(url) {
    if (url === null || url === undefined) return null;
    const safe = safeUrl(url);
    if (!safe) return el("span", "mono", String(url));
    const a = el("a", "", safe.replace("https://github.com/", ""));
    a.href = safe;
    a.target = "_blank";
    a.rel = "noopener noreferrer";
    return a;
  }

  function stuckFact(stuck) {
    const what = {
      process_gone: "process gone",
      overrun: `over the ${stuck.limit_minutes}m limit`,
      ci_failed: "CI failed",
    }[stuck.kind];
    const out = el("span");
    out.append(what ?? stuck.kind);
    if (stuck.since) out.append(stuck.kind === "ci_failed" ? ", " : ", started ", agoSpan(stuck.since));
    return out;
  }

  function jobFacts(entry) {
    const { job, slot, station: where } = entry;
    const list = el("dl", "facts");
    fact(list, "Station", slot ? `Engineer ${slot.slot}` : STATION_LABELS[where]);
    if (job.stale_since) {
      const since = el("span", "stale-note", "stale, last seen ");
      since.append(agoSpan(job.stale_since));
      fact(list, "Stale", since);
    }
    const waiting = where === "needs_you" ? waitingSince(job) : null;
    if (waiting) fact(list, "Waiting", waitSpan(waiting));
    if (job.stuck) fact(list, "Stuck", stuckFact(job.stuck));
    if (slot) {
      const step = el("span");
      if (slot.alive === false) step.textContent = job.finished ? FINISHED_TEXT : "process gone";
      else step.append(typeof slot.step === "string" ? `${slot.step} · ` : "", elapsedOf(slot));
      fact(list, "Step", step);
    }
    fact(list, "Labels", job.labels === null ? "?" : job.labels.length ? job.labels.join(", ") : "none");
    const runs = job.runs === null ? "?" : String(job.runs);
    const asked = job.questions ? ` · ${job.questions} question${job.questions === 1 ? "" : "s"}` : "";
    fact(list, "Run", `${runs}${slot ? ` · ${slot.alive === false ? (job.finished ? "finished" : "gone") : "alive"}` : ""}${asked}`);
    fact(list, "PR", linkOrText(job.pr_url) ?? "not yet");
    if (job.pr_url !== null) {
      fact(list, "CI", CI_TEXT[job.ci] ?? CI_TEXT.unknown);
      fact(list, "Reviewed", job.reviewed === true ? "REVIEWED" : job.reviewed === false ? "not reviewed" : "?");
    }
    if (job.question) fact(list, "Question", job.question);
    if (job.reason) fact(list, "Reason", job.reason);
    if (job.flag) fact(list, "Flag", job.flag);
    return list;
  }

  function openAction(job) {
    const pr = safeUrl(job.pr_url);
    const url = pr ?? safeUrl(job.url);
    if (!url) return el("p", "empty", "No safe link for this job.");
    const a = el("a", "btn", pr ? "Open PR" : "Open issue");
    a.href = url;
    a.target = "_blank";
    a.rel = "noopener noreferrer";
    return a;
  }

  function panelJob() {
    const entry = entries(state.model).find((e) => e.key === state.sel);
    if (!entry) return [el("p", "empty", `${state.sel} is no longer on the line. It moved on or finished.`)];
    const { job } = entry;
    const title = job.title === null ? el("p", "job-title unknown", NO_TITLE) : el("p", "job-title", job.title);
    return [el("span", "mono ref-line", `${job.repo} #${job.issue}`), title, jobFacts(entry), openAction(job)];
  }

  function panelList() {
    const name = state.list;
    const jobs = state.model.stations[name].jobs;
    const rows = jobs.map((job) => {
      const row = el("button", "row");
      row.type = "button";
      row.dataset.listJob = jobKey(job);
      row.append(dot(job.repo), el("span", "ref", `#${job.issue} ${shortName(job.repo)}`), el("span", "row-title", job.title ?? NO_TITLE));
      if (job.stale_since) row.append(staleNote(job));
      return row;
    });
    const list = el("div", "rows");
    list.append(...rows);
    return [el("h2", "panel-title", `${STATION_LABELS[name]} · ${jobs.length} job${jobs.length === 1 ? "" : "s"}`), list];
  }

  function shortcutSetting() {
    const box = el("input");
    box.type = "checkbox";
    box.id = "shortcuts";
    box.checked = state.shortcuts;
    box.setAttribute("aria-labelledby", "shortcuts-name");
    box.setAttribute("aria-describedby", state.unsaved ? "shortcuts-hint shortcuts-fault" : "shortcuts-hint");
    const name = el("span", "setting-name", "Single-key shortcuts");
    name.id = "shortcuts-name";
    const hint = el("span", "setting-hint", SHORTCUTS_HINT);
    hint.id = "shortcuts-hint";
    const label = el("label", "setting");
    label.append(box, name, hint);
    if (state.unsaved) {
      const fault = el("span", "setting-fault", `Not saved (${state.unsaved}). The choice lasts until you reload.`);
      fault.id = "shortcuts-fault";
      label.append(fault);
    }
    return label;
  }

  function panelHelp() {
    const list = el("dl", "facts keys");
    for (const [key, what, character] of KEYS) fact(list, key, character && !state.shortcuts ? `${what} · off` : what);
    return [el("h2", "panel-title", "Keys"), list, shortcutSetting()];
  }

  function queueNote(text, bad) {
    return el("p", bad ? "queue-note bad" : "queue-note", text);
  }

  function claimRow(claim, rank) {
    const row = el("div", "queue-item");
    const title = el("span", "queue-title");
    title.append(dot(claim.repo), `#${claim.issue} ${shortName(claim.repo)} ${claim.title}`);
    const place = ordinal(rank + 1);
    row.append(title, el("span", "mono queue-rank", claim.how === "resume" ? `${place} · resume` : place));
    return row;
  }

  function queueBlock(model) {
    const { claims, free_slots: free } = model.up_next;
    if (claims === null) {
      const cause = model.up_next.claims_unknown_because.map((c) => CAUSE_TEXT[c]).join("; ");
      return [queueNote(`The queue is unknown because ${cause}. The tick may still claim work.`, true)];
    }
    if (claims.length === 0) return [queueNote("Nothing is waiting. The next tick will not claim anything.")];
    if (free === 0) {
      return [
        el("h3", "panel-sub", "Waiting for a slot"),
        queueNote(`All engineer slots are busy. ${claims.length} waiting.`),
      ];
    }
    const shown = free === null ? claims : claims.slice(0, free);
    const out = [el("h3", "panel-sub", "Will be claimed, in order")];
    const list = el("div", "queue");
    list.append(...shown.map((claim, rank) => claimRow(claim, rank)));
    out.push(list);
    if (shown.length < claims.length) out.push(el("p", "caption", `+${claims.length - shown.length} waiting for a slot`));
    return out;
  }

  function nextRun(next) {
    if (next.at) return formatTime(Date.parse(next.at));
    return el("span", "unknown-mark", `? ${next.reason ?? CAUSE_TEXT[next.cause] ?? "unknown"}`);
  }

  const WAIT_TEXT = {
    ready: "Ready to merge",
    review: "Green, not reviewed",
    red: "CI failed",
    running: "CI running",
    none: "No checks",
    human: "Needs a person",
    unknown: "Merge state unknown",
    conflict: "Conflicts with main",
  };

  function ciFailed(pr) {
    const names = pr.failing ?? [];
    if (names.length === 0) return "CI failed";
    return `CI failed: ${names[0]}${names.length > 1 ? ` +${names.length - 1}` : ""}`;
  }

  function prWords(pr) {
    if (pr.wait === "red") return ciFailed(pr);
    if (pr.wait === "conflict" && pr.ci === "failure") return `${WAIT_TEXT.conflict} · ${ciFailed(pr)}`;
    return WAIT_TEXT[pr.wait] ?? String(pr.wait);
  }

  function prRow(pr) {
    const url = safeUrl(pr.url);
    const row = el(url ? "a" : "div", "pr-row");
    row.dataset.wait = pr.wait;
    if (url) {
      row.href = url;
      row.target = "_blank";
      row.rel = "noopener noreferrer";
      row.dataset.pr = url;
    }
    const title = el("span", "pr-title", pr.title);
    title.title = pr.title;
    const wait = pr.stale_since ? staleNote(pr) : el("span", "", prWords(pr));
    wait.classList.add("pr-wait");
    wait.title = wait.textContent;
    const meta = el("span", "pr-meta");
    meta.append(wait);
    if (pr.created) {
      const age = agoSpan(pr.created);
      age.className = "pr-age";
      meta.append(age);
    }
    row.append(dot(pr.repo), el("span", "pr-ref", `#${pr.number} ${shortName(pr.repo)}`), meta, title);
    return row;
  }

  function openPrsBlock(prs) {
    const unknown = prs.state !== "ok";
    const live = prs.jobs.filter((pr) => !pr.stale_since);
    const ready = live.filter((pr) => pr.wait === "ready").length;
    const count = unknown ? (live.length > 0 ? `≥${live.length} ?` : "?") : String(prs.jobs.length);
    const head = el("h2", "prs-title", `Open PRs ${count}`);
    if (ready > 0) head.append(` · ${ready} ready`);
    const out = [head];
    if (unknown) out.push(el("p", "prs-reason", "Unknown, reason at the top"));
    if (!unknown && prs.jobs.length === 0) out.push(el("p", "prs-empty", "No open PRs"));
    if (prs.jobs.length > 0) {
      const list = el("div", "prs-list");
      list.append(...prs.jobs.map(prRow));
      out.push(list);
    }
    return out;
  }

  function paintOpenPrs(prs) {
    $("#open-prs").replaceChildren(...(PHONE.matches ? openPrsBlock(prs) : []));
  }

  function panelOverview(model) {
    const { header, up_next: next } = model;
    const slots = header.engineers.slots;
    const free = next.free_slots;
    const slotText = free === null || slots === null ? "slots unknown" : `${free} of ${slots} slots free`;
    const tickText = header.next_tick_reason ?? CAUSE_TEXT[header.next_tick_cause] ?? "tick time unknown";
    const caption = header.next_tick ? slotText : `${tickText} · ${slotText}`;
    const prs = PHONE.matches ? [] : openPrsBlock(model.prs);
    const out = [...prs, el("h2", "panel-title", "Up next"), el("p", "caption", caption), ...queueBlock(model)];
    if (next.skipped.length) {
      out.push(el("p", "caption", `Skipped: ${next.skipped.map((s) => `#${s.issue} ${s.reason}`).join(" · ")}`));
    }
    const runs = el("dl", "facts");
    fact(runs, "Librarian", nextRun(next.librarian));
    fact(runs, "Miner", nextRun(next.miner));
    out.push(runs);
    const failed = Object.entries(SOURCE_NAMES).filter(([key]) => !model.sources[key].ok);
    if (failed.length) {
      const list = el("dl", "facts");
      for (const [key, name] of failed) fact(list, name, "failed, reason at the top");
      out.push(el("h3", "panel-sub", "Sources"), list);
    }
    const warnings = model.sources.local.warnings ?? [];
    if (warnings.length) {
      const warn = el("ul", "warnings");
      warn.append(...warnings.map((w) => el("li", "", w)));
      out.push(el("h3", "panel-sub", `${warnings.length} warning${warnings.length === 1 ? "" : "s"}`), warn);
    }
    return out;
  }

  function paintPanel(model) {
    const panel = $("#panel");
    const subject = `${state.view}:${{ job: state.sel, list: state.list }[state.view] ?? ""}`;
    const keep = subject === state.shown ? panel.scrollTop : 0;
    state.shown = subject;
    const views = { job: panelJob, list: panelList, help: panelHelp, overview: () => panelOverview(model) };
    const open = state.view !== "overview";
    const close = el("button", "close", "Close");
    close.type = "button";
    panel.replaceChildren(...(open ? [close] : []), ...views[state.view]());
    panel.dataset.open = String(open);
    panel.scrollTop = keep;
  }

  function paintFooterButtons() {
    const keys = $("#keys-button");
    keys.setAttribute("aria-expanded", String(state.view === "help"));
    keys.disabled = false;
    $("#filter-button").disabled = false;
  }

  const quote = (v) => CSS.escape(v);
  const jobSelector = (key) => `[data-job="${quote(key)}"]`;

  function focusToken() {
    const a = document.activeElement;
    if (!a || resting(a) || a.id === "panel" || a.id === "filter") return null;
    if (a.id === "shortcuts") return "#shortcuts";
    if (a.dataset.job) return jobSelector(a.dataset.job);
    if (a.dataset.listJob) return `[data-list-job="${quote(a.dataset.listJob)}"]`;
    if (a.dataset.more) return `[data-more="${quote(a.dataset.more)}"]`;
    if (a.dataset.pr) return `[data-pr="${quote(a.dataset.pr)}"]`;
    if (a.classList.contains("close")) return "#panel .close";
    if (a.classList.contains("btn")) return "#panel a.btn";
    if (a.tagName === "A" && a.closest("#panel dd")) return "#panel dd a";
    return null;
  }

  function focusPlace() {
    const panel = $("#panel");
    const a = document.activeElement;
    if (a === panel) return "panel";
    if (panel.contains(a)) return "inside";
    return resting(a) ? "nowhere" : "elsewhere";
  }

  function anchorSelector() {
    if (state.view === "help" && state.helpOpener) return state.helpOpener;
    const view = state.view === "help" ? state.helpFrom : state.view;
    if (view === "list") return `[data-more="${quote(state.list)}"]`;
    const entry = entries(state.model).find((e) => e.key === state.sel);
    if (!entry) return null;
    const pill = jobSelector(entry.key);
    return $(pill) ? pill : `[data-more="${quote(entry.station)}"]`;
  }

  let restoringFocus = false;

  function parkOnBoard(job) {
    const entry = job && entries(state.model).find((e) => e.key === job);
    const more = entry && $(`[data-more="${quote(entry.station)}"]`);
    (more ?? $(".board")).focus({ preventScroll: true });
  }

  function settleFocus(place, wasOpen, held) {
    const open = state.view !== "overview";
    const lost = () => place !== "nowhere" && document.activeElement === document.body;
    if (open && lost()) $("#panel").focus({ preventScroll: true });
    if (!open && wasOpen && place !== "elsewhere" && state.anchor) $(state.anchor)?.focus();
    if (!open && lost()) parkOnBoard(held);
    state.anchor = open ? anchorSelector() : null;
  }

  function restoreFocus(token, place, wasOpen, held) {
    restoringFocus = true;
    try {
      if (token) $(token)?.focus({ preventScroll: true });
      settleFocus(place, wasOpen, held);
    } finally {
      restoringFocus = false;
    }
  }

  function scrollAboveSheet(target) {
    const panel = $("#panel");
    if (!target || getComputedStyle(panel).position !== "fixed") return;
    const sheetTop = panel.getBoundingClientRect().top;
    const box = (target.closest(".unit, .need") ?? target).getBoundingClientRect();
    const under = box.bottom + SHEET_GAP - sheetTop;
    const dy = under > 0 ? Math.min(under, box.top - SHEET_GAP) : Math.min(0, box.top - SHEET_GAP);
    if (dy !== 0) window.scrollBy({ top: dy, behavior: "instant" });
  }

  function reveal() {
    if (state.anchor) scrollAboveSheet($(state.anchor));
  }

  function placements(model) {
    const map = new Map();
    for (const e of entries(model)) map.set(e.key, e.station);
    return map;
  }

  function rectsOfJobs() {
    const rects = new Map();
    document.querySelectorAll(".board [data-job]").forEach((n) => rects.set(n.dataset.job, n.getBoundingClientRect()));
    return rects;
  }

  function animateChanges(before, placedBefore, placedNow) {
    document.querySelectorAll(".board [data-job]").forEach((n) => {
      const key = n.dataset.job;
      const was = placedBefore.get(key);
      const rect = before.get(key);
      if (was === placedNow.get(key)) return;
      if (was === undefined || !rect) {
        n.animate([{ opacity: 0 }, { opacity: 1 }], { duration: MOVE_MS, easing: "ease-out" });
        return;
      }
      const now = n.getBoundingClientRect();
      const from = `translate(${rect.left - now.left}px, ${rect.top - now.top}px)`;
      n.animate([{ transform: from }, { transform: "none" }], { duration: MOVE_MS, easing: "ease-out" });
    });
  }

  function paintAll() {
    const model = state.model;
    const token = focusToken();
    const place = focusPlace();
    const held = document.activeElement?.dataset.job ?? null;
    const wasOpen = $("#panel").dataset.open === "true";
    const before = state.placed ? rectsOfJobs() : null;
    root.dataset.conn = state.conn;
    const { stations } = model;
    paintStation("intake", stations.intake, stalePill, true);
    paintDispatch(stations.dispatch);
    paintEngineers(stations.engineers);
    paintStation("review", stations.review, (job) => unit(job, reviewCaption(job)), true);
    paintStation("shipped", stations.shipped, pill, true);
    setOccupied("handoff", paintHandoff(stations.handoff));
    const chief = paintChief(stations.chief_answer, model.today);
    setOccupied("question", chief);
    setOccupied("escalated", paintNeeds(stations.needs_you));
    paintAux("librarian", stations.librarian, "nightly");
    paintHeader(model);
    paintNotes(model);
    paintFooter(model);
    paintStrip(model);
    paintCaptains(model);
    paintOpenPrs(model.prs);
    paintPanel(model);
    paintFooterButtons();
    const chosen = entries(model).find((e) => e.key === state.sel);
    const busy = stations.engineers.slots.some((s) => s.job);
    root.dataset.active = chosen ? chosen.station : busy ? "engineers" : "";
    restoreFocus(token, place, wasOpen, held);
    const placed = placements(model);
    if (before && state.conn !== "snapshot") animateChanges(before, state.placed, placed);
    state.placed = placed;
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
    document.querySelectorAll("[data-since]").forEach((n) => {
      n.textContent = formatSpan((nowMs() - Date.parse(n.dataset.since)) / 1000);
    });
    document.querySelectorAll(".card:is([data-stuck], [data-finished]) .run").forEach((n) => {
      n.title = n.textContent;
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
    document.dispatchEvent(new CustomEvent("team-watch:stream", { detail: events }));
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

  const filterBox = $("#filter");

  function repaint() {
    if (state.model) paintAll();
  }

  function select(key) {
    state.sel = key;
    state.view = "job";
    repaint();
    reveal();
  }

  function clearSelection() {
    state.sel = null;
    state.list = null;
    state.view = "overview";
    repaint();
  }

  function closeFilter() {
    filterBox.value = "";
    filterBox.hidden = true;
    state.filter = "";
  }

  function move(step) {
    const visible = entries(state.model).filter((e) => matchesFilter(e.job));
    if (!visible.length) return;
    const at = visible.findIndex((e) => e.key === state.sel);
    const to = at < 0 ? (step > 0 ? 0 : visible.length - 1) : Math.min(visible.length - 1, Math.max(0, at + step));
    const active = document.activeElement;
    const follow = resting(active) || active.matches(BOARD_CONTROL);
    select(visible[to].key);
    const target = follow && state.anchor && $(state.anchor);
    if (!target) return;
    target.focus();
    reveal();
  }

  function openSelected() {
    const entry = entries(state.model).find((e) => e.key === state.sel);
    if (!entry) return;
    const url = safeUrl(entry.job.pr_url) ?? safeUrl(entry.job.url);
    if (url) window.open(url, "_blank", "noopener,noreferrer");
  }

  function toggleHelp(opener = null) {
    if (state.view === "help") state.view = state.helpFrom;
    else {
      state.helpFrom = state.view;
      state.helpOpener = opener;
      state.view = "help";
    }
    repaint();
  }

  function pressKeysButton() {
    const opening = state.view !== "help";
    toggleHelp("#keys-button");
    if (!opening) return;
    $("#panel").focus();
    reveal();
  }

  function openFilter() {
    if (document.activeElement !== filterBox) state.filterReturn = filterOpener();
    filterBox.hidden = false;
    filterBox.focus();
  }

  function filterOpener() {
    const active = document.activeElement;
    if (active?.classList.contains("foot-button")) return `#${active.id}`;
    return focusToken();
  }

  function leaveFilter() {
    const opener = state.filterReturn;
    const back = opener && ($(opener) ?? (state.anchor && $(state.anchor)));
    (back || $(".board")).focus({ preventScroll: true });
  }

  function readShortcuts() {
    try {
      return localStorage.getItem(STORE_KEY) !== "off";
    } catch (error) {
      state.unsaved = error.message || String(error);
      return true;
    }
  }

  function saveShortcuts(on) {
    try {
      localStorage.setItem(STORE_KEY, on ? "on" : "off");
      state.unsaved = null;
    } catch (error) {
      state.unsaved = error.message || String(error);
    }
  }

  function typing(node) {
    if (node instanceof HTMLInputElement) return !NON_TEXT_INPUT.has(node.type);
    if (node instanceof HTMLTextAreaElement || node instanceof HTMLSelectElement) return true;
    return node instanceof HTMLElement && node.isContentEditable;
  }

  function escape() {
    if (state.sel || state.view !== "overview") return clearSelection();
    if (state.filter) {
      closeFilter();
      repaint();
    }
  }

  function onFilterKey(event) {
    if (event.key === "Escape") {
      event.preventDefault();
      closeFilter();
      leaveFilter();
      repaint();
    } else if (event.key === "Enter") {
      event.preventDefault();
      leaveFilter();
    }
  }

  function onKey(event) {
    if (event.metaKey || event.ctrlKey || event.altKey || !state.model) return;
    if (event.target.closest?.("#chat")) return;
    if (event.target === filterBox) return onFilterKey(event);
    if (typing(event.target)) return;
    const keys = {
      ArrowRight: () => move(1),
      ArrowDown: () => move(1),
      ArrowLeft: () => move(-1),
      ArrowUp: () => move(-1),
      o: () => {
        if (!event.repeat) openSelected();
      },
      "?": toggleHelp,
      Escape: escape,
      "/": openFilter,
    };
    const onAnchor = state.anchor && event.target.matches(state.anchor);
    if (event.key === "Enter" && state.view !== "overview" && (onAnchor || resting(event.target))) {
      event.preventDefault();
      return $("#panel").focus();
    }
    const run = keys[event.key];
    if (!run || (CHARACTER_KEYS.has(event.key) && !state.shortcuts)) return;
    event.preventDefault();
    run();
  }

  function onChange(event) {
    if (event.target.id !== "shortcuts") return;
    state.shortcuts = event.target.checked;
    saveShortcuts(state.shortcuts);
    repaint();
  }

  function onClick(event) {
    if (event.target.closest("#keys-button")) return pressKeysButton();
    if (event.target.closest("#filter-button")) return openFilter();
    const hit = event.target.closest("[data-job], [data-more], [data-list-job], .close");
    if (!hit) return;
    if (hit.dataset.job) select(hit.dataset.job);
    else if (hit.dataset.listJob) select(hit.dataset.listJob);
    else if (hit.dataset.more) {
      state.sel = null;
      state.list = hit.dataset.more;
      state.view = "list";
      repaint();
      reveal();
    } else clearSelection();
  }

  function onFocusIn(event) {
    const control = event.target;
    if (restoringFocus || !control.matches(":focus-visible")) return;
    if (control.matches(`${BOARD_CONTROL}, .foot-button`)) scrollAboveSheet(control);
  }

  document.addEventListener("keydown", onKey);
  document.addEventListener("click", onClick);
  document.addEventListener("change", onChange);
  document.addEventListener("focusin", onFocusIn);
  filterBox.addEventListener("input", () => {
    state.filter = filterBox.value.trim().toLowerCase();
    repaint();
  });

  state.shortcuts = readShortcuts();

  const data = document.getElementById("model-data");
  if (data) startSnapshot(data);
  else startLive();
})();
