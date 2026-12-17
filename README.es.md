# lazysolr

[English](README.md) | 🌐 **Español** | [Português](README.pt.md)

Interfaz de terminal (TUI) rápida y reactiva para **Apache Solr** (Standalone y SolrCloud), escrita en **Rust** con `ratatui` + `tokio` + `reqwest`.

![lazysolr demo](assets/demo.jpg)

## Características

- **Multi-motor Solr**: gestioná múltiples clusters/instancias (URL, protocolo, host, puerto, base path, Basic Auth, Bearer Token, variables de entorno para contraseñas, TLS custom o `insecure_tls`, modo `read_only` y badges visuales `PROD` / `STG` / `DEV`).
- **Interfaz multi-idioma**: alterná entre **Español (`spa`)**, **Inglés (`eng`)** y **Portugués (`por`)** al instante con `Ctrl+L`, vía `--lang` o en `config.toml`.
- **`[1] Query` (`/select`)**: parámetros `q`, múltiples `fq` (separados por `;;`), `fl`, `sort`, `rows`, `defType`, `facet`, `hl`, `debugQuery` y parámetros extra; vistas intercambiables (**Tabla**, **JSON con resaltado**, **Facets**, **Debug/Highlight**), paginación, historial persistente con favoritos (`Ctrl+R`), copiar documento JSON (`y`), copiar comando `curl` (`c`) y exportar a JSON/CSV (`e`).
- **`[2] Schema`**: explorador de `Fields`, `Dynamic Fields`, `Field Types` (con pipeline de Analyzers) y `Copy Fields`, filtro instantáneo (`/`), carga de **Top Terms** vía Luke API (`t`) y salto directo a Query (`s`).
- **`[3] Config / Files`**: navegador de archivos del core (`/admin/file`: `solrconfig.xml`, `managed-schema`, `synonyms.txt`, etc.) con búsqueda interna (`/`) y vista de **Config API** (`/config`).
- **`[4] Overview`**: métricas de JVM Heap, nodo, estadísticas del core, hit-ratios de caches (MBeans), visor de **Logs** filtrable por nivel y acciones administrativas (`Ping`, `Reload`, `Commit`, `Optimize`) con confirmación y bloqueo en perfiles `read_only`.
- **`[5] Cloud`**: topología SolrCloud (`Collection → Shard → Replica`, estado y líder) + navegador del árbol de **ZooKeeper**.
- **`[6] Analysis`**: simulador `/analysis/field` por `fieldname` o `fieldtype` comparando etapas de indexación y consulta con resaltado de coincidencias.

## Instalación y Compilación

```bash
cargo build --release
# El binario optimizado queda en:
./target/release/lazysolr
```

## Docker

Construir la imagen:

```bash
docker build -t lazysolr:local .
```

Ejecutar de forma interactiva contra una instancia de Solr (montando tu configuración local si lo necesitás):

```bash
# URL ad-hoc
docker run -it --rm lazysolr:local --url http://host.docker.internal:8983/solr

# Usando tu ~/.config/lazysolr/config.toml local
docker run -it --rm \
  -v "${HOME}/.config/lazysolr:/home/lazysolr/.config/lazysolr" \
  lazysolr:local
```

También podés usar el [docker-compose.yml](docker-compose.yml) incluido para levantar un contenedor de Apache Solr de ejemplo (`techproducts`) y abrir `lazysolr`:

```bash
docker compose up -d solr
docker compose run --rm lazysolr
```

## Uso rápido

```bash
# Abrir usando el perfil por defecto en ~/.config/lazysolr/config.toml
lazysolr

# Abrir un perfil específico
lazysolr -p prod-eu

# Conexión ad-hoc por URL (soporta usuario/password embebidos)
lazysolr --url http://user:pass@localhost:8983/solr --core techproducts

# Elegir idioma (spa, eng, por) y forzar modo solo-lectura
lazysolr -p prod-eu --lang spa --read-only
```

## Configuración (`~/.config/lazysolr/config.toml`)

```toml
default_profile = "local"
theme = "dark" # dark | catppuccin | light
lang = "spa"   # spa | eng | por

[[profiles]]
name = "local"
env = "dev"
scheme = "http"
host = "localhost"
port = 8983
base_path = "/solr"
timeout_ms = 5000
read_only = false

[[profiles]]
name = "prod-eu"
env = "prod"
url = "https://solr.miempresa.com:8983/solr"
auth_type = "basic"
username = "solr_ro"
password_env = "SOLR_PROD_PASSWORD"
default_core = "products"
timeout_ms = 15000
read_only = true
```

También podés crear, editar y probar conexiones en vivo desde la TUI presionando **`Ctrl+P`** (o `a` / `e` en el panel de Motores).

## Opciones de Línea de Comandos

