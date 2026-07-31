# Infraestructura de Remo

El entorno de desarrollo lo levanta **Terraform**, no `docker compose`. A propósito:
así la herramienta se usa todos los días en vez de quedar como un ejercicio aparte.

Ver `docs/ANALISIS.md` §1.1 para por qué no hay nube.

---

## Qué es Terraform, en una línea

**Son migraciones, pero para infraestructura.** Escribís en archivos de texto cómo
tiene que quedar todo, va versionado en git, y se aplica de forma reproducible.
Igual que `migrations/` describe la base, esto describe contenedores, redes y
volúmenes.

## Antes de empezar

1. Docker Desktop corriendo
2. Terraform instalado (`winget install HashiCorp.Terraform`)
3. Copiar la config local:

```bash
cd infra
cp terraform.tfvars.example terraform.tfvars
# editá terraform.tfvars y poné una contraseña
```

## Los cuatro comandos

```bash
terraform init      # baja el provider de Docker. Solo la primera vez (y cuando cambien versiones)
terraform plan      # muestra qué va a cambiar. NO toca nada
terraform apply     # lo hace
terraform destroy   # borra todo lo que creó
```

**`plan` es el comando importante.** Te muestra el diff antes de tocar nada, con
`+` para lo que se crea, `~` para lo que se modifica y `-` para lo que se destruye.
Es el `EXPLAIN` de la infraestructura: se mira siempre antes de aplicar.

## Los cuatro archivos

| Archivo | Qué tiene |
|---|---|
| `versions.tf` | Qué versión de Terraform y qué providers hacen falta |
| `variables.tf` | Los parámetros: puertos, nombres, contraseña |
| `main.tf` | Los recursos: la red, el volumen, Postgres y Redis |
| `outputs.tf` | Lo que Terraform te devuelve al terminar (las connection strings) |

Es una convención, no una obligación: Terraform lee **todos** los `.tf` de la
carpeta como si fueran uno solo. Se separan para que se entiendan.

## Conceptos que aparecen en el código

**Recurso** — una cosa que Terraform crea y de la que lleva registro:

```hcl
resource "docker_container" "postgres" { ... }
//        └─ tipo            └─ nombre interno, para referenciarlo desde otro lado
```

**Referencia** — cuando un recurso menciona a otro, Terraform deduce el orden solo.
En `main.tf`, el contenedor de Postgres referencia `docker_image.postgis.image_id`,
así que la imagen se baja primero. **No hay que declarar el orden a mano.**

**Variable** — un parámetro. Se declara en `variables.tf`, se le da valor en
`terraform.tfvars`, y se usa como `var.postgres_port`.

**Output** — lo que devuelve al terminar. Para ver uno marcado como sensible:

```bash
terraform output -raw postgres_url
```

## El state: lo único que hay que entender bien

Al aplicar, Terraform escribe `terraform.tfstate`. Ahí anota **qué creó y con qué
identificador real**. Es cómo sabe la diferencia entre "esto hay que crearlo" y
"esto ya existe, hay que modificarlo".

Tres consecuencias prácticas:

- **Nunca se commitea.** Contiene la contraseña en texto plano. Ya está en `.gitignore`
- **Si lo borrás, Terraform se olvida de lo que creó.** Los contenedores siguen
  existiendo, pero él cree que no. Se arregla con `terraform import`, o borrando los
  contenedores a mano y empezando de nuevo
- **Si tocás los contenedores por fuera** (`docker rm` a mano), el state queda
  desactualizado. El próximo `plan` te lo va a marcar y `apply` lo corrige

## Uso diario

```bash
terraform apply                        # levantar el entorno
terraform output -raw postgres_url     # sacar la connection string
terraform destroy                      # bajar todo (los datos sobreviven en el volumen)
```

El volumen de Postgres **sobrevive a `destroy`**. Para borrar también los datos:

```bash
docker volume rm remo-postgres-data
```

## Cuando algo se rompe

| Síntoma | Causa probable |
|---|---|
| `Error: port is already allocated` | Ya tenés algo en el 5432. Cambiá `postgres_port` en `terraform.tfvars` |
| `Cannot connect to the Docker daemon` | Docker Desktop no está corriendo |
| `apply` termina ok pero la app no conecta | El healthcheck todavía no pasó. `docker ps` muestra el estado |
| El `plan` quiere recrear todo | Algún contenedor se borró por fuera de Terraform |

## Todavía no está

**OSRM.** Entra en la fase 1, cuando haya matching que probar. Necesita un paso
previo de construcción del grafo (`osrm-extract` → `osrm-partition` →
`osrm-customize`) sobre un extract recortado de AMBA. Ver `docs/ANALISIS.md` §5.5.

No se declara infraestructura que todavía no se usa.
