use serde::Serialize;
use worker::{Response, Result as WorkerResult};

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{0}")]
    BadRequest(String),

    #[error("{0}")]
    Unauthorized(String),

    #[error("{0}")]
    Forbidden(String),

    #[error("{0}")]
    EmailNotVerified(String),

    #[error("{0}")]
    NotFound(String),

    #[error("{0}")]
    Conflict(String),

    #[error("Order prices changed. Review the updated total before placing the order.")]
    CheckoutPriceChanged,

    #[error("{0}")]
    TooManyRequests(String),

    #[error("database error: {message}")]
    Database {
        code: Option<String>,
        constraint: Option<String>,
        message: String,
    },

    #[error("cache error: {0}")]
    Redis(String),

    #[error("internal server error: {0}")]
    Internal(String),
}

impl From<tokio_postgres::Error> for AppError {
    fn from(err: tokio_postgres::Error) -> Self {
        if let Some(db_err) = err.as_db_error() {
            return Self::Database {
                code: Some(db_err.code().code().to_string()),
                constraint: db_err.constraint().map(ToString::to_string),
                message: db_err.message().to_string(),
            };
        }
        Self::Database {
            code: None,
            constraint: None,
            message: err.to_string(),
        }
    }
}

impl From<worker::Error> for AppError {
    fn from(err: worker::Error) -> Self {
        Self::Internal(err.to_string())
    }
}

#[derive(Serialize)]
struct ErrorEnvelope<'a> {
    error: ErrorBody<'a>,
}

#[derive(Serialize)]
struct ErrorBody<'a> {
    code: &'a str,
    message: String,
}

impl AppError {
    pub fn db_code(&self) -> Option<&str> {
        match self {
            Self::Database { code, .. } => code.as_deref(),
            _ => None,
        }
    }

    pub fn db_constraint(&self) -> Option<&str> {
        match self {
            Self::Database { constraint, .. } => constraint.as_deref(),
            _ => None,
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Self::BadRequest(_) => "BAD_REQUEST",
            Self::Unauthorized(_) => "UNAUTHORIZED",
            Self::Forbidden(_) => "FORBIDDEN",
            Self::EmailNotVerified(_) => "EMAIL_NOT_VERIFIED",
            Self::NotFound(_) => "NOT_FOUND",
            Self::Conflict(_) => "CONFLICT",
            Self::CheckoutPriceChanged => "CHECKOUT_PRICE_CHANGED",
            Self::TooManyRequests(_) => "RATE_LIMITED",
            Self::Database { .. } | Self::Redis(_) | Self::Internal(_) => "INTERNAL_ERROR",
        }
    }

    pub fn status_code(&self) -> u16 {
        match self {
            Self::BadRequest(_) => 400,
            Self::Unauthorized(_) => 401,
            Self::Forbidden(_) | Self::EmailNotVerified(_) => 403,
            Self::NotFound(_) => 404,
            Self::Conflict(_) | Self::CheckoutPriceChanged => 409,
            Self::TooManyRequests(_) => 429,
            Self::Database { .. } | Self::Redis(_) | Self::Internal(_) => 500,
        }
    }

    pub fn into_worker_response(&self) -> WorkerResult<Response> {
        let message = match self {
            Self::Database { code, message, .. } => {
                worker::console_error!(
                    "{}",
                    serde_json::json!({
                        "event": "database_error",
                        "code": code,
                        "message": message
                    })
                );
                "An unexpected database error occurred".to_string()
            }
            Self::Redis(detail) => {
                worker::console_error!(
                    "{}",
                    serde_json::json!({ "event": "redis_error", "message": detail })
                );
                "An unexpected session store error occurred".to_string()
            }
            Self::Internal(detail) => {
                worker::console_error!(
                    "{}",
                    serde_json::json!({ "event": "internal_error", "message": detail })
                );
                "An unexpected internal error occurred".to_string()
            }
            other => other.to_string(),
        };

        let body = ErrorEnvelope {
            error: ErrorBody {
                code: self.code(),
                message,
            },
        };
        Ok(Response::from_json(&body)?.with_status(self.status_code()))
    }
}

pub type AppResult<T> = Result<T, AppError>;
