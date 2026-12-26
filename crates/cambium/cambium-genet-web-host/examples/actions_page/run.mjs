import { spawn } from "node:child_process";
import { createServer } from "node:http";
import { mkdtempSync, existsSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { extname, join } from "node:path";
import { checkDialogs } from "./dialogs.mjs";
import { checkFields } from "./fields.mjs";
import { checkLeaving } from "./leaving.mjs";
import { checkLooks } from "./looks.mjs";
import { checkPreferences } from "./preferences.mjs";
import { checkPressing } from "./pressing.mjs";
import { checkSaying } from "./saying.mjs";

const [dir, browser, out, ...extra] = process.argv.slice(2);
if (!dir || !browser || !out) {
  console.error("usage: node run.mjs <built page folder> <browser> <output folder> [?portable | ?webgl] [browser flags]");
  process.exit(2);
}
const query = extra[0]?.startsWith("?") ? extra.shift() : "";
const pause = (ms) => new Promise((done) => setTimeout(done, ms));
const types = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm" };
const server = createServer((request, response) => {
  const { pathname } = new URL(request.url, "http://localhost");
  const path = join(dir, pathname === "/" ? "index.html" : pathname.slice(1));
  if (!existsSync(path)) return response.writeHead(404).end();
  response.writeHead(200, { "content-type": types[extname(path)] ?? "text/plain" });
  response.end(readFileSync(path));
});
await new Promise((ready) => server.listen(0, "127.0.0.1", ready));
const url = `http://127.0.0.1:${server.address().port}/${query}`;

const profile = mkdtempSync(join(tmpdir(), "cambium-actions-"));
const flags = ["--headless=new", "--remote-debugging-port=0", `--user-data-dir=${profile}`];
flags.push("--no-first-run", "--enable-unsafe-webgpu", "--window-size=900,900", ...extra);
const child = spawn(browser, [...flags, "about:blank"], { stdio: "ignore" });
const gone = new Promise((done) => child.on("exit", done));
const portFile = join(profile, "DevToolsActivePort");
for (let i = 0; i < 200 && !existsSync(portFile); i++) await pause(50);
await pause(100);
const [port, path] = readFileSync(portFile, "utf8").trim().split("\n");
const socket = new WebSocket(`ws://127.0.0.1:${port}${path.trim()}`);
await new Promise((open) => socket.addEventListener("open", open));

let next = 0;
const waiting = new Map();
const printed = [];
socket.addEventListener("message", ({ data }) => {
  const message = JSON.parse(data);
  if (message.id) {
    const { resolve, reject } = waiting.get(message.id);
    waiting.delete(message.id);
    return message.error ? reject(new Error(message.error.message)) : resolve(message.result);
  }
  const { method, params } = message;
  if (method === "Runtime.consoleAPICalled") {
    printed.push(params.args.map((arg) => arg.value ?? arg.description).join(" "));
  }
  if (method === "Runtime.exceptionThrown") {
    printed.push(params.exceptionDetails.exception?.description ?? params.exceptionDetails.text);
  }
});
let sessionId;
const send = (method, params = {}) =>
  new Promise((resolve, reject) => {
    const id = ++next;
    waiting.set(id, { resolve, reject });
    socket.send(JSON.stringify({ id, method, params, sessionId }));
  });

const results = [];
let failed = 0;
const check = (name, wanted, got) => {
  const passed = JSON.stringify(wanted) === JSON.stringify(got);
  failed += passed ? 0 : 1;
  results.push({ name, passed, wanted, got });
  console.log(`${passed ? "ok  " : "FAIL"} ${name}${passed ? "" : `: wanted ${JSON.stringify(wanted)}, got ${JSON.stringify(got)}`}`);
};

try {
  const { targetId } = await send("Target.createTarget", { url: "about:blank" });
  ({ sessionId } = await send("Target.attachToTarget", { targetId, flatten: true }));
  await send("Runtime.enable");
  await send("Page.enable");
  await send("Page.navigate", { url });
  const evaluate = async (expression) => {
    const { result, exceptionDetails } = await send("Runtime.evaluate", {
      expression,
      awaitPromise: true,
      returnByValue: true,
    });
    if (exceptionDetails) throw new Error(exceptionDetails.exception?.description);
    return result.value;
  };
  let mounted;
  for (let i = 0; i < 600 && !mounted; i++) {
    await pause(100);
    mounted = await evaluate("document.body?.dataset.mounted");
  }
  if (mounted !== "yes") {
    throw new Error(`not mounted: ${await evaluate("document.body?.dataset.error")}`);
  }
  await evaluate(`
    window.at = (role, name) => [...document.querySelectorAll('[data-cambium-mirror] [role]')]
      .find((node) => node.getAttribute('role') === role
        && (name === undefined || (node.getAttribute('aria-label') ?? node.textContent) === name));
    window.said = () => at('status').getAttribute('aria-label') ?? at('status').textContent;
    window.where = (role, name) => { const r = at(role, name).getBoundingClientRect();
      return [r.x + r.width / 2, r.y + r.height / 2]; };
    true`);
  for (let i = 0; i < 100 && !(await evaluate("!!at('slider', 'Gain')")); i++) await pause(50);
  const settle = () =>
    evaluate("new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(done, 60))))");
  let seen = 0;
  const heard = async () => {
    await settle();
    const lines = (await evaluate("said()")).split("; ").filter(Boolean);
    const fresh = lines.filter((line) => parseInt(line) > seen);
    seen = Math.max(seen, ...lines.map((line) => parseInt(line)));
    return fresh.map((line) => line.replace(/^\d+ /, "")).join("; ");
  };
  const mouse = (type, [x, y], button = "left", buttons = 1) =>
    send("Input.dispatchMouseEvent", { type, x, y, button, buttons, clickCount: 1 });
  const click = async (place, button = "left", buttons = 1) => {
    await mouse("mouseMoved", place, "none", 0);
    await mouse("mousePressed", place, button, buttons);
    await mouse("mouseReleased", place, button, 0);
  };
  const key = async (name, code, modifiers = 0, windowsVirtualKeyCode = 0, commands) => {
    const event = { key: name, code, modifiers, windowsVirtualKeyCode };
    await send("Input.dispatchKeyEvent", { type: "rawKeyDown", commands, ...event });
    await send("Input.dispatchKeyEvent", { type: "keyUp", ...event });
  };
  const picture = async (name) => {
    const { data } = await send("Page.captureScreenshot", { format: "png" });
    writeFileSync(join(out, `${name}.png`), Buffer.from(data, "base64"));
  };
  const colours = async (places) => {
    const { data } = await send("Page.captureScreenshot", { format: "png" });
    return evaluate(`(async () => {
      const picture = await createImageBitmap(await (await fetch("data:image/png;base64,${data}")).blob());
      const context = new OffscreenCanvas(picture.width, picture.height).getContext("2d");
      context.drawImage(picture, 0, 0);
      return ${JSON.stringify(places)}.map(([x, y]) => [...context.getImageData(x, y, 1, 1).data]);
    })()`);
  };
  const last = (text) => text.split("; ").at(-1);
  const menu = "new MouseEvent('contextmenu', { bubbles: true, cancelable: true })";

  await evaluate("at('button', 'Save').click()");
  check("a reader's click reaches the click handler", "save clicked", last(await heard()));
  await evaluate("at('button', 'Details').click()");
  check("a click on a disclosure reaches its click handler", "details clicked", last(await heard()));
  check("and it says it is open", "true", await evaluate("at('button', 'Details').getAttribute('aria-expanded')"));
  await evaluate("at('treeitem', 'Branch').click()");
  check("a press opens a branch that takes no click", "branch open", last(await heard()));
  await evaluate("at('treeitem', 'Branch').click()");
  check("and closes it again", "branch closed", last(await heard()));
  await evaluate("at('button', 'Locked').click()");
  check("a disabled control does nothing", "", await heard());
  check("an inert control is not there", false, await evaluate("!!at('button', 'Behind')"));

  await evaluate("at('spinbutton', 'Copies').focus()");
  await key("ArrowUp", "ArrowUp", 0, 38);
  check("a step arrives as an arrow key", "copies 1 by key", last(await heard()));

  await evaluate("at('slider', 'Gain').focus()");
  await key("End", "End", 0, 35);
  check("a key reaches the focused leaf", "gain Commit 1.00", last(await heard()));
  const [x, y] = await evaluate("where('slider', 'Gain')");
  await mouse("mouseMoved", [x, y], "none", 0);
  await mouse("mousePressed", [x, y]);
  await mouse("mouseMoved", [x, y + 40]);
  check("a drag previews", "gain Update 0.75", last(await heard()));
  await mouse("mouseMoved", [x, y + 80]);
  await mouse("mouseReleased", [x, y + 80], "left", 0);
  check("and commits on release", "gain Commit 0.50", last(await heard()));
  check("its value is published", "0.5", (await evaluate("at('slider', 'Gain').getAttribute('aria-valuenow')"))?.slice(0, 3));

  const prevented = await evaluate(`!at('group', 'File').dispatchEvent(${menu})`);
  check("a reader's menu opens at the middle", "menu at 100,12", last(await heard()));
  check("and keeps the browser's menu shut", true, prevented);
  check("a menu nothing offers is left to the browser", true, await evaluate(`at('button', 'Save').dispatchEvent(${menu})`));
  const file = await evaluate("where('group', 'File')");
  await evaluate(`window.menus = []; document.addEventListener('contextmenu', (e) => menus.push(e.defaultPrevented)); true`);
  await heard();
  await click([file[0] - 90, file[1]], "right", 2);
  check("a right click opens one at the pointer", "menu at 10,12", await heard());
  check("and takes the browser's", [true], await evaluate("menus"));
  await evaluate("at('group', 'File').focus()");
  await key("F10", "F10", 8, 121);
  check("Shift+F10 opens one on the focused element", "menu at 100,12", last(await heard()));

  const notes = await evaluate("at('textbox', 'Notes').value");
  check("a field of several lines is mirrored whole", [true, true], [notes.startsWith("Cafe\u0301"), notes.endsWith("\n\nThe end")]);
  await checkFields({ check, click, evaluate, key, picture, send, settle });
  await checkPressing({ check, evaluate, heard, mouse, send });
  await checkSaying({ check, click, evaluate, key, settle });
  await checkDialogs({ check, click, evaluate, heard, key, mouse, pause, picture, settle });
  await checkLeaving({ check, click, colours, evaluate, key, settle });
  await checkLooks({ check, click, colours, evaluate, printed, settle, webgl: query === "?webgl" });
  await checkPreferences({ check, evaluate, send, settle });

  const { nodes } = await send("Accessibility.getFullAXTree");
  const tree = nodes
    .filter((node) => !node.ignored && node.role?.value !== "InlineTextBox")
    .map((node) => ({
      role: node.role?.value,
      name: node.name?.value,
      value: node.value?.value,
      ...Object.fromEntries((node.properties ?? []).map((p) => [p.name, p.value.value])),
    }));
  const spoken = (role, name) => tree.find((node) => node.role === role && node.name === name);
  check("the browser computes the slider", true, !!spoken("slider", "Gain"));
  check("the browser computes the spin button", 1, Number(spoken("spinbutton", "Copies")?.value));
  check("the browser computes the select box", "Medium", spoken("combobox", "Size")?.value);
  check("the browser reads the words of a plain box", true, !!spoken("StaticText", "Nothing is lost"));
  check("the browser computes a read-only field", true, spoken("textbox", "Code")?.readonly);
  const page = await evaluate(`document.documentElement.outerHTML
    + [...document.querySelectorAll('input, textarea')].map((field) => field.value)`);
  check("the password itself is nowhere on the page", false, /correct|horse/.test(page + JSON.stringify(nodes)));
  await picture("actions-page");
  writeFileSync(join(out, "actions-page.json"), JSON.stringify({ browser, results, tree }, null, 2));
} catch (error) {
  failed += 1;
  console.error(String(error));
} finally {
  if (printed.length) console.log(printed.slice(-20).join("\n"));
  sessionId = undefined;
  send("Browser.close").catch(() => {});
  await Promise.race([gone, pause(5000)]);
  child.kill();
  server.close();
  await Promise.race([gone, pause(5000)]);
  try {
    rmSync(profile, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  } catch (error) {
    console.error(`the browser's profile is still there: ${error.message}`);
  }
}
console.log(`${results.length - results.filter((r) => !r.passed).length} of ${results.length} passed`);
process.exit(failed ? 1 : 0);
