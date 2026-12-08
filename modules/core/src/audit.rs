//! Auditoria universal e imutável.
//!
//! Cada model auditado é registrado uma vez no provider do seu módulo com [`observe`], dizendo
//! quais colunas são sensíveis (ficam fora do diff). A partir daí, todo create/update/delete do
//! model grava uma linha em `audit_logs` sem que o código de negócio saiba — o equivalente dos
//! Observers do PHP, montado sobre os eventos `Created`/`Updated`/`Deleted` do model.
//!
//! `audit_logs` é append-only POR CONSTRUÇÃO: os hooks de [`AuditLog`] recusam update e delete.
//! A auditoria é best-effort: se gravar falhar, loga o erro e não derruba a operação de negócio.

use std::fmt::Display;

use laravel::console::{Console, command};
use laravel::db::Value;
use laravel::event::{Dispatcher, Event};
use laravel::model::{Changes, Created, Deleted, Hooks, Model, Updated, create, model};
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde_json::{Map, Value as Json};

use crate::tenancy::{self, TenantContext};

#[model(table = "audit_logs", hooks)]
pub struct AuditLog {
    #[key]
    pub aud_id: Uuid,
    pub entity_ent_id: Option<Uuid>,
    pub aud_user_id: Option<String>,
    pub aud_table: String,
    pub aud_record_id: String,
    pub aud_action: String,
    pub aud_before: Option<Json>,
    pub aud_after: Option<Json>,
    #[column("aud_created_at")]
    pub created_at: Timestamp,
}

impl Hooks for AuditLog {
    async fn updating(&mut self, _changes: &Changes<Self>) -> laravel::Result<()> {
        laravel::abort!(409, "audit_logs é imutável: não se altera uma linha de auditoria.")
    }

    async fn deleting(&self) -> laravel::Result<()> {
        laravel::abort!(409, "audit_logs é imutável: não se apaga uma linha de auditoria.")
    }
}

/// Liga a auditoria de `M`. `hidden` lista as colunas que nunca entram em `aud_before`/`aud_after`.
pub fn observe<M>(events: &mut Dispatcher, hidden: &'static [&'static str])
where
    M: Model,
    M::Key: Display,
{
    events.listen(async move |event: Event<Created<M>>| {
        record::<M>("created", &event.model, None, Some(snapshot(&event.model, hidden))).await;
    });
    events.listen(async move |event: Event<Updated<M>>| {
        let updated_at = M::META.updated_at.map(|stamp| stamp.name);
        let (mut before, mut after) = (Map::new(), Map::new());
        for change in &event.changes {
            if Some(change.column) == updated_at || hidden.contains(&change.column) {
                continue;
            }
            before.insert(change.column.to_owned(), to_json(&change.old));
            after.insert(change.column.to_owned(), to_json(&change.new));
        }
        if !after.is_empty() {
            record::<M>("updated", &event.model, Some(before), Some(after)).await;
        }
    });
    events.listen(async move |event: Event<Deleted<M>>| {
        record::<M>("deleted", &event.model, Some(snapshot(&event.model, hidden)), None).await;
    });
}

async fn record<M>(action: &str, model: &M, before: Option<Map<String, Json>>, after: Option<Map<String, Json>>)
where
    M: Model,
    M::Key: Display,
{
    let entity_id = column(model, tenancy::COLUMN)
        .and_then(|value| value.as_str().and_then(|id| id.parse::<Uuid>().ok()))
        .or_else(TenantContext::id);
    let written = create!(AuditLog {
        entity_ent_id: entity_id,
        aud_user_id: None::<String>,
        aud_table: M::META.table,
        aud_record_id: laravel::model::__key(model).to_string(),
        aud_action: action,
        aud_before: before.map(Json::Object),
        aud_after: after.map(Json::Object),
    })
    .await;
    if let Err(error) = written {
        tracing::error!(tabela = M::META.table, acao = action, %error, "Falha ao gravar audit_log");
    }
}

/// Todas as colunas do model, menos as sensíveis.
fn snapshot<M: Model>(model: &M, hidden: &[&str]) -> Map<String, Json> {
    M::META
        .columns
        .iter()
        .filter(|field| !hidden.contains(&field.name))
        .map(|field| (field.name.to_owned(), to_json(&(field.value)(model))))
        .collect()
}

fn column<M: Model>(model: &M, name: &str) -> Option<Json> {
    M::META
        .columns
        .iter()
        .find(|field| field.name == name)
        .map(|field| to_json(&(field.value)(model)))
}

/// O valor como o banco o grava, em JSON.
fn to_json(value: &Value<'_>) -> Json {
    let json = match value {
        Value::Boolean(v) => serde_json::to_value(v),
        Value::SmallInteger(v) => serde_json::to_value(v),
        Value::Integer(v) => serde_json::to_value(v),
        Value::BigInteger(v) => serde_json::to_value(v),
        Value::UnsignedInteger(v) => serde_json::to_value(v),
        Value::Real(v) => serde_json::to_value(v),
        Value::Double(v) => serde_json::to_value(v),
        Value::Text(v) => serde_json::to_value(v),
        Value::Date(v) => serde_json::to_value(v),
        Value::Time(v) => serde_json::to_value(v),
        Value::DateTime(v) => serde_json::to_value(v),
        Value::Timestamp(v) => serde_json::to_value(v),
        Value::Decimal(v) => Ok(v.as_ref().map_or(Json::Null, |d| Json::String(d.to_string()))),
        Value::Uuid(v) => serde_json::to_value(v),
        Value::Ulid(v) => serde_json::to_value(v),
        other => Ok(Json::String(format!("{other:?}"))),
    };
    json.unwrap_or(Json::Null)
}

/// A trilha de auditoria de um registro, em ordem cronológica (todos os tenants).
#[command("audit:query")]
pub async fn audit_query(
    /// A tabela, ex.: orders.
    table: String,
    /// O id do registro.
    id: String,
    console: &mut Console,
) -> laravel::Result<()> {
    let logs = TenantContext::without_scope(|| trail(&table, &id)).await?;
    if logs.is_empty() {
        console.info(format!("Nenhum registro de auditoria para {table}/{id}."));
        return Ok(());
    }
    for log in logs {
        console.line(format!(
            "{}  {:<8}  antes={}  depois={}",
            log.created_at,
            log.aud_action,
            log.aud_before.map_or("-".into(), |v| v.to_string()),
            log.aud_after.map_or("-".into(), |v| v.to_string()),
        ));
    }
    Ok(())
}

/// Os logs de um registro, do mais antigo ao mais novo.
pub async fn trail(table: &str, record_id: &str) -> laravel::Result<Vec<AuditLog>> {
    AuditLog::query()
        .filter(AuditLog::aud_table.eq(table) & AuditLog::aud_record_id.eq(record_id))
        .order_by(AuditLog::created_at)
        .order_by(AuditLog::aud_id)
        .get()
        .await
}
