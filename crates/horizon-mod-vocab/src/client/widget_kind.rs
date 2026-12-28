//! What `widget_draw` is asked about.

/// A piece of a screen that `widget_draw` can move and fade.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, horizon_mod_api_macros::Wire)]
#[non_exhaustive]
pub enum WidgetKind {
    /// A button with a label: those `button_draw` is asked about.
    Button,
    /// An option's slider, handle and label together.
    Slider,
    /// A one-line text box.
    TextField,
    /// A line of text of its own, a screen's title for example (`StringWidget`).
    Text,
    /// A tab of the Create World screen.
    Tab,
    /// A row of a list, with the widgets on it. The label is empty for a row of widgets.
    Row,
    /// The title screen's logo, edition line included.
    Logo,
    /// The title screen's splash. `rect` is where its text would be upright and at its own size.
    Splash,
}
