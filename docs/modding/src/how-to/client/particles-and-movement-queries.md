# Client particles and movement queries

## Client particles

`ClientHost::add_particle` submits the API's `ParticleOptions`, a world position and
velocity to the ordinary client particle queue. The client must have a loaded player
and world. Non-finite numeric inputs are refused. A successful submission does not
promise a visible particle: provider availability, sprite sets, distance and the
player's particle settings apply. This method is not available on `ServerHost`.

A mod particle starts with the RGBA of its options' `color` (white and opaque by default); an alpha below 1 is
kept and drawn blended, as vanilla's `Particle.setAlpha`.

Particle options carry a `ParticleKey`, not an engine particle enum or a provider name.
Request the key with `Registrar::particle_key` during registration and retain it. The game resolves
provider identities once when content loads. `ParticleOptions::simple(key)` handles both vanilla
and custom sprite providers; custom providers require an `assets/<namespace>/particles/<path>.json`
sprite set. All option constructors take the resolved key, including `dust`, `item`, `trail`,
`vibration`, `shriek`, `sculk_charge` and `dust_transition`. Use the corresponding vanilla key
for these parameter families. Sending an option performs no string parsing or registry scan.

For stack-derived breaking or eating particles, call
`ClientHost::item_particle_options(&stack)` and pass the returned options to
`add_particle`. This read resolves the ground model with seed 0, preserving all
layer particle sprites and resource-pack and stack-component overrides. It returns
`None` for invalid stacks or unavailable resources/provider. It is available in
Setup, Reloading and World, on native and wasm. Resolve again after resource reloads.
It allocates a sprite list only when called; it adds no per-tick work.

