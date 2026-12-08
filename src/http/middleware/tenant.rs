use laravel::http::{Next, Request, Response, middleware};
use laravel::str::Uuid;
use lmt_core::tenancy::TenantContext;
use lmt_tenancy::Entity;

/// PLACEHOLDER DE AUTENTICAÇÃO do template: resolve o tenant pelo header `X-Tenant-Id`.
///
/// Em produção, troque por um middleware de token que descubra o tenant pelo usuário autenticado.
/// Confiar num header que o cliente escolhe é aceitável só enquanto o sistema é o template.
#[middleware]
pub async fn resolve_tenant(request: Request, next: Next) -> laravel::Result<Response> {
    let Some(header) = request.header("x-tenant-id") else {
        laravel::abort!(
            401,
            "Informe o header X-Tenant-Id (placeholder de autenticação do template)."
        );
    };
    let Ok(entity_id) = header.parse::<Uuid>() else {
        laravel::abort!(401, "Tenant não encontrado.");
    };
    if Entity::find(entity_id).await?.is_none() {
        laravel::abort!(401, "Tenant não encontrado.");
    }

    TenantContext::set(entity_id);
    Ok(next.run(request).await)
}
