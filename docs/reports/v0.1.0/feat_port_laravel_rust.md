# 📦 Documento de Entrega — Template Modular (Laravel Rust) · v0.1.0

> **Data:** 08/12/2026 · **Origem:** `laravel-modular-template` (PHP), portado para Laravel Rust 0.2.

## Entregue

- Workspace com app hospedeiro + 5 crates (`core`, `tenancy`, `orders`, `payments`, `notifications`).
- Kernel: `TenantContext` (contexto task-local) + `Tenanted` (scoped/hooks), `Action`/`Run`,
  auditoria genérica (`audit::observe`, `audit_logs` imutável, `audit:query`), contratos
  `PaymentGateway`/`OrderReadModel`, evento `OrderPaid`, DTOs.
- Exemplo executável completo: `POST /v1/orders` (202, idempotente) → job em fila `orders` com
  retry → `OrderPaid` → listener em fila `notifications`.

## Como foi conferido

- 41 testes `cargo test` verdes em SQLite **e** em PostgreSQL 16 (`TEST_DATABASE_URL`).
- `clippy --all-targets -D warnings` e `fmt --check` limpos.
- Smoke real: `serve` + 3 pedidos (100 → paid, 999.99 → payment_failed, 666.66 → retrying) +
  `queue:work` + `audit:query`.
- Guardas provadas: `Order::query()` num módulo reprova `tests/arquitetura.rs`; `use lmt_payments`
  dentro de `orders` não compila.

## Ressalvas

- Laravel Rust está em beta (0.2). Sem soft delete automático; sem global scope (substituído por
  `Tenanted`). Skills `/prontuario` etc. ainda não portadas.
