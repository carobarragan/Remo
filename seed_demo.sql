-- ============================================================================
-- SEED DEMO: Datos realistas para testear los 3 flujos completos
-- Conductor / Gruista / Despachante
-- Ubicaciones reales en Buenos Aires / AMBA / Ruta 2
-- ============================================================================

BEGIN;

-- ── 1. Tow Units (grúas) para el gruista caro_barragan ──────────────────────
-- caro_barragan ya tiene rol tow_operator (user_id = b2f32adc-d466-4f42-aeb9-d36bd4283f1e)

INSERT INTO tow_unit (id, plate, tow_type, capabilities, lat, lon, status, operator_user_id) VALUES
  -- Grúa principal: plataforma en Lanús
  ('a0000001-0000-0000-0000-000000000001', 'GRU-001', 'flatbed',
   '{"winch","dollies"}', -34.7095, -58.3927, 'available',
   'b2f32adc-d466-4f42-aeb9-d36bd4283f1e'),
  -- Grúa secundaria: wheel lift en Avellaneda
  ('a0000001-0000-0000-0000-000000000002', 'GRU-002', 'wheel_lift',
   '{"winch"}', -34.6603, -58.3654, 'busy',
   'b2f32adc-d466-4f42-aeb9-d36bd4283f1e')
ON CONFLICT (id) DO NOTHING;

-- ── 2. Más vehículos para variedad ──────────────────────────────────────────

INSERT INTO vehicle (id, plate, class, fuel, drivetrain, transmission, low_clearance) VALUES
  ('b0000001-0000-0000-0000-000000000001', 'AB123CD', 'car', 'nafta', 'fwd', 'manual', false),
  ('b0000001-0000-0000-0000-000000000002', 'AC456EF', 'suv', 'diesel', 'awd', 'automatic', false),
  ('b0000001-0000-0000-0000-000000000003', 'AD789GH', 'pickup', 'nafta', 'rwd', 'manual', false),
  ('b0000001-0000-0000-0000-000000000004', 'AE012IJ', 'car', 'electric', 'fwd', 'automatic', true),
  ('b0000001-0000-0000-0000-000000000005', 'AF345KL', 'motorcycle', 'nafta', 'rwd', 'manual', false),
  ('b0000001-0000-0000-0000-000000000006', 'AG678MN', 'van', 'diesel', 'fwd', 'manual', false)
ON CONFLICT (id) DO NOTHING;

-- ── 3. Vehicle owners (vincular vehículos a conductores) ─────────────────────

-- carol@remo.com (driver) es dueña de AB123CD y AC456EF
INSERT INTO vehicle_owner (id, user_id, vehicle_id) VALUES
  ('c0000001-0000-0000-0000-000000000001', '96ad23d5-dcfb-4571-b3d2-e8614bb0181e',
   'b0000001-0000-0000-0000-000000000001'),
  ('c0000001-0000-0000-0000-000000000002', '96ad23d5-dcfb-4571-b3d2-e8614bb0181e',
   'b0000001-0000-0000-0000-000000000002')
ON CONFLICT (user_id, vehicle_id) DO NOTHING;

-- caro_barragan (driver role) es dueña de AD789GH
INSERT INTO vehicle_owner (id, user_id, vehicle_id) VALUES
  ('c0000001-0000-0000-0000-000000000003', 'b2f32adc-d466-4f42-aeb9-d36bd4283f1e',
   'b0000001-0000-0000-0000-000000000003')
ON CONFLICT (user_id, vehicle_id) DO NOTHING;

-- ── 4. User vehicles (registro del conductor en la app driver) ───────────────

INSERT INTO user_vehicle (id, user_id, plate, vehicle_class, fuel, transmission, is_default) VALUES
  ('cc000001-0000-0000-0000-000000000001', '96ad23d5-dcfb-4571-b3d2-e8614bb0181e',
   'AB123CD', 'car', 'nafta', 'manual', true),
  ('cc000001-0000-0000-0000-000000000002', 'b2f32adc-d466-4f42-aeb9-d36bd4283f1e',
   'AD789GH', 'pickup', 'nafta', 'manual', true)
ON CONFLICT (id) DO NOTHING;

-- ── 5. Dispatches en TODOS los estados ───────────────────────────────────────
-- Ubicaciones reales en Buenos Aires y alrededores

