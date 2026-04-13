import { useParams, Link } from "react-router-dom";

export default function Preview() {
  const { slideshowId = "" } = useParams();
  const base = (import.meta.env.VITE_API_BASE as string) || "";
  return (
    <div className="preview">
      <header>
        <Link to="/">&larr; All</Link>
        <Link to={`/editor/${slideshowId}`}>Edit</Link>
      </header>
      <iframe
        title="preview"
        src={`${base}/tv/${slideshowId}`}
        className="preview-frame"
      />
    </div>
  );
}
