// Custom GrapesJS block library — semantic HTML, minimal inline styles.
import type { Editor } from "grapesjs";

export function registerBlocks(editor: Editor) {
  const bm = editor.BlockManager;
  const add = (id: string, label: string, content: string) =>
    bm.add(id, { label, category: "Signage", content, media: "" });

  add("sg-heading", "Heading", `<h1>Your heading</h1>`);
  add("sg-text", "Text", `<p>Body text goes here.</p>`);
  add(
    "sg-image",
    "Image",
    `<img src="https://via.placeholder.com/600x300" alt="" style="max-width:100%;height:auto"/>`,
  );
  add(
    "sg-fullbleed",
    "Full-bleed Image",
    `<div style="position:absolute;inset:0;background:#222 center/cover no-repeat;"></div>`,
  );
  add(
    "sg-rect",
    "Rectangle",
    `<div style="width:200px;height:120px;background:#4a90e2;"></div>`,
  );
  add(
    "sg-cols",
    "2-column layout",
    `<div style="display:flex;gap:24px"><div style="flex:1"><h2>Left</h2></div><div style="flex:1"><h2>Right</h2></div></div>`,
  );
  add(
    "sg-countdown",
    "Countdown",
    `<div data-countdown="2026-12-31T00:00:00Z" style="text-align:center"><h2>Opens in</h2><p style="font-size:48px;font-weight:700">--</p></div>`,
  );
}
