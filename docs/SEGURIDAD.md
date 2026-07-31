# Remo — Modelo de amenazas y capas de seguridad

> Las capas se derivan de las amenazas, no al revés. Una lista de buenas prácticas
> sin modelo de amenazas no protege nada: solo da la sensación de haber hecho algo.
>
> Complementa `ANALISIS.md` §6 (dominio), §7 y §7.1 (auth y autorización) y §8 (LLM).

---

## 1. Modelo de amenazas

### 1.1 La amenaza principal: acoso, no fraude

Remo sabe **dónde está el auto de una persona en tiempo real**. Eso lo saca de la
categoría "app con datos personales" y lo pone en otra: una fuga acá no es un
problema de datos, es un problema de **seguridad física**.

El escenario a impedir es alguien que quiere saber dónde está otra persona: una
expareja, un acosador, alguien haciendo seguimiento. Con violencia de género de por
medio, es lo más grave que maneja el sistema.

**Consecuencia de diseño:** todo lo que toca ubicación se diseña asumiendo que el
atacante es alguien que conoce a la víctima — sabe su patente, su teléfono, su
modelo de auto. Los controles que dependen de "el atacante no sabe X" no sirven acá.

### 1.2 Actores hostiles

| Actor | Quiere | Vector principal |
|---|---|---|
| **Acosador** | Saber dónde está un auto/persona | Enumeración de patentes, IDOR sobre `service_id`, admin sin alcance |
| **Grúero deshonesto** | Ver todos los pedidos, elegir los mejores, robar clientes | Pedir servicios fuera de su asignación |
| **Competidor** | Scrapear flota, zonas de cobertura, volumen | Endpoint de tracking, listados sin alcance |
| **Defraudador** | Consumir cobertura ajena, cobrar servicios no prestados | Pedidos falsos, marcar `entregado` sin entregar |
| **Atacante de disponibilidad** | Dejar gente sin servicio | Rate limiting mal puesto, auth que falla cerrada, agotamiento del pool |

### 1.3 Lo que NO está en el modelo

Se declara explícitamente para no gastar esfuerzo ahí: atacantes con acceso físico a
la infraestructura, ataques de estado-nación, cadena de suministro de la toolchain de
Rust.

---

## 2. Capa 1 — Identidad y sesión

### 2.1 La patente nunca autoriza

Ver `ANALISIS.md` §6.1. Es identificador público y enumerable. Username, no password.

### 2.2 El OTP no puede ser un oráculo

**Si el login responde "esa patente no existe", el login es un enumerador de
patentes.** La respuesta debe ser **idéntica** exista o no:

> "Si la patente está registrada, te enviamos un código."

Mismo texto, mismo status HTTP, **mismo tiempo de respuesta** (cuidado con el timing
side channel: si la rama "no existe" corta antes, se nota).

### 2.3 Reglas del OTP

- Expiración corta (5 min) y **un solo uso**
- Máximo 5 intentos por código, con backoff creciente
- Rate limit en **tres dimensiones a la vez**: por teléfono, por patente y por IP —
  limitar solo por IP es inútil contra CGNAT móvil
- El código nunca se loguea, ni siquiera en debug

### 2.4 Tokens

- Access token corto (15 min), refresh token ligado al dispositivo
- **Rotación de refresh con detección de reuso**: si un refresh ya consumido vuelve a
  usarse, se revoca toda la familia de tokens de ese dispositivo. Es la señal de que
  alguien robó el token, y es barato de implementar
- El `device_id` se genera en el cliente y se ata al refresh en el servidor

### 2.5 Dos flujos, dos niveles de exigencia

- **Conductores**: patente + OTP (velocidad en emergencia)
- **Grúeros / taller / admin**: usuarios B2B, invitación desde la organización,
  contraseña o magic link. Sin patente. Se puede ser más estricto porque no hay
  urgencia — acá sí tiene sentido MFA

---

## 3. Capa 2 — Autorización

Base en `ANALISIS.md` §7.1 (`AccessScope` obligatorio en el repositorio). Se agrega:

### 3.1 IDs opacos

`service_id` secuencial = todos los servicios enumerables. **UUID (v4 o v7) en todo
lo expuesto por la API.** Nunca se expone un serial de base.

### 3.2 Deny by default por construcción

No existe `find_all_services()`. Un endpoint nuevo que se olvide del alcance no
compila, porque la función insegura no está disponible para llamar.

### 3.3 Vigencia, no solo pertenencia

El acceso se valida contra `vehicle_owners.valid_to`. Vendiste el auto → dejás de
ver sus servicios nuevos, y el comprador no ve los viejos. Un check de "es dueño"
sin fecha es una fuga silenciosa hacia el pasado.

### 3.4 El front no autoriza

Ocultar un botón no es un control de seguridad. Todo se decide del lado del
servidor, en cada consulta.

---

## 4. Capa 3 — Datos de ubicación

Es la capa específica de Remo y la que casi ningún proyecto modela.

### 4.1 Las posiciones en vivo no se archivan

Viven en Redis con TTL y mueren ahí. Solo se persiste la **traza del servicio**
(origen, destino, ruta realizada), con retención definida — y pasado ese plazo se
agrega/anonimiza para métricas.

*(Decisión abierta: plazo de retención. Propuesta inicial: 90 días.)*

### 4.2 El tracking se corta al cerrar el servicio

En `entregado`, el stream se apaga. Un servicio cerrado que sigue emitiendo posición
es exactamente el bug que un acosador necesita.

### 4.3 Precisión degradada por rol

