# CLAUDE.md — Template Laravel Modular (Laravel Rust)

Contrato para qualquer pessoa ou agente que trabalhe aqui. **Leia antes de escrever código.** As
regras são executáveis: o compilador, `cargo test` (com `tests/arquitetura.rs`), `cargo clippy
-- -D warnings` e `cargo fmt --check` quebram se forem violadas.

Antes de usar qualquer API do framework, leia a documentação da versão instalada (skill
`writing-laravel-rust-apps` em `.agents/skills/`). **Nunca adivinhe a API do Laravel Rust a partir
do Laravel PHP**: nomes parecidos escondem diferenças (não há global scope, migrations não têm
`down`, `run_as` recebe closure).

## Stack

- Rust 1.99+, edição 2024, **Laravel Rust 0.2 (beta)**, workspace Cargo.
- PostgreSQL 16 em produção (dev e testes: SQLite; `TEST_DATABASE_URL` roda a suíte no Postgres).
- Redis 7 para filas e cache em produção, com filas **nomeadas** por prioridade de negócio
  (`orders`, `notifications`, `default`).
- API pura: o front (Angular, React…) consome JSON. Nada de views no backend.

## As 10 regras de ouro

1. **A verdade mora na documentação** (`docs/`). Em dúvida de negócio, pergunte; não assuma.
2. **O ORM do Laravel Rust é a única camada de dados** para regra de negócio. SQL cru só com
   justificativa escrita.
3. **Fronteira de módulo é sagrada.**
   - Cada módulo é um crate em `modules/`, e um módulo de domínio depende **só** de `lmt_core`.
   - Os módulos conversam por **contrato** (trait no core + `singleton_as`), **evento**
     (`#[derive(Event)]` no core) ou **DTO**.
   - Toda regra vive numa **Action** (`lmt_core::actions::Action`). REST, MCP e CLI são
     adaptadores finos que chamam `.run(input)`.
4. **Multi-tenancy sempre.**
   - Todo model com tenant implementa `Tenanted`: os hooks `creating` (`fill_tenant`) e
     `updating`/`deleting` (`guard_tenant`).
   - Toda leitura começa em `Model::scoped()`, nunca em `Model::query()`/`find`: o teste de
     arquitetura reprova.
   - Jobs carregam `entity_id` e restauram com `TenantContext::run_as(id, || ...)`. Passe uma
     **closure**, não um future pronto.
5. **`#![forbid(unsafe_code)]` em todo módulo.** Tipos fortes no lugar de `String` solta: `Uuid`,
   `Decimal`, enums com `#[derive(Enum)]`.
6. **Segredos nunca em claro.**
   - `Encrypted<T>` para colunas sensíveis e hash para tokens.
   - Nenhuma credencial no repositório; o `.env.example` só tem placeholders.
7. **Trabalho pesado é assíncrono e resiliente.**
   - `POST` de operação demorada responde **202** e despacha um job em fila nomeada, com
     `tries`/`backoff`.
   - Erro de transporte **sobe com `?`** (nunca capture); recusa de negócio vira estado final.
   - Idempotência pela `ref` do cliente.
8. **Tudo auditável e imutável.**
   - `lmt_core::audit::observe::<Model>(app.events(), &["coluna_sensível"])` no provider do módulo.
   - `audit_logs` recusa update e delete por construção.
9. **Padrões sempre verdes.**
   - Antes de commitar: `cargo fmt --check && cargo clippy --all-targets -- -D warnings &&
     cargo test`.
   - Convenções sem exceção: prefixo de 3 letras nas colunas, PK `Uuid`, FK
     `{tabela_singular}_{pk}`.
10. **Nenhuma entrega termina sem relatório.** Toda feature fecha com
    `docs/reports/vX.Y.Z/feat_*.md` e uma entrada `pending` em `docs/reports/sync-state.json`.

## Fluxo canônico (o exemplo executável)

1. `POST /v1/orders` passa pelo middleware `resolve_tenant` (host), que preenche o `TenantContext`.
   - `orders::http::store` recebe `Valid<PlaceOrderInput>` e chama `PlaceOrder.run(input)`:
     sanitize → validate → authorize (exige tenant) → handle.
   - A idempotência é pela `ref`, dentro do tenant.
   - O `create!(Order)` passa pelo hook `fill_tenant` e grava o audit_log.
   - Despacha `ProcessOrderPayment` na fila `orders` e responde **202**.
2. `ProcessOrderPayment` (`tries = 5`, backoff 10/30/60/120 s) faz `run_as(entity_id, || ...)` e o
   guard de idempotência, e então chama `Inject<dyn PaymentGateway>`:
   - **aprovado** → `paid` + `OrderPaid`;
   - **recusa de negócio** → `payment_failed` (estado final);
   - **erro de transporte** → `Err` sobe e a fila reprocessa.
3. `notifications` ouve `OrderPaid` com `#[listener(queued)]`; `orders` não sabe que ele existe.

## Comandos

```bash
cargo run -- serve                         # http://localhost:8000
cargo run -- queue:work --queue orders,notifications
cargo run -- migrate | migrate:status | route:list | list
cargo run -- tenancy:create "Nome"         # imprime o ent_id
cargo run -- audit:query <tabela> <id>     # trilha de auditoria
cargo test                                 # SQLite; TEST_DATABASE_URL=postgres://… para Postgres
cargo clippy --all-targets -- -D warnings && cargo fmt --check
docker compose up -d                       # PostgreSQL 16 + Redis 7
```

## Novo módulo (checklist)

1. `modules/<nome>/` com `Cargo.toml` (dependências: as do workspace + `lmt_core`), `build.rs`,
   `src/lib.rs` com `#![forbid(unsafe_code)]` e um `ServiceProvider` que registre:
   - `migrations()`;
   - `discover(env!("CARGO_CRATE_NAME"))`;
   - a auditoria dos models.
2. Acrescente o crate em `[workspace.dependencies]`, na dependência do host e em
   `providers.add(..)` (`src/app.rs`). Se tiver rotas, monte `<modulo>::http::routes` atrás da
   borda em `src/app.rs`.
3. Inclua o nome em `DOMAIN_MODULES` (`tests/arquitetura.rs`).
4. Migrations: `database/migrations/AAAA_MM_DD_HHMMSS_*.rs` com `migrate(tx: &mut AnyTransaction<'_>)`.
