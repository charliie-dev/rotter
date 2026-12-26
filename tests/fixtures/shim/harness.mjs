// Runs one rendered rotter shim against a stub host API: <engine> harness.mjs <host> <shim>
// <scenario> <cwd>, with Node or Bun as the engine. The shim's exe is a stub rotter (stub.cjs)
// that reads its behaviour from `mode` next to it. Prints one JSON line: the host engine, each
// stop's answer, how many signals the shim sent, and any uncaught exception or unhandled
// rejection, which must never fire; then exits, so a process the shim left behind is not waited
// for.
import { pathToFileURL } from "node:url";

const [host, shim, scenario, cwd] = process.argv.slice(2);
const fired = [];
process.on("uncaughtException", (error) => fired.push(`uncaughtException: ${error}`));
process.on("unhandledRejection", (error) => fired.push(`unhandledRejection: ${error}`));

// Every signal is counted: one sent to a group with no member left could reach a reused id.
let kills = 0;
const signal = process.kill.bind(process);
process.kill = (pid, name) => {
  kills += 1;
  return signal(pid, name);
};

// None of these may reach rotter: the shim passes only PATH and LANG.
process.env.LD_PRELOAD = "/nonexistent/preload.so";
process.env.DYLD_INSERT_LIBRARIES = "/nonexistent/insert.dylib";
process.env.DEVELOPER_DIR = "/nonexistent/developer";
process.env.HOME = "/nonexistent/home";
process.env.ROTTER_STATE_DIR = "/nonexistent/state";
process.env.GIT_DIR = "/nonexistent/git";

const module = await import(pathToFileURL(shim).href);
let handler = null;

// OpenCode: what the stub client was asked to prompt, every session.idle, the `limit` of every
// message listing, and every event promise (OpenCode does not await them; the harness waits only
// to know when a chain ends).
const prompts = [];
let idles = 0;
const limits = [];
let release = () => {};
const events = [];
const emit = (event) => {
  if (event.type === "session.idle") idles += 1;
  const promise = handler({ event: { id: `e${events.length}`, ...event } });
  events.push(promise);
  return promise;
};
const idle = (sessionID) => ({ type: "session.idle", properties: { sessionID } });

