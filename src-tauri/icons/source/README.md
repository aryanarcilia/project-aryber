# Aryber artwork

| File | Use |
|---|---|
| [aryber-logo.svg](aryber-logo.svg) | Transparent mark for dark backgrounds. Edit this one. |
| [aryber-logo-light.svg](aryber-logo-light.svg) | Same mark with slate wings for light backgrounds. Generated; wing colors are in [gen.mjs](gen.mjs). |
| [aryber-app-icon.svg](aryber-app-icon.svg) | Mark on the dark tile. Generated; the tile is in [gen.mjs](gen.mjs). |
| [aryber-app-icon-small.svg](aryber-app-icon-small.svg) | Simplified drawing on a 16 × 16 grid: one wing per side, no circuit. Edit by hand. |

Run `yarn icons` at the repository root to regenerate the PNG masters, the generated SVGs, the desktop icons in `src-tauri/icons` and the three PNGs in `public`. The generator uses the project's Tauri CLI. It puts the small drawing in the 16 px entry of `icon.icns`, the 16 and 24 px entries of `icon.ico` and the 16 px favicon.

## Design reference

The built-in ImageGen tool produced the concept using the previous mark from commit `8b58bd5` as reference. The final artwork was redrawn as SVG to keep the contours clean and the wings symmetrical.

<details>
<summary>ImageGen prompt</summary>

```text
Use case: logo-brand
Asset type: standalone transparent master logo for Aryber, a premium macOS local file inspection and cleaning utility. Square 1:1 canvas. Reference image is the OLD mark to redesign.
Create ONE beautiful, iconic and dramatically simplified redesign of this winged maple leaf. Preserve the idea of a bright orange maple leaf with white circuit veins, flanked by two symmetrical silver-white wings. Completely redraw the shapes for legibility at 32 pixels. A strong compact unified silhouette with athletic upward momentum. Enlarged unmistakable maple leaf in the center, crown highest of all, short tapered stem, broad angular lobes and confident, clean notches. Vivid tangerine amber at top to deep vermilion orange at bottom, with a crisp subtle fold down the vertical center like precision-cut enamel. The ONLY interior ornament is a very simple, bold ivory printed circuit shaped like a Y with a central vertical trace, short diagonal branches bending outward, three distinct circular terminal pads. Emphasize simplicity. The wings rise out and up from behind the leaf and frame it, their tips just below the leaf summit. Each wing is EXACTLY THREE clean broad swept, tapered, stacked silver white blades with beautifully curved cuts between them, like folded paper in flight. Cool pale silver shading, almost white. Strong bilateral mirror symmetry, dimensional but graphic vector-like finish, immaculate contours, a restrained satin gradient on each plane. Minimal, timeless, professional, not intricate. Compact overall proportion around 1.2 wide to 1 tall. Optically centered. Fit full mark with narrow clear margins. Actual transparent background around the isolated emblem and through gaps. No backdrop, no app tile, no words or letters, no border, no black keylines, no shield, no scattered pixels, no halo, no glow, no drop shadow, no realistic feathers or fine lines, no mockup.
```
</details>
