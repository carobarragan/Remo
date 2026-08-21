-- seeds/dev_seed.sql
-- Seed data for local development. Run after migrations:
--   psql $DATABASE_URL -f seeds/dev_seed.sql
--
-- Password for ALL users: Remo2024!
-- Idempotent: uses ON CONFLICT DO NOTHING.

BEGIN;

-- ══════════════════════════════════════════════════════════════════════════════
-- 1. Users
-- ══════════════════════════════════════════════════════════════════════════════

INSERT INTO app_user (id, email, password_hash) VALUES
  ('a0000000-0000-0000-0000-000000000001', 'driver@remo.test',
   '$argon2id$v=19$m=19456,t=2,p=1$JCuusRHGhHWBXdFPlfInaw$oZphLfdyoefOKuIGE98MJH9yK7ocyDA1mKFTGEweptA'),
  ('a0000000-0000-0000-0000-000000000002', 'dispatcher@remo.test',
   '$argon2id$v=19$m=19456,t=2,p=1$JCuusRHGhHWBXdFPlfInaw$oZphLfdyoefOKuIGE98MJH9yK7ocyDA1mKFTGEweptA'),
  ('a0000000-0000-0000-0000-000000000003', 'gruero@remo.test',
   '$argon2id$v=19$m=19456,t=2,p=1$JCuusRHGhHWBXdFPlfInaw$oZphLfdyoefOKuIGE98MJH9yK7ocyDA1mKFTGEweptA'),
  ('a0000000-0000-0000-0000-000000000004', 'taller@remo.test',
   '$argon2id$v=19$m=19456,t=2,p=1$JCuusRHGhHWBXdFPlfInaw$oZphLfdyoefOKuIGE98MJH9yK7ocyDA1mKFTGEweptA')
ON CONFLICT (email) DO NOTHING;

-- ══════════════════════════════════════════════════════════════════════════════
-- 2. Roles
-- ══════════════════════════════════════════════════════════════════════════════

INSERT INTO user_role (id, user_id, role) VALUES
  ('b0000000-0000-0000-0000-000000000001', 'a0000000-0000-0000-0000-000000000001', 'driver'),
  ('b0000000-0000-0000-0000-000000000002', 'a0000000-0000-0000-0000-000000000002', 'dispatcher'),
  ('b0000000-0000-0000-0000-000000000003', 'a0000000-0000-0000-0000-000000000003', 'tow_operator'),
  ('b0000000-0000-0000-0000-000000000004', 'a0000000-0000-0000-0000-000000000004', 'shop_staff')
ON CONFLICT (user_id, role) DO NOTHING;

-- ══════════════════════════════════════════════════════════════════════════════
-- 3. Vehicles
-- ══════════════════════════════════════════════════════════════════════════════

INSERT INTO vehicle (id, plate, class, fuel, drivetrain, transmission, low_clearance) VALUES
  ('c0000000-0000-0000-0000-000000000001', 'AB123CD', 'car', 'combustion', 'fwd', 'manual', false),
  ('c0000000-0000-0000-0000-000000000002', 'MO456TO', 'motorcycle', 'combustion', 'rwd', 'manual', false)
ON CONFLICT (plate) DO NOTHING;

-- ══════════════════════════════════════════════════════════════════════════════
-- 4. Vehicle ↔ Driver ownership
-- ══════════════════════════════════════════════════════════════════════════════

INSERT INTO vehicle_owner (id, user_id, vehicle_id) VALUES
  ('d0000000-0000-0000-0000-000000000001', 'a0000000-0000-0000-0000-000000000001', 'c0000000-0000-0000-0000-000000000001'),
  ('d0000000-0000-0000-0000-000000000002', 'a0000000-0000-0000-0000-000000000001', 'c0000000-0000-0000-0000-000000000002')
ON CONFLICT (user_id, vehicle_id) DO NOTHING;

