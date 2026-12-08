//! Teste de arquitetura: as regras que a revisão humana não deveria precisar lembrar.
//! (No PHP isto era o ArchTest do Pest; aqui boa parte já é garantida pelo compilador, e o resto
//! é verificado lendo o código-fonte.)

use std::fs;
use std::path::{Path, PathBuf};

const ROOT: &str = env!("CARGO_MANIFEST_DIR");
const DOMAIN_MODULES: [&str; 4] = ["tenancy", "orders", "payments", "notifications"];

fn module_deps(module: &str) -> Vec<String> {
    let manifest = fs::read_to_string(Path::new(ROOT).join("modules").join(module).join("Cargo.toml")).unwrap();
    let mut in_deps = false;
    let mut deps = Vec::new();
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            in_deps = line == "[dependencies]";
        } else if in_deps
            && let Some(name) = line
                .split(['=', '.', ' '])
                .next()
                .filter(|name| name.starts_with("lmt_"))
        {
            deps.push(name.to_owned());
        }
    }
    deps
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

fn source_files() -> Vec<PathBuf> {
    let mut files = Vec::new();
    rust_files(&Path::new(ROOT).join("src"), &mut files);
    for module in fs::read_dir(Path::new(ROOT).join("modules")).unwrap().flatten() {
        rust_files(&module.path().join("src"), &mut files);
    }
    files
}

#[test]
fn o_core_nao_depende_de_nenhum_modulo_de_dominio() {
    assert_eq!(module_deps("core"), Vec::<String>::new());
}

#[test]
fn modulo_de_dominio_so_depende_do_core() {
    for module in DOMAIN_MODULES {
        let others: Vec<_> = module_deps(module)
            .into_iter()
            .filter(|dep| dep != "lmt_core")
            .collect();
        assert!(
            others.is_empty(),
            "o módulo `{module}` depende de {others:?}: módulos conversam só pelo lmt_core"
        );
    }
}

#[test]
fn todo_modulo_proibe_unsafe() {
    for module in ["core"].into_iter().chain(DOMAIN_MODULES) {
        let lib = fs::read_to_string(Path::new(ROOT).join("modules").join(module).join("src/lib.rs")).unwrap();
        assert!(
            lib.contains("#![forbid(unsafe_code)]"),
            "modules/{module}/src/lib.rs precisa de #![forbid(unsafe_code)]"
        );
    }
}

/// Todo model com tenant é lido por `Model::scoped()`. Uma query crua pularia o filtro de tenant.
#[test]
fn model_com_tenant_nunca_e_lido_por_query_crua() {
    let files = source_files();
    let tenanted: Vec<String> = files
        .iter()
        .flat_map(|file| {
            let source = fs::read_to_string(file).unwrap();
            source
                .match_indices("impl Tenanted for ")
                .map(|(at, prefix)| {
                    source[at + prefix.len()..]
                        .chars()
                        .take_while(|c| c.is_alphanumeric() || *c == '_')
                        .collect()
                })
                .collect::<Vec<String>>()
        })
        .collect();
    assert!(
        !tenanted.is_empty(),
        "nenhum model com tenant encontrado (o teste ficou cego?)"
    );

    let mut violations = Vec::new();
    for file in &files {
        let source = fs::read_to_string(file).unwrap();
        for model in &tenanted {
            for method in [
                "query",
                "find",
                "find_or_fail",
                "find_many",
                "all",
                "first_where",
                "first_or_create",
            ] {
                let needle = format!("{model}::{method}(");
                for (at, _) in source.match_indices(&needle) {
                    let before = source[..at].chars().next_back();
                    if !before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                        violations.push(format!("{}: {needle}", file.strip_prefix(ROOT).unwrap().display()));
                    }
                }
            }
        }
    }
    assert!(
        violations.is_empty(),
        "leitura crua de model com tenant (use `Model::scoped()`): {violations:#?}"
    );
}
