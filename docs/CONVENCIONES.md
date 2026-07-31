# Remo — Convenciones de arquitectura y código

Este documento define cómo se escribe Remo. Cada convención está justificada por sí
misma; no hay que salir del documento para entender por qué.

---

## 1. Crate único, no workspace

Un solo crate con módulos por capa. El simulador es un binario aparte vía
`src/bin/`, no un crate separado.

*(Se evaluó un workspace con crates `domain` / `dispatch` / `storage` / `api` para
que el compilador impusiera el límite dominio↔storage. Se descartó: para un proyecto
de una persona el costo de coordinación supera al beneficio, y la separación por
capas se sostiene igual con módulos.)*

## 2. Estructura del backend

```
remo/
├── src/
│   ├── main.rs
│   ├── lib.rs
│   ├── bin/
│   │   └── simulator.rs      # binario aparte, con default-run apuntando al servicio
│   ├── config/               # clientes externos: OSRM, Redis, LLM, geocoding
│   ├── constant/
│   │   └── constants.rs      # PATH_*, defaults, nombres de env vars
│   ├── controllers/
│   ├── core/                 # app · wiring · errors · jwt · middleware · startup
│   ├── dtos/                 # incluye el `impl From<Model>` de cada response
│   ├── enums/
│   ├── models/               # entidades de dominio
│   ├── repositories/         # sqlx + PostGIS
│   ├── services/             # dispatch, matching, ofertas, custodia
│   ├── stub/                 # test doubles y builders compartidos
│   └── utils/
├── migrations/
├── data/                     # fixtures geo reales de AMBA (CSV / GeoJSON)
├── web/                      # front (sección 5)
├── infra/                    # Terraform
├── docs/
├── docker-compose.yml
└── Dockerfile
```

Módulos en **plural**.

**Regla de dependencias entre capas:**

```
controllers → services → repositories
      ↓                       ↓
    dtos                    models
```

Un controller nunca toca un repositorio. Un repositorio nunca devuelve un DTO.

**Nombres de archivo:** `{entity}_{domain}[_{qualifier}]_{type}.rs` — entidad primero, tipo al
final: `service_models.rs`, `service_dto.rs`, `service_repository.rs`, `service_service.rs`,
`service_controller.rs`, `service_status_enum.rs`. Todo archivo abre con dos líneas `//!` (ruta +
descripción) y cierra con `// End of File`.

## 3. Convenciones de código (Rust)

### 3.0 Idioma

**Todo el código y su documentación van en inglés**: doc comments, comentarios,
nombres de tests, mensajes de error, nombres de variables y de tipos.

Los documentos de `docs/` van en español — son notas de diseño de uso propio. El
repositorio, en cambio, apunta a un mercado angloparlante.

### 3.1 Propagación de errores

**No se usa el operador `?`.** `match` explícito. Obliga a mirar cada rama de error
en vez de dejarlas pasar por inercia.

```rust
match service.list_services(&scope).await {
    Ok(services) => Ok(Json(services)),
    // cualquier fallo: AppError mapea a su propio status HTTP
    Err(e) => Err(e),
}
```

### 3.2 Controllers

- Funciones libres + `pub fn router() -> Router<DynXService>`
- Retorno `Result<T, AppError>`, **nunca** `impl IntoResponse` — el tipo documenta la
  respuesta y deja que `AppError` decida el status
- **Sin logging.** El logging vive en el service, que es quien tiene el contexto
- Multipart vía `axum_typed_multipart`, no loop manual
- El controller depende solo del **trait** del service, nunca de la implementación

### 3.3 Rutas y constantes

Constantes `PATH_*` en `constant::constants`, con **import explícito** (nunca
`use ...::*`): un glob esconde de dónde sale cada símbolo.

El macro `#[utoipa::path]` usa la misma constante en su campo `path`, no un literal —
si no, la ruta real y la documentada se desincronizan:

```rust
#[utoipa::path(
    get,
    tag = "dispatch",
    path = PATH_API_V1_SERVICES,
    ...
)]
```

