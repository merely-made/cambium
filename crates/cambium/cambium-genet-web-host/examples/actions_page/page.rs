use cambium::{
    AnyView, ContextMenuEvent, ExpandEvent, FocusScope, GenetCtx, GenetElement, HoverContent, Key,
    KeyEvent, LeafSignal, NamedKey, PointerClick, RadioGroup, SHELL_CSS, SelectState, Slider,
    StepEvent, TextInput, button, custom_leaf, el, focus_scope, focusable, lens, on_click,
    on_context_menu, on_dismiss, on_expand, on_hover_content, on_key, on_leaf, on_step, part,
    radio_group, select, slider, text_field_typed, textarea_typed, with_ids,
};
use cambium_rootstock::{AppCtx, FocusedTextSlot, Preferences, Runner};
use layout_dom_api::LayoutDom as _;
use sprigging::{Knob, KnobValue, Size};

pub const DIAL: u64 = 11;
pub const ROWS: usize = 30;
pub const NOTES: &str = "Cafe\u{301} \u{1f469}\u{200d}\u{1f4bb} \u{65e5}\u{672c}\n\
    \u{5e9}\u{5dc}\u{5d5}\u{5dd} abc\n\
    This line is long enough to wrap in its field.\n\nThe end";
pub const PASSWORD: &str = "correct horse";

pub struct Board {
    pub said: Vec<String>,
    pub level: Slider,
    pub copies: i32,
    pub open: bool,
    pub branch: bool,
    pub name: TextInput,
    pub notes: TextInput,
    pub code: TextInput,
    pub password: TextInput,
    pub gain: f32,
    pub tip: bool,
    /// How many dialogs are open.
    pub asks: usize,
    pub view: RadioGroup,
    pub size: SelectState,
    pub preferences: Preferences,
}

impl Default for Board {
    fn default() -> Self {
        let mut code = TextInput::new("CAT-014");
        code.set_read_only(true);
        let mut password = TextInput::new(PASSWORD);
        password.set_secret(true);
        Self {
            said: Vec::new(),
            level: Slider::default(),
            copies: 0,
            open: false,
            branch: false,
            name: TextInput::default(),
            notes: TextInput::new(NOTES),
            code,
            password,
            gain: 0.0,
            tip: false,
            asks: 0,
            view: RadioGroup::new(0),
            size: SelectState::new(1).with_label("Size"),
            preferences: Preferences::default(),
        }
    }
}

type Get = fn(&Board) -> &TextInput;
type GetMut = fn(&mut Board) -> &mut TextInput;

const FIELDS: [(&str, Get, GetMut); 4] = [
    ("name", |board| &board.name, |board| &mut board.name),
    ("notes", |board| &board.notes, |board| &mut board.notes),
    ("code", |board| &board.code, |board| &mut board.code),
    (
        "password",
        |board| &board.password,
        |board| &mut board.password,
    ),
];

/// The field that has the focus.
pub fn focused_text(runner: &Runner<Board, Logic, Child>) -> Option<FocusedTextSlot<Board>> {
    let node = runner.focus()?;
    let dom = runner.dom();
    let dom = dom.borrow();
    let id = dom.attribute(node, &Default::default(), &"id".into())?;
    let (_, get, get_mut) = FIELDS.into_iter().find(|(name, ..)| *name == id)?;
    Some(FocusedTextSlot {
        node,
        get: Box::new(get),
        get_mut: Box::new(get_mut),
    })
}

pub type Child = Box<dyn AnyView<Board, (), GenetCtx, GenetElement>>;
pub type Logic = fn(&Board) -> Child;

const SHEET: &str = "\
    :root { font-family: Roboto, sans-serif; font-size: 16px; color: #1d1d1f; background: #fafaf7; } \
    main { display: flex; flex-direction: column; gap: 8px; padding: 16px; } \
    [role=\"textbox\"] { width: 200px; height: 24px; border: 1px solid #888; } \
    .slider-track { position: relative; width: 200px; height: 24px; background: #ddd; } \
    .slider-thumb { width: 8px; height: 24px; background: #333; } \
    .item { width: 200px; height: 24px; background: #e8e4d8; } \
    .list { width: 200px; height: 72px; overflow-y: auto; } \
    .texts { position: absolute; left: 260px; top: 16px; } \
    .remove { position: absolute; left: 260px; top: 240px; } \
    .remove button { width: 80px; height: 24px; background: #e8e4d8; } \
    .size { position: absolute; left: 260px; top: 320px; width: 120px; } \
    .select-list { width: 120px; background: #e8e4d8; } \
    [role=\"tooltip\"] { width: 180px; height: 24px; background: #fff3c4; } \
    [role=\"dialog\"] { position: absolute; left: 500px; width: 200px; background: #dfe8f4; } \
    .looks { position: absolute; left: 500px; top: 16px; } \
    .card { width: 120px; height: 20px; margin-top: 8px; border-radius: 8px; \
        background: #fff; box-shadow: 0 4px 12px #0008; } \
    .preferences { position: absolute; left: 500px; top: 130px; width: 200px; height: 80px; } \
    @media (prefers-reduced-motion: reduce) { .preferences { width: 210px; } } \
    @media (prefers-contrast: more) { .preferences { height: 90px; } } \
    @media (forced-colors: active) { .preferences { height: 100px; } } \
    @media (prefers-color-scheme: dark) { .preferences { color: #fff; background: #1d1d1f; } } \
    [aria-multiline=\"true\"] { height: 96px; overflow-y: auto; white-space: pre-wrap; }";

