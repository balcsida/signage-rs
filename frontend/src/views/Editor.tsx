import { useEffect, useRef, useState } from "react";
import { useParams, Link } from "react-router-dom";
import grapesjs, { type Editor as GJS } from "grapesjs";
import "grapesjs/dist/css/grapes.min.css";
import { registerBlocks } from "../blocks/blocks";
import { api, type Slide, type Slideshow, type Transition } from "../api/client";

type LocalSlide = { html: string; css: string };

export default function Editor() {
  const { slideshowId = "" } = useParams();
  const canvasRef = useRef<HTMLDivElement>(null);
  const blocksRef = useRef<HTMLDivElement>(null);
  const stylesRef = useRef<HTMLDivElement>(null);
  const editorRef = useRef<GJS | null>(null);

  const [meta, setMeta] = useState<Slideshow | null>(null);
  const [slides, setSlides] = useState<LocalSlide[]>([{ html: "", css: "" }]);
  const [idx, setIdx] = useState(0);
  const [saving, setSaving] = useState(false);

  // Load slideshow
  useEffect(() => {
    if (!slideshowId) return;
    api.get(slideshowId).then((s) => {
      setMeta(s);
      const sl = (s.slides ?? []).map((x: Slide) => ({ html: x.html, css: x.css }));
      setSlides(sl.length > 0 ? sl : [{ html: "", css: "" }]);
      setIdx(0);
    });
  }, [slideshowId]);

  // Init GrapesJS once
  useEffect(() => {
    if (editorRef.current || !canvasRef.current || !blocksRef.current || !stylesRef.current) return;
    const ed = grapesjs.init({
      container: canvasRef.current,
      height: "100%",
      width: "auto",
      storageManager: false,
      panels: { defaults: [] },
      blockManager: { appendTo: blocksRef.current },
      styleManager: { appendTo: stylesRef.current },
    });
    registerBlocks(ed);
    editorRef.current = ed;
    return () => {
      ed.destroy();
      editorRef.current = null;
    };
  }, []);

  // Swap content when idx/slides changes
  useEffect(() => {
    const ed = editorRef.current;
    if (!ed) return;
    const cur = slides[idx];
    ed.setComponents(cur?.html ?? "");
    ed.setStyle(cur?.css ?? "");
  }, [idx, slides]);

  const syncFromEditor = (): LocalSlide[] => {
    const ed = editorRef.current;
    if (!ed) return slides;
    const copy = slides.slice();
    copy[idx] = { html: ed.getHtml(), css: ed.getCss() ?? "" };
    return copy;
  };

  const addSlide = () => {
    const copy = syncFromEditor();
    copy.push({ html: "", css: "" });
    setSlides(copy);
    setIdx(copy.length - 1);
  };
  const deleteSlide = (i: number) => {
    if (slides.length <= 1) return;
    const copy = syncFromEditor();
    copy.splice(i, 1);
    setSlides(copy);
    setIdx(Math.max(0, Math.min(idx, copy.length - 1)));
  };
  const move = (i: number, dir: -1 | 1) => {
    const j = i + dir;
    if (j < 0 || j >= slides.length) return;
    const copy = syncFromEditor();
    [copy[i], copy[j]] = [copy[j], copy[i]];
    setSlides(copy);
    setIdx(j);
  };

  const save = async () => {
    if (!meta) return;
    setSaving(true);
    try {
      const latest = syncFromEditor();
      setSlides(latest);
      await api.update(meta.id, {
        name: meta.name,
        transition: meta.transition,
        duration_ms: meta.duration_ms,
        slides: latest,
      });
    } finally {
      setSaving(false);
    }
  };

  if (!meta) return <div className="page">Loading…</div>;

  return (
    <div className="editor">
      <header className="editor-top">
        <Link to="/">&larr; All</Link>
        <input
          value={meta.name}
          onChange={(e) => setMeta({ ...meta, name: e.target.value })}
        />
        <label>
          Transition
          <select
            value={meta.transition}
            onChange={(e) =>
              setMeta({ ...meta, transition: e.target.value as Transition })
            }
          >
            <option value="fade">fade</option>
            <option value="slide-left">slide-left</option>
            <option value="none">none</option>
          </select>
        </label>
        <label>
          Duration (ms)
          <input
            type="number"
            min={500}
            step={500}
            value={meta.duration_ms}
            onChange={(e) =>
              setMeta({ ...meta, duration_ms: Number(e.target.value) || 500 })
            }
          />
        </label>
        <span className="spacer" />
        <Link to={`/preview/${meta.id}`}>Preview</Link>
        <button onClick={save} disabled={saving}>
          {saving ? "Saving…" : "Save"}
        </button>
      </header>
      <div className="editor-body">
        <aside className="slides-panel">
          <h3>Slides</h3>
          <ol>
            {slides.map((_, i) => (
              <li
                key={i}
                className={i === idx ? "active" : ""}
                onClick={() => {
                  setSlides(syncFromEditor());
                  setIdx(i);
                }}
              >
                <span>#{i + 1}</span>
                <span className="spacer" />
                <button onClick={(e) => { e.stopPropagation(); move(i, -1); }}>&uarr;</button>
                <button onClick={(e) => { e.stopPropagation(); move(i, 1); }}>&darr;</button>
                <button onClick={(e) => { e.stopPropagation(); deleteSlide(i); }}>x</button>
              </li>
            ))}
          </ol>
          <button onClick={addSlide}>+ Add slide</button>
          <h3>Blocks</h3>
          <div ref={blocksRef} className="blocks-host" />
        </aside>
        <main className="canvas-host" ref={canvasRef} />
        <aside className="styles-host" ref={stylesRef} />
      </div>
    </div>
  );
}
