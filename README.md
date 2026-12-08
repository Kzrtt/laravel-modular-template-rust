# Template Laravel Modular — versão Laravel Rust

Port do [`laravel-modular-template`](https://github.com/Kzrtt/laravel-modular-template) para o
**[Laravel Rust](https://laravel.com/rust)** (beta 0.2, lançado em 01/12/2026). A tese é a mesma: a
arquitetura é uma **jaula executável**. Multi-tenancy, auditoria imutável, filas resilientes e
fronteiras de módulo são mecanismos, e não combinados, para que uma IA produza código correto por
construção.

O que muda é **quem guarda a jaula**. No PHP eram o Pest e o ArchTest. Aqui, boa parte é o
**compilador**:

- importar o interno de outro módulo **não compila**;
- um campo de model com tipo errado **não compila**;
- uma Action sem `Input` validável **não compila**.

O que o compilador não alcança continua num teste de arquitetura.

```
cargo test        → 41 testes (SQLite) — os mesmos 41 passam contra PostgreSQL 16
cargo clippy --all-targets -- -D warnings → limpo
```

## Quickstart

Pré-requisitos: Rust 1.99+ (`rustup`) e nada mais. Em dev, o banco é SQLite.

```bash
cp .env.example .env
cargo run -- key:generate
cargo run -- migrate
cargo test                      # 41 testes verdes — se não, algo está errado
cargo run -- serve              # http://localhost:8000
cargo run -- queue:work --queue orders,notifications
```

Produção-like (PostgreSQL 16 + Redis 7): `docker compose up -d`, troque os blocos do `.env` e rode
a suíte contra o Postgres com `TEST_DATABASE_URL=postgres://app:secret@127.0.0.1:5432/app_test cargo test`.

## O tour de 5 minutos

```bash
T=$(cargo run -q -- tenancy:create "Clínica Demo")

# 202: o pedido nasce em processing_payment e a cobrança vai para a fila `orders`
curl -X POST localhost:8000/v1/orders -H "X-Tenant-Id: $T" \
  -H 'content-type: application/json' -H 'accept: application/json' \
  -d '{"ref":"demo-1","customer_name":"Maria Silva","amount":100}'

# 999.99 = recusa de negócio (estado final); 666.66 = gateway fora (a fila reprocessa com backoff)
cargo run -- queue:work --queue orders,notifications --stop-when-empty
cargo run -- audit:query orders <id-do-pedido>     # a história do registro
```

Saída real do worker no smoke test:

```
orders.process_payment  20.2ms                       ← 100,00 → paid + OrderPaid
orders.process_payment  14.6ms                       ← 999,99 → payment_failed (sem retry)
orders.process_payment retrying  5.8ms               ← 666,66 → erro de transporte, volta p/ fila
lmt_notifications::send_order_paid_notification ...  ← o listener em fila do outro módulo
```

## Anatomia

```
Cargo.toml                 workspace: o app hospedeiro + modules/*
src/                       app hospedeiro ENXUTO: providers, borda (tenant + throttle), testing
  app.rs                   liga os módulos e monta as rotas de cada um atrás da borda
  http/middleware/tenant.rs  PLACEHOLDER de auth: X-Tenant-Id → TenantContext
modules/
  core/          lmt_core  shared kernel: TenantContext + Tenanted, Action/Run, auditoria +
                           audit:query, contratos (PaymentGateway, OrderReadModel), eventos
                           (OrderPaid), DTOs. Não depende de nenhum módulo de domínio.
  tenancy/       lmt_tenancy  Entity (o tenant) + tenancy:create
  orders/        lmt_orders   [EXEMPLO] Action → 202 + Job → contrato → evento
  payments/      lmt_payments [EXEMPLO] implementa PaymentGateway (singleton_as)
  notifications/ lmt_notifications [EXEMPLO] listener em fila de OrderPaid
tests/                     tenancy, audit, orders (HTTP + job + read model), actions, arquitetura
```

Cada módulo é um **crate** com o próprio `ServiceProvider`, migrations e listeners/comandos
descobertos, o equivalente do pacote Composer do `internachi/modular`.

## De PHP para Rust, mecanismo por mecanismo

| Grade do template | Laravel PHP | Laravel Rust (aqui) |
|---|---|---|
| Fronteira de módulo | `internachi/modular` + ArchTest | **crate por módulo**: o `Cargo.toml` do módulo só lista `lmt_core`, então `use lmt_payments::…` em `orders` dá erro de compilação. O ArchTest vigia o `Cargo.toml` para ninguém "resolver" acrescentando a dependência |
| Tenant atual | `TenantContext` na sessão | `TenantContext` no **contexto** (task-local do Tokio). Logs saem com `entity_id`; jobs herdam o contexto, mas carregam o tenant explicitamente (regra nº 4) |
| Filtro automático | `EntityScope` (global scope) | **não existe global scope no Laravel Rust**. Trocado por `Tenanted::scoped()` (toda leitura começa nele) + hooks `creating` (preenche o tenant) e `updating`/`deleting` (404 se for de outro tenant) + teste de arquitetura que reprova `Order::query()`/`find` crus |
| Auditoria | `AuditObserver` + `$hidden` | `audit::observe::<M>(events, &["coluna_sensível"])`, sobre os eventos `Created`/`Updated`/`Deleted` do model (o `Updated` traz o diff coluna a coluna) |
| `audit_logs` append-only | convenção (`UPDATED_AT = null`) | **por construção**: os hooks do `AuditLog` recusam update e delete (teste prova) |
| Action (template method) | `AbstractAction::execute()` `final` | trait `Action` + `Run::run` com **impl genérica única**: nenhuma Action consegue sobrescrever o ritual sanitize → validate → authorize → handle |
| Validação | arrays de regras | `#[laravel::input]` + `#[validate(..)]` nos campos: tipo e regra no mesmo lugar |
| Canais (REST/MCP/CLI) | input adapters → array | o handler recebe `Valid<Input>`; MCP/CLI usam `input::from_json` → o **mesmo** `Input` tipado |
| Contratos | interface + bind no provider | trait `async_trait` + `singleton_as`; o job recebe `Inject<dyn PaymentGateway>` |
| Fila resiliente | `$tries`, `backoff()`, `onQueue` | `#[job(queue = "orders", tries = 5, backoff = [..])]`; erro de transporte sobe com `?` |
| Eventos entre módulos | `event()` + listener `ShouldQueue` | `#[derive(Event, Queueable)]` + `#[listener(queued, queue = "notifications")]` |
| Testes | Pest, sqlite `:memory:` | `#[laravel::test]` em paralelo, banco isolado por teste, `queue::fake`, `event::fake`, `swap_as`, `app.job(..)` |
| Estilo | Pint + `strict_types` | `cargo fmt` + `clippy -D warnings` + `#![forbid(unsafe_code)]` em todo módulo |

## O que ficou diferente (e por quê)

- **Sem soft delete.** O Laravel Rust tem `soft_deletes()` no schema, mas o model não filtra
  sozinho. O `Order` daqui apaga de verdade, e a auditoria guarda o estado anterior. Num sistema
  real, o `Tenanted::scoped()` é o lugar natural para acrescentar `deleted_at IS NULL`.
- **`run_as` recebe uma closure.** Ele não aceita um future pronto: o certo é
  `run_as(id, || Order::scoped().get())`. Com um future pronto, a query seria montada antes de o
  tenant entrar no contexto. O primeiro teste de isolamento pegou exatamente isso.
- **`GET /v1/orders/{id}` com id que não é UUID:** responde 422, como no PHP, porque a Action valida.
- **As rotas do módulo são montadas pelo app hospedeiro.** O módulo exporta `http::routes`, e o
  host decide a borda (tenant e throttle). No PHP, era o alias `resolve.tenant` dentro do módulo.
- **Beta.** O Laravel Rust está na 0.2, e antes da 1.0 pode haver mudança que quebra a API.

## O que ainda não foi portado

- As 5 skills do Claude (`/prontuario`, `/nova-feature`, `/sync-docs`, `/dominio`, `/novo-modulo`).
  O `CLAUDE.md` já tem as regras adaptadas, e as skills oficiais do framework estão em `.agents/skills/`.
- Os docs longos de `docs/arquitetura/` do template PHP. O essencial está aqui e no `CLAUDE.md`.

Ver também: [`docs/MIGRACAO.md`](docs/MIGRACAO.md), quanto custa converter um sistema Laravel PHP
de verdade para Laravel Rust.
