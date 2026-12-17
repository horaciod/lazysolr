# lazysolr

[English](README.md) | [Español](README.es.md) | 🌐 **Português**

Interface de terminal (TUI) rápida e reativa para **Apache Solr** (Standalone e SolrCloud), escrita em **Rust** com `ratatui` + `tokio` + `reqwest`.

![lazysolr demo](assets/demo.jpg)

## Recursos

- **Suporte multi-motor Solr**: gerencie múltiplos clusters/instâncias (URL, protocolo, host, porta, base path, Basic Auth, Bearer Token, variáveis de ambiente para senhas, TLS customizado ou `insecure_tls`, modo `read_only` e badges visuais `PROD` / `STG` / `DEV`).
- **Interface multi-idioma**: alterne entre **Português (`por`)**, **Inglês (`eng`)** e **Espanhol (`spa`)** instantaneamente com `Ctrl+L`, via `--lang` ou em `config.toml`.
- **`[1] Query` (`/select`)**: parâmetros `q`, múltiplos `fq` (separados por `;;`), `fl`, `sort`, `rows`, `defType`, `facet`, `hl`, `debugQuery` e parâmetros extras; visões alternáveis (**Tabela**, **JSON com destaque**, **Facets**, **Debug/Highlight**), paginação, histórico persistente com favoritos (`Ctrl+R`), copiar documento JSON (`y`), copiar comando `curl` (`c`) e exportar para JSON/CSV (`e`).
- **`[2] Schema`**: explorador de `Fields`, `Dynamic Fields`, `Field Types` (com pipeline de Analyzers) e `Copy Fields`, filtro instantâneo (`/`), carregamento de **Top Terms** via Luke API (`t`) e salto direto para Query (`s`).
- **`[3] Config / Files`**: navegador de arquivos do core (`/admin/file`: `solrconfig.xml`, `managed-schema`, `synonyms.txt`, etc.) com busca interna (`/`) e visão da **Config API** (`/config`).
- **`[4] Overview`**: métricas de JVM Heap, nó, estatísticas do core, hit-ratios de caches (MBeans), visualizador de **Logs** filtrável por nível e ações administrativas (`Ping`, `Reload`, `Commit`, `Optimize`) com confirmação e bloqueio em perfis `read_only`.
- **`[5] Cloud`**: topologia SolrCloud (`Collection → Shard → Replica`, estado e líder) + navegador da árvore do **ZooKeeper**.
- **`[6] Analysis`**: simulador `/analysis/field` por `fieldname` ou `fieldtype` comparando etapas de indexação e consulta com destaque de correspondências.

## Instalação e Compilação

```bash
cargo build --release
# O binário otimizado fica em:
./target/release/lazysolr
```

## Docker

Construir a imagem:

```bash
docker build -t lazysolr:local .
```

Executar de forma interativa contra uma instância do Solr (montando sua configuração local, se necessário):

```bash
# URL ad-hoc
docker run -it --rm lazysolr:local --url http://host.docker.internal:8983/solr

# Usando seu ~/.config/lazysolr/config.toml local
docker run -it --rm \
  -v "${HOME}/.config/lazysolr:/home/lazysolr/.config/lazysolr" \
  lazysolr:local
```

Você também pode usar o [docker-compose.yml](docker-compose.yml) incluído para subir um container Apache Solr de exemplo (`techproducts`) e abrir o `lazysolr`:

```bash
docker compose up -d solr
docker compose run --rm lazysolr
```

## Uso rápido

```bash
# Abrir usando o perfil padrão em ~/.config/lazysolr/config.toml
lazysolr

# Abrir um perfil específico
lazysolr -p prod-eu

# Conexão ad-hoc por URL (suporta usuário/senha na URL)
lazysolr --url http://user:pass@localhost:8983/solr --core techproducts

# Escolher idioma (por, eng, spa) e modo somente leitura
lazysolr -p prod-eu --lang por --read-only
```

## Configuração (`~/.config/lazysolr/config.toml`)

```toml
default_profile = "local"
theme = "dark" # dark | catppuccin | light
lang = "por"   # por | eng | spa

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
url = "https://solr.minhaempresa.com:8983/solr"
auth_type = "basic"
username = "solr_ro"
password_env = "SOLR_PROD_PASSWORD"
default_core = "products"
timeout_ms = 15000
read_only = true
```

Você também pode criar, editar e testar conexões ao vivo na TUI pressionando **`Ctrl+P`** (ou `a` / `e` no painel de Motores).

## Opções de Linha de Comando