-- 5a. OFFERED — Moto varada en Autopista 25 de Mayo (tiene oferta pendiente)
INSERT INTO dispatch (id, vehicle_id, status, incident_lat, incident_lon, assigned_unit_id, delivery_code) VALUES
  ('d0000001-0000-0000-0000-000000000001', 'b0000001-0000-0000-0000-000000000005',
   'offered', -34.6262, -58.3990, NULL, NULL)
ON CONFLICT (id) DO NOTHING;

-- 5b. ASSIGNED — SUV en Avellaneda, gruista aceptó
INSERT INTO dispatch (id, vehicle_id, status, incident_lat, incident_lon, assigned_unit_id, delivery_code) VALUES
  ('d0000001-0000-0000-0000-000000000002', 'b0000001-0000-0000-0000-000000000002',
   'assigned', -34.6603, -58.3654, 'a0000001-0000-0000-0000-000000000001', '4821')
ON CONFLICT (id) DO NOTHING;

-- 5c. ON_ROUTE — Auto en Quilmes, gruista va en camino
INSERT INTO dispatch (id, vehicle_id, status, incident_lat, incident_lon, assigned_unit_id, delivery_code) VALUES
  ('d0000001-0000-0000-0000-000000000003', 'b0000001-0000-0000-0000-000000000001',
   'on_route', -34.7208, -58.2544, 'a0000001-0000-0000-0000-000000000001', '7193')
ON CONFLICT (id) DO NOTHING;

-- 5d. ON_SITE — Pickup en Ruta 2 km 60 (Chascomús), gruista llegó
INSERT INTO dispatch (id, vehicle_id, status, incident_lat, incident_lon, assigned_unit_id, delivery_code) VALUES
  ('d0000001-0000-0000-0000-000000000004', 'b0000001-0000-0000-0000-000000000003',
   'on_site', -35.4560, -58.8262, 'a0000001-0000-0000-0000-000000000001', '3356')
ON CONFLICT (id) DO NOTHING;

-- 5e. TOWING — Van siendo remolcada hacia taller en Berazategui
INSERT INTO dispatch (id, vehicle_id, status, incident_lat, incident_lon, assigned_unit_id, delivery_code) VALUES
  ('d0000001-0000-0000-0000-000000000005', 'b0000001-0000-0000-0000-000000000006',
   'towing', -34.7636, -58.2103, 'a0000001-0000-0000-0000-000000000002', '9012')
ON CONFLICT (id) DO NOTHING;

-- 5f. DELIVERED — Auto eléctrico entregado en taller La Plata
INSERT INTO dispatch (id, vehicle_id, status, incident_lat, incident_lon, assigned_unit_id, delivery_code) VALUES
  ('d0000001-0000-0000-0000-000000000006', 'b0000001-0000-0000-0000-000000000004',
   'delivered', -34.9215, -57.9545, 'a0000001-0000-0000-0000-000000000001', '5567')
ON CONFLICT (id) DO NOTHING;

-- 5g. ENTERED_SHOP — Auto entró al taller en Lomas de Zamora
INSERT INTO dispatch (id, vehicle_id, status, incident_lat, incident_lon, assigned_unit_id, delivery_code) VALUES
  ('d0000001-0000-0000-0000-000000000007', 'b0000001-0000-0000-0000-000000000001',
   'entered_shop', -34.7613, -58.3990, 'a0000001-0000-0000-0000-000000000001', '2244')
ON CONFLICT (id) DO NOTHING;

-- 5h. EXITED_SHOP — Servicio completado ayer (historial) - SUV en Palermo
INSERT INTO dispatch (id, vehicle_id, status, incident_lat, incident_lon, assigned_unit_id, delivery_code,
  dttm_created, dttm_updated) VALUES
  ('d0000001-0000-0000-0000-000000000008', 'b0000001-0000-0000-0000-000000000002',
   'exited_shop', -34.5875, -58.4236, 'a0000001-0000-0000-0000-000000000001', '8831',
   now() - interval '1 day', now() - interval '20 hours')
ON CONFLICT (id) DO NOTHING;

-- 5i. EXITED_SHOP — Otro completado hace 3 días (historial) - auto en Flores
INSERT INTO dispatch (id, vehicle_id, status, incident_lat, incident_lon, assigned_unit_id, delivery_code,
  dttm_created, dttm_updated) VALUES
  ('d0000001-0000-0000-0000-000000000009', 'b0000001-0000-0000-0000-000000000001',
   'exited_shop', -34.6345, -58.4631, 'a0000001-0000-0000-0000-000000000001', '1122',
   now() - interval '3 days', now() - interval '2 days')