Doc comments de 2 líneas como máximo. Prosa más larga baja a comentario normal (`//`),
que no es rustdoc. Las secciones `# Errors` obligatorias no cuentan como prosa.

### 3.4 Services

- Trait `XServiceTrait: Send + Sync` con `#[async_trait]`
- `#[cfg_attr(test, mockall::automock)]` sobre el trait
- Alias de inyección: `pub type DynXService = Arc<dyn XServiceTrait>`
- Operan sobre DTOs; el mapeo dominio→response va como `impl From<Model> for XResponse` **en el
  archivo del DTO**, reutilizado por los read paths. Sin carpeta `mappers/` ni `map_*` de un solo uso
- Acá vive el logging: `tracing`, `info!` / `error!`

### 3.5 Repositories

Mismo patrón: trait + `DynXRepository`.

**Toda consulta recibe un `AccessScope`. No existe `find_all_*` sin scope.**
Si la función insegura no existe, no se puede llamar por accidente.
Ver `ANALISIS.md` §7.1.

### 3.6 Logging y observabilidad

`tracing` + `tracing-subscriber`, con salida estructurada. Se elige sobre `log`
porque en la fase 4 se conecta OpenTelemetry, que se integra nativamente con
`tracing`.

### 3.7 Dependencias

crates.io directo, versiones pineadas en `Cargo.toml`. Sin forks git.

## 4. Tests

### 4.1 Naming

```
when_<acción>_with_<condición>_should_<resultado>
```

Con doc comment de escenario y expectativa. El nombre solo ya dice qué se rompió
cuando falla en CI:

```rust
/// Scenario:
/// Dispatch con 3 candidatos donde el más cercano en línea recta está cruzando la autopista
/// Expectation:
/// Gana el candidato con menor ETA por ruta, no el de menor distancia
#[tokio::test]
async fn when_matching_with_highway_barrier_should_pick_lowest_eta() { … }
```

### 4.2 Estrategia por capa

| Capa | Estrategia |
|---|---|
| Cálculo puro (matching, scoring, ETA) | **Fixtures reales** desde `data/` — coordenadas verdaderas de AMBA, no puntos random ni inline |
| Services | `mockall` sobre el trait del repositorio |
| Controllers | `tower::ServiceExt::oneshot` sobre el router |
| Multi-caso del mismo path | `#[rstest]` |

Tests unitarios inline (`#[cfg(test)] mod tests`); integración en `tests/`.
`stub/` para test doubles y builders compartidos.

Los tests de ETA son **golden tests**: fallan si el ruteo cambia de comportamiento.
Por eso el motor de ruteo tiene que ser determinista (ver `ANALISIS.md` §5.6).

## 5. Estructura del frontend

React 18 + Vite + TypeScript + Vitest + Testing Library.

```
web/src/
├── api/
│   ├── client.ts        # wrapper de fetch
│   ├── auth.ts
│   ├── types.ts         # tipos espejo de los DTOs del backend
│   └── constants.ts
├── components/          # Foo.tsx + Foo.test.tsx colocados
├── lib/                 # helpers puros (+ .test.ts)
├── pages/               # una por rol (ver ANALISIS.md §7.1)
│   ├── Chat.tsx         # driver
│   ├── Tow.tsx          # tow_operator
│   ├── Shop.tsx         # shop_staff
│   └── Dispatch.tsx     # dispatcher
├── App.tsx
├── main.tsx
└── styles.css
```

- **Test colocado al lado del archivo**, mismo nombre + `.test.tsx`
- Sin framework de CSS; un `styles.css`
- Scripts: `dev` · `build` (`tsc -b && vite build`) · `test` (`vitest run`) ·
  `test:coverage`

## 6. Higiene de origen

Remo es un proyecto **personal e independiente**. Las convenciones de este documento
son patrones de industria (arquitectura en capas, inyección por trait, naming de
tests, fixtures reales) y se aplican por sus méritos, explicados arriba.

No se copia código, configuración ni documentación de repositorios de terceros ni de
empleadores, ni se los nombra en este repo.
