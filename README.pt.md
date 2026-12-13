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