| Opção | Descrição | Exemplo |
| :--- | :--- | :--- |
| `-p, --profile <PROFILE>` | Nome do perfil em `config.toml` ao iniciar | `lazysolr -p prod-eu` |
| `-u, --url <URL>` | URL ad-hoc do Solr (suporta `user:pass`, porta e caminho base) | `lazysolr -u https://admin:secret@solr.remoto:8983/solr` |
| `-c, --core <CORE>` | Core ou collection inicial a selecionar ao conectar | `lazysolr -p prod-eu -c products` |
| `--config <PATH>` | Caminho para um arquivo `config.toml` customizado | `lazysolr --config ./time-solr.toml` |
| `--read-only` | Força modo somente leitura (bloqueia `Reload`, `Commit` e `Optimize`) | `lazysolr -u http://10.0.0.5:8983/solr --read-only` |
| `--insecure` | Ignora verificação de certificado TLS em URLs HTTPS ad-hoc | `lazysolr -u https://10.0.0.5:8983/solr --insecure` |
| `--theme <THEME>` | Tema inicial (`dark`, `catppuccin`, `light`) | `lazysolr --theme catppuccin` |
| `--lang <LANG>` | Idioma inicial (`por`, `eng`, `spa` — também aceita `pt`, `en`, `es`) | `lazysolr --lang por` |
| `--backup <PATH>` | Executa um backup paginado em modo headless para o arquivo de destino e sai | `lazysolr -p prod-eu -c products --backup dump.json` |
| `--batch-size <N>` | Documentos por página no backup CLI (`1..=5000`, padrão `500`) | `lazysolr --backup dump.json --batch-size 1000` |
| `--delay-ms <MS>` | Atraso em ms entre páginas no backup CLI (padrão `50`) | `lazysolr --backup dump.json --delay-ms 100` |
| `--format <FMT>` | Formato de saída (`json` ou `csv`; inferido de `.csv` se omitido) | `lazysolr --backup dump.csv --format csv` |
| `--query <Q>` | Consulta Solr (`q`) para backup CLI (padrão `*:*`) | `lazysolr --backup dump.json --query "inStock:true"` |
| `--fq <FQ>` | Filter query (`fq`) para backup CLI (repetível) | `lazysolr --backup dump.json --fq "cat:books"` |
| `--fl <FL>` | Lista de campos (`fl`) para backup CLI | `lazysolr --backup dump.csv --fl "id,title"` |
| `--sort <SORT>` | Ordenação (`sort`) para backup CLI | `lazysolr --backup dump.json --sort "id asc"` |
| `-h, --help` | Exibe a ajuda da linha de comando | `lazysolr --help` |
| `-V, --version` | Exibe a versão do binário | `lazysolr -V` |

## Rapidez de Conexão mesmo com Solr Remotos

`lazysolr` foi projetado para responder instantaneamente mesmo em VPNs ou servidores Solr remotos com maior latência:

- **HTTP Keep-Alive e Connection Pooling**: construído com `reqwest` + `rustls`, reutilizando conexões TCP/TLS entre consultas, inspeção de schema e chamadas administrativas, evitando handshakes repetidos.
- **Arquitetura Assíncrona Sem Bloqueios**: toda a rede roda em segundo plano no `tokio`; a TUI permanece responsiva e consome ~0% de CPU em repouso.
- **Cancelamento Automático de Requisições**: ao trocar de core ou disparar uma nova consulta, a requisição anterior ainda em curso é cancelada imediatamente (`CancellationToken`).
- **Carregamento Sob Demanda**: consulta apenas os dados da aba ativa (e carrega Top Terms do Luke somente quando solicitado com `t`).
- **Exportação Paginada Amigável ao Servidor**: exporta datasets completos sequencialmente em lotes configuráveis (padrão `500` docs) com pausa entre páginas (`50 ms`) e streaming direto para disco em memória constante.

## Atalhos de Teclado Principais

| Atalho | Ação |
| :--- | :--- |
| `1`..`6` | Alternar aba (`Query`, `Schema`, `Files`, `Overview`, `Cloud`, `Analysis`) |
| `Tab` / `Shift+Tab` | Alternar foco entre Motores, Cores e Painel Principal |
| `Ctrl+B` | Mostrar / ocultar barra lateral |
| `Ctrl+P` | Gerenciador / editor de conexões Solr |
| `Ctrl+R` | Histórico e favoritos de consultas |
| `Ctrl+L` | Alternar idioma (`spa` / `eng` / `por`) |
| `Ctrl+T` | Alternar tema (`dark` / `catppuccin` / `light`) |
| `?` | Abrir ajuda completa de atalhos |
| `q` / `Ctrl+C` | Sair |
