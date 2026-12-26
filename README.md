# Color Swatches for VioletOS

**Create and explore color palettes.**

Tap the **ⓘ** button at the top right of the main screen for a short guide with examples. Scroll to read more. Tap Back or swipe right from the left edge to return.

<img src="preview.png" width="245" alt="Color Swatches in Violet Agent Preview"> <img src="guide.png" width="245" alt="First steps in the Color Swatches guide">

[Download v0.2.0](https://github.com/padresb/swatches/releases/tag/v0.2.0) · [VioletOS mission #191](https://github.com/Immortal-Protocols/VioletOS/issues/191)

The two screens above are from the AArch64 build in Violet Agent Preview. All 20 host tests passed. The guide works offline and requires no additional permissions.

## Get started

Start with five colors. Tap the lock on any you want to keep. **Regenerate** replaces the others and **Undo** brings the previous palette back.

<details><summary>Earlier examples from v0.1.0</summary>

<img src="palette.png" width="295" alt="Five-color palette with teal locked"> <img src="edit.png" width="295" alt="OKLCH sliders and black and white text contrast ratings">

</details>

## Working with a palette

- The arrows below the palette cycle through complementary, split complementary, triadic and monochrome schemes. The first locked swatch anchors the harmony. Additional locks keep their exact values, even if they fall outside the scheme.
- Tap a swatch for live OKLCH or RGB sliders, or enter three or six hex digits. **Done** confirms a manual edit, including edits to a locked color. **Cancel** keeps the original. Out-of-gamut OKLCH colors lose chroma until sRGB can represent them.
- The editor rates black and white text against the current swatch using WCAG 2.1 contrast. Grades use the full ratio before display rounding.
- **Camera** targets the first unlocked swatch or the color currently being edited. **Take photo** requests permission and captures one still. Tap a point to preview that color, then confirm with **Done**. Frames stay in memory. The sliders work without a camera.
- **Save** stores up to eight palettes with their locks. Tap a row in **Saved** to restore it. Removing a row takes two taps. The current palette is saved automatically. Undo covers up to 30 changes during a session.
- **Export CSS** writes a new file under `/data/swatches/` with custom properties named `--swatch-1` through `--swatch-5`.

## Build and test

Put the repository in `apps/swatches` in a Violet Agent Rust workspace. From the workspace root run

```sh
cargo test --offline -p swatches
./build swatches
```

Use the packaged program emitted by the build so it includes the camera manifest. No network access is requested.

The host tests cover all 32 lock combinations, undo, saving, export, 4,096 sRGB round trips, gamut limits, contrast ratios, gestures and simulated camera frames. The earlier examples are host renders. The AArch64 executable passed Violet's build checks. Camera quality and interactions on a phone remain unverified.

Built by [@padresb](https://github.com/padresb) for [Immortal-Protocols/VioletOS#191](https://github.com/Immortal-Protocols/VioletOS/issues/191).
