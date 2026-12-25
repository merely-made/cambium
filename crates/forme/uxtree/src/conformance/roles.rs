//! What ARIA 1.3 says about the roles, in AccessKit's terms.
use accesskit::{Action, Node, Role};

/// An element that says nothing of itself. ARIA looks through it.
pub(super) fn is_plain(role: Role) -> bool {
    matches!(role, Role::GenericContainer | Role::Unknown)
}

pub(super) fn is_words(role: Role) -> bool {
    matches!(role, Role::Label | Role::TextRun)
}

/// Whether a person can do something with it. A context menu alone doesn't make a control.
pub(super) fn is_used(node: &Node) -> bool {
    let ways = [
        Action::Click,
        Action::Focus,
        Action::Increment,
        Action::Decrement,
        Action::Expand,
        Action::Collapse,
        Action::SetValue,
    ];
    ways.iter().any(|action| node.supports_action(*action))
}

pub(super) fn is_window(role: Role) -> bool {
    matches!(role, Role::Window | Role::RootWebArea | Role::WebView)
}

/// 5.2.8.1, "name required".
pub(super) fn needs_a_name(role: Role) -> bool {
    use Role::*;
    matches!(
        role,
        Application
            | Button
            | DefaultButton
            | CheckBox
            | ColumnHeader
            | ComboBox
            | EditableComboBox
            | Heading
            | Image
            | Link
            | ListBox
            | MenuItem
            | MenuItemCheckBox
            | MenuItemRadio
            | Meter
            | ListBoxOption
            | ProgressIndicator
            | RadioButton
            | Region
            | RowHeader
            | SearchInput
            | Slider
            | SpinButton
            | Switch
            | Tab
            | TabPanel
            | TextInput
            | MultilineTextInput
            | PasswordInput
            | Tree
            | TreeGrid
            | TreeItem
    )
}

/// Controls that show their name as text, so that a person can say it to a computer.
pub(super) fn shows_its_name(role: Role) -> bool {
    use Role::*;
    matches!(
        role,
        Button
            | DefaultButton
            | CheckBox
            | Switch
            | RadioButton
            | Link
            | Tab
            | MenuItem
            | MenuItemCheckBox
            | MenuItemRadio
            | ListBoxOption
            | TreeItem
    )
}

pub(super) fn is_named_by_contents(role: Role) -> bool {
    use Role::*;
    shows_its_name(role) || matches!(role, Heading | Cell | GridCell | ColumnHeader | RowHeader)
}

/// The states that a role can't do without and that the tree lacks.
pub(super) fn missing_states(node: &Node) -> Vec<&'static str> {
    use Role::*;
    let mut missing = Vec::new();
    let mut want = |is_there: bool, state| {
        if !is_there {
            missing.push(state);
        }
    };
    match node.role() {
        CheckBox | Switch | RadioButton | MenuItemCheckBox | MenuItemRadio => {
            want(node.toggled().is_some(), "whether it is on");
        },
        Slider | ScrollBar | Meter => {
            want(node.numeric_value().is_some(), "a value");
            want(node.min_numeric_value().is_some(), "a least value");
            want(node.max_numeric_value().is_some(), "a greatest value");
        },
        Splitter if node.supports_action(Action::Focus) => {
            want(node.numeric_value().is_some(), "a value");
        },
        ComboBox | EditableComboBox => want(node.is_expanded().is_some(), "whether it is open"),
        Heading => want(node.level().is_some(), "a level"),
        _ => {},
    }
    missing
}

/// 5.2.7. Empty for a role that may lie anywhere.
pub(super) fn containers(role: Role) -> &'static [Role] {
    use Role::*;
    match role {
        ListBoxOption => &[ListBox],
        MenuItem | MenuItemCheckBox | MenuItemRadio => &[Menu, MenuBar],
        Tab => &[TabList],
        TreeItem => &[Tree, TreeItem],
        Row => &[Table, Grid, TreeGrid, RowGroup],
        RowGroup => &[Table, Grid, TreeGrid],
        Cell | GridCell | ColumnHeader | RowHeader => &[Row],
        ListItem => &[List],
        _ => &[],
    }
}

/// Whether a `group` may stand between an item and its container.
pub(super) fn can_be_grouped(role: Role) -> bool {
    use Role::*;
    matches!(
        role,
        ListBoxOption | MenuItem | MenuItemCheckBox | MenuItemRadio | TreeItem
    )
}

/// 5.2.6. None for a role that may hold anything.
pub(super) fn contents(role: Role) -> Option<&'static [Role]> {
    use Role::*;
    Some(match role {
        ListBox => &[ListBoxOption, Group],
        // An open submenu may lie beside its item, as in the examples of ARIA's patterns.
        Menu | MenuBar => &[
            MenuItem,
            MenuItemCheckBox,
            MenuItemRadio,
            Group,
            Splitter,
            Menu,
        ],
        TabList => &[Tab],
        Tree => &[TreeItem],
        Table | Grid | TreeGrid => &[Row, RowGroup, Caption],
        RowGroup => &[Row],
        Row => &[Cell, GridCell, ColumnHeader, RowHeader],
        // HTML's `dl` is a list too.
        List => &[ListItem, Term, Definition, Group],
        Feed => &[Article],
        _ => return None,
    })
}

/// 5.2.9, and what HTML says of links: nothing in it can be used by itself.
pub(super) fn holds_no_control(role: Role) -> bool {
    use Role::*;
    matches!(
        role,
        Button
            | DefaultButton
            | CheckBox
            | Switch
            | RadioButton
            | MenuItemCheckBox
            | MenuItemRadio
            | ListBoxOption
            | Tab
            | Slider
            | ScrollBar
            | ProgressIndicator
            | Meter
            | Image
            | Splitter
            | Link
    )
}

/// What the arrow keys go through in a container that is one Tab stop. None for other roles.
pub(super) fn items(role: Role) -> Option<&'static [Role]> {
    use Role::*;
    Some(match role {
        ListBox => &[ListBoxOption],
        Menu | MenuBar => &[MenuItem, MenuItemCheckBox, MenuItemRadio],
        TabList => &[Tab],
        RadioGroup => &[RadioButton],
        Tree => &[TreeItem],
        Toolbar => &[Button, DefaultButton, CheckBox, Switch, RadioButton, Link],
        Grid | TreeGrid => &[],
        _ => return None,
    })
}

pub(super) fn is_grid(role: Role) -> bool {
    matches!(role, Role::Grid | Role::TreeGrid)
}

pub(super) fn is_cell(role: Role) -> bool {
    use Role::*;
    matches!(role, Cell | GridCell | ColumnHeader | RowHeader)
}
