#![cfg_attr(doctest, doc = include_str!("../tests/doctests.md"))]
use std::cell::RefCell;
use std::rc::Rc;

use genet_scripted_dom::ScriptedDom;
use layout_dom_api::{LocalName, Namespace, QualName};

mod action_list;
mod arrangement;
mod atlas;
mod backdrop_scene;
mod block_editor;
mod carry;
mod choice_row;
mod combo_box;
mod command_menu_bar;
mod command_palette;
mod command_surface;
mod component;
pub mod composition;
pub mod composition_scheduler;
pub mod control_sheets;
pub mod control_token_settings;
pub mod reactive_diagnostics;
pub use backdrop_scene::{BACKDROP_SCENE_CSS, BackdropSceneEvent, backdrop_scene_reading};
pub use block_editor::{BlockEditor, EditOutcome, EditorFactory};
pub use control_sheets::{
    CONTROL_SHEETS, CONTROLS_CSS, ControlSheet, ControlToken, ControlTokenKind, SETTING_ROWS_CSS,
    control_token, control_token_overrides,
};
mod context;
mod controls;
mod date;
mod detail_panel;
mod detail_popover;
mod dialog;
mod focus_card;
mod forme_swatch;
pub use forme_swatch::{FormeSwatch, FormeSwatchCell, FormeSwatchTile, forme_swatch};
mod scope_field;
pub use scope_field::{ScopeField, ScopeFieldCommand, scope_field_controls};
mod disclosure;
mod divider;
mod editor;
mod elapsed;
mod element;
mod event;
mod events;
mod face;
mod file;
mod focus;
mod focus_request;
mod focus_scope;
mod focusable;
mod fold_projection;
mod frisket;
mod frisket_presentation;
mod graph_canvas;
mod grid;
#[cfg(feature = "highlight")]
mod highlight;
pub mod history;
mod hover;
mod hover_content;
mod ids;
mod key;
mod keyed;
mod leaf_host;
mod list_box;
mod list_focus;
mod list_navigation;
mod menu;
mod multi;
mod notices;
mod number_field;
mod number_format;
mod opened_link;
mod operation;
mod optional_action;
mod overlay;
mod overlay_surface;
mod paged_list;
mod pane_moves;
mod password_field;
#[cfg(feature = "persona-picker")]
pub mod persona_picker;
mod pod;
mod pointer;
mod pop_up;
mod popover;
mod portable;
pub mod preferences;
mod progress;
pub mod projection_table;
mod propagation;
mod radio;
mod range_scrubber;
mod reorderable_list;
mod resize_handle;
mod runner;
mod search_field;
mod sectioned_list;
mod select;
mod selected_items;
mod selection_bar;
mod setting_row;
mod setting_row_managed;
mod setting_row_number;
mod setting_row_session;
mod setting_row_typed;
mod shell;
mod slider;
mod splice;
mod split;
mod status_bar;
mod status_note;
mod styled_field;
mod summary_body;
mod surface;
mod tabs;
mod tags;
mod text;
mod title_bar;
mod toolbar;
mod tooltip;
mod tree;
mod validation_finding;
mod value;
mod value_range;
mod value_track;
mod wheel;
mod workspace;

#[cfg(test)]
mod event_layer_tests;
#[cfg(test)]
mod right_to_left_tests;
#[cfg(test)]
mod test_page;
#[cfg(test)]
mod tests;