ON CONFLICT (id) DO NOTHING;

-- 5j. CANCELLED — Cancelado por el conductor (Microcentro)
INSERT INTO dispatch (id, vehicle_id, status, incident_lat, incident_lon, assigned_unit_id, delivery_code,
  dttm_created, dttm_updated) VALUES
  ('d0000001-0000-0000-0000-000000000010', 'b0000001-0000-0000-0000-000000000003',
   'cancelled', -34.6037, -58.3816, 'a0000001-0000-0000-0000-000000000001', NULL,
   now() - interval '2 days', now() - interval '2 days')
ON CONFLICT (id) DO NOTHING;

-- 5k. UNSERVICEABLE — No se pudo atender (zona inundada en La Matanza)
INSERT INTO dispatch (id, vehicle_id, status, incident_lat, incident_lon, assigned_unit_id, delivery_code,
  dttm_created, dttm_updated) VALUES
  ('d0000001-0000-0000-0000-000000000011', 'b0000001-0000-0000-0000-000000000004',
   'unserviceable', -34.6701, -58.5629, NULL, NULL,
   now() - interval '4 days', now() - interval '4 days')
ON CONFLICT (id) DO NOTHING;

-- ── 6. Ofertas ───────────────────────────────────────────────────────────────

-- Oferta PENDIENTE para el dispatch "offered" (la que el gruista ve en su pantalla)
INSERT INTO offer (id, dispatch_id, unit_id, offered_at, expires_at, outcome) VALUES
  ('f0000001-0000-0000-0000-000000000001',
   'd0000001-0000-0000-0000-000000000001',
   'a0000001-0000-0000-0000-000000000001',
   now(), now() + interval '2 minutes', 'pending')
ON CONFLICT (dispatch_id, unit_id) DO NOTHING;

-- Oferta ACEPTADA para el dispatch "assigned"
INSERT INTO offer (id, dispatch_id, unit_id, offered_at, expires_at, outcome, responded_at) VALUES
  ('f0000001-0000-0000-0000-000000000002',
   'd0000001-0000-0000-0000-000000000002',
   'a0000001-0000-0000-0000-000000000001',
   now() - interval '30 minutes', now() - interval '28 minutes', 'accepted', now() - interval '29 minutes')
ON CONFLICT (dispatch_id, unit_id) DO NOTHING;

-- Oferta ACEPTADA para on_route
INSERT INTO offer (id, dispatch_id, unit_id, offered_at, expires_at, outcome, responded_at) VALUES
  ('f0000001-0000-0000-0000-000000000003',
   'd0000001-0000-0000-0000-000000000003',
   'a0000001-0000-0000-0000-000000000001',
   now() - interval '45 minutes', now() - interval '43 minutes', 'accepted', now() - interval '44 minutes')
ON CONFLICT (dispatch_id, unit_id) DO NOTHING;

-- Oferta RECHAZADA + luego ACEPTADA por otra unidad para on_site
INSERT INTO offer (id, dispatch_id, unit_id, offered_at, expires_at, outcome, responded_at) VALUES
  ('f0000001-0000-0000-0000-000000000004',
   'd0000001-0000-0000-0000-000000000004',
   'a0000001-0000-0000-0000-000000000002',
   now() - interval '2 hours', now() - interval '118 minutes', 'rejected', now() - interval '119 minutes'),
  ('f0000001-0000-0000-0000-000000000005',
   'd0000001-0000-0000-0000-000000000004',
   'a0000001-0000-0000-0000-000000000001',
   now() - interval '1 hour', now() - interval '58 minutes', 'accepted', now() - interval '59 minutes')
ON CONFLICT (dispatch_id, unit_id) DO NOTHING;

-- Oferta EXPIRADA para el dispatch cancelado
INSERT INTO offer (id, dispatch_id, unit_id, offered_at, expires_at, outcome) VALUES
  ('f0000001-0000-0000-0000-000000000006',
   'd0000001-0000-0000-0000-000000000010',
   'a0000001-0000-0000-0000-000000000001',
   now() - interval '2 days', now() - interval '2 days' + interval '2 minutes', 'expired')
ON CONFLICT (dispatch_id, unit_id) DO NOTHING;

