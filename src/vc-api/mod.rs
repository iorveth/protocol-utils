pub struct VcApi {
    /// Url for vc-api
    pub url: String,
    /// Template Id
    pub template_id: String,
}

impl VcApi {
    /// Create a new instance of VcApi
    pub fn new(url: String, template_id: String) -> Self {
        VcApi { url, template_id }
    }

    /// Get the vc file
    pub fn get_vc(&self, vc_id: &str) -> Result<String, Error> {
        let url = format!("{}/vc/{}", self.url, vc_id);
        let response = reqwest::get(&url)?;
        let vc = response.text()?;
        Ok(vc)
    }

    /// Get the vp file
}
