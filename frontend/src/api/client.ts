export type Slide = { id?: string; position?: number; html: string; css: string };
export type Transition = "fade" | "slide-left" | "none";
export type Slideshow = {
  id: string;
  name: string;
  transition: Transition;
  duration_ms: number;
  updated_at?: string;
  slides?: Slide[];
};

const API = (import.meta.env.VITE_API_BASE as string) || "";

async function j<T>(r: Response): Promise<T> {
  if (!r.ok) throw new Error(`${r.status} ${r.statusText}`);
  return r.status === 204 ? (undefined as T) : ((await r.json()) as T);
}

export const api = {
  list: () => fetch(`${API}/api/slideshows`).then(j<Slideshow[]>),
  get: (id: string) => fetch(`${API}/api/slideshows/${id}`).then(j<Slideshow>),
  create: (name: string) =>
    fetch(`${API}/api/slideshows`, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ name }),
    }).then(j<Slideshow>),
  update: (id: string, body: Omit<Slideshow, "id" | "updated_at">) =>
    fetch(`${API}/api/slideshows/${id}`, {
      method: "PUT",
      headers: { "content-type": "application/json" },
      body: JSON.stringify(body),
    }).then(j<Slideshow>),
  remove: (id: string) =>
    fetch(`${API}/api/slideshows/${id}`, { method: "DELETE" }).then(j<void>),
};
