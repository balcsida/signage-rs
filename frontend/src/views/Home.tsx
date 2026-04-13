import { useEffect, useState } from "react";
import { Link } from "react-router-dom";
import { api, type Slideshow } from "../api/client";

export default function Home() {
  const [items, setItems] = useState<Slideshow[]>([]);
  const [name, setName] = useState("");
  const [err, setErr] = useState<string | null>(null);

  const reload = () => api.list().then(setItems).catch((e) => setErr(String(e)));
  useEffect(() => {
    reload();
  }, []);

  const create = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim()) return;
    const s = await api.create(name.trim());
    setName("");
    setItems((xs) => [s, ...xs]);
  };

  const remove = async (id: string) => {
    if (!confirm("Delete this slideshow?")) return;
    await api.remove(id);
    setItems((xs) => xs.filter((x) => x.id !== id));
  };

  return (
    <div className="page">
      <h1>Slideshows</h1>
      {err && <p className="err">{err}</p>}
      <form onSubmit={create} className="row">
        <input
          placeholder="New slideshow name"
          value={name}
          onChange={(e) => setName(e.target.value)}
        />
        <button type="submit">Create</button>
      </form>
      <ul className="list">
        {items.map((s) => (
          <li key={s.id}>
            <span>{s.name}</span>
            <span className="spacer" />
            <Link to={`/editor/${s.id}`}>Edit</Link>
            <Link to={`/preview/${s.id}`}>Preview</Link>
            <button onClick={() => remove(s.id)}>Delete</button>
          </li>
        ))}
        {items.length === 0 && <li className="muted">No slideshows yet.</li>}
      </ul>
    </div>
  );
}
