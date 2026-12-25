// What the page says beyond its controls: which list a select box opens, where an option stands in
// it, words that no element says, and the app's language.
export async function checkSaying({ check, click, evaluate, key, settle }) {
  await evaluate(`
    window.names = (attribute) => {
      const id = at('combobox', 'Size').getAttribute(attribute);
      const node = id && document.getElementById(id);
      return node ? [node.getAttribute('role'), node.getAttribute('aria-label') ?? node.textContent] : null; };
    window.stands = () => {
      const option = document.getElementById(at('combobox', 'Size').getAttribute('aria-activedescendant'));
      return ['aria-posinset', 'aria-setsize'].map((name) => option.getAttribute(name)); };
    window.holding = (words) => [...document.querySelectorAll('[data-cambium-mirror] *')]
      .filter((node) => [...node.childNodes].some((child) => child.nodeType === 3 && child.data === words));
    true`);
  const names = async () => {
    await settle();
    return evaluate("[names('aria-controls'), names('aria-activedescendant')]");
  };
  const list = ["listbox", "Size"];

  check("a closed select box names no list", [null, null], await names());
  await click(await evaluate("where('combobox', 'Size')"));
  check("an open one names its list and the highlighted option", [list, ["option", "Medium"]], await names());
  check("which says where it stands", ["2", "3"], await evaluate("stands()"));
  await key("ArrowDown", "ArrowDown", 0, 40);
  check("the highlight moves on", [list, ["option", "Large"]], await names());
  check("to the next place", ["3", "3"], await evaluate("stands()"));
  await key("Escape", "Escape", 0, 27);
  check("and is gone with the list", [null, null], await names());
  check("the box says what is chosen", "Medium", await evaluate("at('combobox', 'Size').textContent"));

  check("words in a plain box are there once", 1, await evaluate("holding('Nothing is lost').length"));
  check("the app says its language", "en", await evaluate("document.querySelector('[data-cambium-mirror] [lang]')?.lang"));
}
