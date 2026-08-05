// Entorno de desarrollo de Remo.
//
// Un "resource" es una cosa que Terraform crea y de la que lleva registro.
// La forma es siempre:  resource "<tipo>" "<nombre_interno>" { ... }
//
// El <nombre_interno> es como lo llamás dentro de Terraform para referenciarlo
// desde otros recursos. No es el nombre que ve Docker.

// ---------------------------------------------------------------------------
// Red
// ---------------------------------------------------------------------------
// Una red propia para que los contenedores se vean entre sí por nombre
// (la app le pega a "remo-postgres", no a una IP) y queden aislados de otros
// proyectos que tengas corriendo.

resource "docker_network" "remo" {
  name = var.project_name
}

// ---------------------------------------------------------------------------
// Volumen
// ---------------------------------------------------------------------------
// Sin esto, borrar el contenedor borra la base. El volumen sobrevive al
// contenedor: podés destruir y recrear Postgres sin perder los datos.

resource "docker_volume" "postgres_data" {
  name = "${var.project_name}-postgres-data"
}

// ---------------------------------------------------------------------------
// Postgres + PostGIS
// ---------------------------------------------------------------------------

// La imagen se declara como recurso aparte para que Terraform sepa bajarla
// antes de crear el contenedor. Ese orden lo deduce solo por la referencia.
resource "docker_image" "postgis" {
  name         = "postgis/postgis:${var.postgres_version}"
  keep_locally = true // al destruir, no borra la imagen: la próxima vez no la baja de nuevo
}

resource "docker_container" "postgres" {
  name  = "${var.project_name}-postgres"
  image = docker_image.postgis.image_id // ← esta referencia crea la dependencia

  env = [
    "POSTGRES_DB=${var.postgres_db}",
    "POSTGRES_USER=${var.postgres_user}",
    "POSTGRES_PASSWORD=${var.postgres_password}",
  ]

  ports {
    internal = 5432
    external = var.postgres_port
  }

  volumes {
    volume_name    = docker_volume.postgres_data.name
    container_path = "/var/lib/postgresql/data"
  }

  networks_advanced {
    name = docker_network.remo.name
  }

  // Terraform espera a que la base responda antes de darse por terminado.
  // Sin esto, `apply` termina "ok" y la app se cae al arrancar porque Postgres
  // todavía estaba inicializando.
  healthcheck {
    test     = ["CMD-SHELL", "pg_isready -U ${var.postgres_user} -d ${var.postgres_db}"]
    interval = "5s"
    timeout  = "3s"
    retries  = 10
  }

  restart = "unless-stopped"
}

// ---------------------------------------------------------------------------
// Redis
// ---------------------------------------------------------------------------
// Guarda las posiciones de la flota en movimiento, que cambian cada 5-10 s.
// Ver docs/SEGURIDAD.md 4.1: viven acá con TTL y no se archivan.

resource "docker_image" "redis" {
  name         = "redis:7-alpine"
  keep_locally = true
}

resource "docker_container" "redis" {
  name  = "${var.project_name}-redis"
  image = docker_image.redis.image_id

  ports {
    internal = 6379
    external = var.redis_port
  }

  networks_advanced {
    name = docker_network.remo.name
  }

  healthcheck {
    test     = ["CMD", "redis-cli", "ping"]
    interval = "5s"
    timeout  = "3s"
    retries  = 5
  }

  restart = "unless-stopped"
}

// ---------------------------------------------------------------------------
// Prometheus
// ---------------------------------------------------------------------------

resource "docker_image" "prometheus" {
  name         = "prom/prometheus:latest"
  keep_locally = true
}

resource "docker_container" "prometheus" {
  name  = "${var.project_name}-prometheus"
  image = docker_image.prometheus.image_id

  ports {
    internal = 9090
    external = var.prometheus_port
  }

  volumes {
    host_path      = abspath("${path.module}/prometheus.yml")
    container_path = "/etc/prometheus/prometheus.yml"
    read_only      = true
  }

  networks_advanced {
    name = docker_network.remo.name
  }

  restart = "unless-stopped"
}

// ---------------------------------------------------------------------------
// Grafana
// ---------------------------------------------------------------------------

resource "docker_image" "grafana" {
  name         = "grafana/grafana:latest"
  keep_locally = true
}

resource "docker_container" "grafana" {
  name  = "${var.project_name}-grafana"
  image = docker_image.grafana.image_id

  env = [
    "GF_SECURITY_ADMIN_USER=admin",
    "GF_SECURITY_ADMIN_PASSWORD=admin",
    "GF_AUTH_ANONYMOUS_ENABLED=true",
    "GF_AUTH_ANONYMOUS_ORG_ROLE=Viewer",
  ]

  ports {
    internal = 3000
    external = var.grafana_port
  }

  volumes {
    host_path      = abspath("${path.module}/grafana/provisioning")
    container_path = "/etc/grafana/provisioning"
    read_only      = true
  }

  volumes {
    host_path      = abspath("${path.module}/grafana/dashboards")
    container_path = "/var/lib/grafana/dashboards"
    read_only      = true
  }

  networks_advanced {
    name = docker_network.remo.name
  }

  restart = "unless-stopped"
}