if (host === "pi") {
  module.default({
    on(name, fn) {
      if (name === "agent_before_settle") handler = fn;
    },
  });
} else if (host === "letta") {
  const off = module.default({
    capabilities: { events: { turns: true } },
    events: {
      on(name, fn) {
        if (name === "turn_end") handler = fn;
        return () => {};
      },
    },
  });
  if (typeof off !== "function") fired.push("activate returned no disposer");
} else {
  // OpenCode calls every export as a plugin and rejects a module with any other export.
  const plugins = Object.values(module);
  if (plugins.length !== 1 || typeof plugins[0] !== "function") fired.push("not one plugin");
  let listings = 0;
  const released = new Promise((resolve) => {
    release = resolve;
  });
  const client = {
    session: {
      async get({ path }) {
        if (scenario === "throwing") throw new Error("host API failure");
        return { data: path.id === "child" ? { id: path.id, parentID: "parent" } : { id: path.id } };
      },
      // Like OpenCode, a `limit` returns only the newest messages, oldest first.
      async messages({ query } = {}) {
        const call = limits.push(query?.limit ?? null);
        const listed = await this.history();
        const limit = query?.limit;
        // In "overlap", the last read of the first stop answers only after the second stop, whose own
        // last read fails.
        if (scenario === "overlap" && call === 2) await released;
        if (scenario === "overlap" && call === 4) throw new Error("host API failure");
        return { data: limit ? listed.data.slice(-limit) : listed.data };
      },
      // In "laterturn" and "laterthrowing", the user starts and cancels another turn while rotter
      // runs: the second listing (after rotter answered) ends with that cancelled turn, or fails.
      async history() {
        listings += 1;
        if (scenario === "messagesthrowing") throw new Error("host API failure");
        const done = { created: 1, completed: 2 };
        const ended = { id: "a1", role: "assistant", parentID: "u1", time: done, finish: "stop" };
        // The turn ran as the read-only plan agent with the "high" reasoning variant: the re-prompt
        // must keep the agent, the model and the variant.
        const variant =
          scenario === "novariant" ? undefined : scenario === "badvariant" ? 7 : "high";
        const model = { providerID: "p", modelID: "m", ...(variant === undefined ? {} : { variant }) };
        const asked = { agent: "plan", model };
        const first =
          {
            noagent: { model },
            nomodel: { agent: "plan" },
            nomodelid: { agent: "plan", model: { providerID: "p" } },
          }[scenario] ?? asked;
        if (listings > 1 && scenario === "laterthrowing") throw new Error("host API failure");
        if (listings === 2 && scenario === "undelivered-read") throw new Error("host API failure");
        if (listings > 1 && scenario === "laterturn") {
          const aborted = { name: "MessageAbortedError", data: { message: "Aborted" } };
          return {
            data: [
              { info: { id: "u1", role: "user", time: { created: 0 }, ...asked }, parts: [] },
              { info: ended, parts: [] },
              { info: { id: "u2", role: "user", time: { created: 3 }, ...asked }, parts: [] },
              { info: { ...ended, id: "a2", parentID: "u2", error: aborted }, parts: [] },
            ],
          };
        }
        const last = {
          cancelled: {
            ...ended,
            error: { name: "MessageAbortedError", data: { message: "Aborted" } },
          },
          errored: { ...ended, error: { name: "APIError", data: { message: "x" } } },
          running: { role: "assistant", time: { created: 1 } },
          usertail: { role: "user", time: { created: 1 } },
          subtask: { ...ended, finish: "tool-calls" },
          unknownfinish: { ...ended, finish: "unknown" },
          nofinish: { id: "a1", role: "assistant", parentID: "u1", time: done },
          // A message without an id cannot be checked again after rotter answers.
          noid: { role: "assistant", parentID: "u1", time: done, finish: "stop" },
          otherparent: { ...ended, parentID: "u0" },
        }[scenario] ?? ended;
        const tool = (metadata, state) => ({ type: "tool", tool: "bash", metadata, state });
        const parts = {
          toolcall: [tool(undefined, { status: "completed" })],
          providertool: [tool({ providerExecuted: true }, { status: "completed" })],
          orphantool: [tool(undefined, { status: "error", metadata: { interrupted: true } })],
        }[scenario] ?? [];
        const user = { info: { id: "u1", role: "user", time: { created: 0 }, ...first }, parts: [] };
        // A turn of 60 steps: its user message is older than the newest 50 messages.
        const steps =
          scenario === "long"
            ? Array.from({ length: 59 }, (_, step) => ({
                info: { ...ended, id: `s${step}`, finish: "tool-calls" },
                parts: [],
              }))
            : [];
        return { data: scenario === "nomessages" ? [] : [user, ...steps, { info: last, parts }] };
      },
      async promptAsync({ path, body }) {
        const [part, ...extra] = body.parts;
        const variantKept = scenario === "novariant" ? !("variant" in body) : body.variant === "high";
        const same =
          body.agent === "plan" &&
          body.model?.providerID === "p" &&
          body.model?.modelID === "m" &&
          variantKept;
        const plain = same && part.type === "text" && extra.length === 0;
        prompts.push({ session: path.id, answer: plain ? part.text : { bad: body } });
        if (scenario === "rejecting") throw new Error("prompt failed");
        if (prompts.length === 1 && scenario === "undelivered-throw") throw new Error("failed");
        if (prompts.length === 1 && scenario === "undelivered-error") return { error: {} };
        if (scenario === "chain") {
          // The injected prompt is a new user message; its turn ends with the next idle, both
          // before this call has even returned.
          const info = { role: "user", sessionID: path.id };
          void emit({ type: "message.updated", properties: { info } });
          await emit(idle(path.id));
        }
        if (scenario === "latefailure" && prompts.length === 1) {
          // The turn of this request ends and gets the next request, and only then this call fails.
          await emit(idle(path.id));
          throw new Error("late failure");
        }
        return { data: true };
      },
    },
  };
  const hooks = await plugins[0]({ client, directory: cwd, worktree: cwd, project: {} });
  handler = hooks.event;
}
if (typeof handler !== "function") fired.push("no handler registered");