| Rol | Qué ve de ubicación |
|---|---|
| `driver` | Todo lo suyo, en vivo |
| `tow_operator` | El punto del incidente y el destino. Solo del servicio asignado |
| `shop_staff` | **ETA, no posición.** El taller no necesita saber dónde está el auto |
| `dispatcher` | Punto del incidente y estado. No el recorrido minuto a minuto del conductor |

### 4.4 Solo durante un servicio activo

La app del conductor captura ubicación **únicamente mientras hay un servicio en
curso**. No hay tracking en background, y se dice explícitamente en la UI.

---

## 5. Capa 4 — El LLM del intake

### 5.1 La mitigación principal ya está en el diseño

`ANALISIS.md` §8.3: el LLM solo extrae, nunca decide ni muta estado. Con eso, una
inyección de prompt exitosa logra **llenar mal un formulario que el usuario confirma
con un tap**. El daño máximo está acotado por arquitectura, no por filtros de texto.

### 5.2 Reglas adicionales

- **Las herramientas del LLM son de solo lectura.** Ninguna tool muta estado
- **Output validado contra schema estricto.** Si no valida, se rechaza — no se
  "corrige" ni se reintenta a ciegas
- **El input del usuario nunca se concatena al prompt de sistema.** Va en su propio
  turno de usuario
- **Minimización de contexto:** el LLM no recibe teléfono, nombre ni número de
  póliza. No los necesita para entender que el auto no arranca
- **Límite de turnos y de tokens por sesión**, por costo y por abuso

---

## 6. Capa 5 — Abuso y rate limiting

### 6.1 La regla que define el sistema

> **En emergencia se falla abierto. En todo lo demás, cerrado.**

Si alguien pide tres grúas en diez minutos es sospechoso: se **marca para revisión**,
no se le niega el servicio. Un sistema de emergencia que bloquea a un usuario
legítimo por rate limiting causa más daño que el abuso que previene.

### 6.2 Dónde sí se limita duro

| Endpoint | Motivo |
|---|---|
| Envío y verificación de OTP | Enumeración y fuerza bruta |
| Geocoding | Cuesta dinero por llamada |
| Chat LLM | Cuesta dinero por token |
| Listados de admin y exportaciones | Exfiltración masiva |

Siempre por **identidad autenticada**, no solo por IP.

---

## 7. Capa 6 — Integridad de la operación

### 7.1 Verificación de proximidad en los cambios de estado

Un grúero no puede marcar `en_sitio` si su GPS está a 5 km del incidente. Es una
validación de dominio con valor antifraude: convierte el estado declarado en estado
verificable.

### 7.2 Doble confirmación en la custodia

`entregado` lo declara el grúero, `ingresado_taller` lo confirma el taller
(`ANALISIS.md` §5.3). Dos actores independientes sobre el mismo hecho. Una
divergencia sostenida es una alerta, no un detalle.

### 7.3 Audit log

Append-only, inmutable. Registra actor, alcance, acción, IP y timestamp para:

- Todo cambio de estado de un servicio
- **Todo acceso a datos de contacto** (que están detrás de una acción explícita,
  ver `ANALISIS.md` §7.1)
- Todo login, exitoso o fallido

### 7.4 Idempotencia

Claves de idempotencia en las transiciones de estado. Existe por corrección
(reintentos de red), y de paso frena replay.

---

## 8. Capa 7 — Infraestructura y secretos

- **Secretos en AWS Secrets Manager / SSM.** Nunca en el repo, nunca en claro en la
  task definition. `.env` es solo local; se versiona `.env.example`
- **TLS en todo** + HSTS
- **Base sin acceso público.** Aplicación en subnet privada, security groups cerrados
- **Least privilege** en el rol de ejecución: la task lee sus secretos y nada más
- **Imagen mínima**, corriendo como usuario no root
- **CI**: `cargo audit` y `cargo deny` bloqueantes, más actualización automática de
  dependencias
- Ver `ANALISIS.md` §1: esto no es burocracia, **es el aprendizaje que justifica el
  proyecto**

---

## 9. Capa 8 — Detección

Tener logs no es tener seguridad. Alertas concretas sobre el audit log:

| Señal | Qué indica |
|---|---|
| Un `dispatcher` consulta 200 datos de contacto en una hora | Exfiltración de PII |
| Un `tow_operator` pide servicios que no le fueron asignados | Sondeo de autorización |
| Pico de OTP fallidos sobre patentes distintas | Enumeración en curso |
| Consultas de una misma patente desde dispositivos no asociados | Posible acoso |
| Divergencia sostenida `entregado` vs `ingresado_taller` | Fraude o problema operativo |

La última fila es la que más importa dado el modelo de amenazas de §1.1.

---

## 10. Fuera de alcance (explícito)

Para no gastar esfuerzo donde no rinde en un proyecto de portfolio:

- WAF propio o reglas custom de bot detection
- MFA para conductores (rompe la premisa de velocidad; sí para roles B2B)
- Cifrado a nivel de campo (la base ya está cifrada en reposo)
- Pentesting formal o certificaciones

---

## 11. Prioridad por fase

| Fase | Qué entra |
|---|---|
| 0 | Secretos fuera del repo, TLS, base privada, least privilege (§8) |
| 1 | `AccessScope` desde la primera consulta, IDs opacos (§3) |
| 2 | Audit log, idempotencia, verificación de proximidad (§7) |
| 3 | Retención y corte de tracking, precisión por rol (§4) |
| 4 | Rate limiting, alertas sobre el audit log (§6, §9) |
| 5 | Reglas del LLM (§5) |

La capa 3 (ubicación) es la que atiende la amenaza principal — **no debe quedar para
el final**. Si el proyecto se detiene antes de la fase 3, el tracking no se publica.
