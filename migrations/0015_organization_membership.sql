-- Organization: a tenant (insurer, tow company, or Remo operator)
CREATE TABLE organization (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name        TEXT NOT NULL,
    slug        TEXT NOT NULL UNIQUE,
    org_type    TEXT NOT NULL,
    dttm_created TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Membership: which users belong to which orgs, with what role
CREATE TABLE membership (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id     UUID NOT NULL REFERENCES app_user(id),
    org_id      UUID NOT NULL REFERENCES organization(id),
    org_role    TEXT NOT NULL,
    dttm_created TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE(user_id, org_id)
);

-- Seed: default operator org
INSERT INTO organization (name, slug, org_type)
VALUES ('Remo Operaciones', 'remo', 'operator');

-- Seed: all existing dispatchers become admin members
INSERT INTO membership (user_id, org_id, org_role)
SELECT ur.user_id, (SELECT id FROM organization WHERE slug = 'remo'), 'admin'
FROM user_role ur WHERE ur.role = 'dispatcher'
ON CONFLICT DO NOTHING;
