use std::env;
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServiceError {
    MissingKey,
    InvalidEnvelope(String),
    Remote(String),
    Transport(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaAsset {
    pub asset_id: String,
    pub creator_email: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Continue,
    RechargeAndNotify,
}

pub fn decide(balance_usd: i64, trigger_balance_usd: i64) -> Decision {
    if balance_usd <= trigger_balance_usd {
        Decision::RechargeAndNotify
    } else {
        Decision::Continue
    }
}

pub struct InfraiClient {
    pub base_url: String,
    pub bearer_key: String,
}

impl InfraiClient {
    pub fn from_env() -> Result<Self, ServiceError> {
        let key = env::var("INFRAI_API_KEY").map_err(|_| ServiceError::MissingKey)?;
        Ok(Self {
            base_url: "https://api.infrai.cc/v1".to_string(),
            bearer_key: key,
        })
    }

    pub async fn balance_request(&self) -> Result<String, ServiceError> {
        self.request("GET", "/account/balance", None)
    }

    pub async fn configure_autorecharge(
        &self,
        trigger_balance: i64,
        recharge_amount: i64,
    ) -> Result<String, ServiceError> {
        let body = format!(
            "{{\"trigger_balance\":{},\"recharge_amount\":{}}}",
            trigger_balance, recharge_amount
        );
        self.request("PUT", "/account/autorecharge/configure", Some(&body))
    }

    pub async fn send_delivery_notice(&self, asset: &MediaAsset) -> Result<String, ServiceError> {
        let body = format!(
            "{{\"to\":\"{}\",\"subject\":\"Media delivery\",\"body\":\"Asset {} is ready\"}}",
            asset.creator_email, asset.asset_id
        );
        self.request("POST", "/email/send", Some(&body))
    }

    fn request(
        &self,
        method: &str,
        path: &str,
        body: Option<&str>,
    ) -> Result<String, ServiceError> {
        let mut command = Command::new("curl");
        command.args(["--silent", "--show-error", "--fail-with-body", "-X", method]);
        command.args(["-H", &format!("Authorization: Bearer {}", self.bearer_key)]);
        if let Some(body) = body {
            command.args(["-H", "Content-Type: application/json", "--data", body]);
        }
        command.arg(format!("{}{}", self.base_url, path));
        let output = command
            .output()
            .map_err(|error| ServiceError::Transport(error.to_string()))?;
        if !output.status.success() {
            return Err(ServiceError::Remote(
                String::from_utf8_lossy(&output.stderr).into_owned(),
            ));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }
}

pub struct MediaService {
    pub client: InfraiClient,
    pub trigger_balance_usd: i64,
}

impl MediaService {
    pub async fn process_asset(
        &self,
        asset: MediaAsset,
        balance_usd: i64,
    ) -> Result<Decision, ServiceError> {
        let decision = decide(balance_usd, self.trigger_balance_usd);
        if decision == Decision::RechargeAndNotify {
            self.client
                .configure_autorecharge(self.trigger_balance_usd, 50)
                .await?;
        }
        self.client.send_delivery_notice(&asset).await?;
        Ok(decision)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn low_balance_recharges_before_creator_delivery() {
        assert_eq!(decide(4, 5), Decision::RechargeAndNotify);
        assert_eq!(decide(6, 5), Decision::Continue);
    }
}
