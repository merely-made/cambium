use core::marker::PhantomData;
use std::rc::Rc;
use std::time::Duration;

use genet_scripted_dom::NodeId;
use layout_dom_api::LayoutDom;
use meristem::{MessageCtx, MessageResult, Mut, View, ViewId, ViewMarker, ViewPathTracker};

use crate::pod::GenetElement;
use crate::propagation::EditProgress;
use crate::{ElementView, GenetCtx, OptionalAction, SharedClipboard, TextCommand};

const ON_KEY_ID: ViewId = ViewId::new(0x78C7_6F33);

#[derive(Clone, Debug)]
pub enum Key {
    Character(String),
    Named(NamedKey),
    Composition(CompositionEvent),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CompositionEvent {
    Enabled,
    Preedit {
        text: String,
        selection: Option<(usize, usize)>,
    },
    Commit(String),
    Disabled,
}

macro_rules! named_keys {
    ($($key:ident)*) => {
        /// The keys that a control can listen to, by the names UI Events gives them.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum NamedKey {
            $($key,)*
            Other,
        }

        impl NamedKey {
            /// All but `Other`.
            pub const ALL: &'static [Self] = &[$(Self::$key),*];

            pub fn from_name(name: &str) -> Option<Self> {
                match name {
                    $(stringify!($key) => Some(Self::$key),)*
                    _ => None,
                }
            }
        }
    };
}

named_keys! {
    Backspace Enter Tab Escape Space
    ArrowLeft ArrowRight ArrowUp ArrowDown
    Delete Home End F2 F10 ContextMenu Alt PageUp PageDown Insert
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub meta: bool,
}

#[derive(Clone, Debug)]
pub struct KeyEvent {
    pub key: Key,
    pub mods: Modifiers,
    pub prop: crate::Propagation,
    edit: Option<Rc<TextCommand>>,
    clipboard: Option<SharedClipboard>,
    time: Option<Duration>,
}

impl KeyEvent {
    pub fn new(key: Key) -> Self {
        Self::with_mods(key, Modifiers::default())
    }

    pub fn with_mods(key: Key, mods: Modifiers) -> Self {
        Self {
            key,
            mods,
            prop: crate::Propagation::new(),
            edit: None,
            clipboard: None,
            time: None,
        }
    }

    /// Whether Ctrl, Alt or Meta is held, so that the key belongs to a command.
    pub fn is_shortcut(&self) -> bool {
        self.mods.ctrl || self.mods.alt || self.mods.meta
    }

    /// The key for whoever reads along the lines: Right goes on and Left goes back. The two change
    /// places in a part of the window that reads from right to left.
    pub fn reading_key(&self) -> Option<NamedKey> {
        let Key::Named(key) = self.key else {
            return None;
        };
        Some(match key {
            NamedKey::ArrowLeft if self.prop.reads_right_to_left() => NamedKey::ArrowRight,
            NamedKey::ArrowRight if self.prop.reads_right_to_left() => NamedKey::ArrowLeft,
            key => key,
        })
    }

    /// Whether the key presses a button: Enter or Space, and no shortcut.
    pub fn presses(&self) -> bool {
        matches!(self.key, Key::Named(NamedKey::Enter | NamedKey::Space)) && !self.is_shortcut()
    }

    /// When the key was pressed, by the host's own clock. A control that waits for more letters
    /// goes by this.
    #[must_use]
    pub fn with_time(self, time: Duration) -> Self {
        Self {
            time: Some(time),
            ..self
        }
    }

    pub fn time(&self) -> Option<Duration> {
        self.time
    }

    /// The clipboard that copy, cut and paste use. The host brings it.
    #[must_use]
    pub fn with_clipboard(self, clipboard: SharedClipboard) -> Self {
        Self {
            clipboard: Some(clipboard),
            ..self
        }
    }

    pub fn clipboard(&self) -> Option<&SharedClipboard> {
        self.clipboard.as_ref()
    }

    pub(crate) fn carrying(edit: TextCommand) -> Self {
        Self {
            edit: Some(Rc::new(edit)),
            ..Self::new(Key::Named(NamedKey::Other))
        }
    }

    pub(crate) fn carries_edit(&self) -> bool {
        self.edit.is_some()
    }

    /// Whether a request puts another text in place of all there is.
    pub(crate) fn replaces_all(&self) -> bool {
        matches!(self.edit.as_deref(), Some(TextCommand::ReplaceAll(_)))
    }

    pub(crate) fn take_edit(&self) -> Option<TextCommand> {
        let edit = self.edit.as_deref()?;
        (self.prop.edit() == EditProgress::Offered).then(|| {
            self.prop.set_edit(EditProgress::Taken);
            edit.clone()
        })
    }

    pub fn stop_propagation(&self) {
        self.prop.stop_propagation();
    }

