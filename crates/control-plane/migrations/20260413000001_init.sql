-- Slideshow + Slide schema
CREATE TABLE IF NOT EXISTS slideshow (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    transition TEXT NOT NULL DEFAULT 'fade',
    duration_ms INTEGER NOT NULL DEFAULT 5000,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS slide (
    id TEXT PRIMARY KEY NOT NULL,
    slideshow_id TEXT NOT NULL REFERENCES slideshow(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    html TEXT NOT NULL DEFAULT '',
    css TEXT NOT NULL DEFAULT ''
);

CREATE INDEX IF NOT EXISTS idx_slide_slideshow ON slide(slideshow_id, position);
