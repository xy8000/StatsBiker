-- Migration 10 (BE-23): the one-time starter-library seed marker (WKT-24,
-- Q22 = a). The presence of the one row means the four starter template
-- files of §8.12 were written into `<data-dir>/workouts/` once; a starter
-- file the athlete deleted after that stays deleted (WKT-01) until
-- `Restore starter workouts` (WKT-25, v0.4) or a fresh store. The templates
-- themselves are ordinary files in the folder and never rows of this
-- database (WKT-01, Q20/§15).

CREATE TABLE library_seed (
    id INTEGER PRIMARY KEY CHECK (id = 1)
) STRICT;
