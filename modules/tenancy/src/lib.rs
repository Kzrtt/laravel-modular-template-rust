//! `tenancy` — o tenant (`Entity`). Cresce com usuários, papéis e onboarding no sistema real.

#![forbid(unsafe_code)]

use laravel::console::{Console, command};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::str::Uuid;
use laravel::time::Timestamp;

laravel::db::migrations!(fn migrations = "database/migrations");

#[model(table = "entities")]
pub struct Entity {
    #[key]
    pub ent_id: Uuid,
    pub ent_name: String,
    pub ent_email: Option<String>,
    #[column("ent_created_at")]
    pub created_at: Option<Timestamp>,
    #[column("ent_updated_at")]
    pub updated_at: Option<Timestamp>,
    pub ent_deleted_at: Option<Timestamp>,
}

#[factory(Entity)]
pub struct EntityFactory;

impl EntityFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Entity> {
        create!(Entity {
            ent_name: fake.name(),
            ent_email: fake.unique().email()
        })
    }
}

/// Cria um tenant e imprime o id (para o tour do README e para testes manuais).
#[command("tenancy:create")]
pub async fn create_tenant(
    /// O nome do tenant.
    name: String,
    console: &mut Console,
) -> laravel::Result<()> {
    let entity = create!(Entity { ent_name: name }).await?;
    console.line(entity.ent_id.to_string());
    Ok(())
}

pub struct TenancyServiceProvider;

impl ServiceProvider for TenancyServiceProvider {
    fn register(&self, app: &mut Registrar) {
        app.migrations().add(migrations());
        app.discover(env!("CARGO_CRATE_NAME"));
        lmt_core::audit::observe::<Entity>(app.events(), &[]);
    }
}