`Hooks::particle_created` (version 2) can swap a particle as it is made: set `replacement` to another
particle's id and that one is made at once in its place, from options carrying the event's `color`.
Version 3 adds `source` (which vanilla caller added it: `area_effect_cloud`, `arrow`, `tick_effects`,
`level_event:2002` or `level_event:2007`, else `unknown`) and `source_entity` (the cloud's, arrow's or
living entity's id), so a mod can swap only an effect's swirls without keying on colour. Version 4 adds
`source_data`: for the two splash level events, the potion's colour (`0xRRGGBB`) before vanilla darkens each
particle by its own random factor, so a mod need not recover it from the darkened `color`.
Version 6 adds `serial`, this particle's own number, which `particles_tick_post` gives back: key a map on
it for what a Mixin would keep in a `@Unique` field on `Particle`, and drop the numbers no longer listed.
`Hooks::particle_traits` follows it for each particle it kept: `light` set to `Some(240)` draws the particle at
full block light for its whole life, as a Mixin answering `getLightCoords` does, and `lifetime` is how many ticks
it lives, to read or change.
`Hooks::particle_depth` comes after that: set `write` to false to blend the particle over what is behind it
without writing depth, so its see-through edge hides nothing drawn after it.

`ClientHost::add_particle_with(options, at, velocity, override_limiter, always_show)` is
`ClientLevel.addParticle` with vanilla's two flags: `override_limiter` draws past 32 blocks and under
Minimal particles, `always_show` keeps an explosion-style "important" particle (one in ten under Minimal).
`ClientHost::set_particle_distance(Some(80.0))` moves those 32 blocks for every particle, the game's own too.

A mod particle's own numbers (the fields of its Java `ParticleOptions` subclass, such as a blast
wave's radius) travel in `ParticleOptions::with_params(vec![...])`: its `ParticleProvider` reads them as
`ModParticle::params` on every tick of that particle. `ModParticle::emissive` draws it at full
brightness (`getLightColor` 15728880). Its `particles/<name>.json` may also declare `"emissive": true`,
`"additive": true` (added to what is behind it, as mist and light beams are, instead of blended over it),
`"depth_write": false` (blended without writing depth, as soft clouds are),
`"crumb": true` (a random quarter of the sprite's width and height, as a broken block's particles show)
and `"orientation"`: `look_at_xyz` (default, faces the camera), `look_at_y`, `look_up` (flat on the
ground, as a shockwave ring), `movement_aligned` or `none`.

`ParticleProvider::created(particle)` is the particle's constructor: it runs once, before the first frame that
draws it, so a size, a rotation or a sprite that depends on `params` shows from the start. What only `tick` sets
shows a tick later.

A provider that reads the world answers `ParticleProvider::tick_in_level(particle, level)` in place of
`tick`: `level` is the client level (`Particle.level`), with `block(pos)`, `fluid_state(pos)`,
`fluid_height(pos)`, `can_see_sky(pos)` and `is_raining()`, and `entity_position(id)` for a particle that follows an
entity (hand its id over in the spawn's `params`). `ModParticle::bbox` is `setSize` (the box
`physics` collides, vanilla's 0.2 x 0.2 at spawn) and `ModParticle::roll` / `previous_roll` turn the quad
about the view axis as `SingleQuadParticle.roll` / `oRoll` do; the game sets `previous_roll` to `roll`
before each tick. `ModParticle::rotation` (a quaternion) turns the quad itself in place of facing the camera, so a leaf
can lie flat once it lands, and `flip` mirrors its sprite.

`Hooks::fluid_animate_tick` is `Fluid.animateTick`: each display tick pick on a block with a fluid, waterlogged ones
too. `LevelRef::fluid_flow` (`FluidState.getFlow`) gives the current there, on a client as well.

`Hooks::client_explosion` hears each explosion a client draws (`ClientPacketListener.handleExplosion`):
centre, radius, emitter particle id and block count. Set `vanilla_centre_particle` or
`vanilla_block_particles` false to draw the mod's own instead of vanilla's emitter or debris.

## Client fireworks

`ClientHost::create_fireworks` draws a firework's explosions from a `FireworksRequest`: the
position, the rocket's velocity carried by the sparks, a list of `FireworkExplosion`s (shape,
colours, fade colours, trail, twinkle) and `audible`. It uses the starter a bursting rocket
uses, so the explosions follow each other every other tick as a rocket's do. With `audible`
false the sparks and flash draw but the blast and twinkle sounds don't play, as for a
silent rocket. Nothing reaches the server or other players: a mod's server half tells each
client half to draw it. The request is refused on a server, without a loaded client player
and world, for non-finite numbers and for more than 256 explosions.

## Effect colours

`Hooks::mob_effect_colors` replaces the colour of mob effects (`MobEffect.getColor`): push `(effect id,
0xRRGGBB)` once at start. Potions, tipped arrows and effect particles mix the new colour; a resource pack's
Polytone effect colour still wins.

## Bot movement and block collisions

`PlayerRef::simulate_move` predicts one server player's movement tick from
`PlayerInput`, using the game's movement implementation without replacing the
live player's body. It returns `SimulatedMove` with position, velocity, ground,
horizontal-collision and sprinting results. It refuses stale or inaccessible players,
dead players, spectators, riders and invalid numeric input. A supplied velocity is
input to the prediction, not a write to the player.

`LevelRef::collision_boxes` reads block collision boxes within a finite, ordered
axis-aligned box. It excludes entity and border collisions. A refused level or a
query covering more than 1,000,000 cells returns `None`; a valid query with no
collisions returns `Some` containing an empty vector. Keep queries bounded rather
than scanning a whole level each tick.

`LevelRef::block_shape(host, state, pos, kind)` reads an explicit `BlockState`'s
outline or collision boxes with an empty context at a position in that level.
The supplied state can differ from the world's block, without changing it;
level-dependent shape inputs come from the actual level. To query the
stored block, first read `level.block_state(host, pos)` and pass that state.
This server read returns block-local boxes, or `None` for a
stale handle, closed level or client. Parked levels are supported.

`entity.on_ground(host)` (`Entity.onGround`) answers on a client too: for its own player the flag
its own movement keeps, for another entity or player the flag of the server's last move packet
(`ClientPacketListener.handleMoveEntity`). On the server a player's flag is the one its move packets
carry, and its saved `OnGround` (`/data get entity @s OnGround`, `@a[nbt={OnGround:1b}]`) is that flag.

`particles_tick_post` runs at the end of the client's particle tick (`ParticleEngine.tick` TAIL) with every live
particle as `(type id, position, age)`. Push an index to `event.remove` and that particle is gone before the next
frame (`Particle.remove`): a culling mod drops the particles behind the camera or past its limit there.
Version 2 adds `looks`, at the same index: each particle's `serial`, its position before this tick (draw
between the two by the frame's partial tick) and its colour. A label over every particle is these plus
`WorldText` in `submit_custom_geometry`.
