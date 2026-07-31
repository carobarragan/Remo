// Qué versiones de Terraform y de providers necesita este proyecto.
//
// Un "provider" es el plugin que sabe hablar con algo. El de Docker sabe crear
// contenedores, redes y volúmenes. El de AWS sabría crear servidores. El lenguaje
// que escribís es el mismo; cambia el provider.

terraform {
  // Si alguien intenta correr esto con una versión vieja, falla acá y no a mitad
  // de camino con un error raro.
  required_version = ">= 1.6"

  required_providers {
    docker = {
      source  = "kreuzwerker/docker"
      version = "~> 3.0" // 3.x sí, 4.0 no: un major nuevo puede romper la sintaxis
    }
  }
}

// Sin argumentos, el provider usa el Docker que tengas corriendo localmente.
// En Windows con Docker Desktop eso alcanza.
provider "docker" {}
