use thiserror::Error;

/// Top-level error type for the Forge specification compiler.
#[derive(Error, Debug)]
pub enum ForgeError {
    #[error("Configuration error: {0}")]
    Config(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Provider error: {0}")]
    Provider(String),

    #[error("Extraction error: {0}")]
    Extraction(String),

    #[error("Compilation error: {0}")]
    Compilation(String),

    #[error("YAML serialization error: {0}")]
    Yaml(#[from] serde_yaml::Error),

    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Diff error: {0}")]
    Diff(String),

    #[error("Spec not found: {0}")]
    SpecNotFound(String),

    #[error("Rule not found: {0}")]
    RuleNotFound(String),
}

/// Result alias using ForgeError.
pub type ForgeResult<T> = Result<T, ForgeError>;
