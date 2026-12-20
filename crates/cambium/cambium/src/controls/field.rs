use super::text_input::TextInput;
use crate::pod::GenetElement;
use crate::{El, GenetCtx, KeyEvent, OnKey, TextFieldMode, View, el, on_key};

pub(crate) fn edit(input: &mut TextInput, ev: KeyEvent) {
    input.apply_key(&ev, TextFieldMode::SingleLine);
}

pub(crate) fn edit_multiline(input: &mut TextInput, ev: KeyEvent) {
    input.apply_key(&ev, TextFieldMode::Multiline);
}

pub type TextField = OnKey<
    El<Vec<crate::styled_field::FieldChild>, TextInput, ()>,
    TextInput,
    (),
    fn(&mut TextInput, KeyEvent),
>;

fn field_body(
    input: &TextInput,
    multiline: bool,
) -> El<Vec<crate::styled_field::FieldChild>, TextInput, ()> {
    let mut field = el::<_, TextInput, ()>("div", crate::styled_field::field_children(input, &[]))
        .attr("role", "textbox")
        .attr("data-cambium-text-value", input.text());
    if multiline {
        field = field.attr("aria-multiline", "true");
    }
    field
}

pub const SINGLE_LINE_FIELD_STYLE: &str = "white-space: pre; overflow-x: auto; overflow-y: hidden; contain: inline-size; contain-intrinsic-size: var(--cambium-field-intrinsic-width, 10em) 1.2em;";

fn build_text_field(input: &TextInput) -> TextField {
    let handler: fn(&mut TextInput, KeyEvent) = edit;
    on_key(
        field_body(input, false).attr("style", SINGLE_LINE_FIELD_STYLE),
        handler,
    )
}

pub fn text_field(
    input: &TextInput,
) -> impl View<TextInput, (), GenetCtx, Element = GenetElement> + use<> {
    build_text_field(input)
}

pub fn text_field_typed(input: &TextInput) -> TextField {
    build_text_field(input)
}

fn build_textarea(input: &TextInput) -> TextField {
    let handler: fn(&mut TextInput, KeyEvent) = edit_multiline;
    on_key(field_body(input, true), handler)
}

pub fn textarea(
    input: &TextInput,
) -> impl View<TextInput, (), GenetCtx, Element = GenetElement> + use<> {
    build_textarea(input)
}

pub fn textarea_typed(input: &TextInput) -> TextField {
    build_textarea(input)
}

#[cfg(test)]
mod tests {
    use super::{TextInput, edit, edit_multiline};
    use crate::{Key, KeyEvent, Modifiers, NamedKey};

    fn at(text: &str, caret: usize) -> TextInput {
        let mut t = TextInput::new(text);
        t.set_caret_byte(caret, false);
        t
    }

    fn named(k: NamedKey, mods: Modifiers) -> KeyEvent {
        KeyEvent::with_mods(Key::Named(k), mods)
    }

    const CTRL: Modifiers = Modifiers {
        shift: false,
        ctrl: true,
        alt: false,
        meta: false,
    };

    #[test]
    fn ctrl_arrow_routes_to_word_motion() {
        let mut t = at("foo bar", 0);
        edit_multiline(&mut t, named(NamedKey::ArrowRight, CTRL));
        assert_eq!(t.caret(), 3);
    }

    #[test]
    fn home_end_are_line_scoped_but_ctrl_home_end_span_the_buffer() {
        let buf = "line one\nline two";
        let mut t = at(buf, 12);
        edit_multiline(&mut t, named(NamedKey::Home, Modifiers::default()));
        assert_eq!(t.caret(), 9);
        edit_multiline(&mut t, named(NamedKey::Home, CTRL));
        assert_eq!(t.caret(), 0);
        edit_multiline(&mut t, named(NamedKey::End, CTRL));
        assert_eq!(t.caret(), buf.chars().count());
    }

    #[test]
    fn single_line_field_supports_word_motion() {
        let mut t = at("foo bar", 0);
        edit(&mut t, named(NamedKey::ArrowRight, CTRL));
        assert_eq!(t.caret(), 3);
        edit(&mut t, named(NamedKey::Backspace, CTRL));
        assert_eq!(t.text(), " bar");
    }

    #[test]
    fn field_shortcuts_drive_the_default_undo_journal() {
        let mut input = TextInput::default();
        edit(&mut input, KeyEvent::new(Key::Character("h".to_owned())));
        edit(&mut input, KeyEvent::new(Key::Character("i".to_owned())));
        edit(
            &mut input,
            KeyEvent::with_mods(Key::Character("z".to_owned()), CTRL),
        );
        assert_eq!(input.text(), "");

        edit(
            &mut input,
            KeyEvent::with_mods(
                Key::Character("z".to_owned()),
                Modifiers {
                    shift: true,
                    ..CTRL
                },
            ),
        );
        assert_eq!(input.text(), "hi");
    }
}