| Opción | Descripción | Ejemplo |
| :--- | :--- | :--- |
| `-p, --profile <PROFILE>` | Nombre del perfil en `config.toml` al iniciar | `lazysolr -p prod-eu` |
| `-u, --url <URL>` | URL ad-hoc de Solr (soporta `user:pass`, puerto y ruta base) | `lazysolr -u https://admin:secret@solr.remoto:8983/solr` |
| `-c, --core <CORE>` | Core o collection inicial a seleccionar al conectar | `lazysolr -p prod-eu -c biblio` |
| `--config <PATH>` | Ruta a un archivo `config.toml` personalizado | `lazysolr --config ./equipo-solr.toml` |
| `--read-only` | Fuerza modo solo-lectura (bloquea `Reload`, `Commit` y `Optimize`) | `lazysolr -u http://10.0.0.5:8983/solr --read-only` |
| `--insecure` | Omite verificación de certificado TLS en URLs HTTPS ad-hoc | `lazysolr -u https://10.0.0.5:8983/solr --insecure` |
| `--theme <THEME>` | Tema inicial (`dark`, `catppuccin`, `light`) | `lazysolr --theme catppuccin` |
| `--lang <LANG>` | Idioma inicial (`spa`, `eng`, `por` — también acepta `es`, `en`, `pt`) | `lazysolr --lang spa` |
| `--backup <PATH>` | Ejecuta un backup paginado en modo headless al archivo destino y sale | `lazysolr -p prod-eu -c biblio --backup dump.json` |
| `--batch-size <N>` | Documentos por página en backup CLI (`1..=5000`, por defecto `500`) | `lazysolr --backup dump.json --batch-size 1000` |
| `--delay-ms <MS>` | Pausa en ms entre páginas en backup CLI (por defecto `50`) | `lazysolr --backup dump.json --delay-ms 100` |
| `--format <FMT>` | Formato de salida (`json` o `csv`; se infiere de `.csv` si se omite) | `lazysolr --backup dump.csv --format csv` |
| `--query <Q>` | Consulta Solr (`q`) para backup CLI (por defecto `*:*`) | `lazysolr --backup dump.json --query "inStock:true"` |
| `--fq <FQ>` | Filter query (`fq`) para backup CLI (repetible) | `lazysolr --backup dump.json --fq "cat:books"` |
| `--fl <FL>` | Lista de campos (`fl`) para backup CLI | `lazysolr --backup dump.csv --fl "id,title"` |
| `--sort <SORT>` | Ordenamiento (`sort`) para backup CLI | `lazysolr --backup dump.json --sort "id asc"` |
| `-h, --help` | Muestra la ayuda de línea de comandos | `lazysolr --help` |
| `-V, --version` | Muestra la versión del binario | `lazysolr -V` |

## Rapidez de Conexión incluso con Solr Remotos

`lazysolr` está diseñado para responder al instante incluso sobre VPNs o servidores Solr remotos con alta latencia:

- **HTTP Keep-Alive y Connection Pooling**: utiliza `reqwest` + `rustls`, reutilizando las conexiones TCP/TLS entre consultas, inspección de schema y llamadas administrativas para evitar repetir handshakes en cada operación.
- **Arquitectura 100% Asíncrona (sin bloqueos)**: toda la red corre en segundo plano sobre `tokio`; la TUI nunca se congela y consume ~0% de CPU en reposo.
- **Cancelación Automática de Requests**: si cambiás de core o lanzás otra consulta mientras una anterior sigue pendiente, se cancela al instante (`CancellationToken`).
- **Carga Perezosa Bajo Demanda**: solo consulta los endpoints de la pestaña activa (y carga Top Terms de Luke únicamente cuando presionás `t`).
- **Exportación Paginada Segura**: exporta datasets completos de forma secuencial en lotes configurables (por defecto `500` docs) con pausa entre páginas (`50 ms`) y escritura directa a disco con consumo constante de memoria.

## Atajos de Teclado Principales

| Atajo | Acción |
| :--- | :--- |
| `1`..`6` | Cambiar pestaña (`Query`, `Schema`, `Files`, `Overview`, `Cloud`, `Analysis`) |
| `Tab` / `Shift+Tab` | Rotar foco entre Motores, Cores y Panel Principal |
| `Ctrl+B` | Mostrar / ocultar barra lateral |
| `Ctrl+P` | Gestor / editor de conexiones Solr |
| `Ctrl+R` | Historial y favoritos de consultas |
| `Ctrl+L` | Cambiar idioma (`spa` / `eng` / `por`) |
| `Ctrl+T` | Cambiar tema (`dark` / `catppuccin` / `light`) |
| `?` | Abrir ayuda completa de atajos |
| `q` / `Ctrl+C` | Salir |
