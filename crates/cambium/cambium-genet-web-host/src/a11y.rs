use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use cambium_rootstock::{
    A11yAction, A11yRequest, Accessibility, LeafRegistry, OwnedLayout, WindowDom,
};
use wasm_bindgen::JsCast;
use web_sys::{Document, Element, HtmlCanvasElement, HtmlElement, Text};

use crate::mirror::{self, MirrorNode};
use cambium_rootstock::{
    A11yAdapterState, A11yPublication, A11yPublicationOutcome, A11yPublicationRefusal,
    A11yPublicationSkip, A11ySync,
};

mod fields;
mod labels;
mod stops;
pub(crate) use fields::{Field, Held};
use labels::{LabelPublication, SyncInputs};
use stops::Stops;

pub(crate) const NODE_ATTR: &str = "data-node";
const MIRRORED_STYLE: &str = "position:absolute;margin:0;padding:0;";

#[derive(Clone)]
pub(crate) struct MirrorHandle {
    pub root: HtmlElement,
    pub moving: Rc<Cell<bool>>,
    shared: Rc<RefCell<Shared>>,
}

#[derive(Default)]
struct Shared {
    requests: HashMap<u64, A11yRequest>,
    presses: HashMap<u64, A11yAction>,
    elements: HashMap<u64, HtmlElement>,
    fields: HashMap<u64, Field>,
    focused: Option<HtmlElement>,
    stops: Stops,
}

impl Shared {
    fn id_of(&self, element: &Element) -> Option<u64> {
        let id = element.get_attribute(NODE_ATTR)?.parse().ok()?;
        self.elements
            .get(&id)?
            .is_same_node(Some(element.as_ref()))
            .then_some(id)
    }

    fn has_focus_in(&self, element: &Element) -> bool {
        let focused = self.focused.as_ref();
        focused.is_some_and(|focused| element.contains(Some(focused.as_ref())))
    }

    fn clear(&mut self, root: &HtmlElement) {
        let mut stops = std::mem::take(&mut self.stops);
        stops.set(vec![root.clone()]);
        *self = Self {
            stops,
            ..Self::default()
        };
    }
}

impl MirrorHandle {
    pub fn request_of(
        &self,
        event_target: Option<web_sys::EventTarget>,
        action: A11yAction,
    ) -> Option<A11yRequest> {
        let element = self.mirrored_at(event_target)?;
        let shared = self.shared.borrow();
        let mut request = shared.requests.get(&shared.id_of(&element)?)?.clone();
        request.action = action;
        Some(request)
    }

    pub fn press_of(&self, event_target: Option<web_sys::EventTarget>) -> Option<A11yRequest> {
        let shared = self.shared.borrow();
        let mut at = self.mirrored_at(event_target);
        while let Some(element) = at {
            let id = shared.id_of(&element)?;
            if let Some(press) = shared.presses.get(&id) {
                let mut request = shared.requests.get(&id)?.clone();
                request.action = press.clone();
                return Some(request);
            }
            at = element
                .parent_element()
                .filter(|parent| parent.has_attribute(NODE_ATTR));
        }
        None
    }

    fn mirrored_at(&self, event_target: Option<web_sys::EventTarget>) -> Option<Element> {
        let element = event_target?.dyn_into::<Element>().ok()?;
        let element = element.closest(&format!("[{NODE_ATTR}]")).ok()??;
        self.root
            .contains(Some(element.as_ref()))
            .then_some(element)
    }

    pub fn take_focus(&self) {
        let element = self
            .shared
            .borrow()
            .focused
            .clone()
            .unwrap_or_else(|| self.root.clone());
        self.moving.set(true);
        let options = web_sys::FocusOptions::new();
        options.set_prevent_scroll(true);
        let _ = element.focus_with_options(&options);
        self.moving.set(false);
    }

    pub fn leave(&self, exit: cambium::FocusExit) {
        self.shared.borrow_mut().stops.leave(exit);
    }
}

