mod attributes;
mod credential;
mod presentation;
mod template;

use crate::errors::Error;
use credential::{Credential, IssueCredentialRequest, IssueCredentialResponse};
use presentation::{CreatePresentationRequest, CreatePresentationResponse, Presentation};
use reqwest::Client;
use template::{CreateTemplateRequest, CreateTemplateResponse, Template};

#[derive(Debug)]
// Configuration for vc-api
pub struct VcApiConfig {
    /// Url for vc-api
    vc_api_rest_url: String,
    /// Whether we leverage on existing template for credential issuance
    /// or new one should be created
    template_id: Option<String>,
}

impl VcApiConfig {
    /// Create a new instance of VcApiConfig with default vc-api rest url and no template
    pub fn with_default() -> Self {
        Self {
            vc_api_rest_url: "https://dev.dfoundation.io/vc-api/".to_string(),
            template_id: None,
        }
    }

    /// Create  a new instance of VcApiConfig config with given vc-api rest url and template
    pub fn new(vc_api_rest_url: String, template_id: Option<String>) -> Self {
        Self {
            vc_api_rest_url,
            template_id,
        }
    }

    /// Get template id if it exists
    pub fn get_template_id(&self) -> Option<&str> {
        if let Some(template_id) = &self.template_id {
            Some(template_id)
        } else {
            None
        }
    }

    /// Get vc-api rest url
    pub fn get_vc_api_rest_url(&self) -> &str {
        &self.vc_api_rest_url
    }
}

/// VcApi struct for interacting with vc-api
pub struct VcApi {
    // A client for making HTTP requests
    vc_api_client: Client,
    // Configuration for vc-api
    vc_api_config: VcApiConfig,
}

impl VcApi {
    /// Create a new instance of VcApi
    pub fn new(vc_api_config: VcApiConfig) -> Self {
        let vc_api_client = Client::new();
        Self {
            vc_api_client,
            vc_api_config,
        }
    }

    /// Function to create template via API
    pub async fn create_template<'a>(
        &self,
        request: CreateTemplateRequest<'a>,
    ) -> Result<Template, Error> {
        // We have to ensure that template_id is not set in the config before creating a new one
        self.ensure_without_template_id()?;

        // Send the request to the API
        let response = self
            .vc_api_client
            .post(format!(
                "{}/v1/template/create",
                self.vc_api_config.get_vc_api_rest_url()
            ))
            .json(&request)
            .header("Content-Type", "application/json")
            .send()
            .await
            .map_err(|e| Error::ApiError(format!("Failed to send request: {}", e)))?;

        if !response.status().is_success() {
            return Err(Error::ApiError(format!(
                "API returned error status: {}",
                response.status()
            )));
        }

        // Parse the response into a CreateTemplateResponse
        let template_response: CreateTemplateResponse = response
            .json()
            .await
            .map_err(|e| Error::ApiError(format!("Failed to parse response: {}", e)))?;

        Ok(template_response.template())
    }

    /// Function to issue credential via API
    pub async fn issue_credential(
        &self,
        request: &IssueCredentialRequest,
    ) -> Result<Credential, Error> {
        let response = self
            .vc_api_client
            .post(format!(
                "{}/v1/credential/issue",
                self.vc_api_config.get_vc_api_rest_url()
            ))
            .json(&request)
            .send()
            .await
            .map_err(|e| Error::ApiError(format!("Failed to send request: {}", e)))?;

        if !response.status().is_success() {
            return Err(Error::ApiError(format!(
                "API returned error status: {}",
                response.status()
            )));
        }

        let credential_response: IssueCredentialResponse = response
            .json()
            .await
            .map_err(|e| Error::ApiError(format!("Failed to parse response: {}", e)))?;

        Ok(credential_response.into_inner())
    }

    /// Creates a new presentation via the API
    pub async fn create_presentation(
        &self,
        request: &CreatePresentationRequest,
    ) -> Result<Presentation, Error> {
        let response = self
            .vc_api_client
            .post(format!(
                "{}/v1/presentation/create",
                self.vc_api_config.get_vc_api_rest_url()
            ))
            .json(&request)
            .send()
            .await
            .map_err(|e| Error::ApiError(format!("Failed to send request: {}", e)))?;

        if !response.status().is_success() {
            return Err(Error::ApiError(format!(
                "API returned error status: {}",
                response.status()
            )));
        }

        let presentation_response: CreatePresentationResponse = response
            .json()
            .await
            .map_err(|e| Error::ApiError(format!("Failed to parse response: {}", e)))?;

        Ok(presentation_response.into_inner())
    }

    /// ----------------- Validations -----------------

    /// Ensure that the template id is not provided
    fn ensure_without_template_id(&self) -> Result<(), Error> {
        if let Some(template_id) = &self.vc_api_config.template_id {
            return Err(Error::TemplateIdAlreadySet(template_id.clone()));
        }
        Ok(())
    }
}
