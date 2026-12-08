mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use async_trait::async_trait;
use laravel::event;
use laravel::numeric::Decimal;
use laravel::queue;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use lmt_core::contracts::{OrderReadModel, PaymentGateway};
use lmt_core::dtos::PaymentResult;
use lmt_core::events::OrderPaid;
use lmt_core::tenancy::TenantContext;
use lmt_orders::jobs::ProcessOrderPayment;
use lmt_orders::{Order, OrderStatus};

fn pedido(r#ref: &str, amount: f64) -> serde_json::Value {
    json!({ "ref": r#ref, "customer_name": "Maria Silva", "amount": amount })
}

#[laravel::test]
async fn health_check_publico_responde_200(app: Application) {
    app.get("/up").await.assert_ok();
}

#[laravel::test]
async fn post_responde_202_e_despacha_o_job_na_fila_nomeada(app: Application) -> laravel::Result<()> {
    let a = common::tenant().await?;
    let queue = queue::fake();

    app.post("/v1/orders")
        .header("x-tenant-id", a.ent_id.to_string())
        .json(pedido("demo-1", 100.0))
        .await
        .assert_status(202)
        .assert_json_path("status", "processing_payment")
        .assert_json_path("ref", "demo-1");

    queue.assert_pushed_where::<ProcessOrderPayment>(|job| job.queue() == "orders" && job.entity_id == a.ent_id);
    Ok(())
}

#[laravel::test]
async fn e_idempotente_pela_ref(app: Application) -> laravel::Result<()> {
    let a = common::tenant().await?;
    let queue = queue::fake();
    for _ in 0..2 {
        app.post("/v1/orders")
            .header("x-tenant-id", a.ent_id.to_string())
            .json(pedido("mesma-ref", 50.0))
            .await
            .assert_status(202);
    }
    app.assert_database_count("orders", 1).await;
    queue.assert_pushed_times::<ProcessOrderPayment>(1);
    Ok(())
}

#[laravel::test]
async fn valida_a_entrada_e_responde_422_sem_tocar_o_banco(app: Application) -> laravel::Result<()> {
    let a = common::tenant().await?;
    app.post("/v1/orders")
        .header("x-tenant-id", a.ent_id.to_string())
        .json(json!({ "customer_name": "Jo", "amount": 0 }))
        .await
        .assert_status(422)
        .assert_invalid(&["customer_name", "amount"]);
    app.assert_database_empty("orders").await;
    Ok(())
}

#[laravel::test]
async fn recusa_requisicao_sem_tenant_resolvido(app: Application) {
    app.post("/v1/orders").json(pedido("x", 10.0)).await.assert_status(401);
    app.post("/v1/orders")
        .header("x-tenant-id", Uuid::nil().to_string())
        .json(pedido("x", 10.0))
        .await
        .assert_status(401);
}

#[laravel::test]
async fn fluxo_ponta_a_ponta_com_fila_sync(app: Application) -> laravel::Result<()> {
    let a = common::tenant().await?;
    let events = event::fake().only::<OrderPaid>();

    app.post("/v1/orders")
        .header("x-tenant-id", a.ent_id.to_string())
        .json(pedido("e2e", 100.0))
        .await
        .assert_status(202);

    app.assert_database_has("orders", json!({ "ord_ref": "e2e", "ord_status": "paid" }))
        .await;
    events.assert_dispatched_where::<OrderPaid>(|event| {
        event.entity_id == a.ent_id && event.r#ref.as_deref() == Some("e2e")
    });
    Ok(())
}

#[laravel::test]
async fn get_devolve_o_pedido_do_tenant_e_404_para_o_de_outro(app: Application) -> laravel::Result<()> {
    let (a, b) = (common::tenant().await?, common::tenant().await?);
    let order = common::order_for(a.ent_id).await?;
    let url = format!("/v1/orders/{}", order.ord_id);

    app.get(&url)
        .header("x-tenant-id", a.ent_id.to_string())
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_path("id", order.ord_id.to_string());
    app.get(&url)
        .header("x-tenant-id", b.ent_id.to_string())
        .header("accept", "application/json")
        .await
        .assert_status(404);
    Ok(())
}

#[laravel::test]
async fn get_com_id_que_nao_e_uuid_responde_422(app: Application) -> laravel::Result<()> {
    let a = common::tenant().await?;
    app.get("/v1/orders/nao-e-uuid")
        .header("x-tenant-id", a.ent_id.to_string())
        .header("accept", "application/json")
        .await
        .assert_status(422)
        .assert_invalid(&["id"]);
    Ok(())
}

#[laravel::test]
async fn nunca_expoe_colunas_internas_na_resposta(app: Application) -> laravel::Result<()> {
    let a = common::tenant().await?;
    let order = common::order_for(a.ent_id).await?;
    app.get(format!("/v1/orders/{}", order.ord_id))
        .header("x-tenant-id", a.ent_id.to_string())
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_missing_path("ord_internal_notes")
        .assert_json_missing_path("entity_ent_id")
        .assert_json_missing_path("failure_reason");
    Ok(())
}

// ---- o job: as três saídas da cobrança ----

/// Gateway de teste que conta as chamadas e responde o que mandarem.
struct Gateway {
    calls: AtomicUsize,
    answer: fn() -> laravel::Result<PaymentResult>,
}

#[async_trait]
impl PaymentGateway for Gateway {
    async fn charge(&self, _reference: Uuid, _amount: Decimal) -> laravel::Result<PaymentResult> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        (self.answer)()
    }
}

fn gateway(app: &Application, answer: fn() -> laravel::Result<PaymentResult>) -> Arc<Gateway> {
    let gateway = Arc::new(Gateway {
        calls: AtomicUsize::new(0),
        answer,
    });
    app.swap_as(Arc::clone(&gateway) as Arc<dyn PaymentGateway>);
    gateway
}

async fn reload(order: &Order) -> laravel::Result<Order> {
    TenantContext::without_scope(|| Order::find_or_fail(order.ord_id)).await
}

#[laravel::test]
async fn pagamento_aprovado_vira_paid_e_publica_order_paid(app: Application) -> laravel::Result<()> {
    let a = common::tenant().await?;
    let order = common::order_for(a.ent_id).await?;
    gateway(&app, || Ok(PaymentResult::approved("txn_1")));
    let events = event::fake().only::<OrderPaid>();

    app.job(ProcessOrderPayment {
        order_id: order.ord_id,
        entity_id: a.ent_id,
    })
    .await
    .assert_succeeded();

    let order = reload(&order).await?;
    assert_eq!(order.ord_status, OrderStatus::Paid);
    assert!(order.ord_paid_at.is_some());
    events.assert_dispatched_times::<OrderPaid>(1);
    Ok(())
}

#[laravel::test]
async fn recusa_de_negocio_e_estado_final_sem_erro_e_sem_evento(app: Application) -> laravel::Result<()> {
    let a = common::tenant().await?;
    let order = common::order_for(a.ent_id).await?;
    gateway(&app, || Ok(PaymentResult::declined("insufficient_funds")));
    let events = event::fake().only::<OrderPaid>();

    app.job(ProcessOrderPayment {
        order_id: order.ord_id,
        entity_id: a.ent_id,
    })
    .await
    .assert_succeeded();

    let order = reload(&order).await?;
    assert_eq!(order.ord_status, OrderStatus::PaymentFailed);
    assert_eq!(order.ord_failure_reason.as_deref(), Some("insufficient_funds"));
    events.assert_nothing_dispatched();
    Ok(())
}

#[laravel::test]
async fn erro_de_transporte_sobe_e_o_pedido_segue_em_processamento(app: Application) -> laravel::Result<()> {
    let a = common::tenant().await?;
    let order = common::order_for(a.ent_id).await?;
    gateway(&app, || {
        Err(lmt_core::contracts::PaymentGatewayUnavailable("timeout".into()).into())
    });

    app.job(ProcessOrderPayment {
        order_id: order.ord_id,
        entity_id: a.ent_id,
    })
    .await
    .assert_failed();

    assert_eq!(reload(&order).await?.ord_status, OrderStatus::ProcessingPayment);
    Ok(())
}

#[laravel::test]
async fn reentrega_apos_sucesso_nao_reprocessa(app: Application) -> laravel::Result<()> {
    let a = common::tenant().await?;
    let order = common::order_for(a.ent_id).await?;
    let gateway = gateway(&app, || Ok(PaymentResult::approved("txn_1")));
    let job = || ProcessOrderPayment {
        order_id: order.ord_id,
        entity_id: a.ent_id,
    };

    app.job(job()).await.assert_succeeded();
    app.job(job()).await.assert_succeeded();

    assert_eq!(gateway.calls.load(Ordering::SeqCst), 1);
    Ok(())
}

#[laravel::test]
async fn o_job_restaura_o_tenant_dentro_do_worker(app: Application) -> laravel::Result<()> {
    let (a, b) = (common::tenant().await?, common::tenant().await?);
    let order = common::order_for(a.ent_id).await?;
    gateway(&app, || Ok(PaymentResult::approved("txn_1")));

    // Despachado de um contexto de OUTRO tenant: o job usa o entity_id que carrega, não o herdado.
    TenantContext::set(b.ent_id);
    app.job(ProcessOrderPayment {
        order_id: order.ord_id,
        entity_id: a.ent_id,
    })
    .await
    .assert_succeeded();

    assert_eq!(reload(&order).await?.ord_status, OrderStatus::Paid);
    Ok(())
}

// ---- read model: o que outro módulo enxerga ----

#[laravel::test]
async fn read_model_devolve_dto_e_respeita_o_tenant(app: Application) -> laravel::Result<()> {
    let (a, b) = (common::tenant().await?, common::tenant().await?);
    let order = common::order_for(a.ent_id).await?;
    let read_model = app.resolve::<dyn OrderReadModel>().await;

    let summary = TenantContext::run_as(a.ent_id, || read_model.summary_by_id(order.ord_id))
        .await?
        .unwrap();
    assert_eq!(summary.id, order.ord_id);
    assert_eq!(summary.status, "processing_payment");

    assert!(
        TenantContext::run_as(b.ent_id, || read_model.summary_by_id(order.ord_id))
            .await?
            .is_none()
    );
    assert!(
        TenantContext::run_as(a.ent_id, || read_model.summary_by_id(Uuid::nil()))
            .await?
            .is_none()
    );
    Ok(())
}
