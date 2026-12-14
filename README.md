# cliamp-plugin-block-burst

A stereo step-meter visualizer for [cliamp](https://cliamp.stream) - nested rectangular tiers burst outward from a centered divider, each pumping with its own frequency range. Sibling of [led-burst](https://github.com/AlexZeitler/cliamp-plugin-led-burst), [vu-meter](https://github.com/AlexZeitler/cliamp-plugin-vu-meter), and [reverb](https://github.com/AlexZeitler/cliamp-plugin-reverb).

<video src="https://github.com/user-attachments/assets/c794b37f-30d1-41fa-a8fb-a595b2655578" controls></video>

## Install

The repository ships two builds of the same visualizer:

| cliamp | File | Language |
|--------|------|----------|
| 3.x | `block-burst.wasm` | Rust, compiled to WebAssembly |
| 2.5 | `block-burst.lua` | Lua |

Both draw the same pyramid, see [How it works](#how-it-works) for the one difference. cliamp 3 does not load Lua plugins, and cliamp 2.5 does not load WebAssembly plugins.

### cliamp 3

```sh
cliamp plugins install AlexZeitler/cliamp-plugin-block-burst
```

The installer shows the SHA-256 and the permissions of `block-burst.wasm` and asks for your approval. The plugin needs no permissions. Then start cliamp and press `v` to cycle visualizers until `block-burst` appears, or start it directly:

```sh
cliamp --visualizer block-burst
```

To pin a specific version:

```sh
cliamp plugins install AlexZeitler/cliamp-plugin-block-burst@v2.0.0
```

Remove with:

```sh
cliamp plugins remove block-burst
```

### cliamp 2.5

```sh
cliamp plugins install AlexZeitler/cliamp-plugin-block-burst
```

Then start cliamp and press `v` to cycle visualizers until `block-burst` appears.

To pin a specific version:

```sh
cliamp plugins install AlexZeitler/cliamp-plugin-block-burst@v1.0.0
```

Remove with:

```sh
cliamp plugins remove block-burst
```

## Customizing

### cliamp 3

Sizes, colors, and per-tier band ranges and thresholds are in the `TIERS` table at the top of `src/lib.rs`. The installed `.wasm` file is compiled. Change the table, then build and install your own file. The build needs Rust with the WebAssembly target (`rustup target add wasm32-unknown-unknown`).

```sh
cliamp plugins build .
cliamp plugins install ./block-burst.wasm
```

### cliamp 2.5

The plugin is a single Lua file at `~/.config/cliamp/plugins/block-burst.lua`. Open it and edit the `TIERS` table at the top - sizes, colors, and per-tier band ranges and thresholds are all there.

## How it works

The pyramid is at most 21 rows high. The cliamp 3 build centers it vertically in a taller panel, for example in fullscreen mode. The cliamp 2.5 build draws it at the top of the panel.

The colors are ANSI 16-color codes, so the terminal theme supplies the actual RGB values. The cliamp 3 build returns each frame as text with ANSI escapes rather than as a cell buffer, because the cell buffer sets an explicit background color on every cell. The text keeps the terminal's own background.

## Requirements

- cliamp 3 for `block-burst.wasm`, or cliamp 2.5 for `block-burst.lua`
- A terminal with ANSI color support

## Related plugins

- [AlexZeitler/cliamp-plugin-led-burst](https://github.com/AlexZeitler/cliamp-plugin-led-burst) - Stereo LED matrix that bursts outward from a center divider, with green / yellow / red tiers and peak hold.
- [AlexZeitler/cliamp-plugin-vu-meter](https://github.com/AlexZeitler/cliamp-plugin-vu-meter) - Ten analog-needle VU meters, one per spectrum band, drawn with sub-pixel braille.
- [AlexZeitler/cliamp-plugin-reverb](https://github.com/AlexZeitler/cliamp-plugin-reverb) - Horizontal LED matrix inspired by vintage HiFi reverberation graphic displays, with quad-symmetric bars pulsing outward.

## License

MIT - see [LICENSE](LICENSE).
