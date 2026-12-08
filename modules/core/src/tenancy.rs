//! Multi-tenancy por construção.
//!
//! O tenant atual vive no [contexto](laravel::context) da requisição, do comando ou do job — um
//! task-local do Tokio. Jobs e listeners em fila herdam o contexto de quem os despachou, mas a regra
//! de ouro nº 4 continua valendo: todo job carrega o `entity_id` explicitamente e restaura com
//! [`TenantContext::run_as`], para não depender de mágica no dia em que alguém despachar fora de
//! uma requisição.
//!
//! Diferença para o Laravel PHP: aqui não existe *global scope*. O equivalente é o trait
//! [`Tenanted`]: toda leitura de um model com tenant começa em `Model::scoped()` (que filtra pelo
//! tenant do contexto) e toda escrita passa pelos hooks [`Tenanted::fill_tenant`] e
//! [`Tenanted::guard_tenant`]. O teste de arquitetura reprova `Model::query()`/`find` crus nos
//! módulos de domínio — a jaula é a mesma, o mecanismo é outro.

use std::future::IntoFuture;

use laravel::context;
use laravel::db::Builder;
use laravel::model::{Column, Draft, Model};
use laravel::str::Uuid;

/// Chave do tenant no contexto (aparece nas linhas de log como `entity_id`).
pub const CONTEXT_KEY: &str = "entity_id";

/// Nome da coluna de tenant em toda tabela com escopo de tenant.
pub const COLUMN: &str = "entity_ent_id";

/// O tenant do contexto atual.
pub struct TenantContext;

impl TenantContext {
    /// O tenant atual, ou `None` fora de um contexto com tenant (ex.: comando administrativo).
    pub fn id() -> Option<Uuid> {
        context::get(CONTEXT_KEY)
    }

    pub fn has() -> bool {
        Self::id().is_some()
    }

    pub fn set(entity_id: Uuid) {
        context::add(CONTEXT_KEY, entity_id);
    }

    pub fn forget() {
        context::forget(CONTEXT_KEY);
    }

    /// Executa `work` no tenant informado e restaura o anterior — mesmo quando `work` falha.
    ///
    /// `work` é uma closure, não um future pronto: `run_as(id, || Order::scoped().get())`. Assim a
    /// query é MONTADA dentro do tenant. Um future pronto (`run_as(id, Order::scoped().get())`)
    /// montaria o filtro antes de o tenant entrar no contexto — erro que o teste
    /// `busca_por_id_de_outro_tenant_nao_encontra_nada` pegou na primeira versão deste port.
    pub async fn run_as<F: IntoFuture>(entity_id: Uuid, work: impl FnOnce() -> F) -> F::Output {
        let previous = Self::id();
        Self::set(entity_id);
        let result = work().await;
        Self::restore(previous);
        result
    }

    /// Executa `work` sem tenant (acesso administrativo deliberado a todos os tenants).
    pub async fn without_scope<F: IntoFuture>(work: impl FnOnce() -> F) -> F::Output {
        let previous = Self::id();
        Self::forget();
        let result = work().await;
        Self::restore(previous);
        result
    }

    fn restore(previous: Option<Uuid>) {
        match previous {
            Some(id) => Self::set(id),
            None => Self::forget(),
        }
    }
}

/// Um model cujas linhas pertencem a um tenant (`entity_ent_id`).
pub trait Tenanted: Model {
    /// A coluna `entity_ent_id` do model.
    const TENANT: Column<Self, Uuid>;

    /// Ponto de partida de TODA leitura: a query do model filtrada pelo tenant do contexto.
    /// Sem tenant no contexto (só `TenantContext::without_scope`), não filtra.
    fn scoped() -> Builder<Self> {
        // `query()` é gerada pelo #[model] como função inerente; `__query` é a mesma, vista pelo trait.
        let query = laravel::model::__query::<Self>();
        match TenantContext::id() {
            Some(entity_id) => query.filter(Self::TENANT.eq(entity_id)),
            None => query,
        }
    }

    /// Hook `creating`: preenche o tenant a partir do contexto quando a escrita não o informou.
    fn fill_tenant(draft: &mut Draft<Self>) -> laravel::Result<()> {
        if draft.get(Self::TENANT).is_none() {
            match TenantContext::id() {
                Some(entity_id) => draft.set(Self::TENANT, entity_id),
                None => laravel::abort!(403, "Contexto de tenant ausente."),
            }
        }
        Ok(())
    }

    /// Hooks `updating`/`deleting`: uma escrita nunca atravessa tenants. Responde 404 (e não 403)
    /// para não revelar que o registro existe em outro tenant.
    fn guard_tenant(&self) -> laravel::Result<()> {
        if let Some(entity_id) = TenantContext::id()
            && *Self::TENANT.get(self) != entity_id
        {
            laravel::abort!(404);
        }
        Ok(())
    }
}
