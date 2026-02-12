//! Provider router — selects the right provider for each task.

use forge_core::config::{ForgeConfig, RoutingTask};
use forge_core::error::ForgeResult;

use crate::{create_provider, Provider};

/// Routes tasks to the appropriate provider based on configuration.
pub struct ProviderRouter {
    extraction: Box<dyn Provider>,
    classification: Box<dyn Provider>,
    ambiguity: Box<dyn Provider>,
}

impl ProviderRouter {
    /// Create a router from the Forge configuration.
    pub fn from_config(config: &ForgeConfig) -> ForgeResult<Self> {
        let extraction_config = config.provider_for_task(RoutingTask::Extraction)?;
        let classification_config = config.provider_for_task(RoutingTask::Classification)?;
        let ambiguity_config = config.provider_for_task(RoutingTask::AmbiguityResolution)?;

        Ok(Self {
            extraction: create_provider(extraction_config)?,
            classification: create_provider(classification_config)?,
            ambiguity: create_provider(ambiguity_config)?,
        })
    }

    /// Get the provider for rule extraction.
    pub fn extraction(&self) -> &dyn Provider {
        self.extraction.as_ref()
    }

    /// Get the provider for rule classification.
    pub fn classification(&self) -> &dyn Provider {
        self.classification.as_ref()
    }

    /// Get the provider for ambiguity resolution.
    pub fn ambiguity(&self) -> &dyn Provider {
        self.ambiguity.as_ref()
    }
}
