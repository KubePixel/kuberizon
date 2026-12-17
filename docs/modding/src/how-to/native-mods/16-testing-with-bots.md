# Testing server behaviour with bots

Some behaviour needs a player on the server: natural spawning around players, sieges, phantoms. `horizon-bots`
(headless players, [docs/server.md](../../../../server.md) section 9) can be one.

A server that runs a mod with `side = "both"` refuses a client that does not have the same mod: the mod list
(`horizon:mod_list`) and the content identity (`horizon:block_registry`) must match. The bots have no mods of their
own, so for tests they have an explicit mode that declares the server's list as theirs:

```sh
horizon-bots --server 127.0.0.1:25565 --bots 1 --accept-server-mods \
  --behaviour goto --goto 100.5,70,-20.5 --seconds 120 --report bots.json
```

- `--accept-server-mods` (implies `--brand horizon`) echoes the server's both-side mod list and its 32-byte
  content identity. The server's checks run unchanged: without the flag the same server still refuses the bot, and
  a mod that is not in the server's list is never invented. It also declares the server's mod payloads as the
  bot's own (it asks for the server's payload Offer and offers the same back), so the server takes a mod payload
  the bot sends with `--raw TICK:ID:HEX` (the play `custom_payload` packet id, then the channel and the data)
  instead of refusing it as `UnsupportedPeer`. The bot reads none of the payloads the server sends. Use it for tests only.
  As a Horizon client does, it answers the server's known packs only after its mod list and its Offer: a client that
  answers them before its Offer is refused with "the client sent its known packs before its Offer".
- `--behaviour stand` stays where the server puts it (use `/tp`); `--behaviour goto --goto X,Y,Z` flies straight
  there at 0.4 blocks a tick and stays. Bots fly, so give the server `gamemode=creative` and `force-gamemode=true`,
  or `allow-flight=true` in survival.
- `--interact UUID,...` right clicks each entity (a UUID with dashes, or a player's name) once with the main hand
  (`ServerboundInteractPacket`, INTERACT) as soon as the server has shown it, from `--interact-after S` seconds
  after joining (default 5), as `--attack` attacks.
- `--report FILE` writes a JSON summary: `joined`, and per bot `error` (null when it stayed connected).

From a runner crate, add `horizon-bots` as a dependency and call `horizon_bots::run(args)` with the same flags
(without the program name); it blocks until `--seconds` after the first bot joins and returns the exit code (0, 1
when a bot failed, 2 for bad arguments):

```rust,ignore
let code = horizon_bots::run(["--server", &addr, "--accept-server-mods", "--behaviour", "stand"].map(String::from));
```

`crates/horizon-client/tests/bots_with_mods.rs` is a complete example: a `Hub` with a both-side mod list, a bot that
joins and goes to a spot, and the refusal without the flag.
