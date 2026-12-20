use super::*;

pub fn graph_canvas_swatch<State, AppAction, Id, Kind, Click, ClickOut, Hover, Expand, ExpandOut>(
    swatch: &GraphCanvasSwatch<Id, Kind>,
    on_node_click: Click,
    on_node_hover: Hover,
    on_expand: Expand,
) -> impl View<State, AppAction, GenetCtx, Element = GenetElement>
where
    State: 'static,
    AppAction: 'static,
    Id: Clone + PartialEq + 'static,
    ClickOut: OptionalAction<AppAction>,
    Click: Fn(&mut State, Id) -> ClickOut + Clone + 'static,
    Hover: Fn(&mut State, Option<Id>) + Clone + 'static,
    ExpandOut: OptionalAction<AppAction>,
    Expand: Fn(&mut State) -> ExpandOut + Clone + 'static,
{
    graph_canvas_swatch_with_focus_and_drag_and_relations(
        swatch,
        on_node_click,
        on_node_hover,
        |_state: &mut State, _id: Option<Id>| {},
        |_state: &mut State, _event: GraphCanvasNodeDrag<Id>| {},
        |_state: &mut State, _id: String| {},
        |_state: &mut State, _id: Option<String>| {},
        on_expand,
        |_state: &mut State, _event: PointerEvent| {},
        |_state: &mut State, _event: WheelEvent| {},
    )
}

pub fn graph_canvas_swatch_with_drag<
    State,
    AppAction,
    Id,
    Kind,
    Click,
    ClickOut,
    Hover,
    Drag,
    DragOut,
    Expand,
    ExpandOut,
>(
    swatch: &GraphCanvasSwatch<Id, Kind>,
    on_node_click: Click,
    on_node_hover: Hover,
    on_node_drag: Drag,
    on_expand: Expand,
) -> impl View<State, AppAction, GenetCtx, Element = GenetElement>
where
    State: 'static,
    AppAction: 'static,
    Id: Clone + PartialEq + 'static,
    ClickOut: OptionalAction<AppAction>,
    Click: Fn(&mut State, Id) -> ClickOut + Clone + 'static,
    Hover: Fn(&mut State, Option<Id>) + Clone + 'static,
    DragOut: OptionalAction<AppAction>,
    Drag: Fn(&mut State, GraphCanvasNodeDrag<Id>) -> DragOut + Clone + 'static,
    ExpandOut: OptionalAction<AppAction>,
    Expand: Fn(&mut State) -> ExpandOut + Clone + 'static,
{
    graph_canvas_swatch_with_focus_and_drag_and_relations(
        swatch,
        on_node_click,
        on_node_hover,
        |_state: &mut State, _id: Option<Id>| {},
        on_node_drag,
        |_state: &mut State, _id: String| {},
        |_state: &mut State, _id: Option<String>| {},
        on_expand,
        |_state: &mut State, _event: PointerEvent| {},
        |_state: &mut State, _event: WheelEvent| {},
    )
}

pub fn graph_canvas_swatch_with_focus<
    State,
    AppAction,
    Id,
    Kind,
    Click,
    ClickOut,
    Hover,
    Focus,
    Expand,
    ExpandOut,
>(
    swatch: &GraphCanvasSwatch<Id, Kind>,
    on_node_click: Click,
    on_node_hover: Hover,
    on_node_focus: Focus,
    on_expand: Expand,
) -> impl View<State, AppAction, GenetCtx, Element = GenetElement>
where
    State: 'static,
    AppAction: 'static,
    Id: Clone + PartialEq + 'static,
    ClickOut: OptionalAction<AppAction>,
    Click: Fn(&mut State, Id) -> ClickOut + Clone + 'static,
    Hover: Fn(&mut State, Option<Id>) + Clone + 'static,
    Focus: Fn(&mut State, Option<Id>) + Clone + 'static,
    ExpandOut: OptionalAction<AppAction>,
    Expand: Fn(&mut State) -> ExpandOut + Clone + 'static,
{
    graph_canvas_swatch_with_focus_and_drag_and_relations(
        swatch,
        on_node_click,
        on_node_hover,
        on_node_focus,
        |_state: &mut State, _event: GraphCanvasNodeDrag<Id>| {},
        |_state: &mut State, _id: String| {},
        |_state: &mut State, _id: Option<String>| {},
        on_expand,
        |_state: &mut State, _event: PointerEvent| {},
        |_state: &mut State, _event: WheelEvent| {},
    )
}

