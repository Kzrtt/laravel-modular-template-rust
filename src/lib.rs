//! O app hospedeiro: ENXUTO. Liga os módulos (providers), monta as rotas de cada módulo atrás da
//! borda (tenant + throttle) e define o ambiente de teste. Todo o domínio vive em `modules/`.

mod app;
pub mod http;
pub mod testing;

pub use app::{configure, create};
