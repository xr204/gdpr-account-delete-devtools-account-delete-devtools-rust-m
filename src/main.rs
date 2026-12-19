use std::env;
use std::error::Error;
use std::fmt;

const BASE_URL: &str = "https://api.infrai.cc/v1";
// The copied client shape is: base_url = "https://api.infrai.cc/v1".

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeletionError {
    MissingApiKey,
    MissingUserId,
    Envelope {
        code: String,
        message: String,
        status: u16,
    },
    Transport(String),
}

impl fmt::Display for DeletionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingApiKey => write!(f, "INFRAI_API_KEY is required"),
            Self::MissingUserId => write!(f, "user_id is required"),
            Self::Envelope {
                code,
                message,
                status,
            } => write!(f, "{code}: {message} ({status})"),
            Self::Transport(message) => write!(f, "transport: {message}"),
        }
    }
}

impl Error for DeletionError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeletionPlan {
    pub user_id: String,
    pub revoke_sessions: bool,
    pub revoke_credential: bool,
    pub local_delete_after_remote_revoke: bool,
}

pub fn plan_account_deletion(user_id: &str) -> Result<DeletionPlan, DeletionError> {
    if user_id.trim().is_empty() {
        return Err(DeletionError::MissingUserId);
    }
    Ok(DeletionPlan {
        user_id: user_id.to_owned(),
        revoke_sessions: true,
        revoke_credential: true,
        local_delete_after_remote_revoke: true,
    })
}

struct InfraiClient {
    api_key: String,
    base_url: &'static str,
}

#[derive(serde::Deserialize)]
struct Envelope<T> {
    ok: bool,
    data: Option<T>,
    error: Option<ApiError>,
}

#[derive(serde::Deserialize)]
struct ApiError {
    code: String,
    message: String,
}

#[derive(serde::Deserialize)]
struct SessionList {
    items: Vec<Session>,
}

#[derive(serde::Deserialize)]
struct Session {
    #[serde(alias = "id")]
    session_id: String,
}

impl InfraiClient {
    fn from_env() -> Result<Self, DeletionError> {
        let api_key = env::var("INFRAI_API_KEY").map_err(|_| DeletionError::MissingApiKey)?;
        Ok(Self {
            api_key,
            base_url: BASE_URL,
        })
    }

    async fn revoke_sessions(&self, user_id: &str) -> Result<usize, DeletionError> {
        let client = reqwest::blocking::Client::new();
        let list = self.request(&client, reqwest::Method::GET, &format!("auth/session/list_for_user/{user_id}"), None)
            .and_then(|body| self.decode::<SessionList>(&body))?;
        let mut revoked = 0;
        for session in list.items {
            self.request(&client, reqwest::Method::POST, &format!("auth/session/revoke/{}", session.session_id), None)
                .and_then(|body| self.decode::<serde_json::Value>(&body))?;
            revoked += 1;
        }
        Ok(revoked)
    }

    async fn revoke_account_key(&self, key_id: &str) -> Result<(), DeletionError> {
        let client = reqwest::blocking::Client::new();
        let body = self.request(&client, reqwest::Method::DELETE, &format!("account/keys/revoke/{key_id}"), None)?;
        self.decode::<serde_json::Value>(&body)?;
        Ok(())
    }

    fn request(&self, client: &reqwest::blocking::Client, method: reqwest::Method, path: &str, body: Option<serde_json::Value>) -> Result<String, DeletionError> {
        let mut request = client.request(method, format!("{}/{path}", self.base_url))
            .bearer_auth(&self.api_key)
            .header(reqwest::header::ACCEPT, "application/json");
        if let Some(body) = body { request = request.json(&body); }
        let response = request.send().map_err(|error| DeletionError::Transport(error.to_string()))?;
        let status = response.status().as_u16();
        let text = response.text().map_err(|error| DeletionError::Transport(error.to_string()))?;
        if !(200..300).contains(&status) { return Err(DeletionError::Envelope { code: "http_error".into(), message: text, status }); }
        Ok(text)
    }

    fn decode<T: serde::de::DeserializeOwned>(&self, body: &str) -> Result<T, DeletionError> {
        let envelope: Envelope<T> = serde_json::from_str(body).map_err(|error| DeletionError::Transport(error.to_string()))?;
        if envelope.ok { envelope.data.ok_or_else(|| DeletionError::Transport("successful response has no data".into())) }
        else { let error = envelope.error.unwrap_or(ApiError { code: "unknown_error".into(), message: "request failed".into() }); Err(DeletionError::Envelope { code: error.code, message: error.message, status: 400 }) }
    }
}

pub async fn delete_account(user_id: &str, key_id: &str) -> Result<DeletionPlan, DeletionError> {
    let plan = plan_account_deletion(user_id)?;
    let client = InfraiClient::from_env()?;
    client.revoke_sessions(user_id).await?;
    client.revoke_account_key(key_id).await?;
    Ok(plan)
}

fn block_on<F: std::future::Future>(future: F) -> F::Output {
    use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
    fn clone(_: *const ()) -> RawWaker {
        raw_waker()
    }
    fn no_op(_: *const ()) {}
    fn raw_waker() -> RawWaker {
        RawWaker::new(
            std::ptr::null(),
            &RawWakerVTable::new(clone, no_op, no_op, no_op),
        )
    }
    let waker = unsafe { Waker::from_raw(raw_waker()) };
    let mut context = Context::from_waker(&waker);
    let mut future = Box::pin(future);
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(value) => return value,
            Poll::Pending => std::thread::yield_now(),
        }
    }
}

fn main() {
    let user_id = env::args().nth(1).unwrap_or_else(|| "user_demo".to_owned());
    let key_id = env::args()
        .nth(2)
        .unwrap_or_else(|| "temporary-key-id".to_owned());
    match block_on(delete_account(&user_id, &key_id)) {
        Ok(plan) => println!(
            "remote sessions and credential revoked; local delete is next for {}",
            plan.user_id
        ),
        Err(error) => eprintln!("deletion request rejected: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deletion_plan_requires_a_user_and_revokes_both_remote_surfaces() {
        let plan = plan_account_deletion("acct_42").expect("valid account");
        assert_eq!(plan.user_id, "acct_42");
        assert!(plan.revoke_sessions);
        assert!(plan.revoke_credential);
        assert!(plan.local_delete_after_remote_revoke);
        assert_eq!(
            plan_account_deletion(" "),
            Err(DeletionError::MissingUserId)
        );
    }
}
