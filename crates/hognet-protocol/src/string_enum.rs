use serde::{Deserialize, Deserializer, Serializer};

pub(crate) trait StringEnum: Sized {
    fn as_str(&self) -> &str;
    fn from_string(value: String) -> Self;
}

pub(crate) fn serialize<T, S>(value: &T, serializer: S) -> Result<S::Ok, S::Error>
where
    T: StringEnum,
    S: Serializer,
{
    serializer.serialize_str(value.as_str())
}

pub(crate) fn deserialize<'de, T, D>(deserializer: D) -> Result<T, D::Error>
where
    T: StringEnum,
    D: Deserializer<'de>,
{
    let value = String::deserialize(deserializer)?;

    Ok(T::from_string(value))
}
