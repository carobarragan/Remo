# Role-Based Views — Design Spec

> Frontend muestra pantallas y navbar segun el rol del usuario logueado.

## Contexto

El backend ya tiene roles en el JWT (`claims.roles: Vec<Role>`). El frontend trata el token como opaco — nunca lo decodifica. Hoy todas las paginas son visibles para todos.

Roles del backend: `driver`, `tow_operator`, `shop_staff`, `dispatcher`.

## Cambios

### 1. Decodificar el JWT en el frontend

Nueva utilidad `parseToken(token: string): ParsedToken | null` que decodifica el payload base64 del JWT sin verificar firma (eso lo hace el backend). Retorna `{ userId: string, roles: string[], exp: number }`.

### 2. AuthContext

Nuevo contexto React `AuthProvider` que:

- Lee el token de localStorage al montar y lo parsea.
- Expone: `user` (parsed token o null), `login(email, password)`, `logout()`, `hasRole(role)`.
- `login()` llama a la API, guarda token, actualiza estado.
- `logout()` limpia token y redirige a `/login`.
- Se monta en `main.tsx` envolviendo al router.

### 3. Rutas por rol

| Ruta | Roles permitidos | Redirect si no autorizado |
|------|-----------------|--------------------------|
| `/` | todos (publica) | — |
| `/login` | solo sin sesion | home del rol |
| `/request` | `driver`, `dispatcher` | home del rol |
| `/tracking` | `driver`, `dispatcher` | home del rol |
| `/console` | `dispatcher` | home del rol |
| `/my-services` | `tow_operator` | home del rol |

Componente `<RoleGuard roles={[...]}>{children}</RoleGuard>`:
- Si no hay sesion: redirige a `/login`.
- Si hay sesion pero el rol no esta en la lista: redirige a la "home" del rol.

Home por rol:
- `driver` -> `/request`
- `dispatcher` -> `/console`
- `tow_operator` -> `/my-services`
- `shop_staff` -> `/` (placeholder)

### 4. Navbar dinamica

La navbar muestra items segun el rol del usuario logueado:

| Rol | Items visibles |
|-----|---------------|
| `driver` | Inicio, Pedir grua, Tracking, Salir |
| `tow_operator` | Inicio, Mis servicios, Salir |
| `dispatcher` | Inicio, Consola, Pedir grua, Tracking, Salir |
| `shop_staff` | Inicio, Salir |
| Sin sesion | Inicio, Ingresar |

Boton "Salir" llama a `logout()` del AuthContext.

### 5. Login con selector de rol (demo)

El formulario "Crear cuenta demo" muestra un `<select>` con: Driver / Gruero / Dispatcher.
El rol seleccionado se envia al backend en `POST /auth/register`.
Despues de login exitoso, redirige a la home del rol.

### 6. Cambio backend

`auth_service.rs` linea ~79: `register()` actualmente hardcodea `Role::Driver`. Cambiar para usar el rol que viene en el request body. Parsear el string con `Role::from_str` (o `TryFrom`); si es invalido, devolver `BadRequest`.

### 7. Pagina placeholder: `/my-services`

Nueva pagina `MyServices.tsx` para `tow_operator`. Contenido minimo: header + mensaje "Proximamente: tus servicios asignados". Se cablea con datos reales despues.

## Archivos afectados

### Frontend (web/src/)
- **Crear:** `auth.tsx` (AuthContext + parseToken + RoleGuard)
- **Crear:** `pages/MyServices.tsx` (placeholder tow_operator)
- **Modificar:** `main.tsx` (agregar AuthProvider)
- **Modificar:** `App.tsx` (envolver rutas con RoleGuard)
- **Modificar:** `components/Header.tsx` (navbar dinamica por rol)
- **Modificar:** `pages/Login.tsx` (selector de rol en demo + redirect post-login)
- **Modificar:** `pages/RequestTow.tsx` (quitar check manual de token, usar AuthContext)
- **Modificar:** `i18n.tsx` (traducciones nuevas: mis servicios, salir, roles)
- **Modificar:** `api.ts` (login retorna token, register acepta rol)
- **Modificar:** `styles.css` (estilos navbar items, selector rol)

### Backend (src/)
- **Modificar:** `services/auth_service.rs` (register respeta rol del request)

## Fuera de alcance

- Pagina real de `tow_operator` con despachos asignados (viene despues).
- Endpoint `GET /dispatches` para la consola (viene despues).
- Roles `shop_staff` mas alla del placeholder.
- Tracking en vivo (SSE) — Fase 3.

<!-- End of File -->
