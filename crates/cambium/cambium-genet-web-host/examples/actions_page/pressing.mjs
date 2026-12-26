// A click comes when the button is let go on what was pressed. A finger that moves on scrolls the
// page, and clicks nothing.
export async function checkPressing({ check, evaluate, heard, mouse, send }) {
  const { left, right, y } = await evaluate(`(() => {
    const save = at('button', 'Save').getBoundingClientRect();
    return { left: save.left + 2, right: save.right - 2, y: save.top + save.height / 2 };
  })()`);
  const save = [left, y];
  const aside = [450, 700];

  await mouse("mouseMoved", save, "none", 0);
  await heard();
  await mouse("mousePressed", save);
  check("a press alone clicks nothing", "", await heard());
  await mouse("mouseMoved", aside);
  await mouse("mouseReleased", aside, "left", 0);
  check("nor does letting go beside the button", "", await heard());
  await mouse("mouseMoved", save, "none", 0);
  await mouse("mousePressed", save);
  await mouse("mouseMoved", [right, y]);
  await mouse("mouseReleased", [right, y], "left", 0);
  check("letting go anywhere on it does", "save clicked", await heard());

  const touch = (type, ...points) =>
    send("Input.dispatchTouchEvent", { type, touchPoints: points.map(([x, y]) => ({ x, y })) });
  await send("Emulation.setTouchEmulationEnabled", { enabled: true });
  await touch("touchStart", save);
  check("a finger that rests clicks nothing", "", await heard());
  await touch("touchEnd");
  check("a tap does", "save clicked", await heard());
  for (const [action, name] of [["none", "a swipe over the button"], ["auto", "a swipe that scrolls the page"]]) {
    await evaluate(`document.querySelector('canvas').style.touchAction = '${action}'; true`);
    await touch("touchStart", save);
    for (let x = left; x < right; x += 6) await touch("touchMove", [x, y]);
    await touch("touchEnd");
    check(`${name} does not`, "", await heard());
  }
  await evaluate("document.querySelector('canvas').style.touchAction = ''; true");
  await send("Emulation.setTouchEmulationEnabled", { enabled: false });
}
