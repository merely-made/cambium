//! A field for a password, and a button that shows what was typed.
use crate::controls::{FieldSpec, TextFieldMode, TextInput};
use crate::pod::GenetElement;
use crate::{FieldPurpose, GenetCtx, KeyEvent, View, button, el, on_key, part};

/// What a password field says of itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PasswordWords {
    /// What the button does. For screen readers the label of the field comes after it.
    pub show: String,
}

impl Default for PasswordWords {
    fn default() -> Self {
        Self {
            show: "Show".into(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct PasswordField {
    /// Secret while the password is hidden.
    pub text: TextInput,
    pub words: PasswordWords,
}

impl Default for PasswordField {
    fn default() -> Self {
        let mut text = TextInput::default();
        text.set_secret(true);
        Self {
            text,
            words: PasswordWords::default(),
        }
    }
}

impl PasswordField {
    pub fn is_shown(&self) -> bool {
        !self.text.is_secret()
    }

    /// An app hides the password again when it takes it.
    pub fn show(&mut self, shown: bool) {
        self.text.set_secret(!shown);
    }
}

/// The field and its button, with the label and the notes of the form around them. Unless the
/// form says otherwise it asks for the password that a person has already.
pub fn password_field(
    state: &PasswordField,
    spec: &FieldSpec,
) -> impl View<PasswordField, (), GenetCtx, Element = GenetElement> + use<> {
    let mut spec = spec.clone();
    spec.purpose = spec.purpose.or(Some(FieldPurpose::CurrentPassword));
    let field = spec.tied(spec.field(&state.text), None);
    let field = on_key(field, |field: &mut PasswordField, event: KeyEvent| {
        field.text.apply_key(&event, TextFieldMode::SingleLine);
    });
    let show = &state.words.show;
    let show = button(show, |field: &mut PasswordField, _| {
        field.show(!field.is_shown());
    })
    .attr("class", "password-field-show")
    .attr("aria-label", format!("{show} {}", spec.label))
    .attr("aria-controls", part("field"))
    .pressed(state.is_shown())
    .disabled(spec.disabled);
    spec.framed(el("div", (field, show)).attr("class", "password-field"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_page::{Page, PageView};
    use crate::{MASK, NamedKey, PURPOSE_ATTRIBUTE, SECRET_ATTRIBUTE};

    struct Form {
        password: PasswordField,
        spec: FieldSpec,
    }

    fn view(form: &Form) -> PageView<Form> {
        let spec = form.spec.clone();
        Box::new(crate::lens(
            move |password: &mut PasswordField| password_field(password, &spec),
            |form: &mut Form| &mut form.password,
        ))
    }

    fn open(spec: FieldSpec) -> Page<Form> {
        let password = PasswordField::default();
        Page::new(Form { password, spec }, view)
    }

    #[test]
    fn the_password_shows_when_a_person_asks_for_it() {
        let mut page = open(FieldSpec::new("Password"));
        let [field, show] = [page.the("textbox"), page.find("button", "Show Password")];
        assert_eq!(page.name(field), "Password");
        page.focus(field);
        page.type_in("abc");
        let masked = MASK.to_string().repeat(3);
        assert_eq!(page.text(field), masked);
        assert!(page.attr(field, SECRET_ATTRIBUTE).is_some());
        assert_eq!(page.attr(show, "aria-pressed").as_deref(), Some("false"));

        page.press(NamedKey::Tab);
        assert_eq!(page.runner.focus(), Some(show), "a key can reach it");
        page.press(NamedKey::Space);
        assert_eq!(page.text(field), "abc");
        assert!(page.attr(field, SECRET_ATTRIBUTE).is_none());
        assert_eq!(page.attr(show, "aria-pressed").as_deref(), Some("true"));
        assert_eq!(page.name(show), "Show Password", "its state says the rest");

        page.runner.update(|form| form.password.show(false));
        assert_eq!(page.text(field), masked);
    }

    #[test]
    fn it_says_what_kind_of_password_it_asks_for() {
        let mut page = open(FieldSpec::new("Password"));
        let field = page.the("textbox");
        let purpose = |page: &Page<Form>| page.attr(field, PURPOSE_ATTRIBUTE);
        assert_eq!(purpose(&page).as_deref(), Some("current-password"));
        page.runner.update(|form| {
            form.spec = form.spec.clone().for_purpose(FieldPurpose::NewPassword);
        });
        assert_eq!(purpose(&page).as_deref(), Some("new-password"));
    }
}
