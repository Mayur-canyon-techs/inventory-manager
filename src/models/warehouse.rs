use std::collections::HashMap;
use std::time::SystemTime;

#[derive(Debug, Clone)]
pub struct StockEntry {
    pub qty: u32,
    /// Units reserved for pending/processing orders, not yet dispatched.
    pub reserved_qty: u32,
    pub bin_location: String,
}

impl StockEntry {
    pub fn available(&self) -> u32 {
        self.qty.saturating_sub(self.reserved_qty)
    }
}

#[derive(Debug, Clone)]
pub struct Warehouse {
    pub id: String,
    pub name: String,
    pub location: String,
    /// Maximum total units the warehouse can hold across all SKUs.
    pub capacity: u32,
    pub stock: HashMap<String, StockEntry>,
    pub created_at: SystemTime,
}

impl Warehouse {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        location: impl Into<String>,
        capacity: u32,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            location: location.into(),
            capacity,
            stock: HashMap::new(),
            created_at: SystemTime::now(),
        }
    }

    pub fn total_units(&self) -> u32 {
        self.stock.values().map(|e| e.qty).sum()
    }

    pub fn stock_for(&self, sku: &str) -> u32 {
        self.stock.get(sku).map(|e| e.qty).unwrap_or(0)
    }

    pub fn available_for(&self, sku: &str) -> u32 {
        self.stock.get(sku).map(|e| e.available()).unwrap_or(0)
    }

    pub fn utilization_pct(&self) -> f64 {
        if self.capacity == 0 {
            return 0.0;
        }
        self.total_units() as f64 / self.capacity as f64 * 100.0
    }
}

#[derive(Debug, Clone)]
pub enum MovementKind {
    Receive,
    Dispatch,
    Transfer,
    Adjustment,
    Return,
}

impl std::fmt::Display for MovementKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            MovementKind::Receive    => "Receive",
            MovementKind::Dispatch   => "Dispatch",
            MovementKind::Transfer   => "Transfer",
            MovementKind::Adjustment => "Adjustment",
            MovementKind::Return     => "Return",
        };
        write!(f, "{}", s)
    }
}

#[derive(Debug, Clone)]
pub struct StockMovement {
    pub id: String,
    pub warehouse_id: String,
    pub sku: String,
    pub kind: MovementKind,
    /// Positive = stock in, negative = stock out.
    pub qty_delta: i32,
    pub reference: String,
    pub recorded_at: SystemTime,
}