    pub fn stop_immediate_propagation(&self) {
        self.prop.stop_immediate_propagation();
    }

    pub fn prevent_default(&self) {
        self.prop.prevent_default();
    }
}

pub struct OnKey<V, State, Action, F> {
    child: V,
    handler: F,
    capture: bool,
    focusable: bool,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<V, State, Action, F> OnKey<V, State, Action, F> {
    pub fn capture(mut self, value: bool) -> Self {
        self.capture = value;
        self
    }

    pub fn focusable(mut self, value: bool) -> Self {
        self.focusable = value;
        self
    }
}

impl<Seq, State, Action, F> OnKey<crate::El<Seq, State, Action>, State, Action, F> {
    pub fn attr(mut self, name: impl Into<String>, value: impl Into<crate::AttrValue>) -> Self {
        self.child = self.child.attr(name, value);
        self
    }
}

pub fn on_key<V, State, Action, OA, F>(child: V, handler: F) -> OnKey<V, State, Action, F>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
    OA: OptionalAction<Action>,
    F: Fn(&mut State, KeyEvent) -> OA + 'static,
{
    OnKey {
        child,
        handler,
        capture: false,
        focusable: true,
        phantom: PhantomData,
    }
}

pub struct OnKeyState<S> {
    child_state: S,
    node: NodeId,
    path: Vec<ViewId>,
}

impl<V, State, Action, F> ViewMarker for OnKey<V, State, Action, F> {}

impl<V, State, Action, OA, F> View<State, Action, GenetCtx> for OnKey<V, State, Action, F>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
    OA: OptionalAction<Action>,
    F: Fn(&mut State, KeyEvent) -> OA + 'static,
{
    type ViewState = OnKeyState<V::ViewState>;

    type Element = GenetElement;

    fn build(&self, ctx: &mut GenetCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        ctx.with_id(ON_KEY_ID, |ctx| {
            let (element, child_state) = self.child.build(ctx, app_state);
            let node = element.node;
            let path = ctx.view_path().to_vec();
            ctx.register_key(node, path.clone(), self.capture, self.focusable);
            if self.focusable {
                ctx.mark_focusable(node);
            }
            (
                element,
                OnKeyState {
                    child_state,
                    node,
                    path,
                },
            )
        })
    }

    fn rebuild(
        &self,
        prev: &Self,
        view_state: &mut Self::ViewState,
        ctx: &mut GenetCtx,
        mut element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) {
        ctx.with_id(ON_KEY_ID, |ctx| {
            let prev_node = view_state.node;
            self.child.rebuild(
                &prev.child,
                &mut view_state.child_state,
                ctx,
                element.reborrow_mut(),
                app_state,
            );
            let node = *element.node;
            if node != prev_node
                || ctx.view_path() != view_state.path.as_slice()
                || self.capture != prev.capture
                || self.focusable != prev.focusable
            {
                ctx.unregister_key(prev_node, &view_state.path);
                let path = ctx.view_path().to_vec();
                ctx.register_key(node, path.clone(), self.capture, self.focusable);
                if prev.focusable && !self.focusable && !ctx.is_focusable(prev_node) {
                    ctx.request_blur(prev_node);
                }
                if prev.focusable || self.focusable {
                    ctx.mark_focusable(node);
                }
                view_state.node = node;
                view_state.path = path;
            }
        });
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut GenetCtx,
        element: Mut<'_, Self::Element>,
    ) {
        ctx.with_id(ON_KEY_ID, |ctx| {
            ctx.unregister_key(view_state.node, &view_state.path);
            self.child
                .teardown(&mut view_state.child_state, ctx, element);
        });
    }

    fn message(
        &self,
        view_state: &mut Self::ViewState,
        message: &mut MessageCtx,
        element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        let Some(first) = message.take_first() else {
            return MessageResult::Stale;
        };
        if first != ON_KEY_ID {
            return MessageResult::Stale;
        }
        if message.remaining_path().is_empty() {
            match message.take_message::<KeyEvent>() {
                Some(event) => {
                    let propagation = event.prop.clone();
                    propagation.set_key_target(Some(view_state.node));
                    let action = (self.handler)(app_state, *event).action();
                    propagation.set_key_target(None);
                    match action {
                        Some(a) => MessageResult::Action(a),
                        None => MessageResult::Nop,
                    }
                },
                None => MessageResult::Stale,
            }
        } else {
            self.child
                .message(&mut view_state.child_state, message, element, app_state)
        }
    }
}

impl<V, State, Action, OA, F> ElementView<State, Action> for OnKey<V, State, Action, F>
where
    State: 'static,
    Action: 'static,
    V: ElementView<State, Action>,
    OA: OptionalAction<Action>,
    F: Fn(&mut State, KeyEvent) -> OA + 'static,
{
}
