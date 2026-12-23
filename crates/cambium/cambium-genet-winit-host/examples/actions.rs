use cambium_genet_winit_host::{HostFont, HostHooks, HostOptions, Init, run};

#[path = "../../cambium-genet-web-host/examples/actions_page/page.rs"]
mod page;
use page::{Board, Child, DIAL, Logic};

fn main() -> Result<(), winit::error::EventLoopError> {
    let mut hooks: HostHooks<Board, Logic, Child> = HostHooks::inert();
    hooks.frame = Box::new(|ctx| {
        let missing = !ctx.leaves.contains(&DIAL);
        if missing {
            ctx.leaves.insert(DIAL, Box::new(page::dial()));
        }
        missing
    });
    hooks.focused_text = Box::new(page::focused_text);
    let options = HostOptions {
        title: "Cambium actions".into(),
        ..Default::default()
    };
    run(
        options,
        |_, _, _| Init {
            state: Board::default(),
            logic: page::page as Logic,
            sheet: page::SHEET.into(),
            fonts: vec![HostFont {
                family: None,
                bytes: include_bytes!("../../../../testing/assets/fonts/Roboto-Regular.ttf")
                    .to_vec(),
            }],
            images: Vec::new(),
        },
        hooks,
    )
}
