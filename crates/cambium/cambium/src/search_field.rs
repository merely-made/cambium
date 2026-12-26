//! A field to search with, and a button that empties it.
use crate::controls::{FieldSpec, TextFieldMode, TextInput};
use crate::pod::GenetElement;
use crate::{
    FOCUS_FOR_ATTRIBUTE, GenetCtx, Key, KeyEvent, NamedKey, TextCommand, View, button, el, on_key,
    part,
};

/// What a search field says of itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchWords {
    /// What the button does. The label of the field comes after it.
    pub clear: String,
}

impl Default for SearchWords {
    fn default() -> Self {
        Self {
            clear: "Clear".into(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct SearchField {
    pub text: TextInput,
    pub words: SearchWords,
}

impl SearchField {
    /// Empties the field. Undo brings the text back.
    pub fn clear(&mut self) {
        self.text.apply(TextCommand::ReplaceAll(String::new()));
    }

    fn key(&mut self, event: &KeyEvent) {
        let clears = !self.text.text().is_empty()
            && !self.text.is_read_only()
            && self.text.composition().is_none();
        // One Escape empties the field, and the next goes to whatever the field is in.
        if matches!(event.key, Key::Named(NamedKey::Escape)) && clears {
            self.clear();
            event.prevent_default();
        } else {
            self.text.apply_key(event, TextFieldMode::SingleLine);
        }
    }
}

/// The field and its button, with the label and the notes of the form around them. Enter goes on to
/// the app.
pub fn search_field(
    state: &SearchField,
    spec: &FieldSpec,
) -> impl View<SearchField, (), GenetCtx, Element = GenetElement> + use<> {
    let fixed = spec.disabled || state.text.is_read_only();
    let field = spec.tied(spec.field(&state.text), None);
    let field = on_key(
        field.attr("role", "searchbox"),
        |field: &mut SearchField, event: KeyEvent| field.key(&event),
    );
    // Tab passes the button over, since Escape in the field does the same.
    let clear = button("\u{00d7}", |field: &mut SearchField, _| field.clear())
        .attr("class", "search-field-clear")
        .attr(
            "aria-label",
            format!("{} {}", state.words.clear, spec.label),
        )
        .attr("aria-controls", part("field"))
        .attr("tabindex", "-1")
        .attr(FOCUS_FOR_ATTRIBUTE, part("field"))
        .disabled(fixed || state.text.text().is_empty());
    spec.framed(el("div", (field, clear)).attr("class", "search-field"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_page::{Page, PageView};
    use crate::{Modifiers, OverlayDismiss, on_dismiss};

    #[derive(Default)]
    struct Panel {
        search: SearchField,
        disabled: bool,
        entered: usize,
        left: usize,
    }

    fn view(panel: &Panel) -> PageView<Panel> {
        let spec = FieldSpec::new("Files").disabled(panel.disabled);
        let field = crate::lens(
            move |search: &mut SearchField| search_field(search, &spec),
            |panel: &mut Panel| &mut panel.search,
        );
        let around = on_key(el("div", field), |panel: &mut Panel, event: KeyEvent| {
            let enters = matches!(event.key, Key::Named(NamedKey::Enter));
            panel.entered += usize::from(enters);
        })
        .focusable(false);
        Box::new(on_dismiss(
            around,
            |panel: &mut Panel, _: OverlayDismiss| {
                panel.left += 1;
            },
        ))
    }

    #[test]
    fn escape_empties_it_first_and_enter_goes_to_the_app() {
        let mut page = Page::new(Panel::default(), view);
        let field = page.the("searchbox");
        assert_eq!(page.name(field), "Files");
        page.focus(field);
        page.type_in("rust");
        page.press(NamedKey::Enter);
        assert_eq!(page.state().entered, 1);
        assert_eq!(page.state().search.text.text(), "rust");

        assert!(page.press(NamedKey::Escape));
        assert_eq!(page.state().search.text.text(), "");
        assert_eq!(page.state().left, 0);
        page.press(NamedKey::Escape);
        assert_eq!(page.state().left, 1, "nothing is left to empty");

        let ctrl = Modifiers {
            ctrl: true,
            ..Modifiers::default()
        };
        page.key(KeyEvent::with_mods(Key::Character("z".into()), ctrl));
        assert_eq!(page.state().search.text.text(), "rust");
    }

    #[test]
    fn its_button_is_there_while_there_is_something_to_empty() {
        let mut page = Page::new(Panel::default(), view);
        let [field, clear] = [page.the("searchbox"), page.find("button", "Clear Files")];
        assert!(page.attr(clear, "disabled").is_some());
        page.focus(field);
        page.press(NamedKey::Tab);
        assert_ne!(page.runner.focus(), Some(clear), "Escape does the same");
        page.focus(field);
        page.type_in("rust");
        assert!(page.attr(clear, "disabled").is_none());
        page.click(clear);
        assert_eq!(page.state().search.text.text(), "");
        assert_eq!(page.runner.focus(), Some(field));

        page.type_in("rust");
        page.runner.update(|panel| panel.disabled = true);
        assert!(page.attr(clear, "disabled").is_some());
        page.click(clear);
        assert_eq!(page.state().search.text.text(), "rust");
    }
}
