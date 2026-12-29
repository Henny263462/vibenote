use ulid::Ulid;

pub fn fresh() -> String {
    Ulid::new().to_string()
}
