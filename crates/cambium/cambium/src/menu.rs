use crate::pod::GenetElement;
use crate::{GenetCtx, PointerClick, View, el, on_click, overlay_at};

pub const MENU_CLASS: &str = "menu";
pub const MENU_ROW_CLASS: &str = "menu-row";
pub const MENU_ROW_ACTIVE_CLASS: &str = "menu-row-active";

pub fn menu<State, F>(
    x: f32,
    y: f32,
    items: impl IntoIterator<Item = String>,
    selected: usize,
    on_pick: F,
) -> impl View<State, (), GenetCtx, Element = GenetElement>
where
    State: 'static,
    F: Fn(&mut State, usize) + Clone + 'static,
{
    let rows: Vec<_> = items
        .into_iter()
        .enumerate()
        .map(|(i, label)| {
            let f = on_pick.clone();
            let class = if i == selected {
                MENU_ROW_ACTIVE_CLASS
            } else {
                MENU_ROW_CLASS
            };
            on_click(
                el::<_, State, ()>("div", label).attr("class", class),
                move |s: &mut State, _: PointerClick| f(s, i),
            )
        })
        .collect();
    overlay_at::<_, State, ()>(x, y, rows).attr("class", MENU_CLASS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_constructs_over_a_state() {
        let _view = menu(
            10.0,
            20.0,
            ["alpha".to_string(), "beta".to_string(), "gamma".to_string()],
            1,
            |s: &mut usize, i| *s = i,
        );
    }
}
