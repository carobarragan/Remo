# Autenticación B2B (sub-proyecto 2a) — diseño

Fecha: 2026-07-29 · Estado: aprobado, listo para plan de implementación.

## Contexto

Sub-proyecto #2 (auth y roles) del roadmap. Se **decompone**: 2a = autenticación B2B (esta spec);
2b = scoping por filas (los predicados WHERE de §7.1), que depende de datos aún inexistentes
(asignación de grúa, taller/destino, organización) y se hace por rol a medida que existan.

## Objetivo

Login con email + contraseña que emite un JWT, usuarios y roles en la base, y rutas protegidas.
Testeable en Postman (registrar → login → token → ruta protegida) y visible en la base.

## Alcance

**Dentro:** `Role` (4 de §7.1), `app_user` + `user_role`, hashing argon2, JWT HS256 auto-emitido,
`POST /auth/register` (MVP abierto), `POST /auth/login`, `GET /auth/me`, extractor `AuthUser`,
protección (solo autenticación) de las rutas `/services`.

**Fuera:** scoping por filas / `AccessScope` real por rol (2b); flujo conductor patente+OTP (necesita
SMS, choca con $0); invitación por organización; passkeys (futuro, ideal para el flujo conductor);
magic links; revocación de token.

## Decisiones tomadas

1. **JWT auto-emitido HS256** con `JWT_SECRET` del `.env` (sin provider externo, $0).
2. **argon2** para el hash de contraseña.
3. **`POST /auth/register` abierto** (MVP de dev, marcado): se reemplaza por invitación en 2b.
4. Contraseña **≥ 8 caracteres**; email duplicado → **409**.
5. El token lleva la **lista de roles**, no un "rol activo"; la selección de contexto/`scope_id` es 2b.
6. Unicidad de email por **check-then-insert** (no por parseo de código PG); ventana de carrera mínima.
7. `register` = **dos escrituras secuenciales** (user, luego role), sin transacción (MVP).
8. Login: email desconocido y contraseña mala devuelven el **mismo** `Unauthorized`.
9. Wiring: **routers con estado propio anidados** + `Extension(Arc<AuthState>)` (refina el `AppState`
   del brainstorm; mismo resultado, menos código).

## Sección 1 — Dominio + primitivas

- **`enums/role_enum.rs`**: `Role { Driver, TowOperator, ShopStaff, Dispatcher }` con `as_str`
  (`driver` · `tow_operator` · `shop_staff` · `dispatcher`) + `parse` + `TryFrom<String>` + `Display`.
- **`models/user_models.rs`**:
  - `User { id: Uuid, email: String, password_hash: String, dttm_created, dttm_updated }` (`FromRow`).
  - `UserRole { id, user_id, role: Role (try_from), scope_id: Option<Uuid>, valid_from, valid_to: Option }` (`FromRow`).
  - `NewUser { email, password_hash }` (input del insert).
- **`utils/password_util.rs`** (argon2): `hash_password(&str) -> Result<String, AppError>` y
  `verify_password(hash: &str, password: &str) -> Result<bool, AppError>`. Errores internos de argon2
  → `AppError::Internal`.
- **`core/jwt.rs`**: `Claims { sub: Uuid, roles: Vec<Role>, exp: i64, iat: i64 }`;
  `issue_token(secret: &str, ttl_secs: i64, user_id: Uuid, roles: &[Role]) -> Result<String, AppError>`
  y `verify_token(secret: &str, token: &str) -> Result<Claims, AppError>` (HS256; token inválido/
  expirado → `AppError::Unauthorized`). `Role` deriva `Serialize/Deserialize` para viajar en el claim.

## Sección 2 — Persistencia

`migrations/0003_create_users.sql`:
```sql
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
    role        text        NOT NULL,
    scope_id    uuid,
    valid_from  timestamptz NOT NULL DEFAULT now(),
    valid_to    timestamptz,
    UNIQUE (user_id, role)
);
CREATE INDEX IF NOT EXISTS idx_user_role_user_id ON user_role (user_id);
```
`app_user` (no `user`: palabra reservada en PG). Al aplicar: `ALTER TABLE app_user OWNER TO remo;`
y `ALTER TABLE user_role OWNER TO remo;`.

## Sección 3 — API / DTO / flujo + extractor

Endpoints (bajo `/api/v1`): `POST /auth/register`, `POST /auth/login`, `GET /auth/me` (protegido);
y las `/services` pasan a exigir JWT.

