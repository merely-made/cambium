// What shows over a page: a tip that waits for the pointer to rest, and dialogs that keep the rest
// of the page out of use.
export async function checkDialogs({ check, click, evaluate, heard, key, mouse, pause, picture, settle }) {
  await evaluate(`
    window.shown = (role) => [...document.querySelectorAll('[data-cambium-mirror] [role=' + role + ']')]
      .map((node) => node.getAttribute('aria-label') ?? node.textContent);
    window.tips = () => [...document.querySelectorAll('[data-cambium-mirror] *')]
      .filter((node) => !node.children.length && /^Nothing brings/.test(node.textContent));
    window.holds = () => { const now = document.activeElement;
      return now.getAttribute('aria-label') ?? now.textContent; };
    true`);
  const move = (place) => mouse("mouseMoved", place, "none", 0);
  const at = (role, name) => evaluate(`where('${role}', '${name}')`);
  const tips = async () => (await settle(), evaluate("tips().map((tip) => tip.textContent)"));
  const dialogs = async () => (await settle(), evaluate("shown('dialog')"));
  const holds = async () => (await settle(), evaluate("holds()"));
  const tab = (back) => key("Tab", "Tab", back ? 8 : 0, 9);
  const escape = () => key("Escape", "Escape", 0, 27);
  const tip = ["Nothing brings it back"];
  const nowhere = [450, 700];

  const remove = await at("button", "Delete");
  check("a button says what its tip says", tip[0], await evaluate("at('button', 'Delete').getAttribute('aria-description')"));
  await move(nowhere);
  await move(remove);
  check("a tip waits", [], await tips());
  await pause(600);
  check("until the pointer has rested", tip, await tips());
  await picture("tip");
  await move(await evaluate("(() => { const r = tips()[0].getBoundingClientRect(); return [r.x + 9, r.y + 9]; })()"));
  await pause(500);
  check("it stays while the pointer is on it", tip, await tips());
  // By the page's own clock, since a slow renderer can take longer than that to answer.
  await evaluate(`
    window.lasted = new Promise((done) => {
      let left;
      addEventListener('pointermove', () => (left ??= performance.now()), true);
      new MutationObserver((_, watch) => {
        if (left === undefined || tips().length) return;
        watch.disconnect();
        done(performance.now() - left);
      }).observe(document.querySelector('[data-cambium-mirror]'), { childList: true, subtree: true });
      setTimeout(done, 9000, Infinity);
    });
    true`);
  await move(nowhere);
  const lasted = await evaluate("lasted");
  check("and for a moment after", "300 ms or more", lasted >= 300 ? "300 ms or more" : `${lasted} ms`);
  check("then it goes", [], await tips());
  await move(remove);
  await pause(600);
  await evaluate("at('spinbutton', 'Copies').focus()");
  check("a focus elsewhere leaves it", tip, await tips());
  await escape();
  check("Escape puts it away", [], await tips());
  check("and moves no focus", "Copies", await holds());
  await move(nowhere);
  await evaluate("at('button', 'Delete').focus()");
  check("a reader's focus shows it at once", tip, await tips());
  await tab(true);
  check("and it goes with the focus", [], (await pause(500), await tips()));
  await tab(false);
  check("the Tab key shows it too", ["Delete", tip], [await holds(), await tips()]);
  await escape();

  await heard();
  const save = (await at("button", "Save")).map((n, y) => (y ? n : 40));
  await click(remove);
  check("a press opens the dialog", ["Delete the board?"], await dialogs());
  check("a modal one", "true", await evaluate("at('dialog').getAttribute('aria-modal')"));
  check("with the focus in it", "Keep", await holds());
  check("nothing else is there to read", ["Keep", "Why"], await evaluate("shown('button')"));
  check("or to type into", 0, await evaluate("document.querySelectorAll('[data-cambium-mirror] :is(input, textarea)').length"));
  await picture("dialog");
  await tab(false);
  check("Tab goes on", "Why", await holds());
  await tab(false);
  check("and stays inside", "Keep", await holds());
  await tab(true);
  check("backwards too", "Why", await holds());
  await click(save);
  check("a press behind it does nothing", ["Why", ["Delete the board?"]], [await holds(), await dialogs()]);
  await move(remove);
  await pause(600);
  check("and no tip shows there", [], await tips());

  await key("Enter", "Enter", 0, 13);
  check("a second one opens over it", ["Reasons"], await dialogs());
  check("and has the focus itself", "Reasons", await holds());
  await tab(false);
  check("which has nowhere to go", "Reasons", await holds());
  await escape();
  check("Escape closes only that", ["Delete the board?"], await dialogs());
  check("and leads back into the first", "Why", await holds());
  await escape();
  check("then the first", [], await dialogs());
  check("and back to what opened it", "Delete", await holds());
  check("all is there again", true, await evaluate("!!at('button', 'Save') && !!at('textbox', 'Name')"));
  await click(save);
  check("and in use", "save clicked", (await heard()).split("; ").at(-1));
}