-- ══════════════════════════════════════════════════════════════════════════════
-- 5. Tow units (gruas)
-- ══════════════════════════════════════════════════════════════════════════════

INSERT INTO tow_unit (id, plate, tow_type, capabilities, lat, lon, status, operator_user_id) VALUES
  ('e0000000-0000-0000-0000-000000000001', 'GR001AA', 'flatbed',
   ARRAY['heavy_vehicle','low_clearance','electric'], -34.6037, -58.3816, 'available',
   'a0000000-0000-0000-0000-000000000003'),
  ('e0000000-0000-0000-0000-000000000002', 'GR002BB', 'hook',
   ARRAY['motorcycle'], -34.6158, -58.4333, 'available',
   'a0000000-0000-0000-0000-000000000003')
ON CONFLICT DO NOTHING;

-- ══════════════════════════════════════════════════════════════════════════════
-- 6. Dispatches (3 estados distintos)
-- ══════════════════════════════════════════════════════════════════════════════

-- 6a. Completado (exited_shop) — flujo terminado
INSERT INTO dispatch (id, vehicle_id, status, incident_lat, incident_lon, assigned_unit_id, photos, dttm_created, dttm_updated) VALUES
  ('f0000000-0000-0000-0000-000000000001', 'c0000000-0000-0000-0000-000000000001',
   'exited_shop', -34.6037, -58.3816, 'e0000000-0000-0000-0000-000000000001',
   '[{"mime_type":"image/jpeg","description":"Auto con rueda pinchada en Av. Corrientes","tags":["flat_tire","damage"]}]'::jsonb,
   now() - interval '3 days', now() - interval '2 days')
ON CONFLICT DO NOTHING;

-- 6b. En camino (on_route) — operador aceptó y sale
INSERT INTO dispatch (id, vehicle_id, status, incident_lat, incident_lon, assigned_unit_id, photos, dttm_created, dttm_updated) VALUES
  ('f0000000-0000-0000-0000-000000000002', 'c0000000-0000-0000-0000-000000000001',
   'on_route', -34.6158, -58.4333, 'e0000000-0000-0000-0000-000000000001',
   '[]'::jsonb,
   now() - interval '1 hour', now() - interval '30 minutes')
ON CONFLICT DO NOTHING;

-- 6c. Recién pedido (requested) — sin asignar
INSERT INTO dispatch (id, vehicle_id, status, incident_lat, incident_lon, photos, dttm_created, dttm_updated) VALUES
  ('f0000000-0000-0000-0000-000000000003', 'c0000000-0000-0000-0000-000000000002',
   'requested', -34.5890, -58.3970, '[]'::jsonb,
   now() - interval '5 minutes', now() - interval '5 minutes')
ON CONFLICT DO NOTHING;

-- ══════════════════════════════════════════════════════════════════════════════
-- 7. Dispatch events (log de transiciones del dispatch completado)
-- ══════════════════════════════════════════════════════════════════════════════

