# Design Decisions

## Editor: GrapesJS (vs Puck, Craft.js, Editor.js)

We picked [GrapesJS](https://grapesjs.com) (MIT) because:

- It is **purpose-built for WYSIWYG web builders** and produces clean
  `HTML + CSS` output, which is exactly the storage format the TV player
  consumes. No runtime framework dependency in the stored artifact.
- Supports a **block library**, **style manager**, **device/responsive
  preview**, and **undo/redo** out of the box — features the other options
  would require us to reimplement.
- Puck (React-centric) stores a JSON tree tied to React components — that
  would force the TV player to ship a React runtime *or* implement a JSON
  renderer. Rejected for payload/complexity reasons.
- Craft.js is a page-builder framework (a lower-level toolkit). Too much
  DIY for the scope here.
- Editor.js targets **long-form content** (block-based articles), not free
  positioning / full-bleed signage layouts. Wrong shape for the problem.

Trade-off: GrapesJS itself is ~1.3 MB minified. That cost is paid by the
**editor** — a desktop authoring tool, not the TV — so it does not affect
the player footprint.

## TV player: keeping HTML tiny

The player renders one document with:

- Pure HTML + inline `<style>` + a single inline `<script>`.
- No external fonts, no external JS, no icon fonts.
- CSS-only transitions (`opacity`, `transform: translateX`).
- Slides stay in the DOM as siblings (`<section class="slide">`); only the
  `.active` class rotates — animation stays on the compositor and layout
  does not reflow.
- Single-slide case: no `setInterval` is emitted (saves bytes, avoids a
  degenerate timer).

### Measured byte sizes for the 3-slide sample (`sample-tv-output.html`)

Source: `backend-module/verify/src/render_sample.rs` →
`cargo run --bin render_sample`.

| Region                      | Bytes |
|-----------------------------|------:|
| Total HTML document         | 1260  |
| `<script>…</script>` tag    |  186  |
| Inline JS only (sans tags)  |  169  |

Inline JS well under the 1 KB target. Adding more slides grows the document
linearly in slide markup; the JS remains constant ~170 B.

### CSP

`default-src 'self'; img-src 'self' data:; style-src 'self' 'unsafe-inline';
script-src 'self' 'unsafe-inline'`.

`'unsafe-inline'` is required because all CSS/JS lives inline to keep the
document self-contained. Acceptable for a single-tenant digital-signage
player running authored content; revisit if/when authors can inject
arbitrary third-party strings.

## Known limits / caveats

- **LG webOS compatibility**: CSS `inset` shorthand, `aspect-ratio`, and
  `transform` on `<section>` should work on webOS 5+; on webOS 3.x/4.x
  **verify on target device**. The base fallback (`opacity` + `visibility`
  + `position:absolute`) is safe on all modern WebKit/Blink.
- The player uses a single `setInterval` with fixed `duration_ms`. Per-slide
  durations, Ken-Burns effects, video, and media preloading are out of
  scope for this first cut.
- Slides are stored as arbitrary HTML+CSS from GrapesJS. We do not
  sanitize on the backend — authors are trusted. Revisit if the authoring
  surface ever accepts untrusted input.
- Static serving uses `ServeDir("frontend/dist")` relative to the
  control-plane's runtime working directory. Deployments must ensure the
  frontend is built and the CWD is correct, or the path should be made
  configurable.
- `AppState` is consumed only via `SqlitePool` clones (`router_with_pool`).
  If the sibling agent wants a trait-based wiring, `HasDb` is provided for
  a future refactor but not used.
- The frontend's countdown block is static placeholder markup; live
  countdown logic is a TODO (would require extra inline JS on the TV).
