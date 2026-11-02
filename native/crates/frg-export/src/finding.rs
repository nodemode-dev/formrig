use serde::Serialize;
use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
    Info,
}

#[derive(Debug, Clone, Serialize)]
pub struct Finding {
    pub id: &'static str,
    pub severity: Severity,
    pub message: String,
    pub fix: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<usize>,
    pub auto: bool,
}

impl Finding {
    pub fn new(id: &'static str, severity: Severity, message: impl Into<String>, fix: impl Into<String>) -> Self {
        Finding { id, severity, message: message.into(), fix: fix.into(), count: None, auto: false }
    }

    pub fn error(id: &'static str, message: impl Into<String>, fix: impl Into<String>) -> Self {
        Self::new(id, Severity::Error, message, fix)
    }

    pub fn warning(id: &'static str, message: impl Into<String>, fix: impl Into<String>) -> Self {
        Self::new(id, Severity::Warning, message, fix)
    }

    pub fn info(id: &'static str, message: impl Into<String>) -> Self {
        Self::new(id, Severity::Info, message, "")
    }

    pub fn counted(mut self, count: usize) -> Self {
        self.count = Some(count);
        self
    }

    pub fn automatic(mut self) -> Self {
        self.auto = true;
        self
    }
}

pub fn summary(findings: &[Finding]) -> Value {
    let count = |s: Severity| findings.iter().filter(|f| f.severity == s).count();
    json!({"error": count(Severity::Error), "warning": count(Severity::Warning), "info": count(Severity::Info)})
}

pub fn has_errors(findings: &[Finding]) -> bool {
    findings.iter().any(|f| f.severity == Severity::Error)
}
