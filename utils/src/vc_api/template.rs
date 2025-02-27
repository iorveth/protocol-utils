use super::attributes::AttributeType;
use serde::{Deserialize, Serialize};

/// Represents a template attribute configuration
#[derive(Serialize, Debug)]
pub struct AttributeConfig<'a> {
    name: &'a str,
    description: &'a str,
    #[serde(rename = "type")]
    attr_type: AttributeType,
    is_disclosed: bool,
}

impl<'a> AttributeConfig<'a> {
    pub fn new(
        name: &'a str,
        description: &'a str,
        attr_type: AttributeType,
        is_disclosed: bool,
    ) -> Self {
        AttributeConfig {
            name,
            description,
            attr_type,
            is_disclosed,
        }
    }
}

#[derive(Serialize, Debug)]
pub struct CreateTemplateRequest<'a> {
    tenant_id: String,
    name: String,
    description: String,
    issuer: String,
    #[serde(rename = "type")]
    template_type: String,
    attributes: Vec<AttributeConfig<'a>>,
}

impl<'a> CreateTemplateRequest<'a> {
    pub fn new(
        tenant_id: String,
        name: String,
        description: String,
        issuer: String,
        template_type: String,
        attributes: Vec<AttributeConfig<'a>>,
    ) -> Self {
        CreateTemplateRequest {
            tenant_id,
            name,
            description,
            issuer,
            template_type,
            attributes,
        }
    }
}

/// Response we get from the vc-api when we create a template
#[derive(Deserialize, Debug)]
pub struct CreateTemplateResponse {
    template: Template,
}

impl CreateTemplateResponse {
    pub fn template(self) -> Template {
        self.template
    }
}

/// Template we get from the vc-api after successful creation
#[derive(Deserialize, Debug)]
pub struct Template {
    id: String,
    issuer: String,
}

impl Template {
    /// Get template id
    pub fn get_id(&self) -> &str {
        &self.id
    }
    /// Get template issuer
    pub fn get_issuer(&self) -> &str {
        &self.issuer
    }
}
