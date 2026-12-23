use cambium::{
    AnyView, ContextMenuEvent, ExpandEvent, GenetCtx, GenetElement, Key, KeyEvent, LeafSignal,
    NamedKey, PointerClick, Slider, StepEvent, TextInput, button, custom_leaf, el, focusable, lens,
    on_click, on_context_menu, on_expand, on_key, on_leaf, on_step, slider, text_field_typed,
};
use sprigging::{Knob, KnobValue, Size};

pub const DIAL: u64 = 11;
pub const ROWS: usize = 30;

#[derive(Default)]
pub struct Board {
    pub said: Vec<String>,
    pub level: Slider,
    pub copies: i32,
    pub open: bool,
    pub branch: bool,
    pub name: TextInput,
    pub gain: f32,
}

pub type Child = Box<dyn AnyView<Board, (), GenetCtx, GenetElement>>;

pub const SHEET: &str = "\
    :root { font-family: Roboto, sans-serif; font-size: 16px; color: #1d1d1f; background: #fafaf7; } \
    main { display: flex; flex-direction: column; gap: 8px; padding: 16px; } \
    [role=\"textbox\"] { width: 200px; height: 24px; border: 1px solid #888; } \
    .slider-track { position: relative; width: 200px; height: 24px; background: #ddd; } \
    .slider-thumb { width: 8px; height: 24px; background: #333; } \
    .item { width: 200px; height: 24px; background: #e8e4d8; } \
    .list { width: 200px; height: 72px; overflow-y: auto; }";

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

pub fn page(board: &Board) -> Child {
    let file = el("div", "File")
        .attr("id", "file")
        .attr("class", "item")
        .attr("role", "group")
        .attr("aria-label", "File");
    let rows: Vec<_> = (1..=ROWS)
        .map(|row| el::<_, Board, ()>("li", format!("Row {row}")).attr("id", format!("row{row}")))
        .collect();
    Box::new(el(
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
                |name: &mut TextInput| text_field_typed(name).attr("aria-label", "Name"),
                |board: &mut Board| &mut board.name,
            ),
            on_context_menu(
                focusable(file),
                |board: &mut Board, event: ContextMenuEvent| {
                    let (x, y) = event.local;
                    board.say(format!("menu at {x:.0},{y:.0}"));
                },
            ),
            gain(),
            el("ul", rows).attr("class", "list"),
            el("p", board.heard())
                .attr("id", "said")
                .attr("role", "status"),
        ),
    ))
}