-- ── 7. Dispatch Events (timeline de cada servicio) ───────────────────────────
-- Actor: despachante = caro@remo.com, gruista = caro_barragan

-- Events para dispatch ASSIGNED
INSERT INTO dispatch_event (id, dispatch_id, from_status, to_status, actor_id, actor_role, dttm_created) VALUES
  ('e0000001-0000-0000-0000-000000000001', 'd0000001-0000-0000-0000-000000000002',
   'requested', 'offered', '3e4237a1-707f-4757-9fbc-70310accf7b6', 'dispatcher', now() - interval '35 minutes'),
  ('e0000001-0000-0000-0000-000000000002', 'd0000001-0000-0000-0000-000000000002',
   'offered', 'assigned', 'b2f32adc-d466-4f42-aeb9-d36bd4283f1e', 'tow_operator', now() - interval '29 minutes')
ON CONFLICT (id) DO NOTHING;

-- Events para dispatch ON_ROUTE (completo hasta on_route)
INSERT INTO dispatch_event (id, dispatch_id, from_status, to_status, actor_id, actor_role, dttm_created) VALUES
  ('e0000001-0000-0000-0000-000000000003', 'd0000001-0000-0000-0000-000000000003',
   'requested', 'offered', '3e4237a1-707f-4757-9fbc-70310accf7b6', 'dispatcher', now() - interval '50 minutes'),
  ('e0000001-0000-0000-0000-000000000004', 'd0000001-0000-0000-0000-000000000003',
   'offered', 'assigned', 'b2f32adc-d466-4f42-aeb9-d36bd4283f1e', 'tow_operator', now() - interval '44 minutes'),
  ('e0000001-0000-0000-0000-000000000005', 'd0000001-0000-0000-0000-000000000003',
   'assigned', 'on_route', 'b2f32adc-d466-4f42-aeb9-d36bd4283f1e', 'tow_operator', now() - interval '40 minutes')
ON CONFLICT (id) DO NOTHING;

-- Events para dispatch ON_SITE
INSERT INTO dispatch_event (id, dispatch_id, from_status, to_status, actor_id, actor_role, dttm_created) VALUES
  ('e0000001-0000-0000-0000-000000000006', 'd0000001-0000-0000-0000-000000000004',
   'requested', 'offered', '3e4237a1-707f-4757-9fbc-70310accf7b6', 'dispatcher', now() - interval '2 hours'),
  ('e0000001-0000-0000-0000-000000000007', 'd0000001-0000-0000-0000-000000000004',
   'offered', 'assigned', 'b2f32adc-d466-4f42-aeb9-d36bd4283f1e', 'tow_operator', now() - interval '59 minutes'),
  ('e0000001-0000-0000-0000-000000000008', 'd0000001-0000-0000-0000-000000000004',
   'assigned', 'on_route', 'b2f32adc-d466-4f42-aeb9-d36bd4283f1e', 'tow_operator', now() - interval '55 minutes'),
  ('e0000001-0000-0000-0000-000000000009', 'd0000001-0000-0000-0000-000000000004',
   'on_route', 'on_site', 'b2f32adc-d466-4f42-aeb9-d36bd4283f1e', 'tow_operator', now() - interval '30 minutes')
ON CONFLICT (id) DO NOTHING;

-- Events para dispatch TOWING
INSERT INTO dispatch_event (id, dispatch_id, from_status, to_status, actor_id, actor_role, dttm_created) VALUES
  ('e0000001-0000-0000-0000-000000000010', 'd0000001-0000-0000-0000-000000000005',
   'requested', 'offered', '3e4237a1-707f-4757-9fbc-70310accf7b6', 'dispatcher', now() - interval '3 hours'),
  ('e0000001-0000-0000-0000-000000000011', 'd0000001-0000-0000-0000-000000000005',
   'offered', 'assigned', 'b2f32adc-d466-4f42-aeb9-d36bd4283f1e', 'tow_operator', now() - interval '2 hours 50 minutes'),
  ('e0000001-0000-0000-0000-000000000012', 'd0000001-0000-0000-0000-000000000005',
   'assigned', 'on_route', 'b2f32adc-d466-4f42-aeb9-d36bd4283f1e', 'tow_operator', now() - interval '2 hours 45 minutes'),
  ('e0000001-0000-0000-0000-000000000013', 'd0000001-0000-0000-0000-000000000005',
   'on_route', 'on_site', 'b2f32adc-d466-4f42-aeb9-d36bd4283f1e', 'tow_operator', now() - interval '2 hours'),
  ('e0000001-0000-0000-0000-000000000014', 'd0000001-0000-0000-0000-000000000005',
   'on_site', 'towing', 'b2f32adc-d466-4f42-aeb9-d36bd4283f1e', 'tow_operator', now() - interval '1 hour 30 minutes')