async function stop(session, { outcome, throwing } = {}) {
  if (host === "pi") {
    const earlier = { type: "custom", customType: "other" };
    const ctx = throwing
      ? {
          cwd,
          get sessionManager() {
            throw new Error("host API failure");
          },
        }
      : { cwd, sessionManager: { getSessionId: () => session } };
    const result = await handler(
      { type: "agent_before_settle", outcome: outcome ?? "completed", entries: [earlier], continue: false },
      ctx,
    );
    if (result === undefined) return null;
    const [kept, added, ...extra] = result.entries;
    if (result.continue !== true || kept !== earlier || extra.length > 0) return { bad: result };
    if (added.type !== "custom_message" || added.display !== true) return { bad: result };
    return added.content;
  }
  if (host === "letta") {
    const result = await handler(
      { agentId: "a", conversationId: session, stopReason: outcome ?? "end_turn" },
      throwing ? null : { cwd, sessionId: "fallback" },
    );
    if (result === undefined) return null;
    return typeof result.continue === "string" ? result.continue : { bad: result };
  }
  const before = prompts.length;
  const id = outcome ?? session;
  const result = await emit(idle(id));
  if (result !== undefined) return { bad: result };
  // Only a prompt to the session that went idle answers it.
  const mine = prompts.slice(before).filter((prompt) => prompt.session === id);
  return mine.length > 0 ? mine[mine.length - 1].answer : null;
}

// Starts the clock before the stop: Pi's and Letta's handlers spawn rotter and set the shim's
// timer synchronously, before an already-made promise could be timed.
const timed = async (run) => {
  const start = performance.now();
  const answer = await run();
  return { answer, ms: Math.round(performance.now() - start) };
};

const answers = [];
switch (scenario) {
  case "loop": {
    // Four stops in one session; with the capped stub the third is rotter's silent one.
    for (let turn = 0; turn < 4; turn += 1) answers.push(await timed(() => stop("s")));
    // One run at a time: a second stop while the first runs asks nothing.
    const [first, second] = await Promise.all([timed(() => stop("t")), timed(() => stop("t"))]);
    answers.push(first, second);
    break;
  }
  case "twosessions": {
    // Stops of two sessions at once: each runs rotter.
    answers.push(...(await Promise.all([timed(() => stop("a")), timed(() => stop("b"))])));
    break;
  }
  case "chain": {
    // OpenCode: one idle, then whatever the injected prompts cause, until nothing is pending.
    const start = Date.now();
    await emit(idle("s"));
    for (let seen = 0; seen < events.length; ) {
      seen = events.length;
      await Promise.allSettled(events);
    }
    for (const { answer } of prompts) answers.push({ answer, ms: Date.now() - start });
    break;
  }
  case "undelivered-read":
  case "undelivered-throw":
  case "undelivered-error":
  case "latefailure": {
    // OpenCode: the first request does not arrive, the second one does.
    for (let turn = 0; turn < 3; turn += 1) answers.push(await timed(() => stop("s")));
    break;
  }
  case "overlap": {
    const first = timed(() => stop("s"));
    while (limits.length < 2) await new Promise((resolve) => setTimeout(resolve, 5));
    const second = await timed(() => stop("s"));
    release();
    answers.push(await first, second, await timed(() => stop("s")));
    break;
  }
  case "skipped":
    answers.push(
      await timed(() => stop("s", { outcome: { pi: "aborted", letta: "max_steps", opencode: "child" }[host] })),
    );
    break;
  case "throwing":
    answers.push(await timed(() => stop("s", { throwing: true })));
    break;
  default:
    answers.push(await timed(() => stop("s")));
}

// Keep the loop alive a while so late callbacks (kills, closes, timers) still run.
setTimeout(() => {
  const engine = typeof Bun === "undefined" ? `node ${process.versions.node}` : `bun ${Bun.version}`;
  const report = JSON.stringify({ engine, answers, idles, limits, kills, fired });
  process.stdout.write(`${report}\n`, () => process.exit(0));
}, 1200);
