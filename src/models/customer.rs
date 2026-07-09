use std::time::SystemTime;

#[derive(Debug, Clone, PartialEq)]
pub enum LoyaltyTier {
    Bronze,
    Silver,
    Gold,
    Platinum,
}

impl LoyaltyTier {
    pub fn discount_pct(&self) -> f64 {
        match self {
            LoyaltyTier::Bronze   => 0.00,
            LoyaltyTier::Silver   => 0.03,
            LoyaltyTier::Gold     => 0.07,
            LoyaltyTier::Platinum => 0.12,
        }
    }

    pub fn from_lifetime_spend(spend: f64) -> Self {
        if spend >= 50_000.0      { LoyaltyTier::Platinum }
        else if spend > 10_000.0  { LoyaltyTier::Gold     }
        else if spend >= 2_000.0  { LoyaltyTier::Silver   }
        else                      { LoyaltyTier::Bronze   }
    }
}

impl std::fmt::Display for LoyaltyTier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            LoyaltyTier::Bronze   => "Bronze",
            LoyaltyTier::Silver   => "Silver",
            LoyaltyTier::Gold     => "Gold",
            LoyaltyTier::Platinum => "Platinum",
        };
        write!(f, "{}", s)
    }
}

#[derive(Debug, Clone)]
pub struct Address {
    pub label: String,
    pub line1: String,
    pub city: String,
    pub country: String,
    pub postal_code: String,
}

#[derive(Debug, Clone)]
pub struct Customer {
    pub id: String,
    pub name: String,
    pub email: String,
    pub loyalty_tier: LoyaltyTier,
    pub credit_limit: f64,
    pub outstanding_balance: f64,
    pub lifetime_spend: f64,
    pub shipping_addresses: Vec<Address>,
    pub preferred_warehouse: Option<String>,
    pub created_at: SystemTime,
}

impl Customer {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        email: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            email: email.into(),
            loyalty_tier: LoyaltyTier::Bronze,
            credit_limit: 5_000.0,
            outstanding_balance: 0.0,
            lifetime_spend: 0.0,
            shipping_addresses: Vec::new(),
            preferred_warehouse: None,
            created_at: SystemTime::now(),
        }
    }

    pub fn available_credit(&self) -> f64 {
        self.credit_limit - self.outstanding_balance
    }

    pub fn recalculate_tier(&mut self) {
        self.loyalty_tier = LoyaltyTier::from_lifetime_spend(self.lifetime_spend);
    }
}
