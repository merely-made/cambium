//! What a person sets for every app, and what they choose for the catalog alone.
use cambium::preferences::{Contrast, Motion, Preference, PreferenceChoices, Preferences, Scheme};
use cambium::{AnyView, GenetCtx, GenetElement, PointerClick, View, el, setting_row};
use genet_scripted_dom::ScriptedDom;
use surface_api::settings::SettingValue;

use super::{CatalogRunner, attr, find_id, find_where, has_class};

type Row = Box<dyn AnyView<Looks, (), GenetCtx, GenetElement>>;

#[derive(Default)]
pub struct Looks {
    pub choices: PreferenceChoices,
    pub system: Preferences,
}

fn row(looks: &Looks, preference: Preference) -> Row {
    let spec = looks.choices.setting(preference, looks.system);
    let id = spec.id.clone();
    let row = setting_row(
        &spec,
        spec.label.clone(),
        move |looks: &mut Looks, value: SettingValue| {
            looks
                .choices
                .apply(&id, &value)
                .expect("a row offers what it takes");
        },
    );
    Box::new(row)
}

pub fn view(looks: &mut Looks) -> impl View<Looks, (), GenetCtx, Element = GenetElement> + use<> {
    let heading = el::<_, Looks, ()>("h2", "Preferences").attr("class", "catalog-label");
    let rows = Preference::ALL.map(|preference| row(looks, preference));
    el("section", (heading, Vec::from(rows)))
        .attr("id", "preferences-section")
        .attr("class", "catalog-section")
}

pub fn run_interactions(runner: &mut CatalogRunner, looks: impl Fn(&CatalogRunner) -> &Looks) {
    let root = runner.root();
    let find = |runner: &CatalogRunner, preference: Preference, choice: Option<&str>| {
        let dom = runner.dom();
        let dom = dom.borrow();
        let section = find_id(&dom, root, "preferences-section");
        let id = preference.setting_id();
        let is_its_row = |dom: &ScriptedDom, node| {
            has_class(dom, node, "setting-row") && attr(dom, node, "data-setting") == Some(id)
        };
        let row = find_where(&dom, section, &is_its_row).expect("a row for each preference");
        let is_it = |dom: &ScriptedDom, node| match choice {
            Some(_) => {
                attr(dom, node, "role") == Some("radio") && attr(dom, node, "aria-label") == choice
            },
            None => has_class(dom, node, "setting-apply"),
        };
        find_where(&dom, row, &is_it).unwrap_or_else(|| panic!("{choice:?} in {id}"))
    };
    let mut choose = |preference, text| {
        let option = find(runner, preference, Some(text));
        runner.dispatch_click(option, PointerClick::at((2.0, 2.0)));
        let apply = find(runner, preference, None);
        runner.dispatch_click(apply, PointerClick::at((2.0, 2.0)));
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