#[derive(Clone, Default, PartialEq)]
struct Written {
    attrs: Vec<(&'static str, String)>,
    text: Option<String>,
    rect: Option<[f32; 4]>,
    focusable: bool,
}

struct Mirrored {
    element: HtmlElement,
    field: Option<Field>,
    text: Option<Text>,
    written: Written,
}

pub struct DomAccessibility {
    canvas: HtmlCanvasElement,
    document: Document,
    handle: MirrorHandle,
    elements: HashMap<u64, Mirrored>,
    focus: Option<u64>,
    /// The focused element had to be made anew.
    focus_lost: bool,
    labels: Option<LabelPublication>,
}

impl Drop for DomAccessibility {
    fn drop(&mut self) {
        self.handle.root.remove();
        self.handle.shared.borrow_mut().clear(&self.handle.root);
    }
}

impl DomAccessibility {
    pub fn new(canvas: HtmlCanvasElement, label: impl Into<String>) -> Result<Self, String> {
        let document = canvas
            .owner_document()
            .ok_or("the canvas has no document")?;
        let root: HtmlElement = document
            .create_element("div")
            .map_err(|_| "could not create the mirror")?
            .unchecked_into();
        root.set_attribute("role", "region")
            .map_err(|_| "could not configure the mirror")?;
        root.set_attribute("aria-label", &label.into())
            .map_err(|_| "could not configure the mirror")?;
        root.set_attribute("data-cambium-mirror", "")
            .map_err(|_| "could not configure the mirror")?;
        let _ = root.style().set_css_text(
            "position:absolute;margin:0;padding:0;border:0;overflow:clip;\
             pointer-events:none;opacity:0;",
        );
        let parent = canvas
            .parent_node()
            .ok_or("the canvas is not in the page")?;
        parent
            .insert_before(&root, canvas.next_sibling().as_ref())
            .map_err(|_| "could not place the mirror")?;
        if canvas.set_attribute("aria-hidden", "true").is_err() {
            root.remove();
            return Err("could not configure the canvas accessibility".into());
        }
        let mut shared = Shared::default();
        shared.clear(&root);
        Ok(Self {
            canvas,
            document,
            handle: MirrorHandle {
                root,
                moving: Rc::new(Cell::new(false)),
                shared: Rc::new(RefCell::new(shared)),
            },
            elements: HashMap::new(),
            focus: None,
            focus_lost: false,
            labels: None,
        })
    }

    pub(crate) fn handle(&self) -> MirrorHandle {
        self.handle.clone()
    }

    fn clear_publication(&mut self) {
        self.labels = None;
        for (_, old) in self.elements.drain() {
            old.element.remove();
        }
        self.handle.shared.borrow_mut().clear(&self.handle.root);
        self.focus = None;
    }

    fn cover_canvas(&self) -> Result<(), wasm_bindgen::JsValue> {
        let root = &self.handle.root;
        let canvas = self.canvas.get_bounding_client_rect();
        let here = root.get_bounding_client_rect();
        let style = root.style();
        let left = root.offset_left() as f64 + canvas.left() - here.left();
        let top = root.offset_top() as f64 + canvas.top() - here.top();
        for (property, value) in [
            ("left", left),
            ("top", top),
            ("width", canvas.width()),
            ("height", canvas.height()),
        ] {
            let value = format!("{value}px");
            if style.get_property_value(property)? != value {
                style.set_property(property, &value)?;
            }
        }
        Ok(())
    }

