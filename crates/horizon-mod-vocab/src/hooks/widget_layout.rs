//! The `widget_layout` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The title or the pause screen places one of its buttons, for a mod that lays the menu out
    /// its own way (a listener of `ScreenEvent.Init.Post` that calls `setX`, `setWidth`,
    /// `visible`, `active` and `setMessage` on the screen's widgets). `screen` is `title` or
    /// `pause`, `size` its width and height in GUI pixels, and `widget` the button's name, the
    /// same in every language:
    ///
    /// - `title`: `singleplayer`, `multiplayer`, `minecraft-realms`, `mods`, `friends`,
    ///   `language`, `accessibility-settings`, `options`, `quit-game`.
    /// - `pause`: `back-to-game`, `advancements`, `statistics`, `report-bugs`, `send-feedback`,
    ///   `friends`, `player-reporting`, `server-links`, `dialog` (a server's own button),
    ///   `options`, `world-options`, `disconnect`, `save-and-quit-to-title`. A row a crate added
    ///   has its page's title key.
    ///
    /// Write `rect` (x, y, width, height in GUI pixels) to move and resize it: it draws there and
    /// takes the mouse, the keyboard and the controller there; an icon keeps its size in the
    /// middle. One with a non-finite value or no area is ignored. Write `label` for its text; an
    /// icon button's is only its narration and tooltip on the title, and not used on the pause
    /// screen. `visible` false takes it out: it draws nothing and nothing presses it. `active`
    /// false greys it out; true does not switch on what the game has off.
    ///
    /// Asked for each button whenever its screen needs its layout, several times a frame on the
    /// title, once an opening, resize or change of its buttons on the pause screen: answer the
    /// same for the same `size`, and animate with `button_draw`. The logo, splash and version are
    /// `widget_draw`'s. Every listener sees what the ones before it wrote. No host. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        target = "horizon_client_render::widget_hooks::native_widget_layout",
        neoforge = "none (AbstractWidget's setters in ScreenEvent.Init.Post)"
    )]
    fn widget_layout(
        screen: &str,
        size: [f32; 2],
        widget: &str,
        rect: &mut [f32; 4],
        label: &mut String,
        visible: &mut bool,
        active: &mut bool,
    );
}
