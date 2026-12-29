use netrender::{FontBlob, Glyph, Scene};
use parley::{
    Alignment, AlignmentOptions, FontContext, Layout, LayoutContext, OverflowWrap,
    PositionedLayoutItem, StyleProperty,
};

use super::DocumentHost;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Command {
    Back,
    Forward,
    Stop,
    Reload,
    Markdown,
    Reject,
    Accept,
}

#[derive(Default)]
pub(super) struct Text {
    fonts: FontContext,
    layout: LayoutContext,
}

type Label = Layout<[u8; 4]>;
type Color = [f32; 4];
const PAD: f32 = 10.;
const ROW: f32 = 30.;
const GAP: f32 = 6.;
const INK: Color = [0.94, 0.96, 0.99, 1.];

impl Text {
    fn shape(&mut self, text: &str, width: Option<f32>) -> Label {
        let mut builder = self.layout.ranged_builder(&mut self.fonts, text, 1., true);
        builder.push_default(StyleProperty::FontSize(14.));
        builder.push_default(StyleProperty::OverflowWrap(OverflowWrap::Anywhere));
        let mut layout = builder.build(text);
        layout.break_all_lines(width);
        layout.align(Alignment::Start, AlignmentOptions::default());
        layout
    }
}

fn paint_text(scene: &mut Scene, label: &Label, x: f32, y: f32) {
    for line in label.lines() {
        for item in line.items() {
            let PositionedLayoutItem::GlyphRun(run) = item else {
                continue;
            };
            let font = run.run().font();
            let id = scene.push_font(FontBlob {
                data: font.data.clone(),
                index: font.index,
            });
            let glyphs = run
                .positioned_glyphs()
                .map(|glyph| Glyph {
                    id: glyph.id,
                    x: glyph.x + x,
                    y: glyph.y + y,
                })
                .collect();
            scene.push_glyph_run(id, run.run().font_size(), glyphs, INK);
        }
    }
}

pub(super) struct Button {
    pub command: Command,
    pub name: &'static str,
    pub bounds: [f32; 4],
    label: Label,
}

#[derive(Default)]
pub(super) struct Bar {
    pub buttons: Vec<Button>,
    pub top: f32,
    pub status: String,
    message: Option<Label>,
    trust: bool,
}

impl Bar {
    pub fn layout(text: &mut Text, host: &impl DocumentHost, w: u32, h: u32) -> Self {
        let width = w as f32;
        let height = h as f32;
        let trust = host.trust_pending();
        let mut status = host.status().to_owned();
        let mut commands = if trust {
            vec![
                (Command::Reject, "Reject"),
                (Command::Accept, "Trust certificate"),
            ]
        } else {
            vec![
                (Command::Back, "Back"),
                (Command::Forward, "Forward"),
                (Command::Reload, "Reload"),
                (Command::Stop, "Stop"),
            ]
        };
        if !trust && let Some(enabled) = host.markdown_enabled() {
            commands.push((
                Command::Markdown,
                if enabled {
                    "Disable Markdown"
                } else {
                    "Enable Markdown"
                },
            ));
        }
        let available = (width - PAD * 2.).max(1.);
        let mut message = text.shape(&status, Some(available));
        let mut buttons = Vec::new();
        let mut x = PAD;
        let mut y = 0.;
        for (command, name) in commands {
            let label = text.shape(name, None);
            let length = label.width().ceil() + PAD * 2.;
            if x > PAD && x + length > width - PAD {
                x = PAD;
                y += ROW + GAP;
            }
            buttons.push(Button {
                command,
                name,
                label,
                bounds: [x, y, x + length, y + ROW],
            });
            x += length + GAP;
        }
        let mut button_top = height - PAD - y - ROW;
        if trust
            && (message.height() + 2. * PAD > button_top
                || x - GAP > width
                || status.is_empty()
                || message.width() < 1.)
        {
            // Never give consent from a clipped or absent identity.
            status = "Certificate details unavailable. Enlarge the window or reject.".into();
            message = text.shape(&status, Some(available));
            buttons.retain(|b| b.command == Command::Reject);
            button_top = height - PAD - ROW;
        }
        for button in &mut buttons {
            button.bounds[1] += button_top;
            button.bounds[3] += button_top;
        }
        let top = (button_top - message.height() - 2. * PAD).floor().max(0.);
        Self {
            buttons,
            top,
            status,
            message: Some(message),
            trust,
        }
    }

    pub fn hit(&self, x: f32, y: f32) -> Option<Command> {
        self.buttons.iter().find_map(|button| {
            let [x0, y0, x1, y1] = button.bounds;
            (x >= x0 && x < x1 && y >= y0 && y < y1).then_some(button.command)
        })
    }

    pub fn has(&self, command: Command) -> bool {
        self.buttons.iter().any(|button| button.command == command)
    }

    pub fn next(&self, current: Option<Command>, reverse: bool) -> Option<Command> {
        let index = self
            .buttons
            .iter()
            .position(|button| Some(button.command) == current);
        let next = match index {
            Some(index) if reverse => index.checked_sub(1).unwrap_or(self.buttons.len() - 1),
            Some(index) => (index + 1) % self.buttons.len(),
            None => 0,
        };
        self.buttons.get(next).map(|button| button.command)
    }

    pub fn paint(&self, scene: &mut Scene, focused: Option<Command>) {
        let bg = if self.trust {
            [0.24, 0.13, 0.06, 1.]
        } else {
            [0.08, 0.10, 0.14, 1.]
        };
        scene.push_rect(
            0.,
            self.top,
            scene.viewport_width as f32,
            scene.viewport_height as f32,
            bg,
        );
        if let Some(message) = &self.message {
            paint_text(scene, message, PAD, self.top + PAD);
        }
        for button in &self.buttons {
            let [x0, y0, x1, y1] = button.bounds;
            if Some(button.command) == focused {
                scene.push_rect(x0 - 2., y0 - 2., x1 + 2., y1 + 2., INK);
            }
            let color = if button.command == Command::Accept {
                [0.06, 0.32, 0.26, 1.]
            } else {
                [0.17, 0.23, 0.31, 1.]
            };
            scene.push_rect_clipped_rounded(x0, y0, x1, y1, color, 0, button.bounds, [4.; 4]);
            paint_text(
                scene,
                &button.label,
                x0 + PAD,
                y0 + (ROW - button.label.height()) * 0.5,
            );
        }
    }
}
