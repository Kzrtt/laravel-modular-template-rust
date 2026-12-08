//! Actions: a regra de negócio, escrita uma vez, atrás de qualquer canal (REST, MCP, CLI).
//!
//! Uma Action recebe uma entrada tipada (`Input`) e passa sempre pelo mesmo ritual:
//! **sanitize → validate → authorize → handle**. O ritual é o método [`Run::run`], implementado
//! uma única vez para toda Action (impl genérica): nenhuma Action consegue pulá-lo ou reordená-lo,
//! que é o equivalente Rust do `final public function execute()` do PHP.
//!
//! Os canais são adaptadores finos que só produzem o `Input`:
//! - HTTP: o handler recebe `Json<Input>` e chama `action.run(input)`;
//! - MCP/CLI: [`input::from_json`] transforma os argumentos (JSON) no mesmo `Input`.

use async_trait::async_trait;
use laravel::validation::Validate;

/// Uma operação de negócio. Implemente `handle` (e, se precisar, `sanitize`/`authorize`).
#[async_trait]
pub trait Action: Send + Sync {
    type Input: Validate + Send + Sync + 'static;
    type Output: Send;

    /// Normaliza a entrada antes da validação (ex.: `trim`).
    fn sanitize(&self, input: Self::Input) -> Self::Input {
        input
    }

    /// Recusa a operação (403/404) antes do `handle`.
    async fn authorize(&self, _input: &Self::Input) -> laravel::Result<()> {
        Ok(())
    }

    /// A regra de negócio. Só roda com a entrada já sanitizada, validada e autorizada.
    async fn handle(&self, input: Self::Input) -> laravel::Result<Self::Output>;
}

/// O template method de toda Action. Implementado só aqui: não há como sobrescrever.
#[async_trait]
pub trait Run: Action {
    async fn run(&self, input: Self::Input) -> laravel::Result<Self::Output>;
}

#[async_trait]
impl<A: Action> Run for A {
    async fn run(&self, input: Self::Input) -> laravel::Result<Self::Output> {
        let input = self.sanitize(input);
        input.validate().await?;
        self.authorize(&input).await?;
        self.handle(input).await
    }
}

/// Adaptadores de entrada para canais sem HTTP.
pub mod input {
    use serde::de::DeserializeOwned;

    /// MCP/CLI: argumentos JSON → a mesma `Input` que o handler HTTP recebe. Um campo de tipo
    /// errado vira 422, como no HTTP.
    pub fn from_json<T: DeserializeOwned>(arguments: serde_json::Value) -> laravel::Result<T> {
        serde_json::from_value(arguments).map_err(|error| {
            laravel::Error::from(laravel::validation::InvalidInput::new().with("input", error.to_string()))
        })
    }
}
