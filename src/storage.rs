pub struct Storage;

impl Storage {
    #[allow(clippy::should_implement_trait)]
    pub fn default() -> Result<Self, String> {
        Ok(Self)
    }
}
