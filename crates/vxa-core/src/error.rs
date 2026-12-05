//! Single error type for the whole library, mapped to CLI exit codes:
//! 1 = usage, 2 = failed, 3 = cancelled.

/// Library-wide error. The variant decides the process exit code.
#[derive(Debug, thiserror::Error)]
pub enum VxaError {
    /// Bad user input: unknown keys, values, names, modes. Exit code 1.
    #[error("{0}")]
    Usage(String),
    /// Anything that went wrong while doing a valid request. Exit code 2.
    #[error("{0}")]
    Failed(String),
    /// The user (or a cancelled MDL job) stopped the action. Exit code 3.
    #[error("cancelled")]
    Cancelled,
}

impl VxaError {
    pub fn usage(message: impl Into<String>) -> Self {
        VxaError::Usage(message.into())
    }

    pub fn failed(message: impl Into<String>) -> Self {
        VxaError::Failed(message.into())
    }

    /// Exit code matching the voxprint-common `cli_protocol` (0/1/2/3).
    pub fn code(&self) -> i32 {
        match self {
            VxaError::Usage(_) => 1,
            VxaError::Failed(_) => 2,
            VxaError::Cancelled => 3,
        }
    }
}

impl From<std::io::Error> for VxaError {
    fn from(e: std::io::Error) -> Self {
        VxaError::Failed(e.to_string())
    }
}

impl From<serde_json::Error> for VxaError {
    fn from(e: serde_json::Error) -> Self {
        VxaError::Failed(format!("invalid JSON: {e}"))
    }
}

/// Library-wide result alias.
pub type Result<T> = std::result::Result<T, VxaError>;
