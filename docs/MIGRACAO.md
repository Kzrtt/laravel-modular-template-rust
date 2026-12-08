# Converter um sistema Laravel PHP para Laravel Rust: quanto custa

Resposta curta: **não é uma conversão, é uma reescrita guiada.** O Laravel Rust copia os
*conceitos* e os *nomes* do Laravel (rotas, middleware, models, migrations, filas, eventos,
providers, `#[laravel::test]`), então o mapa mental passa inteiro. O código não passa: é outra
linguagem, não existe tradutor, e várias peças do ecossistema PHP não existem do lado Rust.

## O que o port do template mostrou (números reais)

| | PHP | Rust |
|---|---|---|
| Código de domínio + kernel | 1.768 linhas | 1.143 linhas |
| Testes | 669 linhas, 44 testes | 760 linhas, 41 testes (mesmos cenários, sem os de `strict_types`) |
| Suíte | `composer test` | `cargo test` em ~2 s depois de compilado; SQLite e PostgreSQL |
| Primeira compilação | — | ~1,5 min (dependências) |

Os testes do PHP viraram a especificação: cada `it(...)` virou um `#[laravel::test]` com o mesmo
nome. Esse é o método que vale para qualquer sistema. **A suíte de testes é o que torna a
reescrita segura.**

## Peça por peça: o que existe, o que muda e o que falta

| Peça do Laravel PHP | No Laravel Rust | Esforço |
|---|---|---|
| Rotas, controllers finos, middleware, throttle | equivalente direto | baixo |
| Eloquent: models, relações, factories, migrations | equivalente, **tipado** (coluna errada não compila); migrations só para frente, sem `down` | médio (reescrever cada model) |
| Global scopes (`EntityScope`) | **não existe** → padrão `Tenanted::scoped()` + hooks + teste de arquitetura (feito aqui) | médio, uma vez |
| SoftDeletes | só a coluna; o filtro é manual | médio |
| Observers | eventos `Created`/`Updated`/`Deleted` + listener; auditoria genérica feita aqui | baixo depois do core |
| Casts `encrypted` | `Encrypted<T>` existe; blind index (busca por hash) é manual | médio |
| Validação (`rules()`/FormRequest) | `#[laravel::input]` + `#[validate(..)]` | médio, mecânico |
| Filas, retries, backoff, eventos em fila | equivalente direto (sem Horizon: `queue:work` + logs) | baixo |
| Sanctum (tokens de API) | **não vem pronto**: escreve-se um `RequestGuard` (exemplo na doc oficial) | médio |
| Notificações, mail, storage, cache, Redis | existem | baixo |
| SQL cru (`DB::raw`, `whereRaw`) | `db::query!`, `raw` existem | baixo/médio |
| **Filament** (painel admin) | **não existe** | alto: refazer as telas (Inertia/React ou no front existente) |
| **Livewire** | não existe (só Inertia ou views MiniJinja) | alto |
| dompdf | não existe | médio: PDF via HTML + Playwright/Chromium (como já fazemos) |
| google2fa (TOTP) | não existe pronto | baixo: crate `totp-rs` |
| laravel/mcp (servidor MCP) | não existe | médio: crate `rmcp` |
| Pacotes Composer em geral | não servem; procura-se um crate equivalente | caso a caso |

## Os seus sistemas

**Fibro+** (`laravel_fibromais`): ~43,7 mil linhas de PHP, 810 testes, 7 módulos. Usa:
- Filament em 143 arquivos;
- SoftDeletes em 41, Observers em 80, casts cifrados em 23, SQL cru em 18;
- Sanctum, dompdf, google2fa e Horizon.

O front Angular não muda, porque consome a API, e isso ajuda. O que pesa:
- **Filament**: o painel admin teria de ser refeito;
- **SoftDeletes e a exclusão em cascata**;
- **o volume**: 810 testes para reescrever como especificação.

É um projeto de **semanas**, com o sistema em produção e o framework em beta. **Não recomendo
agora.**

**LifeOS** (`lifeos-laravel`): ~17,9 mil linhas, 30 arquivos de teste, 17 módulos. Usa:
- o módulo MCP, que não tem equivalente pronto;
- Livewire e Filament em poucos pontos;
- SoftDeletes em 24 arquivos.

É menor, mas o MCP é o coração dele (é por onde eu falo com o LifeOS). Também não recomendo
agora.

## Recomendação

1. **Projeto novo → este template.** Começa-se em Rust desde o primeiro dia, com as mesmas regras.
2. **Sistema existente → só por partes, se houver motivo.** Um módulo com problema real de
   desempenho pode virar um serviço Rust à parte, no mesmo Postgres e no mesmo padrão de tabelas
   (prefixo, `entity_ent_id`, `audit_logs`), enquanto o resto continua em PHP.
3. **Esperar a 1.0** antes de levar para produção qualquer coisa crítica. Antes da 1.0, a API pode
   mudar e quebrar o que existe.

Ganhos reais, para pesar contra o custo:
- **desempenho**: o benchmark oficial dá ~18× mais requisições por segundo, com ~4% de CPU contra
  52% na mesma carga;
- **um binário só** no deploy;
- **mais erros pegos na compilação**: coluna, tipo, fronteira de módulo e regra de validação.