ON CONFLICT (id) DO NOTHING;

-- Events para EXITED_SHOP (completo, ayer)
INSERT INTO dispatch_event (id, dispatch_id, from_status, to_status, actor_id, actor_role, dttm_created) VALUES
  ('e0000001-0000-0000-0000-000000000020', 'd0000001-0000-0000-0000-000000000008',
   'requested', 'offered', '3e4237a1-707f-4757-9fbc-70310accf7b6', 'dispatcher', now() - interval '25 hours'),
  ('e0000001-0000-0000-0000-000000000021', 'd0000001-0000-0000-0000-000000000008',
   'offered', 'assigned', 'b2f32adc-d466-4f42-aeb9-d36bd4283f1e', 'tow_operator', now() - interval '24 hours 50 minutes'),
  ('e0000001-0000-0000-0000-000000000022', 'd0000001-0000-0000-0000-000000000008',
   'assigned', 'on_route', 'b2f32adc-d466-4f42-aeb9-d36bd4283f1e', 'tow_operator', now() - interval '24 hours 45 minutes'),
  ('e0000001-0000-0000-0000-000000000023', 'd0000001-0000-0000-0000-000000000008',
   'on_route', 'on_site', 'b2f32adc-d466-4f42-aeb9-d36bd4283f1e', 'tow_operator', now() - interval '24 hours'),
  ('e0000001-0000-0000-0000-000000000024', 'd0000001-0000-0000-0000-000000000008',
   'on_site', 'towing', 'b2f32adc-d466-4f42-aeb9-d36bd4283f1e', 'tow_operator', now() - interval '23 hours 30 minutes'),
  ('e0000001-0000-0000-0000-000000000025', 'd0000001-0000-0000-0000-000000000008',
   'towing', 'delivered', 'b2f32adc-d466-4f42-aeb9-d36bd4283f1e', 'tow_operator', now() - interval '22 hours'),
  ('e0000001-0000-0000-0000-000000000026', 'd0000001-0000-0000-0000-000000000008',
   'delivered', 'entered_shop', '3e4237a1-707f-4757-9fbc-70310accf7b6', 'dispatcher', now() - interval '21 hours'),
  ('e0000001-0000-0000-0000-000000000027', 'd0000001-0000-0000-0000-000000000008',
   'entered_shop', 'exited_shop', '3e4237a1-707f-4757-9fbc-70310accf7b6', 'dispatcher', now() - interval '20 hours')
ON CONFLICT (id) DO NOTHING;

-- Events para CANCELLED
INSERT INTO dispatch_event (id, dispatch_id, from_status, to_status, actor_id, actor_role, dttm_created) VALUES
  ('e0000001-0000-0000-0000-000000000030', 'd0000001-0000-0000-0000-000000000010',
   'requested', 'offered', '3e4237a1-707f-4757-9fbc-70310accf7b6', 'dispatcher', now() - interval '2 days'),
  ('e0000001-0000-0000-0000-000000000031', 'd0000001-0000-0000-0000-000000000010',
   'offered', 'assigned', 'b2f32adc-d466-4f42-aeb9-d36bd4283f1e', 'tow_operator', now() - interval '2 days' + interval '5 minutes'),
  ('e0000001-0000-0000-0000-000000000032', 'd0000001-0000-0000-0000-000000000010',
   'assigned', 'cancelled', '96ad23d5-dcfb-4571-b3d2-e8614bb0181e', 'driver', now() - interval '2 days' + interval '10 minutes')
ON CONFLICT (id) DO NOTHING;

-- ── 8. Dispatch Messages (chat conductor ↔ gruista) ──────────────────────────