pub fn sheet() -> String {
    format!("{SHELL_CSS} {SHEET}")
}

impl Board {
    fn say(&mut self, said: impl Into<String>) {
        self.said.push(said.into());
    }

    pub fn heard(&self) -> String {
        let from = self.said.len().saturating_sub(4);
        let numbered = self.said.iter().enumerate().skip(from);
        let lines: Vec<_> = numbered
            .map(|(n, said)| format!("{} {said}", n + 1))
            .collect();
        lines.join("; ")
    }
}

pub fn before_frame(ctx: &mut AppCtx<'_, Board, Logic, Child>) -> bool {
    if ctx.preferences_changed {
        let now = ctx.preferences;
        ctx.runner.update(|board| board.preferences = now);
    }
    let missing = !ctx.leaves.contains(&DIAL);
    if missing {
        ctx.leaves.insert(DIAL, Box::new(dial()));
    }
    missing
}

pub fn dial() -> Knob {
    Knob::new(Size {
        width: 48.0,
        height: 48.0,
    })
}

fn stepped(board: &mut Board, up: bool, by: &str) {
    board.copies += if up { 1 } else { -1 };
    let copies = board.copies;
    board.say(format!("copies {copies} by {by}"));
}

fn details(open: bool) -> Child {
    let row = el("div", "Details")
        .attr("id", "details")
        .attr("class", "item")
        .attr("role", "button")
        .attr("aria-expanded", open.to_string());
    Box::new(on_expand(
        on_click(focusable(row), |board: &mut Board, _: PointerClick| {
            board.open = !board.open;
            board.say("details clicked");
        }),
        |board: &mut Board, event: ExpandEvent| {
            board.open = event.expanded;
            let now = if event.expanded { "open" } else { "closed" };
            board.say(format!("details {now}"));
        },
    ))
}

fn branch(open: bool) -> Child {
    let row = el("div", "Branch")
        .attr("class", "item")
        .attr("role", "treeitem")
        .attr("aria-expanded", open.to_string());
    Box::new(
        el(
            "div",
            on_expand(focusable(row), |board: &mut Board, event: ExpandEvent| {
                board.branch = event.expanded;
                let now = if event.expanded { "open" } else { "closed" };
                board.say(format!("branch {now}"));
            }),
        )
        .attr("role", "tree")
        .attr("aria-label", "Outline"),
    )
}

fn copies(count: i32) -> Child {
    let spin = el("div", count.to_string())
        .attr("id", "copies")
        .attr("class", "item")
        .attr("role", "spinbutton")
        .attr("aria-label", "Copies")
        .attr("aria-valuenow", count.to_string())
        .attr("aria-valuemin", "-10")
        .attr("aria-valuemax", "10");
    Box::new(on_step(
        on_key(
            focusable(spin),
            |board: &mut Board, event: KeyEvent| match event.key {
                Key::Named(NamedKey::ArrowUp) => stepped(board, true, "key"),
                Key::Named(NamedKey::ArrowDown) => stepped(board, false, "key"),
                _ => {},
            },
        ),
        |board: &mut Board, event: StepEvent| {
            stepped(board, event == StepEvent::Increment, "step");
        },
    ))
}

fn gain() -> Child {
    let knob = custom_leaf::<Board, ()>(DIAL, 48, 48)
        .attr("id", "gain")
        .attr("aria-label", "Gain");
    Box::new(on_leaf(
        focusable(knob),
        |board: &mut Board, signal: LeafSignal| {
            if let Some(KnobValue(value)) = signal.get() {
                board.gain = *value;
            }
            let gain = board.gain;
            board.say(format!("gain {:?} {gain:.2}", signal.phase));
        },
    ))
}

fn texts() -> Child {
    let fields = (
        lens(
            |notes: &mut TextInput| {
                textarea_typed(notes)
                    .attr("id", "notes")
                    .attr("aria-label", "Notes")
            },
            |board: &mut Board| &mut board.notes,
        ),
        lens(
            |code: &mut TextInput| {
                text_field_typed(code)
                    .attr("id", "code")
                    .attr("aria-label", "Code")
            },
            |board: &mut Board| &mut board.code,
        ),
        lens(
            |password: &mut TextInput| {
                text_field_typed(password)
                    .attr("id", "password")
                    .attr("aria-label", "Password")
            },
            |board: &mut Board| &mut board.password,
        ),
    );
    Box::new(el("div", fields).attr("class", "texts"))
}

