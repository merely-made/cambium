import { drive } from "../browser.mjs";
import { checkDialogs } from "./dialogs.mjs";
import { checkFields } from "./fields.mjs";
import { checkLeaving } from "./leaving.mjs";
import { checkLooks } from "./looks.mjs";
import { checkPreferences } from "./preferences.mjs";
import { checkPressing } from "./pressing.mjs";
import { checkSaying } from "./saying.mjs";

await drive("actions-page", async (tools) => {
  const { check, click, colours, computed, evaluate, key, mouse, pause, picture, printed, query, send, settle, until } = tools;
  await evaluate("window.said = () => at('status').getAttribute('aria-label') ?? at('status').textContent; true");
  await until("!!at('slider', 'Gain')");
  let seen = 0;
  const heard = async () => {
    await settle();
    const lines = (await evaluate("said()")).split("; ").filter(Boolean);
    const fresh = lines.filter((line) => parseInt(line) > seen);
    seen = Math.max(seen, ...lines.map((line) => parseInt(line)));
    return fresh.map((line) => line.replace(/^\d+ /, "")).join("; ");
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

  const { nodes, spoken } = await computed();
  check("the browser computes the slider", true, !!spoken("slider", "Gain"));
  check("the browser computes the spin button", 1, Number(spoken("spinbutton", "Copies")?.value));
  check("the browser computes the select box", "Medium", spoken("combobox", "Size")?.value);
  check("the browser reads the words of a plain box", true, !!spoken("StaticText", "Nothing is lost"));
  check("the browser computes a read-only field", true, spoken("textbox", "Code")?.readonly);
  const page = await evaluate(`document.documentElement.outerHTML
    + [...document.querySelectorAll('input, textarea')].map((field) => field.value)`);
  check("the password itself is nowhere on the page", false, /correct|horse/.test(page + JSON.stringify(nodes)));
});
