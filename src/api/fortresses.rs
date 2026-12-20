use serde_json::json;

use crate::error::HtbError;

use super::HtbClient;

pub struct FortressApi<'a>(pub(crate) &'a HtbClient);

impl FortressApi<'_> {
    pub async fn list(&self) -> Result<serde_json::Value, HtbError> {
        self.0.get("/api/v4/fortresses").await
    }

    pub async fn info(&self, id: u64) -> Result<serde_json::Value, HtbError> {
        self.0.get(&format!("/api/v4/fortress/{id}")).await
    }

    pub async fn submit_flag(&self, id: u64, flag: &str) -> Result<serde_json::Value, HtbError> {
        self.0
            .post(
                &format!("/api/v4/fortress/{id}/flag"),
                &json!({"flag": flag}),
            )
            .await
    }

    pub async fn reset(&self, id: u64) -> Result<serde_json::Value, HtbError> {
        self.0
            .post(&format!("/api/v4/fortress/{id}/reset"), &json!({}))
            .await
    }
}
