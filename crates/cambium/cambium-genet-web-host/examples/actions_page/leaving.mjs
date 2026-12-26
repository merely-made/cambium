// The app is one part of a page: the Tab key comes into it, goes through it and leaves it again.
export async function checkLeaving({ check, click, colours, evaluate, key, settle }) {
  const tab = async (back) => {
    await key("Tab", "Tab", back ? 8 : 0, 9);
    await settle();
  };
  const go = async (id) => {
    await evaluate(`document.getElementById('${id}').focus()`);
    await settle();
  };
  const called = "(node) => node.getAttribute('aria-label') ?? node.textContent";
  const holds = () => evaluate(`(${called})(document.activeElement)`);
  const ring = async () => {
    const place = "(({ x, y, height }) => [x - 1, y + height / 2])(at('button', 'Locked').getBoundingClientRect())";
    const [[red, , blue]] = await colours([await evaluate(place)]);
    return blue > red + 60;
  };
  const named = (selector) =>
    evaluate(`[...document.querySelectorAll('[data-cambium-mirror] ${selector}')].map(${called})`);

  const controls = await named("[tabindex]");
  // The app ends in two radio buttons, and Tab stops at the one that is checked.
  const [first, last] = [controls[0], "Map"];
  check("the app ends in a group", ["Map", "List"], controls.slice(-2));
  await evaluate("document.querySelector('[data-cambium-mirror] [tabindex]').focus()");
  for (let at = 0; at < controls.length + 5 && (await holds()) !== "After"; at++) await tab(false);
  check("Tab goes through the app and on to what comes after it", "After", await holds());
  await tab(true);
  check("from there it comes back in at the last place where it stops", last, await holds());

  await go("before");
  await tab(false);
  check("from before the app it comes in at the first", first, await holds());
  await tab(true);
  check("and leaves in front of it", "Before", await holds());

  await tab(false);
  await tab(false);
  check("inside, the app moves the focus", "Locked", await holds());
  check("with a ring around what has it", true, await ring());
  const place = "document.getElementById('after').getBoundingClientRect()";
  await click(await evaluate(`(({ x, y, width, height }) => [x + width / 2, y + height / 2])(${place})`));
  check("a press elsewhere on the page takes it away", "After", (await settle(), await holds()));
  check("and the ring too", false, await ring());
  check("the browser has two stops in the whole app", [first, last], await named('[tabindex="0"]'));
}
