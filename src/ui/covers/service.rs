//! The requests to OpenAI over HTTPS (COV-03). What they say is in
//! [`stesura_core::cover_painting`]; the key goes only into their header.

use gtk::glib;
use soup::prelude::*;
use stesura_core::cover_painting::{Job, PaintingError};

/// Seconds without an answer after which a request is given up. A picture can take
/// two minutes, and nothing arrives before it is done.
const TIMEOUT: u32 = 300;

/// A service that speaks as OpenAI does.
#[derive(Clone)]
pub(in crate::ui) struct Service {
    session: soup::Session,
    address: String,
}

impl Service {
    pub(super) fn open_ai() -> Self {
        Self::at("https://api.openai.com/v1")
    }

    /// The service at `address`; a scenario has one of its own on this computer.
    pub(in crate::ui) fn at(address: &str) -> Self {
        Self {
            session: soup::Session::builder().timeout(TIMEOUT).build(),
            address: address.to_owned(),
        }
    }

    /// The picture painted from `story`: first a brief, then the picture.
    pub(super) async fn paint(&self, key: &str, story: &str) -> Result<Vec<u8>, PaintingError> {
        let brief = self.ask(key, Job::Brief, story).await?;
        let picture = self.ask(key, Job::Picture, &brief).await?;
        Ok(glib::base64_decode(&picture))
    }

    /// Asks each model of `job` in turn; only one that is gone makes room for the next.
    /// When all are, the newest that the service names is asked.
    async fn ask(&self, key: &str, job: Job, input: &str) -> Result<String, PaintingError> {
        for model in job.models() {
            match self.ask_model(key, job, model, input).await {
                Err(PaintingError::Model) => {}
                answer => return answer,
            }
        }
        let list = self.send(key, "GET", "/models", None).await?;
        let newest = job.newest(&list).ok_or(PaintingError::Model)?;
        self.ask_model(key, job, &newest, input).await
    }

    async fn ask_model(
        &self,
        key: &str,
        job: Job,
        model: &str,
        input: &str,
    ) -> Result<String, PaintingError> {
        let body = job.request(model, input);
        let answer = self.send(key, "POST", job.path(), Some(body)).await?;
        job.answer(&answer)
    }

    async fn send(
        &self,
        key: &str,
        method: &str,
        path: &str,
        body: Option<String>,
    ) -> Result<glib::Bytes, PaintingError> {
        let address = format!("{}{path}", self.address);
        let message = soup::Message::new(method, &address).map_err(|_| PaintingError::Offline)?;
        // Another address must not get the key or the text.
        message.add_flags(soup::MessageFlags::NO_REDIRECT);
        let headers = message.request_headers().ok_or(PaintingError::Offline)?;
        headers.append("Authorization", &format!("Bearer {key}"));
        if let Some(body) = body {
            let body = glib::Bytes::from_owned(body.into_bytes());
            message.set_request_body_from_bytes(Some("application/json"), Some(&body));
        }
        let answer = self
            .session
            .send_and_read_future(&message, glib::Priority::DEFAULT);
        let answer = answer.await.map_err(|_| PaintingError::Offline)?;
        match message.status_code() {
            200..=299 => Ok(answer),
            status => Err(PaintingError::of(status, &answer)),
        }
    }
}
