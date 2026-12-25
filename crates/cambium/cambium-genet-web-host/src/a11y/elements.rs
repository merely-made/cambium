//! The elements of the mirror and what is written on them.
use std::collections::HashMap;

use wasm_bindgen::JsCast;
use web_sys::{Document, HtmlElement, Text};

use super::{Field, NODE_ATTR, fields};
use crate::mirror::MirrorNode;

const MIRRORED_STYLE: &str = "position:absolute;margin:0;padding:0;";

/// What the ids of the elements begin with. Two apps in one page keep theirs apart.
pub(super) struct Ids(String);

impl Ids {
    pub fn unused(document: &Document) -> Self {
        let mut names = (1..).map(|n: u32| format!("cambium-mirror-{n}"));
        let free = names.find(|name| document.get_element_by_id(name).is_none());
        Self(free.expect("a page has fewer mirrors"))
    }

    pub fn root(&self) -> &str {
        &self.0
    }

    fn of(&self, node: u64) -> String {
        format!("{}-{node}", self.0)
    }
}

#[derive(Clone, Default, PartialEq)]
pub(super) struct Written {
    pub attrs: Vec<(&'static str, String)>,
    pub text: Option<String>,
    pub rect: Option<[f32; 4]>,
    pub focusable: bool,
}

impl Written {
    pub fn of(node: &MirrorNode, ids: &Ids) -> Self {
        let related = node.related.iter().map(|(name, nodes)| {
            let named: Vec<_> = nodes.iter().map(|node| ids.of(*node)).collect();
            (*name, named.join(" "))
        });
        Self {
            attrs: node.attrs.iter().cloned().chain(related).collect(),
            text: node.text.clone(),
            rect: node.rect,
            focusable: node.focusable,
        }
    }
}

pub(super) struct Mirrored {
    pub element: HtmlElement,
    pub field: Option<Field>,
    pub text: Option<Text>,
    pub written: Written,
}

pub(super) fn mirrored<'a>(
    elements: &'a mut HashMap<u64, Mirrored>,
    document: &Document,
    ids: &Ids,
    node: &MirrorNode,
) -> Result<&'a mut Mirrored, wasm_bindgen::JsValue> {
    let id = node.id;
    if let std::collections::hash_map::Entry::Vacant(entry) = elements.entry(id) {
        let field = node
            .field
            .map(|kind| Field::new(document, kind))
            .transpose()?;
        let element: HtmlElement = match &field {
            Some(field) => {
                let element = field.element().clone();
                // Without this the browser would stop at every field.
                element.set_attribute("tabindex", "-1")?;
                element
            },
            None => document.create_element("div")?.unchecked_into(),
        };
        element.set_attribute(NODE_ATTR, &id.to_string())?;
        element.set_attribute("id", &ids.of(id))?;
        let plain = if field.is_some() { fields::PLAIN } else { "" };
        element
            .style()
            .set_css_text(&format!("{MIRRORED_STYLE}{plain}"));
        entry.insert(Mirrored {
            element,
            field,
            text: None,
            written: Written::default(),
        });
    }
    Ok(elements.get_mut(&id).expect("inserted mirror element"))
}

pub(super) fn update(
    document: &Document,
    mirrored: &mut Mirrored,
    wanted: &Written,
) -> Result<(), wasm_bindgen::JsValue> {
    let element = &mirrored.element;
    let old = &mirrored.written;
    for (name, _) in &old.attrs {
        if !wanted.attrs.iter().any(|(key, _)| key == name) {
            element.remove_attribute(name)?;
        }
    }
    for (name, value) in &wanted.attrs {
        if !old
            .attrs
            .iter()
            .any(|(key, old)| key == name && old == value)
        {
            element.set_attribute(name, value)?;
        }
    }
    if let Some(field) = &mirrored.field {
        if old.text != wanted.text {
            field.write_app_text(wanted.text.as_deref().unwrap_or(""));
        }
        if old.rect != wanted.rect {
            field.place(wanted.rect)?;
        }
    } else if old.text != wanted.text {
        match (&mirrored.text, &wanted.text) {
            (Some(node), Some(text)) => node.set_data(text),
            (None, Some(text)) => {
                let node = document.create_text_node(text);
                element.insert_before(&node, element.first_child().as_ref())?;
                mirrored.text = Some(node);
            },
            (Some(node), None) => {
                element.remove_child(node)?;
                mirrored.text = None;
            },
            (None, None) => {},
        }
    }
    if old.rect != wanted.rect && mirrored.field.is_none() {
        let [x, y, width, height] = wanted.rect.unwrap_or_default();
        element.style().set_css_text(&format!(
            "{MIRRORED_STYLE}left:{x}px;top:{y}px;width:{width}px;height:{height}px;"
        ));
    }
    if old.focusable != wanted.focusable && mirrored.field.is_none() {
        if wanted.focusable {
            element.set_attribute("tabindex", "-1")?;
        } else {
            element.remove_attribute("tabindex")?;
        }
    }
    Ok(())
}