/// A button that says more about itself while the pointer rests on it, and then asks.
fn remove(tip: bool) -> Child {
    let about = el("div", "Nothing brings it back")
        .attr("id", part("about"))
        .attr("role", "tooltip");
    let about = if tip { about } else { about.attr("hidden", "") };
    let remove = button("Delete", |board: &mut Board, _: PointerClick| {
        board.asks = 1;
        board.say("delete clicked");
    })
    .attr("aria-describedby", part("about"));
    Box::new(with_ids(on_hover_content(
        el("div", (remove, about)).attr("class", "remove"),
        |board: &mut Board, content: HoverContent| board.tip = content.shown,
    )))
}

/// Closes with Escape, to the one below it.
fn dialog(depth: usize, label: &'static str, content: Child) -> Child {
    let panel = el("div", content)
        .attr("role", "dialog")
        .attr("aria-label", label)
        .attr("style", format!("top:{}px", 100 * depth));
    Box::new(on_dismiss(
        focus_scope(panel, FocusScope::modal()),
        move |board: &mut Board, _| board.asks = depth - 1,
    ))
}

fn dialogs(open: usize) -> Vec<Child> {
    let mut dialogs = Vec::new();
    if open > 0 {
        let keep = button("Keep", |board: &mut Board, _: PointerClick| board.asks = 0);
        let why = button("Why", |board: &mut Board, _: PointerClick| board.asks = 2);
        let answers = Box::new(el("div", (keep, why)));
        dialogs.push(dialog(1, "Delete the board?", answers));
    }
    if open > 1 {
        dialogs.push(dialog(2, "Reasons", Box::new(el("p", "It is old."))));
    }
    dialogs
}

/// A select box, and words that no element says.
fn size() -> Child {
    let sizes = lens(
        |size: &mut SelectState| select(size, &["Small", "Medium", "Large"]),
        |board: &mut Board| &mut board.size,
    );
    Box::new(el("div", (sizes, el("div", "Nothing is lost"))).attr("class", "size"))
}

fn preferences(now: &Preferences) -> Child {
    Box::new(
        el("div", format!("{now:?}"))
            .attr("class", "preferences")
            .attr("role", "group")
            .attr("aria-label", "Preferences"),
    )
}

fn looks() -> Child {
    let card = el("div", ())
        .attr("class", "card")
        .attr("role", "group")
        .attr("aria-label", "Card");
    let views = lens(
        |view: &mut RadioGroup| radio_group(view, &["Map", "List"]),
        |board: &mut Board| &mut board.view,
    );
    Box::new(el("div", (views, card)).attr("class", "looks"))
}

pub fn page(board: &Board) -> Child {
    let file = el("div", "File")
        .attr("id", "file")
        .attr("class", "item")
        .attr("role", "group")
        .attr("aria-label", "File");
    let rows: Vec<_> = (1..=ROWS)
        .map(|row| el::<_, Board, ()>("li", format!("Row {row}")).attr("id", format!("row{row}")))
        .collect();
    Box::new(
        el(
            "main",
            (
                button("Save", |board: &mut Board, _: PointerClick| {
                    board.say("save clicked");
                })
                .attr("id", "save"),
                button("Locked", |board: &mut Board, _: PointerClick| {
                    board.say("locked clicked");
                })
                .attr("aria-disabled", "true"),
                el(
                    "div",
                    button("Behind", |board: &mut Board, _: PointerClick| {
                        board.say("behind clicked");
                    }),
                )
                .attr("inert", ""),
                details(board.open),
                branch(board.branch),
                lens(
                    |level: &mut Slider| slider(level),
                    |board: &mut Board| &mut board.level,
                ),
                copies(board.copies),
                lens(
                    |name: &mut TextInput| {
                        text_field_typed(name)
                            .attr("id", "name")
                            .attr("aria-label", "Name")
                    },
                    |board: &mut Board| &mut board.name,
                ),
                (texts(), remove(board.tip), size(), dialogs(board.asks)),
                on_context_menu(
                    focusable(file),
                    |board: &mut Board, event: ContextMenuEvent| {
                        let (x, y) = event.local;
                        board.say(format!("menu at {x:.0},{y:.0}"));
                    },
                ),
                gain(),
                el("ul", rows).attr("class", "list"),
                (
                    el("p", board.heard())
                        .attr("id", "said")
                        .attr("role", "status"),
                    looks(),
                    preferences(&board.preferences),
                ),
            ),
        )
        .attr("lang", "en"),
    )
}
