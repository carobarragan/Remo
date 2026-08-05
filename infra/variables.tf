// Las variables son los parámetros de esta infraestructura.
//
// Se declaran acá con su tipo y su default. Los valores reales van en
// terraform.tfvars (que está en .gitignore porque lleva la contraseña).

variable "project_name" {
  description = "Prefijo para nombrar todos los recursos. Evita chocar con otros proyectos en el mismo Docker."
  type        = string
  default     = "remo"
}

variable "postgres_version" {
  description = "Tag de la imagen de PostGIS. Se pinea a propósito: 'latest' hace que el entorno cambie solo."
  type        = string
  default     = "16-3.4"
}

variable "postgres_port" {
  description = "Puerto local donde se expone Postgres."
  type        = number
  default     = 5432
}

variable "postgres_db" {
  description = "Nombre de la base."
  type        = string
  default     = "remo"
}

variable "postgres_user" {
  description = "Usuario de la base."
  type        = string
  default     = "remo"
}

variable "postgres_password" {
  description = "Contraseña de la base. Se define en terraform.tfvars, nunca acá."
  type        = string
  sensitive   = true // con esto Terraform no la imprime en el plan ni en los outputs
}

variable "redis_port" {
  description = "Puerto local donde se expone Redis."
  type        = number
  default     = 6379
}

variable "prometheus_port" {
  description = "Puerto local donde se expone Prometheus."
  type        = number
  default     = 9090
}

variable "grafana_port" {
  description = "Puerto local donde se expone Grafana (3001 para no chocar con Vite)."
  type        = number
  default     = 3001
}
