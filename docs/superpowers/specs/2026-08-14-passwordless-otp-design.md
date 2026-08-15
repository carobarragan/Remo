# Passwordless Auth via Email OTP

## Decisiones

- **Reemplaza** email+password completamente (no conviven)
- **Sender**: console log (`tracing::info!`) -- cero costo, se enchufar Resend/SMTP despues via trait
- **Registro**: usuario nuevo elige rol despues de verificar el codigo (como hoy)
- **Passkey**: descartado por ahora, OTP es suficiente para MVP

## Flow del usuario

```
1. Ingresa email        -> "Enviar codigo"
2. Ingresa codigo 6 dig -> "Verificar"
3. (solo nuevo) Elige rol -> "Crear cuenta"
4. JWT emitido          -> redirect a home del rol
```

## API Endpoints

Tres endpoints nuevos. Se eliminan `POST /auth/register` y `POST /auth/login`.

### POST /api/v1/auth/otp/send

Request: `{ "email": "user@example.com" }`
Response: `200 OK` (codigo logueado en consola del server)

- Valida formato de email
- Genera codigo de 6 digitos random
- Hashea con argon2, guarda en OTP store (moka cache, TTL 10 min)
- Loguea: `tracing::info!("OTP for {email}: {code}")`
- Si el email ya tiene un codigo pendiente, lo reemplaza (nuevo codigo)

### POST /api/v1/auth/otp/verify

Request: `{ "email": "user@example.com", "code": "482913" }`

Response (usuario existente):
```json
{ "token": "eyJ...", "token_type": "Bearer", "expires_in": 3600, "needs_role": false }
```

Response (usuario nuevo):
```json
{ "needs_role": true }
```

- Verifica el codigo contra el hash guardado
- Max 3 intentos por codigo, despues se invalida
- Si el usuario existe en DB: emite JWT directo
- Si no existe: marca el OTP como "verified" en el store, responde needs_role=true
- Codigo usado (exitosamente) se invalida

### POST /api/v1/auth/otp/register

Request: `{ "email": "user@example.com", "role": "driver" }`
Response:
```json
{ "token": "eyJ...", "token_type": "Bearer", "expires_in": 3600, "needs_role": false }
```

- Solo funciona si el email tiene un OTP en estado "verified" en el store
- Crea el usuario en DB con password_hash vacio (no se usa)
- Asigna el rol
- Emite JWT
- Invalida el OTP del store

### GET /api/v1/auth/me (sin cambios)

## Backend

### OtpService (`src/services/otp_service.rs`)

Trait + automock + DynOtpService, siguiendo el esqueleto d2c.

```rust
#[async_trait]
pub trait OtpServiceTrait: Send + Sync {
    async fn send_code(&self, email: &str) -> Result<(), AppError>;
    async fn verify_code(&self, email: &str, code: &str) -> Result<OtpVerifyResponse, AppError>;
    async fn register_verified(&self, email: &str, role: &str) -> Result<TokenResponse, AppError>;
}
```

**OTP Store**: `moka::future::Cache<String, OtpEntry>` con TTL 10 min.

```rust
struct OtpEntry {
    code_hash: String,       // argon2 hash del codigo
    attempts: u8,            // intentos de verificacion (max 3)
    verified: bool,          // true despues de verify exitoso (para register)
}
```

**Dependencias inyectadas**:
- `DynUserRepository` (buscar/crear usuario)
- JWT secret + TTL (para emitir tokens)

**Console sender**: `tracing::info!("OTP for {}: {}", email, code)` en el metodo `send_code`.

### Cambios en AuthService

- Se elimina `login()` y `register()` del trait
- Se mantiene `me()` sin cambios
- Los metodos privados `issue_for` y `load_user_response` se reusan desde OtpService (o se extraen a un helper compartido)

### DTOs (`src/dtos/otp_dto.rs`)

```rust
pub struct OtpSendRequest { pub email: String }
pub struct OtpVerifyRequest { pub email: String, pub code: String }
pub struct OtpRegisterRequest { pub email: String, pub role: String }
pub struct OtpVerifyResponse { pub token: Option<TokenResponse>, pub needs_role: bool }
```

### Constantes

Nuevas rutas en `src/constant/constants.rs`:
- `PATH_OTP_SEND`, `PATH_OTP_VERIFY`, `PATH_OTP_REGISTER`
- `PATH_API_V1_AUTH_OTP_SEND`, etc.

### Wiring (`src/core/wiring.rs`)

Instanciar `OtpService` con moka cache + user repo + jwt config. Montar rutas nuevas.

## Frontend

### SplashLogin.tsx

Multi-step form con 3 estados:

1. **step=email**: campo email + boton "Enviar codigo"
2. **step=code**: 6 inputs numericos con auto-advance + boton "Verificar" + link "Reenviar"
3. **step=role** (solo si needs_role): selector de rol + boton "Crear cuenta"

Se eliminan: campo password, toggle ojo, link "olvidaste password".

### auth.tsx

El AuthContext cambia:
- `login(email, password)` -> se elimina
- Nuevo: `sendOtp(email)`, `verifyOtp(email, code)`, `completeRegistration(email, role)`

### api.ts

Nuevas funciones:
- `sendOtp(email)` -> POST /auth/otp/send
- `verifyOtp(email, code)` -> POST /auth/otp/verify
- `completeRegistration(email, role)` -> POST /auth/otp/register

Se eliminan: `login()`, `register()`.

## Tests

### otp_service.rs (unit)
- when_send_code_should_store_hashed_entry
- when_verify_with_correct_code_existing_user_should_return_token
- when_verify_with_correct_code_new_user_should_return_needs_role
- when_verify_with_wrong_code_should_unauthorized
- when_verify_exceeds_max_attempts_should_invalidate
- when_register_without_verified_otp_should_bad_request
- when_register_with_verified_otp_should_create_user_and_return_token
- when_register_with_unknown_role_should_bad_request

### auth_controller.rs (unit)
- Actualizar tests para los 3 endpoints nuevos
- Eliminar tests de login/register viejos

### auth_it.rs (integration)
- Actualizar para el flow OTP completo

## Archivos tocados

**Nuevos:**
- `src/services/otp_service.rs`
- `src/dtos/otp_dto.rs`
- `src/stub/otp_stub.rs`

**Modificados:**
- `src/services/auth_service.rs` (eliminar login/register)
- `src/controllers/auth_controller.rs` (nuevas rutas, eliminar viejas)
- `src/dtos/auth_dto.rs` (eliminar LoginRequest, RegisterRequest)
- `src/constant/constants.rs` (nuevas rutas)
- `src/core/wiring.rs` (inyectar OtpService)
- `src/services/mod.rs`, `src/dtos/mod.rs`, `src/stub/mod.rs`
- `web/src/pages/SplashLogin.tsx` (multi-step OTP)
- `web/src/auth.tsx` (nuevo auth context)
- `web/src/api.ts` (nuevas llamadas)
- `tests/auth_it.rs`
