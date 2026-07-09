use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("product not found: {sku}")]
    ProductNotFound { sku: String },

    #[error("customer not found: {id}")]
    CustomerNotFound { id: String },

    #[error("warehouse not found: {id}")]
    WarehouseNotFound { id: String },

    #[error("order not found: {id}")]
    OrderNotFound { id: String },

    #[error("insufficient stock: need {needed}, have {available} of '{sku}'")]
    InsufficientStock { sku: String, needed: u32, available: u32 },

    #[error("invalid status transition: {from} -> {to}")]
    InvalidStatusTransition { from: String, to: String },

    #[error("credit limit exceeded: limit ${limit:.2}, attempted ${attempted:.2}")]
    CreditLimitExceeded { limit: f64, attempted: f64 },

    #[error("duplicate SKU: {0}")]
    DuplicateSku(String),

    #[error("warehouse capacity exceeded")]
    CapacityExceeded,

    #[error("order is already cancelled")]
    AlreadyCancelled,

    #[error("cannot modify a fulfilled order")]
    OrderAlreadyFulfilled,

    #[error("promo code not found: '{0}'")]
    PromoCodeNotFound(String),

    #[error("promo code expired or exhausted: '{0}'")]
    PromoCodeExpired(String),

    #[error("invalid quantity: {0}")]
    InvalidQuantity(String),

    #[error("logging setup failed: {0}")]
    LoggingSetup(String),
}