INSERT INTO dispatch_event (id, dispatch_id, from_status, to_status, actor_id, actor_role, dttm_created) VALUES
  -- Dispatch 1: flujo completo
  ('10000000-0000-0000-0000-000000000001', 'f0000000-0000-0000-0000-000000000001',
   'requested', 'offered', 'a0000000-0000-0000-0000-000000000002', 'dispatcher',
   now() - interval '3 days' + interval '5 minutes'),
  ('10000000-0000-0000-0000-000000000002', 'f0000000-0000-0000-0000-000000000001',
   'offered', 'assigned', 'a0000000-0000-0000-0000-000000000003', 'tow_operator',
   now() - interval '3 days' + interval '10 minutes'),
  ('10000000-0000-0000-0000-000000000003', 'f0000000-0000-0000-0000-000000000001',
   'assigned', 'on_route', 'a0000000-0000-0000-0000-000000000003', 'tow_operator',
   now() - interval '3 days' + interval '12 minutes'),
  ('10000000-0000-0000-0000-000000000004', 'f0000000-0000-0000-0000-000000000001',
   'on_route', 'on_site', 'a0000000-0000-0000-0000-000000000003', 'tow_operator',
   now() - interval '3 days' + interval '30 minutes'),
  ('10000000-0000-0000-0000-000000000005', 'f0000000-0000-0000-0000-000000000001',
   'on_site', 'towing', 'a0000000-0000-0000-0000-000000000003', 'tow_operator',
   now() - interval '3 days' + interval '45 minutes'),
  ('10000000-0000-0000-0000-000000000006', 'f0000000-0000-0000-0000-000000000001',
   'towing', 'delivered', 'a0000000-0000-0000-0000-000000000003', 'tow_operator',
   now() - interval '2 days' - interval '12 hours'),
  ('10000000-0000-0000-0000-000000000007', 'f0000000-0000-0000-0000-000000000001',
   'delivered', 'entered_shop', 'a0000000-0000-0000-0000-000000000004', 'shop_staff',
   now() - interval '2 days' - interval '11 hours'),
  ('10000000-0000-0000-0000-000000000008', 'f0000000-0000-0000-0000-000000000001',
   'entered_shop', 'exited_shop', 'a0000000-0000-0000-0000-000000000004', 'shop_staff',
   now() - interval '2 days'),
  -- Dispatch 2: hasta on_route
  ('10000000-0000-0000-0000-000000000009', 'f0000000-0000-0000-0000-000000000002',
   'requested', 'offered', 'a0000000-0000-0000-0000-000000000002', 'dispatcher',
   now() - interval '55 minutes'),
  ('10000000-0000-0000-0000-000000000010', 'f0000000-0000-0000-0000-000000000002',
   'offered', 'assigned', 'a0000000-0000-0000-0000-000000000003', 'tow_operator',
   now() - interval '50 minutes'),
  ('10000000-0000-0000-0000-000000000011', 'f0000000-0000-0000-0000-000000000002',
   'assigned', 'on_route', 'a0000000-0000-0000-0000-000000000003', 'tow_operator',
   now() - interval '30 minutes')
ON CONFLICT DO NOTHING;

-- ══════════════════════════════════════════════════════════════════════════════
-- 8. Offers (dispatch 2 — aceptado por la grúa 1)
-- ══════════════════════════════════════════════════════════════════════════════

INSERT INTO offer (id, dispatch_id, unit_id, offered_at, expires_at, outcome, responded_at) VALUES
  ('20000000-0000-0000-0000-000000000001', 'f0000000-0000-0000-0000-000000000002',
   'e0000000-0000-0000-0000-000000000001',
   now() - interval '55 minutes', now() - interval '50 minutes',
   'accepted', now() - interval '50 minutes')
ON CONFLICT (dispatch_id, unit_id) DO NOTHING;

INSERT INTO offer_cycle (dispatch_id, attempt, candidates, position, started_at) VALUES
  ('f0000000-0000-0000-0000-000000000002', 1,
   ARRAY['e0000000-0000-0000-0000-000000000001'::uuid, 'e0000000-0000-0000-0000-000000000002'::uuid],
   1, now() - interval '55 minutes')
ON CONFLICT (dispatch_id) DO NOTHING;

COMMIT;

-- ══════════════════════════════════════════════════════════════════════════════
-- Verification queries (uncomment to check)
-- ══════════════════════════════════════════════════════════════════════════════
-- SELECT u.email, r.role FROM app_user u JOIN user_role r ON r.user_id = u.id ORDER BY u.email;
-- SELECT d.id, v.plate, d.status, d.assigned_unit_id FROM dispatch d JOIN vehicle v ON v.id = d.vehicle_id;
-- SELECT de.dispatch_id, de.from_status, de.to_status, u.email, de.actor_role FROM dispatch_event de JOIN app_user u ON u.id = de.actor_id ORDER BY de.dispatch_id, de.dttm_created;
