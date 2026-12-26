//! What a text field is for, as its element says.
use cambium::{FieldPurpose, PURPOSE_ATTRIBUTE, SECRET_ATTRIBUTE};
use genet_scripted_dom::NodeId;
use layout_dom_api::{LayoutDom as _, LocalName, Namespace};

use crate::WindowDom;

/// What goes into a field, as far as an input method or a keyboard on the screen cares.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextPurpose {
    #[default]
    Plain,
    /// Nothing that is typed may be shown, learned or suggested.
    Password,
    Search,
    /// A number, with its sign and its point.
    Number,
    /// Digits and nothing else, as in a code or the number of a card.
    Digits,
    Phone,
    Email,
    Url,
}

/// What a text field is for. AccessKit has no words for it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FieldUse {
    pub purpose: TextPurpose,
    /// What about the person it asks for, so that a program can fill it in.
    pub asks_for: Option<FieldPurpose>,
}

/// Reads what a field of the window is for. `node` is its opaque id.
pub fn field_use(window: &WindowDom<'_>, node: u64) -> FieldUse {
    let node = NodeId::from_raw(node);
    if !window.contains(node) {
        return FieldUse::default();
    }
    let said = |name| window.attribute(node, &Namespace::from(""), &LocalName::from(name));
    let asks_for = said(PURPOSE_ATTRIBUTE).and_then(FieldPurpose::from_token);
    let purpose = match said("role") {
        _ if said(SECRET_ATTRIBUTE).is_some() => TextPurpose::Password,
        Some("searchbox") => TextPurpose::Search,
        Some("spinbutton") => TextPurpose::Number,
        _ => asks_for.map_or_else(TextPurpose::default, purpose_of),
    };
    FieldUse { purpose, asks_for }
}

fn purpose_of(asks_for: FieldPurpose) -> TextPurpose {
    use FieldPurpose::*;
    match asks_for {
        CurrentPassword | NewPassword => TextPurpose::Password,
        OneTimeCode | CardNumber | CardCode | CardExpiryMonth | CardExpiryYear | BirthDay
        | BirthMonth | BirthYear => TextPurpose::Digits,
        TransactionAmount => TextPurpose::Number,
        Telephone | TelephoneCountryCode | TelephoneNational | TelephoneAreaCode
        | TelephoneLocal | TelephoneLocalPrefix | TelephoneLocalSuffix | TelephoneExtension => {
            TextPurpose::Phone
        },
        Email => TextPurpose::Email,
        Url | Photo | InstantMessaging => TextPurpose::Url,
        _ => TextPurpose::Plain,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use genet_scripted_dom::ScriptedDom;
    use layout_dom_api::LayoutDomMut as _;

    #[test]
    fn a_field_says_what_goes_into_it() {
        let used = |attributes: &str| {
            let mut dom = ScriptedDom::new();
            let root = dom.document();
            dom.set_inner_html(root, &format!("<div {attributes}></div>"));
            let field = dom.dom_children(root).next().unwrap();
            let found = field_use(&WindowDom::document(&dom), dom.opaque_id(field));
            (found.purpose, found.asks_for)
        };
        for (attributes, purpose, asks_for) in [
            ("role=textbox", TextPurpose::Plain, None),
            ("role=searchbox", TextPurpose::Search, None),
            ("role=spinbutton", TextPurpose::Number, None),
            (
                "role=textbox data-cambium-secret",
                TextPurpose::Password,
                None,
            ),
            (
                "role=textbox autocomplete=tel",
                TextPurpose::Phone,
                Some(FieldPurpose::Telephone),
            ),
            (
                "role=spinbutton autocomplete=bday-year",
                TextPurpose::Number,
                Some(FieldPurpose::BirthYear),
            ),
            (
                "role=textbox autocomplete=new-password data-cambium-secret",
                TextPurpose::Password,
                Some(FieldPurpose::NewPassword),
            ),
            (
                "role=textbox autocomplete=family-name",
                TextPurpose::Plain,
                Some(FieldPurpose::FamilyName),
            ),
            ("role=textbox autocomplete=on", TextPurpose::Plain, None),
        ] {
            assert_eq!(used(attributes), (purpose, asks_for), "{attributes}");
        }
        let dom = ScriptedDom::new();
        let nowhere = field_use(&WindowDom::document(&dom), u64::MAX);
        assert_eq!(nowhere, FieldUse::default());
    }
}
