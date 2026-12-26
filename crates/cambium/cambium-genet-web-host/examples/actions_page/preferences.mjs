// What the person has set in the system and in the browser reaches the running page.
export async function checkPreferences({ check, evaluate, send, settle }) {
  const features = (set) =>
    send("Emulation.setEmulatedMedia", {
      features: Object.entries(set).map(([name, value]) => ({ name, value })),
    });
  const shown = async () => {
    await settle();
    return evaluate(`(() => {
      const box = at('group', 'Preferences');
      const { width, height } = box.getBoundingClientRect();
      const words = box.textContent.match(/motion: (\\w+), contrast: (\\w+), scheme: (.+), text_scale: ([\\d.]+)/);
      return [...words.slice(1), Math.round(width), Math.round(height)].join(' ');
    })()`);
  };
  const usual = { "prefers-reduced-motion": "no-preference", "prefers-contrast": "no-preference", "forced-colors": "none", "prefers-color-scheme": "light" };
  await features(usual);
  check("the browser asks for nothing", "Full Normal Some(Light) 1.0 200 80", await shown());
  await features({ ...usual, "prefers-reduced-motion": "reduce" });
  check("less motion reaches the page and its sheet", "Reduced Normal Some(Light) 1.0 210 80", await shown());
  await features({ ...usual, "prefers-contrast": "more", "prefers-color-scheme": "dark" });
  check("so do more contrast and dark", "Full More Some(Dark) 1.0 200 90", await shown());
  await features({ ...usual, "forced-colors": "active" });
  check("and a contrast theme", "Full Forced Some(Light) 1.0 200 100", await shown());
  await features(usual);
  await send("Page.setFontSizes", { fontSizes: { standard: 20, fixed: 16 } });
  await evaluate("window.dispatchEvent(new Event('focus'))");
  check("larger text enlarges the whole page", "Full Normal Some(Light) 1.25 250 100", await shown());
  await send("Page.setFontSizes", { fontSizes: { standard: 16, fixed: 13 } });
  await evaluate("window.dispatchEvent(new Event('focus'))");
  check("and it goes back", "Full Normal Some(Light) 1.0 200 80", await shown());
}
