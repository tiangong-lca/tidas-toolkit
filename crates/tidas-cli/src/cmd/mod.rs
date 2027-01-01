pub mod convert;
pub mod export;
pub mod import;
pub mod release;
pub mod ruleset;
pub mod validate;
pub mod version;

use tidas_runtime::RuntimeError;

pub(crate) fn runtime_error_in_chain<'a>(
    error: &'a (dyn std::error::Error + 'static),
) -> Option<&'a RuntimeError> {
    let mut current = Some(error);
    while let Some(candidate) = current {
        if let Some(runtime) = candidate.downcast_ref::<RuntimeError>() {
            return Some(runtime);
        }
        current = candidate.source();
    }
    None
}
