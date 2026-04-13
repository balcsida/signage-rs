import { BrowserRouter, Routes, Route } from "react-router-dom";
import Home from "./views/Home";
import Editor from "./views/Editor";
import Preview from "./views/Preview";
import "./App.css";

export default function App() {
  return (
    <BrowserRouter>
      <Routes>
        <Route path="/" element={<Home />} />
        <Route path="/editor/:slideshowId" element={<Editor />} />
        <Route path="/preview/:slideshowId" element={<Preview />} />
      </Routes>
    </BrowserRouter>
  );
}
