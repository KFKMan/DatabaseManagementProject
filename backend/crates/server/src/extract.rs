//! ============================================================================
//! Request body extraction that never breaks the error contract
//! ----------------------------------------------------------------------------
//! `axum::Json` rejects a body with its own `text/plain` response — a missing
//! field, a wrong type or a body that is not JSON at all would bypass the
//! RFC 9457 layer the front-end relies on for inline form errors.
//!
//! [`JsonBody`] wraps that extractor and translates every rejection into an
//! [`ApiError`], so a malformed payload is answered exactly like a failed
//! validation rule:
//!
//! ```json
//! HTTP/1.1 422 Unprocessable Entity
//! Content-Type: application/problem+json
//! {"type":"…/problems/validation","status":422,"field":"currency",
//!  "detail":"The `currency` field is required", "instance":"/api/products"}
//! ```
//!
//! When serde names the offending field (`missing field \`x\``, `… for key
//! \`x\``) the problem carries it, so the Svelte form can highlight the exact
//! input instead of showing a generic banner.
//! ============================================================================

use axum::extract::rejection::JsonRejection;
use axum::extract::{FromRequest, Request};
use axum::Json;
use serde::de::DeserializeOwned;

use crate::error::ApiError;

/// `Json<T>` with RFC 9457 rejections.
pub struct JsonBody<T>(pub T);

impl<T, S> FromRequest<S> for JsonBody<T>
where
    T: DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        match Json::<T>::from_request(req, state).await {
            Ok(Json(value)) => Ok(JsonBody(value)),
            Err(rejection) => Err(translate(rejection)),
        }
    }
}

/// Map an axum JSON rejection onto the problem layer.
fn translate(rejection: JsonRejection) -> ApiError {
    match rejection {
        JsonRejection::JsonDataError(err) => {
            // serde's message: "… : missing field `currency` at line 1 column 103"
            let text = strip_location(&err.body_text());
            match named_field(&text) {
                Some(field) => ApiError::Validation {
                    message: format!("The `{field}` field is invalid or missing ({text})"),
                    field: Some(field),
                },
                None => ApiError::general(format!("Invalid request body: {text}")),
            }
        }
        JsonRejection::JsonSyntaxError(err) => ApiError::general(format!(
            "Malformed JSON body: {}",
            strip_location(&err.body_text())
        )),
        JsonRejection::MissingJsonContentType(_) => ApiError::UnsupportedMediaType(
            "Requests with a body must send Content-Type: application/json".into(),
        ),
        JsonRejection::BytesRejection(err) => {
            if err.status() == axum::http::StatusCode::PAYLOAD_TOO_LARGE {
                ApiError::PayloadTooLarge("The request body is too large".into())
            } else {
                ApiError::general("The request body could not be read")
            }
        }
        // `JsonRejection` is non-exhaustive: unknown future variants are still
        // reported as a problem document rather than a bare status code.
        other => ApiError::general(format!("Invalid request body: {}", other.body_text())),
    }
}

/// serde appends ` at line L column C`; that noise means nothing to an API
/// client, so it is trimmed before the message reaches the response.
fn strip_location(text: &str) -> String {
    let text = text.rsplit_once(" at line ").map_or(text, |(head, _)| head);
    text.trim().to_owned()
}

/// The field serde complained about, if it named one.
///
/// Handles both shapes serde produces:
/// * `missing field \`currency\``
/// * `invalid type: string "1", expected i64 for key \`price_minor\``
fn named_field(text: &str) -> Option<String> {
    for marker in ["missing field `", "for key `"] {
        if let Some(rest) = text.split_once(marker).map(|(_, rest)| rest) {
            if let Some(field) = rest.split_once('`').map(|(field, _)| field) {
                if !field.is_empty() && field.chars().all(|c| c.is_alphanumeric() || c == '_') {
                    return Some(field.to_owned());
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn location_suffix_is_trimmed() {
        assert_eq!(
            strip_location("missing field `currency` at line 1 column 103"),
            "missing field `currency`"
        );
        assert_eq!(strip_location("plain message"), "plain message");
    }

    #[test]
    fn missing_field_is_named() {
        assert_eq!(
            named_field("missing field `currency`").as_deref(),
            Some("currency")
        );
        assert_eq!(
            named_field("invalid type: integer `1`, expected a string for key `name`").as_deref(),
            Some("name")
        );
    }

    #[test]
    fn unnamed_errors_stay_general() {
        assert_eq!(named_field("missing field"), None);
        assert_eq!(named_field("trailing characters"), None);
        // A field name with SQL/HTML characters is not echoed as a field.
        assert_eq!(named_field("missing field `<script>`"), None);
    }
}