DTOs (`dtos/auth_dto.rs`): `RegisterRequest{email,password,role}`, `LoginRequest{email,password}`
(Deserialize+ToSchema); `TokenResponse{token,token_type,expires_in}`,
`UserResponse{id,email,roles:Vec<String>}` (Serialize+ToSchema).

`AuthUser` extractor (`core/auth_user.rs`): `FromRequestParts`; lee `Authorization: Bearer`, valida
con `verify_token` usando el secreto de `Arc<AuthState>` (vía `Extension`), produce
`AuthUser{ user_id: Uuid, roles: Vec<Role> }`; falla → `Unauthorized`. `AuthState { jwt_secret: String }`.

`AuthService` (trait `#[cfg_attr(test, mockall::automock)]` + `DynAuthService`), inyecta
`DynUserRepository` + `jwt_secret` + `jwt_ttl_secs`:
- `register(&RegisterRequest) -> UserResponse`: valida pass≥8 y rol; `find_by_email` (Some → Conflict);
  hash; `create_user`; `add_role`.
- `login(&LoginRequest) -> TokenResponse`: `find_by_email`; `verify_password`; `find_roles`;
  `issue_token`. Falla → `Unauthorized`.
- `me(user_id) -> UserResponse`.

`UserRepository` (trait + `PgUserRepository` + `DynUserRepository`): `find_by_email(&str)
-> Result<Option<User>>`, `find_by_id(Uuid) -> Result<Option<User>>`, `create_user(&NewUser)
-> Result<User>`, `add_role(user_id, role, scope_id) -> Result<UserRole>`, `find_roles(user_id)
-> Result<Vec<UserRole>>`.

Wiring (`core/wiring.rs`, `main.rs`): `build_auth_service(pool, config)`; el router arma
`service_controller::router().with_state(service)` y `auth_controller::router().with_state(auth)`
como `Router<()>`, los nestea (`/api/v1` y `/api/v1/auth`), agrega `.route("/health")` y
`.layer(Extension(Arc::new(AuthState{ jwt_secret })))`. Los handlers de `/services` reciben
`_auth: AuthUser` para exigir token.

Config (`core/config.rs`): `jwt_secret` (requerido) + `jwt_ttl_secs` (default 86400). `.env.example`
suma `JWT_SECRET=...`.

Deps nuevas: `argon2`, `jsonwebtoken`.

## Sección 4 — Testing (CONVENCIONES §4.2)

- **`Role`**: roundtrip `as_str`/`parse`.
- **`password_util`**: hash ≠ texto; verify true/false.
- **`jwt`**: issue→verify roundtrip; token manipulado → error; token expirado → error.
- **`UserRepository`**: tests mock.
- **`AuthService` (`mockall`):** register válido (hash ≠ pass, UserResponse) · email existente →
  Conflict · pass<8 → BadRequest · rol inválido → BadRequest · login válido → token · email
  desconocido → Unauthorized · pass mala → Unauthorized · me → user+roles.
- **`AuthUser`:** Bearer válido → AuthUser; sin header → 401; token inválido → 401.
- **Controllers:** register 201/409, login 200/401, me 200.
- **Integración (`tests/auth_it.rs`, `tower::oneshot` + fakes, hash+JWT reales):** register → 201;
  login → 200+token; `GET /auth/me` con Bearer → 200 (email correcto); `/services` sin token → 401,
  con token → pasa. El SQL real se prueba contra Postgres al correrlo.

## Archivos afectados

Nuevos: `enums/role_enum.rs`, `models/user_models.rs`, `utils/password_util.rs`, `core/jwt.rs`,
`core/auth_user.rs`, `dtos/auth_dto.rs`, `repositories/user_repository.rs`, `services/auth_service.rs`,
`controllers/auth_controller.rs`, `migrations/0003_create_users.sql`, `tests/auth_it.rs`.
Modificados: `Cargo.toml` (deps), `core/config.rs`, `core/wiring.rs`, `core/mod.rs`, `main.rs`
(router + Extension), `controllers/service_controller.rs` (param `AuthUser`), `constant/constants.rs`
(paths de auth), y los `mod.rs` de cada capa. `.env.example`.

## Decisiones abiertas

- Rol activo / `scope_id` real y predicados por fila → 2b.
- Transacción en `register` (hoy dos escrituras) → cuando aparezca la capa de transacciones.
- Passkeys / flujo conductor OTP → futuro.

<!-- End of File -->
