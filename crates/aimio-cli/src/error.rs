//! 稳定错误码与退出码映射（设计 02 §5）。

use serde_json::{Value, json};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
    InvalidArgument,
    InvalidInput,
    InputTooLarge,
    LimitExceeded,
    Unsupported,
    NotFound,
    PermissionDenied,
    IoError,
    Internal,
}

impl ErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidArgument => "INVALID_ARGUMENT",
            Self::InvalidInput => "INVALID_INPUT",
            Self::InputTooLarge => "INPUT_TOO_LARGE",
            Self::LimitExceeded => "LIMIT_EXCEEDED",
            Self::Unsupported => "UNSUPPORTED",
            Self::NotFound => "NOT_FOUND",
            Self::PermissionDenied => "PERMISSION_DENIED",
            Self::IoError => "IO_ERROR",
            Self::Internal => "INTERNAL",
        }
    }

    pub fn exit_code(self) -> i32 {
        match self {
            Self::InvalidArgument | Self::InvalidInput => 2,
            Self::InputTooLarge | Self::LimitExceeded | Self::Unsupported => 3,
            Self::NotFound | Self::PermissionDenied | Self::IoError => 4,
            Self::Internal => 1,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CliError {
    pub code: ErrorCode,
    pub message: String,
    pub details: Value,
}

impl CliError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            details: json!({}),
        }
    }

    pub fn with_details(mut self, details: Value) -> Self {
        self.details = details;
        self
    }

    pub fn invalid_argument(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::InvalidArgument, message)
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Internal, message)
    }
}

/// 把 `std::io::Error` 映射为稳定错误码（找不到/无权限与一般 IO 分开）。
pub fn io_error(context: &str, error: &std::io::Error) -> CliError {
    let code = match error.kind() {
        std::io::ErrorKind::NotFound => ErrorCode::NotFound,
        std::io::ErrorKind::PermissionDenied => ErrorCode::PermissionDenied,
        _ => ErrorCode::IoError,
    };
    CliError::new(code, format!("{context}: {error}"))
        .with_details(json!({ "kind": format!("{:?}", error.kind()) }))
}
