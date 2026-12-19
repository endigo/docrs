use serde_json::{Value, json};

#[derive(Debug)]
pub struct Failure(pub Value);

impl Failure {
    pub fn new(reason: &str, message: impl Into<String>) -> Failure {
        Failure(json!({"reason": reason, "message": message.into()}))
    }

    #[cfg(test)]
    pub fn reason(&self) -> &str {
        self.0["reason"].as_str().unwrap_or_default()
    }

    pub fn add_note(&mut self, note: &str) {
        self.0["message"] = json!(format!("{}; {note}", self.message()));
    }

    pub fn message(&self) -> &str {
        self.0["message"].as_str().unwrap_or_default()
    }
}

impl From<docrs::Error> for Failure {
    fn from(error: docrs::Error) -> Failure {
        Failure(error.to_json()["error"].take())
    }
}

pub type Outcome<T> = Result<T, Failure>;
