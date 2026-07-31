# Remo — Frontend (web)

PWA de Remo: Vite + React + TypeScript. Es la carpeta del front (§9 de `docs/ANALISIS.md`),
separada del backend Rust (`src/`) igual que `migrations/`.

## Correr

```bash
cd web
npm install
npm run dev        # http://localhost:5173
```

`npm run build` compila a `dist/`; `npm run preview` lo sirve.

## Rutas

| Ruta | Pantalla | Para |
|---|---|---|
| `/` | Landing | Público |
| `/login` | Inicio de sesión | Operadores / aseguradora |
| `/console` | Consola de operaciones + balance | Dueño / aseguradora |
| `/tracking` | Seguimiento en vivo | Conductor |

## Estructura

- `src/styles.css` — design system (tokens, temas claro/oscuro) y estilos de las pantallas.
- `src/i18n.tsx` — contexto ES/EN + hook `useLang()`.
- `src/components/` — `Header`, `ViewSwitcher`, `LangToggle`, `ThemeToggle`, `TrackingMap`.
- `src/pages/` — `Landing`, `Login`, `Console`, `Tracking`.
- `src/types.ts` — tipos alineados al dominio (Rust).
- `src/data.ts` — datos mock de demostración.

Los mockups HTML originales quedan en `web/mockups/` como referencia visual.

Datos de demostración: sin backend ni autenticación real; el costo se modela como dato
contable (no hay pagos), y la posición de la grúa en el tracking es una ruta simulada.
