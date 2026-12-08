use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use laravel::testing::prelude::*;
use laravel::validation::Validate;
use lmt_core::actions::{Action, Run, input};
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize, Validate)]
struct Input {
    #[validate(required, min_length(3))]
    name: String,
}

struct Recording(Arc<Mutex<Vec<&'static str>>>);

#[async_trait]
impl Action for Recording {
    type Input = Input;
    type Output = String;

    fn sanitize(&self, mut input: Input) -> Input {
        self.0.lock().unwrap().push("sanitize");
        input.name = input.name.trim().to_owned();
        input
    }

    async fn authorize(&self, _input: &Input) -> laravel::Result<()> {
        self.0.lock().unwrap().push("authorize");
        Ok(())
    }

    async fn handle(&self, input: Input) -> laravel::Result<String> {
        self.0.lock().unwrap().push("handle");
        Ok(input.name)
    }
}

#[laravel::test]
async fn executa_na_ordem_sanitize_validate_authorize_handle(_app: Application) -> laravel::Result<()> {
    let steps = Arc::new(Mutex::new(Vec::new()));
    let name = Recording(Arc::clone(&steps))
        .run(Input {
            name: "  Maria  ".into(),
        })
        .await?;
    assert_eq!(name, "Maria");
    assert_eq!(*steps.lock().unwrap(), ["sanitize", "authorize", "handle"]);
    Ok(())
}

#[laravel::test]
async fn entrada_invalida_falha_com_erro_de_validacao_e_nao_chega_ao_handle(_app: Application) {
    let steps = Arc::new(Mutex::new(Vec::new()));
    // "  ab  " vira "ab" no sanitize — a validação vê a entrada já sanitizada.
    let error = Recording(Arc::clone(&steps))
        .run(Input { name: "  ab  ".into() })
        .await
        .unwrap_err();
    assert!(error.downcast_ref::<laravel::validation::InvalidInput>().is_some());
    assert_eq!(*steps.lock().unwrap(), ["sanitize"]);
}

#[laravel::test]
async fn adaptador_mcp_cli_produz_a_mesma_entrada_tipada(_app: Application) -> laravel::Result<()> {
    let parsed: Input = input::from_json(json!({ "name": "Maria" }))?;
    assert_eq!(parsed.name, "Maria");
    let wrong = input::from_json::<Input>(json!({ "name": 42 })).unwrap_err();
    assert!(wrong.downcast_ref::<laravel::validation::InvalidInput>().is_some());
    Ok(())
}