pub use action_list::{ActionItem, ActionListEvent, ActionListState, action_list};
pub use arrangement::{arrangement, placed, placed_with};
pub use atlas::{
    GraphCanvasAtlas, GraphCanvasAtlasCallout, GraphCanvasAtlasCompoundOutline,
    GraphCanvasAtlasField, GraphCanvasAtlasPaint, GraphCanvasAtlasProjectedCompoundPath,
    GraphCanvasAtlasProjectedShape, GraphCanvasAtlasRoute, GraphCanvasAtlasView,
};
pub use backstep::{Clipboard, ClipboardError, MemoryClipboard, NoClipboard};
pub use choice_row::choice_row;
pub use combo_box::{ComboBox, ComboWords, Completion, Matching, combo_box};
pub use command_menu_bar::{
    COMMAND_MENU_BAR_CSS, CommandMenuBarState, command_menu_bar, command_menu_bar_with_icons,
};
pub use command_palette::{CommandPalette, command_palette};
pub use command_surface::{
    CommandEvent, CommandItem, CommandKind, CommandState, CommandSurfaceKind, command_menu,
    command_picker, command_surface,
};
pub use component::{COMPONENT_PROBE_ATTR, Component, ComponentView, component};
pub use context::GenetCtx;
pub use controls::{
    BUTTON_GROUP_ATTRIBUTE, BUTTON_LABEL_ATTRIBUTE, BUTTON_SHAPE_ATTRIBUTE, BUTTON_SHOWS_ATTRIBUTE,
    BUTTON_WEARS_ATTRIBUTE, ButtonKind, CaretAffinity, CaretMove, CaretPosition, CaretSelection,
    CheckControl, CheckElement, Checkbox, Checked, ClipboardCommand, Composition, FieldElement,
    FieldPurpose, FieldSpec, MASK, PURPOSE_ATTRIBUTE, SECRET_ATTRIBUTE, SHAPED_BUTTON_CSS,
    SINGLE_LINE_FIELD_STYLE, ShapedButton, SharedClipboard, TextCommand, TextField, TextFieldMode,
    TextInput, button, button_group, button_with, checkbox, checkbox_with,
    clipboard_command_from_key, field_element, form_field, holds_text, link, link_with,
    shaped_button, shaped_button_with, text_command_from_key, text_field, text_field_typed,
    text_field_with, textarea, textarea_typed, toggle, toggle_with, word_ranges,
};
pub use date::{
    Calendar, CalendarView, Date, DateField, DateFieldView, DateFormat, DateOrder, DatePart,
    DateWords, Weekday, calendar, date_field, date_field_with,
};
pub use detail_panel::{DetailRow, DetailSection, detail_panel};
pub use detail_popover::{
    DetailPopoverEvent, DetailPopoverMode, DetailPopoverState, detail_popover, detail_popover_panel,
};
pub use dialog::{AnswerKind, ClosedBy, Dialog, DialogAnswer, DialogEvent, dialog};
pub use disclosure::{
    AccordionConfig, AccordionItem, AccordionMode, AccordionState, DisclosureState, accordion,
    accordion_with, disclosure, disclosure_trigger, disclosure_with,
};
pub use editor::{EditHistory, History, pair_close, wrap_selection};
pub use elapsed::{Elapsed, OnElapsed, OnElapsedState, on_elapsed};
pub use element::{El, Element, ElementView, el};
pub use event::{OnClick, OnClickState, PointerClick, clickable, on_click};
pub use events::{CAMBIUM_OWNER, NativeOwner};
pub use focus::{
    FocusEvent, FocusPhase, FocusWithin, OnFocus, OnFocusState, on_focus, on_focus_within,
};
pub use focus_request::{FocusRequest, FocusRequestState, request_focus};
pub use focus_scope::{
    BESIDE_MODAL_ATTRIBUTE, FocusScope, FocusScoped, FocusScopedState, InitialFocus,
    MODAL_ATTRIBUTE, focus_scope, on_dismiss,
};
pub use focusable::{FOCUSABLE_ATTRIBUTE, Focusable, FocusableState, focusable, focusable_if};
pub use fold_projection::{
    FOLD_GUTTER_CLASS, FOLD_LINE_CLASS, FOLD_MARKER_ACCESSIBLE_LABEL, FOLD_MARKER_CLASS,
    FOLD_ROW_CLASS, FOLD_ROWS_CSS, FoldProjection, FoldProjectionError, FoldProjectionLine,
    FoldProjectionSegment, FoldRange, fold_projection,
};
pub use graph_canvas::{
    GRAPH_CANVAS_SWATCH_CSS, GraphAtlasEvent, GraphCanvasEdge, GraphCanvasEvent, GraphCanvasInput,
    GraphCanvasNode, GraphCanvasNodeDrag, GraphCanvasNodeFootprint, GraphCanvasNodeRegion,
    GraphCanvasRelation, GraphCanvasSubgraph, GraphCanvasSwatch, GraphLabelPlacement,
    graph_atlas_swatch, graph_canvas, graph_canvas_swatch, graph_canvas_swatch_with_drag,
    graph_canvas_swatch_with_drag_and_relations, graph_canvas_swatch_with_focus,
    graph_canvas_swatch_with_focus_and_drag, graph_canvas_swatch_with_focus_and_drag_and_relations,
    graph_canvas_with_wheel,
};
pub use grid::{
    DataGrid, GridAct, GridBand, GridBranch, GridCell, GridEvent, GridFocus, GridHeading,
    GridNavigation, GridOptions, GridPart, GridSelection, GridView, data_grid,
};
pub use hest::catalogue;
pub use hest::menu::{Command, CommandChoices, CommandSet, MenuSession};
pub use hest::{EffectClass, Invocation, Outcome};
#[cfg(feature = "highlight")]
pub use highlight::{
    Highlight, SYNTAX_HIGHLIGHT_CSS, code_styles, entity_styles, highlighted_code,
    highlighted_text_field, highlighted_textarea, note_styles, role_class, styles_for, syntax_css,
    syntax_css_with,
};
pub use hover::{HoverEvent, HoverPhase, OnHover, OnHoverState, on_hover};
pub use hover_content::{
    HoverContent, HoverDelays, PointerRest, Wake, on_hover_content, on_pointer_rest,
};
pub use ids::{AttrValue, MADE_ID_PREFIX, WithIds, WithIdsState, part, parts, with_ids};
pub use key::{CompositionEvent, Key, KeyEvent, Modifiers, NamedKey, OnKey, OnKeyState, on_key};
pub use keyed::Keyed;
pub use leaf_host::{
    LeafGesture, LeafHost, LeafPlace, LeafTarget, custom_leaf_key, is_custom_leaf, is_disabled,
    leaf_button, leaf_key, leaf_modifiers, leaf_target,
};
pub use list_box::{ListBox, ListItem, list_box, list_box_with};
pub use list_focus::{ItemEvent, SelectionMode};
pub use list_navigation::{ListAxis, ListNavigation, TypeAhead};
pub use multi::{GenetMultiRunner, Projection as RunnerProjection, ProjectionId};
pub use notices::{Notice, NoticeEvent, NoticeWords, Notices, notices};
pub use number_field::{NumberField, NumberWords, number_field};
pub use number_format::NumberFormat;
pub use opened_link::{LinkMemberAction, LinkMemberTarget, OpenedLinkEvent, opened_link_swatch};
pub use operation::{
    ContextMenuEvent, ExpandEvent, LeafSignal, OnOperation, OnOperationState, Operation,
    OperationKind, StepEvent, on_context_menu, on_expand, on_leaf, on_step,
};
pub use optional_action::{Action, OptionalAction};
pub use overlay::{Placement, anchor_point, anchor_point_clamped, overlay_at, overlay_rect};
pub use overlay_surface::{OverlayDismiss, OverlayRole, OverlaySurface, overlay_surface};
pub use pod::{GenetElement, GenetElementMut};
pub use pointer::{
    OnPointer, POINTER_AREA_ATTRIBUTE, PointerArea, PointerButton, PointerEvent, PointerPhase,
    on_pointer, pointer_area,
};
pub use portable::{PortableKeyed, PortableKeyedState};
pub use setting_row::setting_row;
pub use setting_row_managed::{SettingRowEvent, setting_row_managed};
pub use setting_row_session::{
    SettingRowAckDisposition, SettingRowFailureKind, SettingRowObservation, SettingRowPhase,
    SettingRowSession, SettingRowSnapshot,
};
mod retained_composition;
mod retained_mount;
pub use face::{FACE_CLASS, face};
pub use file::{
    FileEvent, FileFilter, FileRequest, OpenFile, OpenFileState, OpenedFile, open_file,
};
pub use frisket::{
    DividerTarget, FRISKET_CSS, FRISKET_TILE_ATTR, PaneView, Slot, SlotKind, close_target,
    content_target, decode_pane_path, divider_target, encode_pane_path, frisket, frisket_with,
    frisket_with_current, frisket_with_faces, frisket_with_marks, frisket_with_tab_policy,
    slot_kind, stack_target, tab_drop_index, tab_target,
};
pub use frisket_presentation::frisket_presented_with;
pub use paged_list::{PagedWindow, shell_paged_list};
pub use pane_moves::{PaneMoveWords, pane_move_items};
pub use password_field::{PasswordField, PasswordWords, password_field};
pub use pop_up::{OpenOver, PopsUp, PopsUpState, Shift, pop_up};
pub use popover::{
    POPOVER_CSS, Popover, PopoverEvent, PopoverPlacement, PopoverState, PopoverView, popover,
    popover_with_icon,
};
pub use progress::{Band, Meter, Progress, meter, progress_bar};
pub use propagation::Propagation;
pub use radio::{RadioGroup, RadioOption, radio_group, radio_options};
pub use range_scrubber::{RangeScrubber, RangeScrubberEvent, RangeScrubberPin, range_scrubber};
pub use reorderable_list::{
    ReorderItem, ReorderMove, ReorderState, reorderable_list, reorderable_list_with,
};
pub use resize_handle::{RESIZE_HANDLE_CSS, ResizeBounds, ResizeHandleEvent, resize_handle};
pub use retained_composition::{
    ComponentRoute, ComponentRouteSnapshot, ErasedComponentView, LifecycleEvent,
    LifecycleEventSink, LifecycleRefusal, RetainedComponentFactory, RetainedComposition,
    RetainedState,
};
pub use retained_mount::{RetainedMount, RetainedMountView};
pub use runner::{
    BLOCKING_ATTRIBUTES, DISABLED_ATTRIBUTE, DispatchOutcome, FOCUS_FOR_ATTRIBUTE, FocusExit,
    GenetAppRunner, ONE_STOP_ATTRIBUTE, PreparationPurpose, Unavailable, blocks,
    passed_over_by_tab, stays_beside,
};
pub use search_field::{SearchField, SearchWords, search_field};
pub use sectioned_list::{ListRow, ListRowKind, ListSection, sectioned_list};
pub use select::{SelectOption, SelectState, select, select_options};
pub use selected_items::{Pick, SelectedItems};
pub use selection_bar::{
    Orientation, SelectionBarConfig, SelectionBarKind, SelectionItem, SelectionState,
    TabActivation, filter_chips, segmented_control, selection_bar, tab_bar,
};
pub use shell::{
    SHELL_CSS, ShellControl, ShellDensity, ShellMetrics, ShellSlot, shell_activity_control,
    shell_activity_rail, shell_control, shell_document_rail, shell_face_control,
    shell_navigation_item, shell_popup, shell_projection_switch, shell_source_binding,
    shell_toolbar,
};
pub use slider::{Slider, slider};
pub use splice::GenetChildrenSplice;
pub use split::{Split, SplitAxis, split};
pub use sprigging::{
    AngleStrip, AngleStripMark, ColorF, DimensionLine, DimensionLineTraversal, GraphCanvas,
    GraphViewport, GridColumn, GridSpec, RelationLine,
};
pub use status_bar::{
    STATUS_BAR_CSS, StatusBar, StatusBarEvent, StatusBarState, StatusChip, StatusSeverity,
    StatusView, status_bar,
};
pub use status_note::{status_note, status_note_labelled};
pub use styled_field::{
    FIELD_CARET_CLASS, FIELD_PLACEHOLDER_CLASS, FIELD_PREEDIT_CLASS, FieldChild, StyleRange,
    TRANSIENT_ATTRIBUTE, caret_field_children, caret_text_field, styled_text_children,
    styled_text_field, styled_textarea,
};
pub use summary_body::{SummaryBody, summary_body};
pub use surface::{
    ContainedSession, MereFocus, ResolvedSurfaceEvent, RetainedSurfaceSession,
    RunnerSurfaceSession, STALE_CONTROLS, STALE_SEARCH, SessionFailure, SurfaceActionChoice,
    SurfaceActionField, SurfaceActionInput, SurfaceActionOffer, SurfaceActionSubmission,
    SurfaceActions, SurfaceControl, SurfaceControlKind, SurfaceControlOption,
    SurfaceControlSubmission, SurfaceControlValue, SurfaceControls, SurfaceEffect,
    SurfaceLeafEvent, SurfaceRecord, SurfaceSearch, SurfaceSearchActivation, SurfaceSearchQuery,
    SurfaceSearchRow, SurfaceSearchRows, SurfaceViewport,
};
pub use tabs::{
    SHAPED_TABS_CSS, TAB_WEARS_ATTRIBUTE, TABS_FADE_ATTRIBUTE, TABS_SHAPE_ATTRIBUTE,
    TabAccentColors, TabBar, TabBarNames, TabItem, TabMark, TabStrip, TabStripPolicy, shaped_tabs,
    tab_bar_view, tab_strip, tab_strip_closable, tab_strip_items,
};
pub use tags::*;
pub use text::text;
pub use title_bar::{TITLE_BAR_CSS, TitleBarSlot, icon_button, title_bar};
pub use toolbar::toolbar;
pub use tooltip::{SHOWS_ATTRIBUTE, TIP_ATTRIBUTE, Tooltip, tooltip};
pub use tree::{TreeItem, TreeState, tree_view};
pub use validation_finding::{ValidationEvidence, ValidationFinding, validation_finding_panel};
pub use value::{OnValue, OnValueState, ValueEvent, on_value};
pub use value_range::{ValueRange, ValueText};
pub use wheel::{OnWheel, WheelEvent, on_wheel};
pub use workspace::{
    INSTRUMENT_CSS, WORKSPACE_CSS, WorkspaceModel, WorkspacePaneStatus, composited_slots,
    workspace_pane_header, workspace_view, workspace_view_presented_with_marks,
    workspace_view_with_marks,
};

pub use meristem::{
    AnyView, Lens, MessageResult, View, lens, map_action, map_message_result, map_state, memoize,
};

pub const HTML_NS: &str = "http://www.w3.org/1999/xhtml";

pub type DomHandle = Rc<RefCell<ScriptedDom>>;

pub fn html_qual(local: &str) -> QualName {
    QualName::new(None, Namespace::from(HTML_NS), LocalName::from(local))
}

pub fn attr_qual(local: &str) -> QualName {
    QualName::new(None, Namespace::from(""), LocalName::from(local))
}

mod reading_find;
mod reading_toolbar;
pub use reading_find::{
    ReadEvent, ReadFind, find_failed, find_field, find_key, find_row, find_status, is_find_shortcut,
};
pub use reading_toolbar::{
    ReadCommand, ReadIdentity, RelationshipPreviewCommand, read_toolbar,
    read_toolbar_with_identity, read_toolbar_with_trailing, relationship_preview,
};
pub mod scope_navigation;

pub use focus_card::{
    FocusCardCommand, FocusCardDeck, FocusCardInfo, context_graph_swatch, focus_card,
    focus_card_with_body,
};
