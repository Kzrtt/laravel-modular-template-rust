mod common;

use laravel::model::update;
use laravel::testing::prelude::*;
use lmt_core::audit::{self, AuditLog};
use lmt_core::tenancy::TenantContext;

#[laravel::test]
async fn cria_registro_em_audit_logs_ao_criar_um_pedido(_app: Application) -> laravel::Result<()> {
    let a = common::tenant().await?;
    let order = common::order_for(a.ent_id).await?;
    let logs = audit::trail("orders", &order.ord_id.to_string()).await?;
    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].aud_action, "created");
    assert_eq!(logs[0].entity_ent_id, Some(a.ent_id));
    Ok(())
}

#[laravel::test]
async fn registra_o_diff_real_antes_e_depois_no_update(_app: Application) -> laravel::Result<()> {
    let a = common::tenant().await?;
    let mut order = common::order_for(a.ent_id).await?;
    let before = order.ord_customer_name.clone();
    TenantContext::run_as(a.ent_id, || async {
        update!(order {
            ord_customer_name: "Nome Novo"
        })
        .await
    })
    .await?;

    let updated = audit::trail("orders", &order.ord_id.to_string()).await?.pop().unwrap();
    assert_eq!(updated.aud_action, "updated");
    assert_eq!(updated.aud_before.unwrap(), json!({ "ord_customer_name": before }));
    assert_eq!(updated.aud_after.unwrap(), json!({ "ord_customer_name": "Nome Novo" }));
    Ok(())
}

#[laravel::test]
async fn nao_expoe_colunas_sensiveis_no_diff(_app: Application) -> laravel::Result<()> {
    let a = common::tenant().await?;
    let mut order = common::order_for(a.ent_id).await?;
    TenantContext::run_as(a.ent_id, || async {
        update!(order {
            ord_internal_notes: Some("segredo".to_owned())
        })
        .await
    })
    .await?;

    let logs = audit::trail("orders", &order.ord_id.to_string()).await?;
    let created = logs[0].aud_after.as_ref().unwrap();
    assert!(created.get("ord_internal_notes").is_none());
    assert_eq!(logs.len(), 1, "mudar só a coluna sensível não gera diff");
    Ok(())
}

#[laravel::test]
async fn registra_deleted_com_o_estado_anterior(_app: Application) -> laravel::Result<()> {
    let a = common::tenant().await?;
    let order = common::order_for(a.ent_id).await?;
    let id = order.ord_id.to_string();
    TenantContext::run_as(a.ent_id, || order.delete()).await?;

    let deleted = audit::trail("orders", &id).await?.pop().unwrap();
    assert_eq!(deleted.aud_action, "deleted");
    assert_eq!(deleted.aud_before.unwrap()["ord_id"], json!(id));
    assert!(deleted.aud_after.is_none());
    Ok(())
}

#[laravel::test]
async fn update_sem_mudanca_real_nao_gera_audit_log(_app: Application) -> laravel::Result<()> {
    let a = common::tenant().await?;
    let mut order = common::order_for(a.ent_id).await?;
    let same = order.ord_customer_name.clone();
    TenantContext::run_as(a.ent_id, || async {
        update!(order {
            ord_customer_name: same
        })
        .await
    })
    .await?;
    assert_eq!(audit::trail("orders", &order.ord_id.to_string()).await?.len(), 1);
    Ok(())
}

#[laravel::test]
async fn audit_logs_registra_mutacoes_de_todos_os_tenants(_app: Application) -> laravel::Result<()> {
    let (a, b) = (common::tenant().await?, common::tenant().await?);
    common::order_for(a.ent_id).await?;
    common::order_for(b.ent_id).await?;
    let orders = AuditLog::query()
        .filter(AuditLog::aud_table.eq("orders"))
        .count()
        .await?;
    assert_eq!(orders, 2);
    Ok(())
}

#[laravel::test]
async fn conta_a_historia_completa_em_ordem_cronologica(_app: Application) -> laravel::Result<()> {
    let a = common::tenant().await?;
    let mut order = common::order_for(a.ent_id).await?;
    let id = order.ord_id.to_string();
    TenantContext::run_as(a.ent_id, || async {
        update!(order {
            ord_customer_name: "Segundo Nome"
        })
        .await?;
        update!(order {
            ord_customer_name: "Terceiro Nome"
        })
        .await?;
        order.delete().await
    })
    .await?;

    let actions: Vec<String> = audit::trail("orders", &id)
        .await?
        .into_iter()
        .map(|log| log.aud_action)
        .collect();
    assert_eq!(actions, ["created", "updated", "updated", "deleted"]);
    Ok(())
}

#[laravel::test]
async fn audit_logs_e_imutavel(_app: Application) -> laravel::Result<()> {
    let a = common::tenant().await?;
    let order = common::order_for(a.ent_id).await?;
    let mut log = audit::trail("orders", &order.ord_id.to_string()).await?.pop().unwrap();
    assert!(update!(log { aud_action: "forjado" }).await.is_err());
    assert!(log.delete().await.is_err());
    Ok(())
}