    fn write(
        &mut self,
        parent: &HtmlElement,
        nodes: &[MirrorNode],
        live: &mut HashSet<u64>,
    ) -> Result<(), wasm_bindgen::JsValue> {
        let text_node = |element: &HtmlElement| {
            element
                .first_child()
                .filter(|child| child.node_type() == web_sys::Node::TEXT_NODE)
        };
        let mut cursor = match text_node(parent) {
            Some(text) => text.next_sibling(),
            None => parent.first_child(),
        };
        for node in nodes {
            live.insert(node.id);
            let kind_of = |old: &Mirrored| old.field.as_ref().map(|field| field.kind);
            if self
                .elements
                .get(&node.id)
                .is_some_and(|old| kind_of(old) != node.field)
                && let Some(old) = self.elements.remove(&node.id)
            {
                if cursor
                    .as_ref()
                    .is_some_and(|at| at.is_same_node(Some(old.element.as_ref())))
                {
                    cursor = old.element.next_sibling();
                }
                self.focus_lost |= self.handle.shared.borrow().has_focus_in(&old.element);
                old.element.remove();
            }
            let mirrored = mirrored(&mut self.elements, &self.document, node)?;
            let element = mirrored.element.clone();
            let wanted = Written {
                attrs: node.attrs.clone(),
                text: node.text.clone(),
                rect: node.rect,
                focusable: node.focusable,
            };
            if mirrored.written != wanted {
                update(&self.document, mirrored, &wanted)?;
                mirrored.written = wanted;
            }
            let in_place = cursor
                .as_ref()
                .is_some_and(|at| at.is_same_node(Some(element.as_ref())));
            if !in_place {
                parent.insert_before(&element, cursor.as_ref())?;
            }
            cursor = element.next_sibling();
            self.write(&element, &node.children, live)?;
        }
        Ok(())
    }
}

fn mirrored<'a>(
    elements: &'a mut HashMap<u64, Mirrored>,
    document: &Document,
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

fn update(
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

impl Accessibility for DomAccessibility {
    fn moving_interval(&self) -> std::time::Duration {
        std::time::Duration::from_millis(250)
    }

    fn adapter_state(&self) -> A11yAdapterState {
        if self.canvas.is_connected()
            && self.handle.root.is_connected()
            && self
                .canvas
                .parent_node()
                .zip(self.handle.root.parent_node())
                .is_some_and(|(canvas, root)| canvas.is_same_node(Some(&root)))
        {
            A11yAdapterState::Installed
        } else {
            A11yAdapterState::Detached
        }
    }

    fn sync(
        &mut self,
        owner: &cambium_rootstock::A11yOwner,
        dom: &WindowDom<'_>,
        layout: &OwnedLayout,
        leaves: &LeafRegistry<u64>,
        producers: &cambium_rootstock::ProducerRegistry,
        focus: Option<u64>,
        layout_scale: f64,
    ) -> A11ySync {
        let attached = self.adapter_state() == A11yAdapterState::Installed;
        if !owner.is_live() {
            self.clear_publication();
            return A11ySync {
                requests: Vec::new(),
                publication: A11yPublication::skipped(
                    if attached {
                        A11yAdapterState::Installed
                    } else {
                        A11yAdapterState::Detached
                    },
                    A11yPublicationSkip::OwnerEnded,
                ),
            };
        }
        if !attached {
            self.clear_publication();
            return A11ySync {
                requests: Vec::new(),
                publication: A11yPublication::refused(
                    A11yAdapterState::Detached,
                    A11yPublicationRefusal::DetachedMirror,
                ),
            };
        }
        if self.cover_canvas().is_err() {
            self.clear_publication();
            return A11ySync {
                requests: Vec::new(),
                publication: A11yPublication::refused(
                    A11yAdapterState::Installed,
                    A11yPublicationRefusal::DomWrite,
                ),
            };
        }
        let device = web_sys::window().map_or(1.0, |window| window.device_pixel_ratio());
        let scale = (layout_scale / device) as f32;
        let mut source = leaves
            .is_empty()
            .then(|| producers.producer_label_revision(dom))
            .flatten();
        let inputs = SyncInputs {
            owner,
            dom,
            layout,
            leaves,
            producers,
            focus,
            scale,
        };
        if let Some(sync) = self.sync_labels_only(&inputs, &mut source) {
            return sync;
        }
        let retained = self.retain_document(&inputs, source.as_ref());
        let fresh;
        let (projection, plan) = match &retained {
            Some(kept) => (&kept.projection, &kept.plan),
            None => {
                let projection =
                    cambium_rootstock::project_semantics(dom, layout, leaves, producers, focus);
                let plan = mirror::plan(&projection, scale);
                fresh = (projection, plan);
                (&fresh.0, &fresh.1)
            },
        };
        let mut prior_list = self.labels.take().and_then(|publication| publication.list);
        let requests = match projection.publication_envelopes(owner, dom, leaves, producers) {
            Ok(bindings) => bindings.requests,
            Err(_) => {
                self.clear_publication();
                return A11ySync {
                    requests: Vec::new(),
                    publication: A11yPublication::refused(
                        A11yAdapterState::Installed,
                        A11yPublicationRefusal::InvalidBindings,
                    ),
                };
            },
        };
        let root = self.handle.root.clone();
        let active_before = self.document.active_element();
        let held_before = active_before.as_ref().is_some_and(|active| {
            active.is_same_node(Some(self.canvas.as_ref())) || root.contains(Some(active.as_ref()))
        });
        self.focus_lost = false;
        {
            let shared = self.handle.shared.borrow();
            for (id, old) in &shared.requests {
                if requests
                    .get(id)
                    .is_none_or(|new| !old.same_publication_target(new))
                {
                    if let Some(old) = self.elements.remove(id) {
                        self.focus_lost |= shared.has_focus_in(&old.element);
                        old.element.remove();
                    }
                }
            }
        }
        let mut live = HashSet::new();
        if self.write(&root, plan, &mut live).is_err() {
            self.clear_publication();
            return A11ySync {
                requests: Vec::new(),
                publication: A11yPublication::refused(
                    A11yAdapterState::Installed,
                    A11yPublicationRefusal::DomWrite,
                ),
            };
        }
        let settled = self
            .settle_list(&mut prior_list, retained.as_ref(), source.as_ref(), &live)
            .and_then(|()| {
                if !projection.producer_issues.is_empty() {
                    return Ok(());
                }
                let kept = prior_list.take().filter(|_| retained.is_some());
                self.record_labels(&inputs, source, kept, projection, plan, &live)
            });
        if settled.is_err() {
            self.clear_publication();
            return A11ySync {
                requests: Vec::new(),
                publication: A11yPublication::refused(
                    A11yAdapterState::Installed,
                    A11yPublicationRefusal::DomWrite,
                ),
            };
        }
        let focus = focus.map(|_| projection.tree.focus.0);
        let element = |id: u64| self.elements.get(&id).map(|m| m.element.clone());
        let focused = focus.and_then(element);
        let ends = match mirror::ends(plan, &mirror::passed_over(dom)) {
            Some(ends) => ends.into_iter().filter_map(element).collect(),
            None => vec![root],
        };
        {
            let mut shared = self.handle.shared.borrow_mut();
            shared.elements = requests
                .keys()
                .filter_map(|id| {
                    self.elements
                        .get(id)
                        .map(|element| (*id, element.element.clone()))
                })
                .collect();
            let fields = self.elements.iter();
            shared.fields = fields
                .filter_map(|(id, mirrored)| Some((*id, mirrored.field.clone()?)))
                .collect();
            shared.requests = requests;
            shared.presses = mirror::presses(plan);
            shared.stops.set(ends);
            shared.focused = focused;
        }
        if focus != self.focus || self.focus_lost {
            self.focus = focus;
            let active = self.document.active_element();
            let holds = active.as_ref().is_some_and(|active| {
                active.is_same_node(Some(self.canvas.as_ref()))
                    || self.handle.root.contains(Some(active.as_ref()))
            });
            if held_before || holds {
                self.handle.take_focus();
            }
        }
        A11ySync {
            requests: Vec::new(),
            publication: A11yPublication {
                adapter: A11yAdapterState::Installed,
                outcome: A11yPublicationOutcome::Mirrored {
                    nodes: self.elements.len(),
                    contribution_issues: projection.producer_issues.len(),
                },
            },
        }
    }
}
