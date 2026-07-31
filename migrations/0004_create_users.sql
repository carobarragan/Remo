-- migrations/0004_create_users.sql
-- B2B authentication (sub-project 2a): users and their role grants. See docs/ANALISIS.md §7.1.
-- `app_user` (not `user`: reserved word in PostgreSQL). Roles live in `user_role`, not a column.

CREATE TABLE IF NOT EXISTS app_user (
    id            uuid        PRIMARY KEY,
    email         text        NOT NULL UNIQUE,
    password_hash text        NOT NULL,
    dttm_created  timestamptz NOT NULL DEFAULT now(),
    dttm_updated  timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS user_role (
    id          uuid        PRIMARY KEY,
    user_id     uuid        NOT NULL REFERENCES app_user (id) ON DELETE CASCADE,
    role        text        NOT NULL,          -- canonical Role::as_str
    scope_id    uuid,                          -- nullable until 2b defines the predicate
    valid_from  timestamptz NOT NULL DEFAULT now(),
    valid_to    timestamptz,
    UNIQUE (user_id, role)                     -- MVP; becomes (user_id, role, scope_id) in 2b
);

CREATE INDEX IF NOT EXISTS idx_user_role_user_id ON user_role (user_id);
