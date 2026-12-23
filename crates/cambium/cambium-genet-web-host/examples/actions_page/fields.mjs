// What a browser does in its own text fields has to reach the app's. The page holds what the app
// says as the default value of a field, beside what the browser shows in it.
export async function checkFields({ check, click, evaluate, key, picture, send, settle }) {
  await evaluate(`
    window.field = (name) => document.querySelector('[data-cambium-mirror] [aria-label="' + name + '"]');
    window.text = (name) => { const { value, defaultValue } = field(name);
      return value === defaultValue ? value : { browser: value, app: defaultValue }; };
    window.pick = (name, start, end) => { field(name).setSelectionRange(start, end); return true; };
    window.picked = (name) => [field(name).selectionStart, field(name).selectionEnd];
    window.kept = []; addEventListener('keydown', (e) => kept.push([e.key, !e.defaultPrevented]));
    true`);
  const text = async (name) => (await settle(), evaluate(`text('${name}')`));
  const focused = async () => (await settle(), evaluate("document.activeElement.getAttribute('aria-label')"));
  const type = async (letter) => {
    await send("Input.dispatchKeyEvent", { type: "keyDown", key: letter, text: letter });
    await send("Input.dispatchKeyEvent", { type: "keyUp", key: letter });
  };
  const insert = (text) => send("Input.insertText", { text });
  const compose = async (text) => {
    await send("Input.imeSetComposition", { text, selectionStart: text.length, selectionEnd: text.length });
    await settle();
  };
  const mac = process.platform === "darwin";
  const chord = async (letter, command) => {
    const code = letter.toUpperCase().charCodeAt(0);
    await settle();
    await key(letter, `Key${letter.toUpperCase()}`, mac ? 4 : 2, code, mac ? [command] : undefined);
  };
  const go = async (name) => {
    await click(await evaluate(`(() => { const r = field('${name}').getBoundingClientRect();
      return [r.x + r.width / 2, r.y + r.height / 2]; })()`));
    await settle();
  };

  await go("Name");
  check("a press puts the browser's focus into the field", "Name", await focused());
  await type("h");
  await type("i");
  check("typed letters reach the app", "hi", await text("Name"));
  await insert("\u00e9");
  check("so does text without a key", "hi\u00e9", await text("Name"));

  await compose("\u304b");
  await compose("\u304b\u3093");
  check("what is being composed is the browser's", { browser: "hi\u00e9\u304b\u3093", app: "hi\u00e9" }, await text("Name"));
  await picture("composing");
  await insert("\u6f22");
  check("what was composed is the app's", "hi\u00e9\u6f22", await text("Name"));
  await compose("x");
  await compose("");
  check("a composition can be given up", "hi\u00e9\u6f22", await text("Name"));
  await evaluate("pick('Name', 0, 2)");
  await settle();
  await compose("n");
  await insert("n\u00ed");
  check("a composition takes the place of what is selected", "n\u00ed\u00e9\u6f22", await text("Name"));

  await key("Dead", "Quote", 0, 222);
  check("a dead key is left to the browser", ["Dead", true], await evaluate("kept.at(-1)"));
  await evaluate("pick('Name', 0, 2)");
  await settle();
  await insert("N");
  check("the app follows the browser's selection", "N\u00e9\u6f22", await text("Name"));
  await evaluate("pick('Name', 1, 2) && document.execCommand('insertText', false, 'eu')");
  check("also when a word is replaced at once", "Neu\u6f22", await text("Name"));
  check("with the caret behind it", [3, 3], await evaluate("picked('Name')"));

  await chord("z", "undo");
  check("one step back is the app's", "N\u00e9\u6f22", await text("Name"));
  await key("F13", "F13", 0, 124, ["undo"]);
  check("a menu's undo is, too", "n\u00ed\u00e9\u6f22", await text("Name"));
  // A browser's menu only offers to redo what the browser itself took back.
  await chord("y", "redo");
  check("one step forward again", "N\u00e9\u6f22", await text("Name"));
  check("with what was selected then", [1, 2], await evaluate("picked('Name')"));
  await key("ArrowLeft", "ArrowLeft", 0, 37);
  await settle();
  check("the browser's caret follows the app's", [1, 1], await evaluate("picked('Name')"));

  const before = await text("Notes");
  await chord("a", "selectAll");
  await settle();
  check("everything is selected in both", [0, 3], await evaluate("picked('Name')"));
  await chord("c", "copy");
  await key("Tab", "Tab", 0, 9);
  check("Tab goes to the next field", "Notes", await focused());
  await key("End", "End", 2, 35);
  await chord("v", "paste");
  check("copied text is pasted elsewhere", `${before}N\u00e9\u6f22`, await text("Notes"));
  await evaluate(`pick('Notes', ${before.length - 9}, ${before.length + 3})`);
  await chord("x", "cut");
  check("cut text is gone", before.slice(0, -9), await text("Notes"));
  await go("Name");
  await chord("a", "selectAll");
  await chord("v", "paste");
  check("line breaks become spaces in one line", "  The endN\u00e9\u6f22", await text("Name"));
  await go("Notes");
  await key("End", "End", 2, 35);
  await key("Enter", "Enter", 0, 13);
  await type("!");
  check("Enter breaks a line", `${before.slice(0, -9)}\n!`, await text("Notes"));

  await go("Code");
  await insert("x");
  check("a read-only field keeps its text", "CAT-014", await text("Code"));
  check("and is one to the browser", true, await evaluate("field('Code').readOnly"));
  await go("Password");
  await key("End", "End", 0, 35);
  await type("s");
  await insert("e");
  await type("t");
  check("a password takes letters and shows masks", "\u2022".repeat(16), await text("Password"));
  await key("Backspace", "Backspace", 0, 8);
  check("and loses them", "\u2022".repeat(15), await text("Password"));
  check("it is one to the browser", "password", await evaluate("field('Password').type"));
  await chord("a", "selectAll");
  await chord("c", "copy");
  await go("Code");
  await go("Name");
  await chord("a", "selectAll");
  await chord("v", "paste");
  check("nothing of it can be copied", "  The endN\u00e9\u6f22", await text("Name"));

  await go("Code");
  await evaluate(`field('Name').value = 'Ada';
    field('Name').dispatchEvent(new InputEvent('input', { bubbles: true, inputType: 'insertReplacementText' }))`);
  check("a browser can fill in a field without the focus", "Ada", await text("Name"));
  await evaluate(`field('Code').value = 'none';
    field('Code').dispatchEvent(new InputEvent('input', { bubbles: true, inputType: 'insertReplacementText' }))`);
  check("but none that is read-only", "CAT-014", await text("Code"));

  await send("Emulation.setTouchEmulationEnabled", { enabled: true });
  await evaluate("addEventListener('pointerup', () => { window.touched = document.activeElement.getAttribute('aria-label'); }, { once: true })");
  const [x, y] = await evaluate("(() => { const r = field('Name').getBoundingClientRect(); return [r.x + 5, r.y + 5]; })()");
  await send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ x, y }] });
  await send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
  await settle();
  check("a touch has the focus in the field before it is over", "Name", await evaluate("window.touched"));
  check("where it stays", "Name", await focused());
  await send("Emulation.setTouchEmulationEnabled", { enabled: false });
}
