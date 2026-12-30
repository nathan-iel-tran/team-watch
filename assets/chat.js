(() => {
  "use strict";

  const TOKEN = document.querySelector('meta[name="team-watch-chat"]')?.content;
  const foot = document.querySelector(".foot");
  const actions = document.querySelector(".foot-actions");
  if (!TOKEN || !foot || !actions) return;

  const RESULT_LIMIT = 2000;
  const SUMMARY_LIMIT = 80;
  const PIN_SLACK = 24;
  const SUMMARY_KEYS = ["command", "file_path", "path", "pattern", "url", "query", "description", "prompt"];

  function el(tag, className, text) {
    const node = document.createElement(tag);
    if (className) node.className = className;
    if (text !== undefined) node.textContent = text;
    return node;
  }

  const button = el("button", "foot-button", "Chat");
  button.type = "button";
  button.id = "chat-button";
  button.setAttribute("aria-controls", "chat");
  button.setAttribute("aria-expanded", "false");

  const pane = el("section", "chat");
  pane.id = "chat";
  pane.hidden = true;
  pane.setAttribute("aria-label", "Chat");

  const bar = el("div", "chat-bar");
  const title = el("h2", "label", "Chat");
  const pickLabel = el("label", "chat-pick");
  const pickName = el("span", "chat-pick-name", "Directory");
  const picker = el("select");
  picker.id = "chat-dir";
  pickLabel.append(pickName, picker);
  const status = el("span", "chat-status");
  status.setAttribute("role", "status");
  const close = el("button", "chat-close", "Close");
  close.type = "button";
  bar.append(title, pickLabel, status, close);

  const log = el("div", "chat-log");
  log.id = "chat-log";
  log.setAttribute("role", "log");
  log.tabIndex = 0;
  log.setAttribute("aria-label", "Chat log");

  const form = el("form", "chat-form");
  const prompt = el("textarea");
  prompt.id = "chat-prompt";
  prompt.rows = 2;
  prompt.placeholder = "Message Claude";
  prompt.setAttribute("aria-label", "Message Claude");
  const send = el("button", "chat-send", "Send");
  send.type = "submit";
  const stop = el("button", "chat-stop", "Stop");
  stop.type = "button";
  const buttons = el("div", "chat-buttons");
  buttons.append(send, stop);
  form.append(prompt, buttons);

  pane.append(bar, log, form);
  foot.before(pane);
  actions.append(button);

  const state = {
    open: false,
    dirsLoaded: false,
    session: null,
    turn: null,
    sending: false,
    lastSeq: 0,
    stopping: false,
    mine: new Set(),
    held: [],
    sessions: new Map(),
    exits: new Set(),
    tools: new Map(),
  };

  const atBottom = () => log.scrollHeight - log.scrollTop - log.clientHeight <= PIN_SLACK;
  const toBottom = () => {
    log.scrollTop = log.scrollHeight;
  };

  function add(node) {
    const follow = atBottom();
    log.append(node);
    if (follow) toBottom();
    return node;
  }

  function line(kind, text) {
    return add(el("p", `chat-line ${kind}`, text));
  }

  function running() {
    return state.sending || state.turn !== null;
  }

  function paint() {
    const busy = running();
    send.disabled = busy;
    stop.disabled = !busy || state.turn === null || !state.session || state.stopping;
    picker.disabled = busy;
    status.textContent = state.stopping ? "stopping" : busy ? "turn running" : "";
    status.dataset.busy = String(busy);
  }

  function clip(text) {
    const flat = text.replace(/\s+/g, " ").trim();
    return flat.length > SUMMARY_LIMIT ? `${flat.slice(0, SUMMARY_LIMIT - 1)}…` : flat;
  }

  function textOf(content) {
    if (typeof content === "string") return content;
    if (Array.isArray(content)) return content.map((part) => part?.text ?? textOf(part)).join("\n");
    return content == null ? "" : JSON.stringify(content, null, 2);
  }

  function summaryOf(input) {
    if (input == null) return "";
    const values = typeof input === "object" ? [...SUMMARY_KEYS.map((key) => input[key]), ...Object.values(input)] : [input];
    return clip(String(values.find((value) => typeof value === "string") ?? JSON.stringify(input)));
  }

  function normalise(data) {
    let event;
    try {
      event = JSON.parse(data);
    } catch (error) {
      return { kind: "unreadable", turn: null, text: `A chat event could not be read: ${error.message}` };
    }
    const turn = event.turn;
    switch (event.type) {
      case "text":
        return { kind: "text", turn, text: event.text };
      case "tool_use":
        return {
          kind: "tool_use",
          turn,
          id: event.id,
          name: event.name,
          detail: event.input == null ? "" : JSON.stringify(event.input, null, 2),
          sum: summaryOf(event.input),
        };
      case "tool_result": {
        const text = textOf(event.content);
        return {
          kind: "tool_result",
          turn,
          id: event.id,
          text,
          first: clip(text.split("\n").find((row) => row.trim()) ?? "(empty)"),
          failed: event.is_error === true,
        };
      }
      case "result":
        return { kind: "result", turn, failed: event.is_error === true, text: event.text || "The turn failed." };
      case "error":
        return { kind: "error", turn, text: event.message };
      case "exit":
        return {
          kind: "exit",
          turn,
          how: event.signal ? `killed by signal ${event.signal}` : `exit ${event.code ?? "?"}`,
          stderr: event.stderr || "",
        };
      case "session":
        return { kind: "session", turn, sessionId: event.session_id };
      default:
        return { kind: "unknown", turn, text: `Unrecognised chat event: ${String(event.type)}` };
    }
  }

  function tool(head, body, className) {
    const details = el("details", `chat-tool ${className}`);
    const label = el("summary");
    label.append(...head);
    details.append(label, body);
    return add(details);
  }

  function showToolUse(event) {
    state.tools.set(event.id, event.name);
    tool(
      [el("span", "chat-tool-name", event.name), el("span", "chat-tool-sum", event.sum)],
      el("pre", "chat-pre", event.detail),
      "use",
    );
  }

  function showToolResult(event) {
    const full = event.text;
    const cut = full.length > RESULT_LIMIT;
    const body = el("div", "chat-result");
    body.append(el("pre", "chat-pre", cut ? full.slice(0, RESULT_LIMIT) : full));
    if (cut) body.append(el("p", "chat-cut", `cut at ${RESULT_LIMIT} of ${full.length} characters`));
    const name = state.tools.get(event.id) ?? "tool";
    tool(
      [
        el("span", "chat-tool-name", event.failed ? `${name} failed` : `${name} result`),
        el("span", "chat-tool-sum", event.first),
      ],
      body,
      event.failed ? "result bad" : "result",
    );
  }

  function showExit(event) {
    const wrap = el("div", "chat-line exit");
    wrap.append(el("p", "", `Turn ${event.turn} ended: ${event.how}`));
    if (event.stderr) wrap.append(el("pre", "chat-pre", event.stderr));
    add(wrap);
  }

  function endTurn() {
    state.mine.delete(state.turn);
    state.tools.clear();
    state.turn = null;
    state.stopping = false;
    paint();
  }

  function note(event) {
    if (event.kind === "session") {
      if (state.sending) state.sessions.set(event.turn, event.sessionId);
      if (event.turn === state.turn) state.session = event.sessionId;
    } else if (event.kind === "exit") {
      if (state.sending) state.exits.add(event.turn);
      if (event.turn === state.turn) endTurn();
    }
    paint();
  }

  function show(event) {
    switch (event.kind) {
      case "text":
        return line("claude", event.text);
      case "tool_use":
        return showToolUse(event);
      case "tool_result":
        return showToolResult(event);
      case "result":
        return event.failed ? line("error", event.text) : undefined;
      case "exit":
        return showExit(event);
      case "session":
        return undefined;
      default:
        return line("error", event.text);
    }
  }

  function onChat(message) {
    const seq = Number(message.lastEventId);
    if (Number.isFinite(seq) && seq > 0) {
      if (seq <= state.lastSeq) return;
      state.lastSeq = seq;
    }
    const event = normalise(message.data);
    if (event.kind === "unreadable") return void show(event);
    const own = state.mine.has(event.turn);
    note(event);
    if (own) show(event);
    else if (state.sending) state.held.push(event);
  }

  document.addEventListener("team-watch:stream", (message) => {
    message.detail.addEventListener("chat", onChat);
  });

  async function request(path, init) {
    const reply = await fetch(path, {
      cache: "no-store",
      ...init,
      headers: { "X-Team-Watch-Token": TOKEN, ...(init?.body ? { "Content-Type": "application/json" } : {}) },
    });
    const text = await reply.text();
    if (reply.status === 403) {
      throw new Error(`403 ${text.trim()} (the token is new on every start of team-watch: reload this page if it restarted)`);
    }
    if (!reply.ok) throw new Error(`${reply.status} ${text.trim() || reply.statusText}`);
    return text;
  }

  async function loadDirs() {
    try {
      const listing = JSON.parse(await request("/chat/dirs"));
      const first = el("option", "", "Pick a directory");
      first.value = "";
      const root = el("option", "", `${listing.root} (root)`);
      root.value = listing.root;
      const rest = listing.dirs.map((name) => {
        const option = el("option", "", name);
        option.value = `${listing.root}/${name}`;
        return option;
      });
      picker.replaceChildren(first, root, ...rest);
      state.dirsLoaded = true;
      if (listing.truncated) line("note", "The directory list was cut off at 500 names.");
    } catch (error) {
      line("error", `Could not list directories: ${error.message}`);
    }
    paint();
  }

  function setOpen(open) {
    state.open = open;
    pane.hidden = !open;
    button.setAttribute("aria-expanded", String(open));
    if (!open) return button.focus();
    if (!state.dirsLoaded) loadDirs();
    toBottom();
    pane.scrollIntoView({ block: "nearest" });
    prompt.focus({ preventScroll: true });
  }

  function adopt(turn) {
    state.sending = false;
    state.turn = turn;
    state.mine.add(turn);
    const session = state.sessions.get(turn);
    if (session) state.session = session;
    const exited = state.exits.has(turn);
    const own = state.held.filter((event) => event.turn === turn);
    forget();
    own.forEach(show);
    if (exited) endTurn();
    else paint();
  }

  function forget() {
    state.held = [];
    state.sessions.clear();
    state.exits.clear();
  }

  async function submit() {
    const text = prompt.value;
    if (running() || !text.trim()) return;
    if (!picker.value) return void line("note", "Pick a directory first.");
    state.sending = true;
    paint();
    line("you", text);
    prompt.value = "";
    toBottom();
    const body = { path: picker.value, prompt: text };
    if (state.session) body.session_id = state.session;
    try {
      const answer = JSON.parse(await request("/chat", { method: "POST", body: JSON.stringify(body) }));
      adopt(answer.turn);
    } catch (error) {
      state.sending = false;
      forget();
      line("error", `Not sent: ${error.message}`);
      if (!prompt.value) prompt.value = text;
      paint();
    }
  }

  async function stopTurn() {
    if (!state.session || state.turn === null || state.stopping) return;
    state.stopping = true;
    paint();
    try {
      await request("/chat/stop", { method: "POST", body: JSON.stringify({ session_id: state.session }) });
    } catch (error) {
      state.stopping = false;
      line("error", `Could not stop: ${error.message}`);
      paint();
    }
  }

  button.addEventListener("click", () => setOpen(!state.open));
  close.addEventListener("click", () => setOpen(false));
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    submit();
  });
  stop.addEventListener("click", stopTurn);
  picker.addEventListener("change", () => {
    if (state.session) line("note", "New directory, new session.");
    state.session = null;
    paint();
  });
  prompt.addEventListener("keydown", (event) => {
    if (event.key === "Enter" && !event.shiftKey && !event.isComposing) {
      event.preventDefault();
      submit();
    }
  });
  pane.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && event.target !== picker) setOpen(false);
  });

  paint();
})();
