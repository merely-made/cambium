// Serves a built example page, opens it in a browser and drives it. Each page's run.mjs says what to
// check there, with the tools that this hands it.
import { spawn } from "node:child_process";
import { createServer } from "node:http";
import { mkdtempSync, existsSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { extname, join } from "node:path";

export async function drive(name, checks) {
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

  const profile = mkdtempSync(join(tmpdir(), "cambium-page-"));
  const flags = ["--headless=new", "--remote-debugging-port=0", `--user-data-dir=${profile}`];
  flags.push("--no-first-run", "--enable-unsafe-webgpu", "--window-size=900,900", ...extra);
  const child = spawn(browser, [...flags, "about:blank"], { stdio: "ignore" });
  const gone = new Promise((done) => child.on("exit", done));
  const portFile = join(profile, "DevToolsActivePort");
  for (let i = 0; i < 200 && !existsSync(portFile); i++) await pause(50);
  if (!existsSync(portFile)) throw new Error("The browser did not start. Does it know all the flags?");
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
  const check = (what, wanted, got) => {
    const passed = JSON.stringify(wanted) === JSON.stringify(got);
    failed += passed ? 0 : 1;
    results.push({ name: what, passed, wanted, got });
    console.log(`${passed ? "ok  " : "FAIL"} ${what}${passed ? "" : `: wanted ${JSON.stringify(wanted)}, got ${JSON.stringify(got)}`}`);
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
      window.where = (role, name) => { const r = at(role, name).getBoundingClientRect();
        return [r.x + r.width / 2, r.y + r.height / 2]; };
      true`);
    const settle = () =>
      evaluate("new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(done, 60))))");
    const mouse = (type, [x, y], button = "left", buttons = 1) =>
      send("Input.dispatchMouseEvent", { type, x, y, button, buttons, clickCount: 1 });
    const click = async (place, button = "left", buttons = 1) => {
      await mouse("mouseMoved", place, "none", 0);
      await mouse("mousePressed", place, button, buttons);
      await mouse("mouseReleased", place, button, 0);
    };
    const key = async (which, code, modifiers = 0, windowsVirtualKeyCode = 0, commands) => {
      const event = { key: which, code, modifiers, windowsVirtualKeyCode };
      await send("Input.dispatchKeyEvent", { type: "rawKeyDown", commands, ...event });
      await send("Input.dispatchKeyEvent", { type: "keyUp", ...event });
    };
    const picture = async (called) => {
      const { data } = await send("Page.captureScreenshot", { format: "png" });
      writeFileSync(join(out, `${called}.png`), Buffer.from(data, "base64"));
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
    const until = async (expression) => {
      for (let i = 0; i < 100 && !(await evaluate(expression)); i++) await pause(50);
    };
    // What the browser makes of the page for a screen reader.
    const computed = async () => {
      const { nodes } = await send("Accessibility.getFullAXTree");
      const tree = nodes
        .filter((node) => !node.ignored && node.role?.value !== "InlineTextBox")
        .map((node) => ({
          role: node.role?.value,
          name: node.name?.value,
          value: node.value?.value,
          ...Object.fromEntries((node.properties ?? []).map((p) => [p.name, p.value.value])),
        }));
      return { nodes, tree, spoken: (role, name) => tree.find((node) => node.role === role && node.name === name) };
    };
    await checks({ check, click, colours, computed, evaluate, key, mouse, pause, picture, printed, query, send, settle, until });
    await picture(name);
    const { tree } = await computed();
    writeFileSync(join(out, `${name}.json`), JSON.stringify({ browser, results, tree }, null, 2));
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
}
