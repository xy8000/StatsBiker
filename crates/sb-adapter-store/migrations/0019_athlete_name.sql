-- Migration 19 (v0.1.6 follow-up, operator request 2026-12-20): the athlete's
-- own display name behind the settings option that brings the athlete line of
-- the laptop navigation rail back. There is no default name: the column starts
-- empty and the empty string means "no name" (nothing is shown). The trimmed
-- name is stored at most 40 characters long, enforced here by the CHECK and by
-- the domain's `normalize_athlete_name`.

ALTER TABLE settings ADD COLUMN athlete_name TEXT NOT NULL DEFAULT ''
    CHECK (length(athlete_name) <= 40);
