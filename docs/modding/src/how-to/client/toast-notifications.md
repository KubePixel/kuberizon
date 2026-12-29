# Toast notifications

## Showing a toast

`host.show_toast(id, title, message)` shows a system toast of yours on this client, or changes the one with that `id` while
it is still on screen (`SystemToast.addOrUpdate`), so a progress line keeps its place. `host.hide_toast(id)` slides it out
before its time (`SystemToast.forceHide`). `Hooks::mod_toast_draw` is asked each frame for each such toast with its `id` and
`size`: what you push to `draws` is drawn over it from its top left corner, and slides with it.

## Filtering toasts

Implement `Hooks::toast_add` to filter a client notification before it enters its
queue (NeoForge `ToastAddEvent`). The hook receives a read-only `ClientHost` and
`ToastAddEvent`: `kind` is a `ToastKind`, and `title` and `description` are mutable
text components. Return `Flow::Cancel` to discard only that candidate, or
`Flow::Continue` after optionally replacing either component. No slot, animation
or toast sound is started for a cancelled candidate.

## Toast families and edits

The families are `Advancement`, `Recipe`, `Tutorial`, `System` and `Other` (including
now-playing music). Match non-exhaustively. For advancement toasts, the title is
the task/goal/challenge label and the description is the advancement's name, not
its advancement-screen description. Recipe notifications keep their rotating
station/result icons; tutorial hints keep their progress bar. Edits change only
the displayed text, not these identities or lifetimes. Setting the optional
description to `None` removes that line. An advancement toast also carries the advancement itself,
read-only, for a mod that draws its own toast: `advancement` is an `AdvancementInfo` with its `id`
and `display` (its `icon` item, `title`, advancement-screen `description` and `frame`: task, goal
or challenge). It is `None` for the other families. A mod drawing its own toast frame can blit
any texture of its own: `GuiDraw::Blit` takes `mymod:toast/frame` for
`assets/mymod/textures/toast/frame.png`, every folder under `textures/` but `block/` and `item/`
(those are the block atlas's), as vanilla's `GuiGraphics.blit` binds a texture by id.

## Admission rules

The hook runs for new additions, not in-place `addOrUpdate` changes to an existing
recipe or system toast. A cancelled tutorial hint is not retried every frame;
a later, different hint is a new candidate. Title-screen backup/access failures,
narrator notices, pack download/failure and chunk IO notices all use the same
admission point. Candidates produced during the initial resource loading screen wait until
the game can invoke the hook with a `ClientHost`. The pause screen's persistent song label
is HUD content, not a queued toast, and is not filtered by this hook.

## Hiding a toast for a while

`toast_render_pre` fires once a frame for each family with a toast on screen, before it is drawn
(the Mixin on a toast's `render` HEAD). Return `Flow::Cancel` to draw none of that family this frame:
the toasts keep their slots, timers and sounds, and show again the first frame the mod lets them.
`kind` is the family: download, narrator and chat-safety notices are `System`, the Now Playing toast
`Other`. The pause screen's song label and the title screen's own notices are not asked.

## The item of an advancement's toast

`advancement_toast_item(advancement, offset, rotation)` moves and turns the item in vanilla's advancement toast each
frame, by GUI pixels and radians about its centre. The toast and its text stay where they are.
