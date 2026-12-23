# Graph-canvas swatch

**Revised 2026-12-08 against graphshell host code:** the contract below still
holds; added the variants and fields the swatch has gained and where the code
is. **2026-12-23:** added how many nodes are painted.

`graph_canvas_swatch` is a bounded instance of Sprigging's `GraphCanvas`, for a
Related panel, preview card, or section-line summary. It is content-sized at
260 by 128 pixels by default and remains configurable through
`GraphCanvasSwatch`.

The app-facing contract is:

- `GraphCanvasSubgraph`: nodes carrying id, kind, normalized position, and an
  accessible label; edges carrying endpoint ids;
- selected, focused, and hovered node ids;
- one stable leaf key and a pane-local `GraphViewport`;
- callbacks for node click, hover transition, and expansion.

Node kind stays opaque to Cambium. The consumer supplies the kind-to-color
mapping when it calls `GraphCanvasSwatch::paint_leaf`, so the same product
palette drives a swatch and a full canvas.

The view is a relative card containing one `custom_leaf`, a native button at
each projected node coordinate, and a small Expand button. Node buttons use
`on_click` and `on_hover`; keyboard focus remains native. The leaf and hit
targets both call `GraphViewport::project`, which is the alignment contract.

The host owns its `LeafRegistry`. After a graph, viewport, selection, focus, or
hover change, rebuild the registered leaf with `paint_leaf` before the next
paint pass. App navigation and staging remain callback policy rather than
component state.

`GRAPH_CANVAS_SWATCH_CSS` provides a quiet baseline. Hosts may use their own
palette against the emitted structural classes.

## Since this note (checked 2026-12-08)

The code is in `crates/cambium/cambium/src/graph_canvas.rs` and
`graph_canvas/`; `GraphCanvas` and `GraphViewport` are Sprigging's
(`sprigging/src/glyphs.rs`). The 260 by 128 default is set in
`GraphCanvasSwatch::new` (`graph_canvas/builder.rs`).

`graph_canvas_swatch` now has four siblings: `graph_canvas_swatch_with_drag`,
`graph_canvas_swatch_with_focus`, `graph_canvas_swatch_with_drag_and_relations`
and `graph_canvas_swatch_with_focus_and_drag`.

`GraphCanvasSwatch` also carries:

- `relations` and `relation_lines`: relation cells, painted in preference to
  the endpoint-only `edges` when present, each kind with its own line;
- `node_footprints`: app-owned rectangles occupying graph nodes;
- `node_attrs`: extra attributes on a node target, such as `aria-expanded`;
- `focus_request`: the node that takes keyboard focus when the request first
  appears;
- a shorter visible label per node (`with_visible_label`) and a label
  placement (`with_label_placement`); the node's `label` stays its accessible
  name.

## Painting many nodes (2026-12-23)

`GraphCanvas` paints all edges as one path, and all nodes of one color as one
path. A graph of 10,000 nodes in four colors with 30,000 edges is one stroke and
four fills, where it was 40,000 separate paths. Edges share one stroke, so a
translucent `edge_color` no longer darkens where two of them cross. The marks
for hover, selection and focus are painted last, over the nodes, and are sized
as if the node were at least 2.5 pixels in radius.

Two public fields bound the work for a host with more nodes than pixels:

- `node_spacing`: nodes of one color in the same square of this size are drawn
  once. Half a pixel by default.
- `most_edges`: with more edges than this, only every second, third or later one
  is drawn. The choice depends on the order of the edges alone, so it does not
  flicker while nodes move. No limit by default.

`set_nodes` moves the nodes without giving the edges again. A node whose
position is not a finite number is left out along with its edges, so a host can
keep its own numbering while nodes come and go. `nearest_node` finds the node
that a click close to it means, for a host that does not give every node a
button of its own, as Turnstone's Overview does not.
