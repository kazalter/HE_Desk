use serde::{Deserialize, Deserializer};

pub mod he_manager;
pub mod mangafinder;

/// Deserialize a field that may be missing OR explicitly `null` in JSON using `T::default()`.
pub fn de_null_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}
