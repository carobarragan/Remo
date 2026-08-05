// Los outputs son lo que Terraform te muestra al terminar un apply.
//
// Sirven para dos cosas: que no tengas que ir a buscar datos a mano, y para que
// otros módulos puedan consumirlos.

output "postgres_url" {
  description = "Connection string para la app y para las migraciones."
  value       = "postgres://${var.postgres_user}:${var.postgres_password}@localhost:${var.postgres_port}/${var.postgres_db}"

  // Marcarlo sensible evita que la contraseña quede impresa en la terminal
  // o en los logs de CI. Para verlo a propósito:  terraform output -raw postgres_url
  sensitive = true
}

output "redis_url" {
  description = "Connection string de Redis."
  value       = "redis://localhost:${var.redis_port}"
}

output "network_name" {
  description = "Red de Docker a la que hay que conectar la app cuando corra en contenedor."
  value       = docker_network.remo.name
}

output "prometheus_url" {
  description = "URL de Prometheus."
  value       = "http://localhost:${var.prometheus_port}"
}

output "grafana_url" {
  description = "URL de Grafana."
  value       = "http://localhost:${var.grafana_port}"
}