pub fn graph_canvas_swatch_with_drag_and_relations<
    State,
    AppAction,
    Id,
    Kind,
    Click,
    ClickOut,
    Hover,
    Drag,
    DragOut,
    RelationClick,
    RelationClickOut,
    RelationHover,
    Expand,
    ExpandOut,
>(
    swatch: &GraphCanvasSwatch<Id, Kind>,
    on_node_click: Click,
    on_node_hover: Hover,
    on_node_drag: Drag,
    on_relation_click: RelationClick,
    on_relation_hover: RelationHover,
    on_expand: Expand,
) -> impl View<State, AppAction, GenetCtx, Element = GenetElement>
where
    State: 'static,
    AppAction: 'static,
    Id: Clone + PartialEq + 'static,
    ClickOut: OptionalAction<AppAction>,
    Click: Fn(&mut State, Id) -> ClickOut + Clone + 'static,
    Hover: Fn(&mut State, Option<Id>) + Clone + 'static,
    DragOut: OptionalAction<AppAction>,
    Drag: Fn(&mut State, GraphCanvasNodeDrag<Id>) -> DragOut + Clone + 'static,
    RelationClickOut: OptionalAction<AppAction>,
    RelationClick: Fn(&mut State, String) -> RelationClickOut + Clone + 'static,
    RelationHover: Fn(&mut State, Option<String>) + Clone + 'static,
    ExpandOut: OptionalAction<AppAction>,
    Expand: Fn(&mut State) -> ExpandOut + Clone + 'static,
{
    graph_canvas_swatch_with_focus_and_drag_and_relations(
        swatch,
        on_node_click,
        on_node_hover,
        |_state: &mut State, _id: Option<Id>| {},
        on_node_drag,
        on_relation_click,
        on_relation_hover,
        on_expand,
        |_state: &mut State, _event: PointerEvent| {},
        |_state: &mut State, _event: WheelEvent| {},
    )
}

pub fn graph_canvas_swatch_with_focus_and_drag<
    State,
    AppAction,
    Id,
    Kind,
    Click,
    ClickOut,
    Hover,
    Focus,
    Drag,
    DragOut,
    Expand,
    ExpandOut,
>(
    swatch: &GraphCanvasSwatch<Id, Kind>,
    on_node_click: Click,
    on_node_hover: Hover,
    on_node_focus: Focus,
    on_node_drag: Drag,
    on_expand: Expand,
) -> impl View<State, AppAction, GenetCtx, Element = GenetElement>
where
    State: 'static,
    AppAction: 'static,
    Id: Clone + PartialEq + 'static,
    ClickOut: OptionalAction<AppAction>,
    Click: Fn(&mut State, Id) -> ClickOut + Clone + 'static,
    Hover: Fn(&mut State, Option<Id>) + Clone + 'static,
    Focus: Fn(&mut State, Option<Id>) + Clone + 'static,
    DragOut: OptionalAction<AppAction>,
    Drag: Fn(&mut State, GraphCanvasNodeDrag<Id>) -> DragOut + Clone + 'static,
    ExpandOut: OptionalAction<AppAction>,
    Expand: Fn(&mut State) -> ExpandOut + Clone + 'static,
{
    graph_canvas_swatch_with_focus_and_drag_and_relations(
        swatch,
        on_node_click,
        on_node_hover,
        on_node_focus,
        on_node_drag,
        |_state: &mut State, _id: String| {},
        |_state: &mut State, _id: Option<String>| {},
        on_expand,
        |_state: &mut State, _event: PointerEvent| {},
        |_state: &mut State, _event: WheelEvent| {},
    )
}
