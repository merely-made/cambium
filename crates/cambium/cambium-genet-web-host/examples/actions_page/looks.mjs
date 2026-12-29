// What the page looks like. The portable renderer refuses a whole frame over one thing it can't
// draw, and the page then keeps its last picture while everything else goes on.
export async function checkLooks({ check, click, colours, evaluate, printed, settle, webgl }) {
  const isWebgl = await evaluate("!!document.querySelector('canvas').getContext('webgl2')");
  check("the renderer that was asked for draws", webgl, isWebgl);
  const dots = async () => {
    const [first, second] = await evaluate(`[...document.querySelectorAll('[data-cambium-mirror] [role=radio]')]
      .map((node) => node.getBoundingClientRect()).map((r) => [r.x + 7, r.y + r.height / 2])`);
    await settle();
    return (await colours([first, second])).map(([red]) => (red < 100 ? "filled" : "empty"));
  };
  check("the first choice has the dot", ["filled", "empty"], await dots());
  await click(await evaluate("where('radio', 'List')"));
  check("the dot goes to the choice that was clicked", ["empty", "filled"], await dots());
  await click(await evaluate("where('radio', 'Map')"));
  check("and back", ["filled", "empty"], await dots());
  // Compare with bare ground beside the shadow. Below it the Preferences text can
  // put ink at the sample point, depending on the font and the active preferences.
  const [middle, beside, y] = await evaluate(`(() => {
    const r = at('group', 'Card').getBoundingClientRect();
    return [r.x + r.width / 2, r.right + 24, r.bottom + 4];
  })()`);
  const [shadow, ground] = await colours([[middle, y], [beside, y]]);
  check("the card casts a shadow", true, shadow[0] < ground[0] - 20);
  check("no frame was refused", [], printed.filter((line) => line.includes("could not draw")));
}
