use crate::ids::AttrValue;
use crate::pod::GenetElement;
use crate::{GenetChildrenSplice, GenetCtx, attr_qual, html_qual};
use layout_dom_api::LayoutDomMut;
use meristem::{
    AnyView, AppendVec, MessageCtx, MessageResult, Mut, View, ViewMarker, ViewSequence,
};

pub use crate::pod::GenetElement as Element;

pub trait ElementView<State: 'static, Action>:
    View<State, Action, GenetCtx, Element = GenetElement>
{
}

pub struct El<Seq, State, Action> {
    name: String,
    children: Seq,
    attrs: Vec<(String, AttrValue)>,
    phantom: core::marker::PhantomData<fn() -> (State, Action)>,
}

pub fn el<Seq, State, Action>(name: impl Into<String>, children: Seq) -> El<Seq, State, Action>
where
    State: 'static,
    Action: 'static,
    Seq: ViewSequence<State, Action, GenetCtx, GenetElement>,
{
    El {
        name: name.into(),
        children,
        attrs: Vec::new(),
        phantom: core::marker::PhantomData,
    }
}

impl<Seq, State, Action> El<Seq, State, Action> {
    /// What an attribute says, unless it names parts by their ids.
    pub(crate) fn text_of(&self, name: &str) -> Option<&str> {
        let mut attrs = self.attrs.iter();
        attrs.find(|(known, _)| known == name)?.1.text()
    }

    #[must_use]
    pub fn append_style(mut self, declarations: impl AsRef<str>) -> Self {
        let declarations = declarations.as_ref().trim();
        if declarations.is_empty() {
            return self;
        }
        let mut attrs = self.attrs.iter_mut();
        let style = attrs.find(|(name, _)| name == "style");
        if let Some(style) = style.and_then(|(_, style)| style.text_mut()) {
            if !style.trim_end().ends_with(';') {
                style.push(';');
            }
            style.push(' ');
            style.push_str(declarations);
        } else {
            self.attrs.push(("style".into(), declarations.into()));
        }
        self
    }
    #[must_use]
    pub fn attr(mut self, name: impl Into<String>, value: impl Into<AttrValue>) -> Self {
        let name = name.into();
        let value = value.into();
        if let Some(existing) = self.attrs.iter_mut().find(|(n, _)| *n == name) {
            existing.1 = value;
        } else {
            self.attrs.push((name, value));
        }
        self
    }
}

pub struct ElementState<SeqState> {
    seq_state: SeqState,
    children: Vec<GenetElement>,
    append_scratch: AppendVec<GenetElement>,
    vec_splice_scratch: Vec<GenetElement>,
}

fn apply_attr_diff(
    ctx: &GenetCtx,
    node: genet_scripted_dom::NodeId,
    prev: &[(String, AttrValue)],
    next: &[(String, AttrValue)],
) {
    let dom = ctx.dom();
    let mut dom = dom.borrow_mut();
    let moved = ctx.route_refresh_requested();
    for (name, value) in next {
        let old = prev.iter().find(|(n, _)| n == name).map(|(_, old)| old);
        if old == Some(value) && !(moved && value.has_ids()) {
            continue;
        }
        match value.resolve(ctx) {
            Some(value) => dom.set_attribute(node, attr_qual(name), &value),
            None if old.is_some() => dom.remove_attribute(node, attr_qual(name)),
            None => {},
        }
    }
    for (name, _) in prev {
        if !next.iter().any(|(n, _)| n == name) {
            dom.remove_attribute(node, attr_qual(name));
        }
    }
}

impl<Seq, State, Action> ViewMarker for El<Seq, State, Action> {}

impl<Seq, State, Action> View<State, Action, GenetCtx> for El<Seq, State, Action>
where
    State: 'static,
    Action: 'static,
    Seq: ViewSequence<State, Action, GenetCtx, GenetElement>,
{
    type Element = GenetElement;

    type ViewState = ElementState<Seq::SeqState>;

    fn build(&self, ctx: &mut GenetCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let dom = ctx.dom();
        let node = dom.borrow_mut().create_element(html_qual(&self.name));

        let mut append_scratch = AppendVec::default();
        let seq_state = self.children.seq_build(ctx, &mut append_scratch, app_state);
        let children: Vec<GenetElement> = append_scratch.into_inner();
        {
            let mut dom_mut = dom.borrow_mut();
            for child in &children {
                dom_mut.insert_before(node, child.node, None);
            }
        }

        apply_attr_diff(ctx, node, &[], &self.attrs);

        let state = ElementState {
            seq_state,
            children,
            append_scratch: AppendVec::default(),
            vec_splice_scratch: Vec::new(),
        };
        (GenetElement::new(node, dom), state)
    }

    fn rebuild(
        &self,
        prev: &Self,
        view_state: &mut Self::ViewState,
        ctx: &mut GenetCtx,
        element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) {
        let node = *element.node;
        let dom = element.dom.clone();

        let mut splice = GenetChildrenSplice::new(
            &mut view_state.append_scratch,
            &mut view_state.children,
            &mut view_state.vec_splice_scratch,
            node,
            dom.clone(),
            false,
        );
        self.children.seq_rebuild(
            &prev.children,
            &mut view_state.seq_state,
            ctx,
            &mut splice,
            app_state,
        );

        apply_attr_diff(ctx, node, &prev.attrs, &self.attrs);
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut GenetCtx,
        element: Mut<'_, Self::Element>,
    ) {
        let node = *element.node;
        let dom = element.dom.clone();
        let mut splice = GenetChildrenSplice::new(
            &mut view_state.append_scratch,
            &mut view_state.children,
            &mut view_state.vec_splice_scratch,
            node,
            dom,
            true,
        );
        self.children
            .seq_teardown(&mut view_state.seq_state, ctx, &mut splice);
    }

    fn message(
        &self,
        view_state: &mut Self::ViewState,
        message: &mut MessageCtx,
        element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        let node = *element.node;
        let dom = element.dom.clone();
        let mut splice = GenetChildrenSplice::new(
            &mut view_state.append_scratch,
            &mut view_state.children,
            &mut view_state.vec_splice_scratch,
            node,
            dom,
            false,
        );
        self.children
            .seq_message(&mut view_state.seq_state, message, &mut splice, app_state)
    }
}

impl<Seq, State, Action> ElementView<State, Action> for El<Seq, State, Action>
where
    State: 'static,
    Action: 'static,
    Seq: ViewSequence<State, Action, GenetCtx, GenetElement>,
{
}

/// A handler moves along when the view in the box becomes one of another kind.
impl<State: 'static, Action: 'static> ElementView<State, Action>
    for Box<dyn AnyView<State, Action, GenetCtx, GenetElement>>
{
}
