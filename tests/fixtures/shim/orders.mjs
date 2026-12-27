// Runs the OpenCode shim through each order of its events: <engine> orders.mjs <shim> <stops>.
//
// Each read of the messages, each prompt and each answer of rotter stays open until this file ends
// it. At each step, the start of the next stop and each open wait are a choice, and a read or a
// prompt can also fail. One time in each path, a request of rotter can also end together with one
// other wait: the shim then runs the two continuations in turns. A depth-first walk replays the shim
// from the start for each path, so it takes each order of these events for <stops> stops in one
// session.
//
// Rotter must hear that its last request is lost only after its last read or its prompt failed, and
// not while one of them is open. After each path, one more stop runs alone: what rotter then hears
// about the last request must be true. Prints one JSON line: the engine, the number of orders, the
// first broken rule with its path, and each unhandled rejection.
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { pathToFileURL } from "node:url";

const [shim, count] = process.argv.slice(2);
const STOPS = Number(count);

// The real shim, but rotter is one more open answer, and the state that it keeps can be emptied.
const source = readFileSync(shim, "utf8");
const START = "function ask(input) {\n";
if (source.split(START).length !== 2) throw new Error("the shim has no `ask` to replace");
const file = join(dirname(shim), "orders-shim.mjs");
writeFileSync(
  file,
  source.replace(START, "function ask(input) {\n  return globalThis.rotterAnswers(input);\n}\nfunction spawned(input) {\n") +
    "\nexport const forget = () => { inFlight.clear(); undelivered.clear(); latest.clear(); };\n",
);
const { RotterReview, forget } = await import(pathToFileURL(file).href);

const rejections = [];
process.on("unhandledRejection", (error) => rejections.push(String(error)));

// Lets every continuation of the shim that can run now run.
const settle = async () => {
  for (let turn = 0; turn < 12; turn += 1) await Promise.resolve();
};

// One run of the shim along `path`; returns the number of choices at each step.
async function replay(path) {
  forget();
  const widths = [];
  const open = [];
  const broken = [];
  const asked = [];
  const wait = (name, answers) =>
    new Promise((resolve, reject) => open.push({ name, answers, resolve, reject }));
  let running = 0;
  // The last request of rotter and what became of it: "open" until its last read or its prompt
  // fails ("lost") or its prompt ends well ("arrived").
  let request = 0;
  let fate = null;
  globalThis.rotterAnswers = async (input) => {
    running += 1;
    if (running > 1) broken.push("rotter runs twice at once in one session");
    const told = input.undelivered === true;
    asked.push(told);
    if (told && fate !== "lost") broken.push(`rotter hears that a request is lost, but it is ${fate}`);
    const answer = await wait("rotter", ["ask", "silent"]);
    running -= 1;
    if (answer === "silent") return null;
    request += 1;
    fate = "open";
    return `request ${request}`;
  };
  const model = { providerID: "p", modelID: "m" };
  const user = { info: { id: "u1", role: "user", agent: "build", model }, parts: [] };
  const last = {
    info: { id: "a1", role: "assistant", parentID: "u1", time: { completed: 1 }, finish: "stop" },
    parts: [],
  };
  const client = {
    session: {
      get: async () => ({ data: { id: "s" } }),
      messages: async ({ query }) => {
        if (query.limit !== 1) {
          if ((await wait("list", ["ok", "fails"])) === "fails") throw new Error("read failed");
          return { data: [user, last] };
        }
        const mine = request;
        const answer = await wait("read", ["same", "newer", "fails"]);
        if (mine === request && answer !== "same") fate = "lost";
        if (answer === "fails") throw new Error("read failed");
        // "newer": the user started another turn, so the shim must drop the request.
        return { data: [answer === "same" ? last : { info: { ...last.info, id: "a2" } }] };
      },
      promptAsync: async ({ body }) => {
        const mine = Number(body.parts[0].text.split(" ")[1]);
        if (mine !== request) broken.push(`request ${mine} went out after request ${request}`);
        const answer = await wait("prompt", ["ok", "error", "throws"]);
        if (mine === request) fate = answer === "ok" ? "arrived" : "lost";
        if (answer === "throws") throw new Error("prompt failed");
        return answer === "error" ? { error: {} } : {};
      },
    },
  };
  const { event } = await RotterReview({ client, directory: "/w" });
  const handlers = [];
  const stop = () =>
    handlers.push(event({ event: { type: "session.idle", properties: { sessionID: "s" } } }));
  let started = 0;
  let paired = false;
  for (let step = 0; ; step += 1) {
    await settle();
    const single = open.flatMap((entry) => entry.answers.map((answer) => ({ entry, answer })));
    const choices = single.map((one) => [one]);
    for (const one of paired ? [] : single) {
      for (const two of single) {
        if (one.entry !== two.entry && (one.answer === "ask" || two.answer === "ask")) {
          choices.push([one, two]);
        }
      }
    }
    if (started < STOPS) choices.push([]);
    if (choices.length === 0) break;
    widths.push(choices.length);
    const chosen = choices[path[step] ?? 0];
    if (chosen.length === 0) {
      started += 1;
      stop();
    }
    if (chosen.length === 2) paired = true;
    for (const { entry, answer } of chosen) {
      open.splice(open.indexOf(entry), 1);
      entry.resolve(answer);
    }
  }
  await Promise.all(handlers);
  const lost = fate === "lost";
  const before = asked.length;
  stop();
  await settle();
  open.pop()?.resolve("ok");
  await settle();
  if (asked.length !== before + 1) broken.push("the last stop does not reach rotter");
  else if (asked[before] !== lost) {
    broken.push(lost ? "rotter does not hear of a lost request" : "rotter hears of a request that arrived");
  }
  return { widths, broken };
}

let orders = 0;
let failure = null;
for (let path = []; path !== null && failure === null; ) {
  const { widths, broken } = await replay(path);
  orders += 1;
  if (broken.length > 0) failure = { path, broken };
  const full = widths.map((_, step) => path[step] ?? 0);
  let step = full.length - 1;
  while (step >= 0 && full[step] + 1 >= widths[step]) step -= 1;
  path = step < 0 ? null : [...full.slice(0, step), full[step] + 1];
}
await new Promise((resolve) => setTimeout(resolve, 0));
const engine =
  typeof Bun === "undefined" ? `node ${process.versions.node}` : `bun ${Bun.version}`;
process.stdout.write(`${JSON.stringify({ engine, orders, failure, rejections })}\n`);
