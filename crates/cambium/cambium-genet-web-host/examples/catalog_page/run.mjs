// The component catalog, used with the keyboard alone and read back as the browser computes it.
// AXE is the path of axe-core's axe.min.js. Without it the browser's rules aren't asked for.
import { readFileSync } from "node:fs";
import { drive } from "../browser.mjs";

const codes = { Enter: 13, Delete: 46, Tab: 9, ArrowDown: 40, ArrowRight: 39, ArrowLeft: 37 };

await drive("catalog-page", async ({ check, colours, computed, evaluate, key, send, settle, until }) => {
  await until("!!at('button', 'Node details')");
  const press = async (which) => (await key(which, which, 0, codes[which]), settle());
  const focus = async (role, name) => (await evaluate(`at('${role}', '${name}').focus()`), settle());
  const holds = () =>
    evaluate("(() => { const now = document.activeElement; return now.getAttribute('aria-label') ?? now.textContent; })()");
  const says = async (role, name, what) => (await computed()).spoken(role, name)?.[what];
  const write = async (text) => {
    await key("a", "KeyA", 2, 65, ["selectAll"]);
    await send("Input.insertText", { text });
    await settle();
  };

  await focus("button", "Node details");
  check("a closed disclosure says so", false, await says("button", "Node details", "expanded"));
  await press("Enter");
  check("Enter opens it", true, await says("button", "Node details", "expanded"));
  await press("Enter");
  check("and closes it", false, await says("button", "Node details", "expanded"));

  await focus("combobox", "Rendering mode");
  check("a select box says what is chosen", "Balanced", await says("combobox", "Rendering mode", "value"));
  await press("Enter");
  check("Enter opens its list", true, await says("combobox", "Rendering mode", "expanded"));
  check("with the options in it", true, await says("option", "Detailed", "selected") !== undefined);
  await press("ArrowDown");
  await press("Enter");
  check("an arrow key and Enter pick another", "Detailed", await says("combobox", "Rendering mode", "value"));
  check("and close the list", false, await says("combobox", "Rendering mode", "expanded"));

  await focus("textbox", "Single line");
  await write("graphshell");
  check("text reaches a field", "graphshell", await says("textbox", "Single line", "value"));
  check("a field with a mistake says so", "true", await says("textbox", "Email", "invalid"));

  await focus("slider", "Zoom");
  const zoom = Number(await says("slider", "Zoom", "value"));
  await press("ArrowRight");
  check("an arrow key steps a slider", true, Number(await says("slider", "Zoom", "value")) > zoom);

  await focus("button", "Rename the note");
  await press("Enter");
  check("a dialog opens", true, await says("dialog", "A new name", "modal"));
  check("with the focus in its field", "Name of the note", await holds());
  await write("Lichen");
  for (let steps = 0; steps < 9 && (await holds()) !== "Rename"; steps++) await press("Tab");
  await press("Enter");
  check("its button closes it", undefined, await says("dialog", "A new name", "role"));
  check("and the focus goes back", "Rename the note", await holds());

  const usual = {
    "prefers-reduced-motion": "no-preference",
    "prefers-contrast": "no-preference",
    "forced-colors": "none",
    "prefers-color-scheme": "light",
  };
  const ask = async (set) => {
    const features = Object.entries({ ...usual, ...set }).map(([name, value]) => ({ name, value }));
    await send("Emulation.setEmulatedMedia", { features });
    await settle();
  };
  // A corner of the page, where nothing lies.
  const ground = async () => (await settle(), String((await colours([[3, 3]]))[0]));
  const choice = (words) => evaluate(`!!at('radio', '${words}')`);
  await ask({});
  const light = await ground();
  await ask({ "prefers-color-scheme": "dark" });
  const dark = await ground();
  check("a dark system darkens the catalog", true, dark !== light);
  await evaluate("at('radio', 'Light').click()");
  check("what is chosen in it wins", light, await ground());
  await evaluate("at('radio', 'As in the system (dark)').click()");
  check("until it is left to the system again", dark, await ground());
  await ask({ "prefers-color-scheme": "dark", "prefers-contrast": "more" });
  check("more contrast changes its colours", true, (await ground()) !== dark);
  await ask({ "prefers-reduced-motion": "reduce" });
  check("less motion reaches it", true, await choice("As in the system (reduced)"));
  await ask({});
  check("and all of it goes back", [light, true], [await ground(), await choice("As in the system (full)")]);

  await evaluate("at('switch', 'Read from right to left').click()");
  await settle();
  await focus("tab", "Overview");
  await press("ArrowLeft");
  check("the left arrow goes on where the page reads from the right", "Links", await holds());

  if (process.env.AXE) {
    await evaluate(`${readFileSync(process.env.AXE, "utf8")}; true`);
    const faults = await evaluate(`axe.run('[data-cambium-mirror]').then(({ violations }) => violations.flatMap(
      ({ id, nodes }) => nodes.map((node) => id + ': ' + node.html.slice(0, 160))))`);
    check("axe-core finds nothing", [], faults);
  }

  const strip = "at('tablist', 'With close buttons')";
  check("the close buttons follow the tab list in order", ["Close Letter", "Close Map", "Close Receipt"],
    await evaluate(`(() => {
      const list = ${strip};
      const names = [];
      for (let button = list.nextElementSibling; button?.getAttribute("role") === "button"; button = button.nextElementSibling)
        names.push(button.getAttribute("aria-label") ?? button.textContent);
      return names;
    })()`));
  const { spoken } = await computed();
  check("the browser names all three close buttons", [true, true, true],
    ["Letter", "Map", "Receipt"].map(name => !!spoken("button", "Close " + name)));
  await focus("tab", "Map");
  await press("Tab");
  check("Tab reaches the open tab's close button", "Close Map", await holds());
  await focus("tab", "Map");
  await press("Delete");
  check("Delete removes the tab and its button", [false, false],
    await evaluate(`[!!at('tab', 'Map'), !!at('button', 'Close Map')]`));
});