-- Chat en dispatch ON_ROUTE (conductor pregunta cuánto falta)
INSERT INTO dispatch_message (id, dispatch_id, sender_id, sender_role, body, dttm_created) VALUES
  ('da000001-0000-0000-0000-000000000001', 'd0000001-0000-0000-0000-000000000003',
   '96ad23d5-dcfb-4571-b3d2-e8614bb0181e', 'driver',
   'Hola, estoy en Quilmes sobre Av. Mitre. El auto no arranca.', now() - interval '42 minutes'),
  ('da000001-0000-0000-0000-000000000002', 'd0000001-0000-0000-0000-000000000003',
   'b2f32adc-d466-4f42-aeb9-d36bd4283f1e', 'tow_operator',
   'Buen dia! Ya salgo para alla, estoy a unos 15 min. Esperame sobre la derecha.', now() - interval '40 minutes'),
  ('da000001-0000-0000-0000-000000000003', 'd0000001-0000-0000-0000-000000000003',
   '96ad23d5-dcfb-4571-b3d2-e8614bb0181e', 'driver',
   'Dale, perfecto. Estoy al lado de la YPF', now() - interval '39 minutes')
ON CONFLICT (id) DO NOTHING;

-- Chat en dispatch ON_SITE (gruista ya llegó)
INSERT INTO dispatch_message (id, dispatch_id, sender_id, sender_role, body, dttm_created) VALUES
  ('da000001-0000-0000-0000-000000000004', 'd0000001-0000-0000-0000-000000000004',
   'b2f32adc-d466-4f42-aeb9-d36bd4283f1e', 'tow_operator',
   'Ya estoy en la Ruta 2, te veo? Soy la grua blanca GRU-001', now() - interval '32 minutes'),
  ('da000001-0000-0000-0000-000000000005', 'd0000001-0000-0000-0000-000000000004',
   'b2f32adc-d466-4f42-aeb9-d36bd4283f1e', 'tow_operator',
   'Pasame el codigo de entrega cuando estes listo', now() - interval '28 minutes'),
  ('da000001-0000-0000-0000-000000000006', 'd0000001-0000-0000-0000-000000000004',
   '96ad23d5-dcfb-4571-b3d2-e8614bb0181e', 'driver',
   'Si te veo! El codigo es 3356', now() - interval '25 minutes')
ON CONFLICT (id) DO NOTHING;

-- Chat en dispatch TOWING
INSERT INTO dispatch_message (id, dispatch_id, sender_id, sender_role, body, dttm_created) VALUES
  ('da000001-0000-0000-0000-000000000007', 'd0000001-0000-0000-0000-000000000005',
   'b2f32adc-d466-4f42-aeb9-d36bd4283f1e', 'tow_operator',
   'Ya cargue la van, vamos para el taller de Berazategui. Llego en 20 min aprox.', now() - interval '1 hour'),
  ('da000001-0000-0000-0000-000000000008', 'd0000001-0000-0000-0000-000000000005',
   '96ad23d5-dcfb-4571-b3d2-e8614bb0181e', 'driver',
   'Gracias! Me avisas cuando llegues?', now() - interval '55 minutes'),
  ('da000001-0000-0000-0000-000000000009', 'd0000001-0000-0000-0000-000000000005',
   'b2f32adc-d466-4f42-aeb9-d36bd4283f1e', 'tow_operator',
   'Si, te mando foto cuando descargue', now() - interval '50 minutes')
ON CONFLICT (id) DO NOTHING;

-- ── 9. Offer cycles (tracking de reintentos) ─────────────────────────────────

INSERT INTO offer_cycle (dispatch_id, attempt, candidates, position, started_at) VALUES
  ('d0000001-0000-0000-0000-000000000001', 1,
   ARRAY['a0000001-0000-0000-0000-000000000001'::uuid], 0, now()),
  ('d0000001-0000-0000-0000-000000000002', 1,
   ARRAY['a0000001-0000-0000-0000-000000000001'::uuid], 0, now() - interval '35 minutes')
ON CONFLICT (dispatch_id) DO NOTHING;

-- ── 10. Organization memberships (para la consola multi-tenant) ──────────────

-- Asegurar que existe la org Remo
INSERT INTO organization (id, name, slug, org_type) VALUES
  ('ab000001-0000-0000-0000-000000000001', 'Remo Operaciones', 'remo', 'operator')
ON CONFLICT (slug) DO NOTHING;

-- Memberships para los dispatchers
INSERT INTO membership (user_id, org_id, org_role)
SELECT ur.user_id, (SELECT id FROM organization WHERE slug = 'remo'), 'admin'
FROM user_role ur WHERE ur.role = 'dispatcher'
ON CONFLICT (user_id, org_id) DO NOTHING;

COMMIT;
