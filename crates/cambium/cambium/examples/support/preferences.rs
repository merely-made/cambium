//! What a person sets for every app, and what they choose for the catalog alone.
use cambium::preferences::{
    AppPreferences, Contrast, Motion, Preference, PreferenceChoices, Scheme, preference_rows,
};
use cambium::{GenetCtx, GenetElement, PointerClick, View, el};
use genet_scripted_dom::ScriptedDom;

use super::{CatalogRunner, attr, find_id, find_where, has_class};

pub fn view(
    looks: &mut AppPreferences,
) -> impl View<AppPreferences, (), GenetCtx, Element = GenetElement> + use<> {
    let heading = el::<_, AppPreferences, ()>("h2", "Preferences").attr("class", "catalog-label");
    let rows = preference_rows(
        looks.choices,
        looks.system,
        &Preference::ALL,
        |looks: &mut AppPreferences, now| looks.choices = now,
    );
    el("section", (heading, rows))
        .attr("id", "preferences-section")
        .attr("class", "catalog-section")
}

pub fn run_interactions(
    runner: &mut CatalogRunner,
    looks: impl Fn(&CatalogRunner) -> &AppPreferences,
) {
    let root = runner.root();
    let find = |runner: &CatalogRunner, preference: Preference, choice: &str| {
        let dom = runner.dom();
        let dom = dom.borrow();
        let section = find_id(&dom, root, "preferences-section");
        let id = preference.setting_id();
        let is_its_row = |dom: &ScriptedDom, node| {
            has_class(dom, node, "setting-row") && attr(dom, node, "data-setting") == Some(id)
        };
        let row = find_where(&dom, section, &is_its_row).expect("a row for each preference");
        let is_it = |dom: &ScriptedDom, node| {
            attr(dom, node, "role") == Some("radio")
                && attr(dom, node, "aria-label") == Some(choice)
        };
        find_where(&dom, row, &is_it).unwrap_or_else(|| panic!("{choice} in {id}"))
    };
    let mut choose = |preference, text| {
        let option = find(runner, preference, text);
        runner.dispatch_click(option, PointerClick::at((2.0, 2.0)));
        looks(runner).choices
    };
    assert_eq!(
        choose(Preference::Motion, "Reduced").motion,
        Some(Motion::Reduced)
    );
    assert_eq!(
        choose(Preference::Contrast, "More").contrast,
        Some(Contrast::More)
    );
    assert_eq!(
        choose(Preference::Scheme, "Dark").scheme,
        Some(Scheme::Dark)
    );
    assert_eq!(choose(Preference::TextScale, "200%").text_scale, Some(2.0));
    for (preference, system) in [
        (Preference::Motion, "As in the system (full)"),
        (Preference::Contrast, "As in the system (normal)"),
        (Preference::Scheme, "As in the system"),
        (Preference::TextScale, "As in the system (100%)"),
    ] {
        choose(preference, system);
    }
    assert_eq!(looks(runner).choices, PreferenceChoices::default());
}
