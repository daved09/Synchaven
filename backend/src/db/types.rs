//! Storing [`Language`] and [`ViewMode`] as text: their lowercase names (`de`, `en` / `month`, `week`, …).
//! A value that is none of these is an error when reading, not a silent default.

use sqlx::{
    Decode, Encode, Sqlite, Type,
    encode::IsNull,
    error::BoxDynError,
    sqlite::{SqliteArgumentValue, SqliteTypeInfo, SqliteValueRef},
};

use crate::{i18n::Language, models::ViewMode};

impl ViewMode {
    fn name(self) -> &'static str {
        match self {
            Self::Month => "month",
            Self::Week => "week",
            Self::Day => "day",
            Self::List => "list",
        }
    }
}

macro_rules! text_type {
    ($ty:ty, $name:expr, $parse:expr) => {
        impl Type<Sqlite> for $ty {
            fn type_info() -> SqliteTypeInfo {
                <&str as Type<Sqlite>>::type_info()
            }

            fn compatible(ty: &SqliteTypeInfo) -> bool {
                <&str as Type<Sqlite>>::compatible(ty)
            }
        }

        impl<'q> Encode<'q, Sqlite> for $ty {
            fn encode_by_ref(&self, args: &mut Vec<SqliteArgumentValue<'q>>) -> Result<IsNull, BoxDynError> {
                let name: fn($ty) -> &'static str = $name;
                <&str as Encode<Sqlite>>::encode(name(*self), args)
            }
        }

        impl<'r> Decode<'r, Sqlite> for $ty {
            fn decode(value: SqliteValueRef<'r>) -> Result<Self, BoxDynError> {
                let text = <&str as Decode<Sqlite>>::decode(value)?;
                let parse: fn(&str) -> Option<$ty> = $parse;
                parse(text).ok_or_else(|| format!("invalid value {text:?} for {}", stringify!($ty)).into())
            }
        }
    };
}

text_type!(ViewMode, ViewMode::name, ViewMode::parse);
text_type!(Language, Language::code, |text| match text {
    "de" => Some(Language::De),
    "en" => Some(Language::En),
    _ => None,
});
