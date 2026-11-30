//! Error mapping to `application/problem+json`. Internal details never leave the server.

use backend::ServiceError;
use hyper::StatusCode;
use shared::errors::{code, FieldError, Problem};

use crate::http::Resp;

const TYPE_BASE: &str = "https://errors.ibadah.example";

pub fn problem(status: StatusCode, code: &str, title: &str, request_id: &str, errors: Vec<FieldError>) -> Resp {
    let body = Problem {
        kind: format!("{TYPE_BASE}/{code}"),
        title: title.to_string(),
        status: status.as_u16(),
        code: code.to_string(),
        request_id: request_id.to_string(),
        errors,
    };
    let mut r = Resp::json(status, &body);
    r.set("content-type", "application/problem+json");
    r
}

pub fn from_service(e: &ServiceError, request_id: &str) -> Resp {
    match e {
        ServiceError::Validation(errors) => {
            problem(StatusCode::UNPROCESSABLE_ENTITY, code::VALIDATION_FAILED, "Some fields need attention", request_id, errors.clone())
        }
        ServiceError::NotFound => problem(StatusCode::NOT_FOUND, code::NOT_FOUND, "That item was not found.", request_id, vec![]),
        ServiceError::Forbidden => problem(StatusCode::FORBIDDEN, code::FORBIDDEN, "You are not allowed to do that.", request_id, vec![]),
        ServiceError::Unauthenticated => problem(StatusCode::UNAUTHORIZED, code::NOT_AUTHENTICATED, "Please sign in.", request_id, vec![]),
        ServiceError::BadCredentials => problem(StatusCode::UNAUTHORIZED, code::BAD_CREDENTIALS, "Incorrect username or password.", request_id, vec![]),
        ServiceError::MfaRequired => problem(StatusCode::UNAUTHORIZED, code::MFA_REQUIRED, "A second step is needed.", request_id, vec![]),
        ServiceError::Conflict { code, message } => problem(StatusCode::CONFLICT, code, message, request_id, vec![]),
        ServiceError::StaleVersion { current } => {
            problem(StatusCode::PRECONDITION_FAILED, code::STALE_VERSION, "Someone else changed this item. Reload it and try again.", request_id, vec![])
                .with("etag", &format!("\"{current}\""))
        }
        ServiceError::PreconditionRequired => {
            problem(StatusCode::PRECONDITION_REQUIRED, code::PRECONDITION_REQUIRED, "Send the version you are changing in If-Match.", request_id, vec![])
        }
        ServiceError::RateLimited => {
            problem(StatusCode::TOO_MANY_REQUESTS, code::RATE_LIMITED, "Too many attempts. Wait a while and try again.", request_id, vec![])
                .with("retry-after", "900")
        }
        ServiceError::TooLarge => problem(StatusCode::PAYLOAD_TOO_LARGE, code::TOO_LARGE, "That is too large.", request_id, vec![]),
        ServiceError::Unavailable(_) => {
            problem(StatusCode::SERVICE_UNAVAILABLE, code::UNAVAILABLE, "The service is busy. Try again in a moment.", request_id, vec![])
                .with("retry-after", "5")
        }
        ServiceError::Internal(detail) => {
            tracing::error!(request_id, "internal error: {detail}");
            problem(StatusCode::INTERNAL_SERVER_ERROR, code::INTERNAL, "Something went wrong on the server.", request_id, vec![])
        }
    }
}

pub fn bad_request(request_id: &str, message: &str) -> Resp {
    problem(StatusCode::BAD_REQUEST, code::BAD_REQUEST, message, request_id, vec![])
}

pub fn csrf_failed(request_id: &str) -> Resp {
    problem(StatusCode::FORBIDDEN, code::CSRF_FAILED, "The request could not be verified. Reload the page and try again.", request_id, vec![])
}

pub fn not_authenticated(request_id: &str) -> Resp {
    problem(StatusCode::UNAUTHORIZED, code::NOT_AUTHENTICATED, "Please sign in.", request_id, vec![])
}

pub fn not_found(request_id: &str) -> Resp {
    problem(StatusCode::NOT_FOUND, code::NOT_FOUND, "That page or item was not found.", request_id, vec![])
}

pub fn method_not_allowed(request_id: &str) -> Resp {
    problem(StatusCode::METHOD_NOT_ALLOWED, code::BAD_REQUEST, "That method is not allowed here.", request_id, vec![])
}

pub fn too_large(request_id: &str) -> Resp {
    problem(StatusCode::PAYLOAD_TOO_LARGE, code::TOO_LARGE, "That is too large.", request_id, vec![])
}

pub fn rate_limited(request_id: &str, retry_after: u64) -> Resp {
    problem(StatusCode::TOO_MANY_REQUESTS, code::RATE_LIMITED, "Too many requests. Slow down and try again.", request_id, vec![])
        .with("retry-after", &retry_after.to_string())
}

pub fn timed_out(request_id: &str) -> Resp {
    problem(StatusCode::SERVICE_UNAVAILABLE, code::UNAVAILABLE, "The request took too long. Try again.", request_id, vec![]).with("retry-after", "5")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(r: &Resp) -> Problem {
        serde_json::from_slice(&r.body).unwrap()
    }

    #[test]
    fn every_error_kind_maps_to_the_documented_status() {
        let cases: Vec<(ServiceError, u16, &str)> = vec![
            (ServiceError::validation("f", "m"), 422, "validation_failed"),
            (ServiceError::NotFound, 404, "not_found"),
            (ServiceError::Forbidden, 403, "forbidden"),
            (ServiceError::Unauthenticated, 401, "not_authenticated"),
            (ServiceError::BadCredentials, 401, "bad_credentials"),
            (ServiceError::duplicate("d"), 409, "duplicate"),
            (ServiceError::conflict("c"), 409, "conflict"),
            (ServiceError::StaleVersion { current: 4 }, 412, "stale_version"),
            (ServiceError::PreconditionRequired, 428, "precondition_required"),
            (ServiceError::RateLimited, 429, "rate_limited"),
            (ServiceError::TooLarge, 413, "too_large"),
            (ServiceError::Unavailable("x".into()), 503, "unavailable"),
            (ServiceError::Internal("secret detail".into()), 500, "internal"),
        ];
        for (e, status, code) in cases {
            let r = from_service(&e, "req-1");
            let b = body(&r);
            assert_eq!((r.status.as_u16(), b.code.as_str(), b.request_id.as_str()), (status, code, "req-1"));
            assert!(r.headers.iter().any(|(n, v)| n == "content-type" && v == "application/problem+json"));
            assert!(!String::from_utf8_lossy(&r.body).contains("secret detail"), "internal details never leak");
        }
        let stale = from_service(&ServiceError::StaleVersion { current: 4 }, "r");
        assert!(stale.headers.iter().any(|(n, v)| n == "etag" && v == "\"4\""));
    }
}
