mod common;

use laravel::model::update;
use laravel::testing::prelude::*;
use lmt_core::tenancy::{TenantContext, Tenanted};
use lmt_orders::Order;

#[laravel::test]
async fn devolve_none_quando_nao_ha_tenant_no_contexto(_app: Application) {
    assert_eq!(TenantContext::id(), None);
    assert!(!TenantContext::has());
}

#[laravel::test]
async fn set_e_forget_definem_e_limpam_o_tenant(_app: Application) -> laravel::Result<()> {
    let entity = common::tenant().await?;
    TenantContext::set(entity.ent_id);
    assert_eq!(TenantContext::id(), Some(entity.ent_id));
    TenantContext::forget();
    assert_eq!(TenantContext::id(), None);
    Ok(())
}

#[laravel::test]
async fn run_as_executa_no_tenant_informado_e_restaura_o_anterior(_app: Application) -> laravel::Result<()> {
    let (a, b) = (common::tenant().await?, common::tenant().await?);
    TenantContext::set(a.ent_id);
    let inside = TenantContext::run_as(b.ent_id, || async { TenantContext::id() }).await;
    assert_eq!(inside, Some(b.ent_id));
    assert_eq!(TenantContext::id(), Some(a.ent_id));
    Ok(())
}

#[laravel::test]
async fn run_as_restaura_o_contexto_mesmo_quando_o_bloco_falha(_app: Application) -> laravel::Result<()> {
    let (a, b) = (common::tenant().await?, common::tenant().await?);
    TenantContext::set(a.ent_id);
    let result: laravel::Result<()> = TenantContext::run_as(b.ent_id, || async { laravel::abort!(500) }).await;
    assert!(result.is_err());
    assert_eq!(TenantContext::id(), Some(a.ent_id));
    Ok(())
}

#[laravel::test]
async fn without_scope_executa_sem_tenant_e_restaura_ao_final(_app: Application) -> laravel::Result<()> {
    let a = common::tenant().await?;
    TenantContext::set(a.ent_id);
    let inside = TenantContext::without_scope(|| async { TenantContext::id() }).await;
    assert_eq!(inside, None);
    assert_eq!(TenantContext::id(), Some(a.ent_id));
    Ok(())
}

#[laravel::test]
async fn queries_retornam_apenas_dados_do_tenant_atual(_app: Application) -> laravel::Result<()> {
    let (a, b) = (common::tenant().await?, common::tenant().await?);
    common::order_for(a.ent_id).await?;
    common::order_for(a.ent_id).await?;
    common::order_for(b.ent_id).await?;

    let of_a = TenantContext::run_as(a.ent_id, || Order::scoped().get()).await?;
    assert_eq!(of_a.len(), 2);
    assert!(of_a.iter().all(|order| order.entity_ent_id == a.ent_id));
    Ok(())
}

#[laravel::test]
async fn create_preenche_o_tenant_a_partir_do_contexto(_app: Application) -> laravel::Result<()> {
    let a = common::tenant().await?;
    let order = common::order_for(a.ent_id).await?;
    assert_eq!(order.entity_ent_id, a.ent_id);
    Ok(())
}

#[laravel::test]
async fn create_sem_tenant_no_contexto_e_recusado(_app: Application) {
    let result = Order::factory().create().await;
    assert!(result.is_err(), "sem tenant, o hook creating recusa a escrita");
}

#[laravel::test]
async fn busca_por_id_de_outro_tenant_nao_encontra_nada(_app: Application) -> laravel::Result<()> {
    let (a, b) = (common::tenant().await?, common::tenant().await?);
    let of_b = common::order_for(b.ent_id).await?;
    let found = TenantContext::run_as(a.ent_id, || {
        Order::scoped().filter(Order::ord_id.eq(of_b.ord_id)).first()
    })
    .await?;
    assert!(found.is_none());
    Ok(())
}

#[laravel::test]
async fn escrita_nunca_atravessa_tenants(_app: Application) -> laravel::Result<()> {
    let (a, b) = (common::tenant().await?, common::tenant().await?);
    let mut of_b = common::order_for(b.ent_id).await?;
    let result = TenantContext::run_as(a.ent_id, || async {
        update!(of_b {
            ord_customer_name: "Invasor"
        })
        .await
    })
    .await;
    assert!(result.is_err(), "o hook updating barra a escrita em outro tenant");
    Ok(())
}

#[laravel::test]
async fn without_scope_permite_acesso_administrativo_a_todos_os_tenants(_app: Application) -> laravel::Result<()> {
    let (a, b) = (common::tenant().await?, common::tenant().await?);
    common::order_for(a.ent_id).await?;
    common::order_for(b.ent_id).await?;
    TenantContext::set(a.ent_id);
    let all = TenantContext::without_scope(|| Order::scoped().count()).await?;
    assert_eq!(all, 2);
    assert_eq!(TenantContext::id(), Some(a.ent_id), "o contexto volta depois do bloco");
    Ok(())
}
