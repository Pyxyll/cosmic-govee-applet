# cosmic-govee-applet

A COSMIC panel applet for controlling Govee lights via the Govee Cloud API.

Originally a [Dank Material Shell](https://github.com/AvengeMedia/DankMaterialShell) plugin, ported to libcosmic for the COSMIC desktop.

## Features

- Power toggle per device
- Brightness slider
- Color presets (Warm White, Pink)
- API key stored via `cosmic-config`

## Build

```sh
cargo build --release
```

First build pulls libcosmic from git and takes a while.

## Install

```sh
install -Dm0755 target/release/cosmic-govee-applet ~/.local/bin/cosmic-govee-applet
install -Dm0644 resources/com.pyxyll.CosmicGoveeApplet.desktop \
    ~/.local/share/applications/com.pyxyll.CosmicGoveeApplet.desktop
```

Then restart the panel (`pkill cosmic-panel`) and add the applet via COSMIC Settings → Panel → Configure panel applets.

## Setup

1. Get an API key at [developer.govee.com](https://developer.govee.com)
2. Click the applet icon, paste the key, hit Save

## Status

Quick-and-dirty port. No auto-polling, no color picker, no per-device theming.

## License

MIT
