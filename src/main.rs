mod config;
mod errors;
mod models;
mod services;
mod util;

use std::time::SystemTime;

use anyhow::Result;
use tracing::{error, info, warn};
use tracing_subscriber::{fmt, layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

use config::AppConfig;
use models::{
    customer::{Address, Customer},
    order::{LineItem, OrderStatus},
    product::{Category, PriceTier, Product},
    warehouse::Warehouse,
};
use services::{
    customer_service::CustomerService,
    inventory_service::InventoryService,
    order_service::OrderService,
    pricing_service::{PricingService, PromoCode},
};

// ── logging ──────────────────────────────────────────────────────────────────

fn init_logging(cfg: &AppConfig) -> Result<tracing_appender::non_blocking::WorkerGuard> {
    std::fs::create_dir_all(&cfg.log_dir)?;
    let appender = tracing_appender::rolling::RollingFileAppender::builder()
        .rotation(tracing_appender::rolling::Rotation::DAILY)
        .filename_prefix("app-")
        .filename_suffix("log")
        .build(&cfg.log_dir)?;
    let (non_blocking, guard) = tracing_appender::non_blocking(appender);

    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::registry()
        .with(filter)
        .with(fmt::layer().with_target(false))
        .with(fmt::layer().with_writer(non_blocking).with_target(true))
        .init();

    Ok(guard)
}

fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let loc = info.location()
            .map(|l| format!("{}:{}", l.file(), l.line()))
            .unwrap_or_default();
        let msg = info.payload().downcast_ref::<&str>().copied().unwrap_or("unknown");
        error!(location = %loc, message = %msg, "PANIC");
    }));
}

// ── seed helpers ──────────────────────────────────────────────────────────────

fn seed_products(inv: &mut InventoryService) -> Result<()> {
    let mut laptop = Product::new("ELEC-001", "UltraBook Pro 15", Category::Electronics, 1_299.99);
    laptop.price_tiers = vec![
        PriceTier { min_quantity: 5,  price_per_unit: 1_199.99 },
        PriceTier { min_quantity: 10, price_per_unit: 1_099.99 },
    ];
    laptop.weight_kg = 1.8;
    laptop.low_stock_threshold = 5;
    laptop.tags = vec!["laptop".into(), "business".into()];

    let mut headphones = Product::new("ELEC-002", "NoiseCancelling Pro", Category::Electronics, 249.99);
    headphones.price_tiers = vec![
        PriceTier { min_quantity: 10, price_per_unit: 219.99 },
        PriceTier { min_quantity: 50, price_per_unit: 189.99 },
    ];

    let mut jacket = Product::new("CLTH-001", "Merino Wool Jacket", Category::Clothing, 189.99);
    jacket.price_tiers = vec![
        PriceTier { min_quantity: 20, price_per_unit: 159.99 },
    ];
    jacket.weight_kg = 0.8;

    let mut desk = Product::new("HOME-001", "Standing Desk 160cm", Category::HomeGoods, 449.99);
    desk.weight_kg = 35.0;
    desk.low_stock_threshold = 3;

    let mut book = Product::new("BOOK-001", "Rust Programming Handbook", Category::Books, 49.99);
    book.price_tiers = vec![
        PriceTier { min_quantity: 5,  price_per_unit: 39.99 },
        PriceTier { min_quantity: 20, price_per_unit: 29.99 },
    ];

    let mut drill = Product::new("TOOL-001", "Cordless Drill Set", Category::Tools, 129.99);
    drill.low_stock_threshold = 8;

    let mut mat = Product::new("SPRT-001", "Premium Yoga Mat", Category::Sports, 59.99);
    mat.price_tiers = vec![
        PriceTier { min_quantity: 10, price_per_unit: 49.99 },
    ];

    let mut coffee = Product::new("FOOD-001", "Specialty Coffee Blend 1kg", Category::Food, 24.99);
    coffee.price_tiers = vec![
        PriceTier { min_quantity: 12, price_per_unit: 19.99 },
    ];
    coffee.weight_kg = 1.05;

    for p in [laptop, headphones, jacket, desk, book, drill, mat, coffee] {
        inv.register_product(p)?;
    }
    Ok(())
}

fn seed_warehouses(inv: &mut InventoryService) -> Result<()> {
    inv.register_warehouse(Warehouse::new("WH-EAST", "East Coast Hub",    "Newark, NJ",      50_000))?;
    inv.register_warehouse(Warehouse::new("WH-WEST", "West Coast Hub",    "Los Angeles, CA", 40_000))?;
    inv.register_warehouse(Warehouse::new("WH-CENT", "Central Depot",     "Chicago, IL",     30_000))?;
    inv.register_warehouse(Warehouse::new("WH-INTL", "International Hub", "Toronto, ON",     20_000))?;
    Ok(())
}

fn seed_stock(inv: &mut InventoryService) -> Result<()> {
    inv.receive_stock("WH-EAST", "ELEC-001", 50,  "PO-2026-001")?;
    inv.receive_stock("WH-EAST", "ELEC-002", 200, "PO-2026-001")?;
    inv.receive_stock("WH-EAST", "CLTH-001", 150, "PO-2026-002")?;
    inv.receive_stock("WH-EAST", "HOME-001", 30,  "PO-2026-002")?;
    inv.receive_stock("WH-EAST", "BOOK-001", 500, "PO-2026-003")?;
    inv.receive_stock("WH-EAST", "TOOL-001", 80,  "PO-2026-003")?;
    inv.receive_stock("WH-EAST", "FOOD-001", 300, "PO-2026-004")?;

    inv.receive_stock("WH-WEST", "ELEC-001", 40,  "PO-2026-005")?;
    inv.receive_stock("WH-WEST", "ELEC-002", 150, "PO-2026-005")?;
    inv.receive_stock("WH-WEST", "SPRT-001", 200, "PO-2026-006")?;
    inv.receive_stock("WH-WEST", "CLTH-001", 100, "PO-2026-006")?;
    inv.receive_stock("WH-WEST", "BOOK-001", 300, "PO-2026-007")?;

    inv.receive_stock("WH-CENT", "ELEC-001", 20,  "PO-2026-008")?;
    inv.receive_stock("WH-CENT", "HOME-001", 15,  "PO-2026-008")?;
    inv.receive_stock("WH-CENT", "TOOL-001", 60,  "PO-2026-009")?;
    inv.receive_stock("WH-CENT", "SPRT-001", 120, "PO-2026-009")?;

    inv.receive_stock("WH-INTL", "ELEC-001", 15,  "PO-2026-010")?;
    inv.receive_stock("WH-INTL", "BOOK-001", 100, "PO-2026-010")?;
    inv.receive_stock("WH-INTL", "FOOD-001", 200, "PO-2026-011")?;
    Ok(())
}

fn seed_customers(cs: &mut CustomerService) {
    let mut acme = Customer::new("CUST-001", "Acme Corp", "orders@acme.com");
    acme.credit_limit = 50_000.0;
    acme.lifetime_spend = 45_000.0;
    acme.recalculate_tier();
    acme.preferred_warehouse = Some("WH-EAST".into());
    acme.shipping_addresses.push(Address {
        label: "HQ".into(), line1: "123 Business Ave".into(),
        city: "New York".into(), country: "US".into(), postal_code: "10001".into(),
    });

    let mut beta = Customer::new("CUST-002", "Beta Retail", "purchasing@betaretail.com");
    beta.credit_limit = 20_000.0;
    beta.lifetime_spend = 12_500.0;
    beta.recalculate_tier();
    beta.preferred_warehouse = Some("WH-WEST".into());

    let gamma = Customer::new("CUST-003", "Gamma Startup", "ops@gammastartup.io");

    let mut delta = Customer::new("CUST-004", "Delta University", "procurement@delta.edu");
    delta.credit_limit = 100_000.0;
    delta.lifetime_spend = 55_000.0;
    delta.recalculate_tier();

    let mut echo = Customer::new("CUST-005", "Echo Fitness", "supply@echofitness.ca");
    echo.credit_limit = 15_000.0;
    echo.lifetime_spend = 3_200.0;
    echo.recalculate_tier();
    echo.preferred_warehouse = Some("WH-INTL".into());

    for c in [acme, beta, gamma, delta, echo] {
        cs.register(c);
    }
}

fn seed_promos(ps: &mut PricingService) {
    ps.add_promo(PromoCode {
        code: "SAVE10".into(), discount_pct: 0.10, min_order_value: 500.0,
        valid_until: SystemTime::now() + util::days(30),
        uses_remaining: 100, applicable_categories: vec![],
    });
    ps.add_promo(PromoCode {
        code: "TECH15".into(), discount_pct: 0.15, min_order_value: 1_000.0,
        valid_until: SystemTime::now() + util::days(7),
        uses_remaining: 20, applicable_categories: vec!["Electronics".into()],
    });
    ps.add_promo(PromoCode {
        code: "EXPIRED20".into(), discount_pct: 0.20, min_order_value: 0.0,
        valid_until: SystemTime::now() - util::days(1),
        uses_remaining: 50, applicable_categories: vec![],
    });
    ps.add_promo(PromoCode {
        code: "SINGLEUSE".into(), discount_pct: 0.05, min_order_value: 100.0,
        valid_until: SystemTime::now() + util::days(90),
        uses_remaining: 1, applicable_categories: vec![],
    });
}

// ── simulation scenarios ──────────────────────────────────────────────────────

/// Acme Corp orders 10 laptops with TECH15 promo and Platinum loyalty pricing.
fn scenario_bulk_electronics(
    inv: &mut InventoryService,
    cs: &mut CustomerService,
    os: &mut OrderService,
    ps: &mut PricingService,
) -> Result<()> {
    info!("── Scenario 1: Bulk Electronics with Promo ──");

    let customer = cs.get("CUST-001")?.clone();
    let product = inv.products.get("ELEC-001")
        .ok_or_else(|| anyhow::anyhow!("ELEC-001 not found"))?.clone();
    let qty = 10u32;

    info!("{}", ps.pricing_breakdown(&product, &customer, qty));

    let unit_price = ps.unit_price(&product, &customer, qty);
    let order_id = os.create_order("CUST-001", "WH-EAST");

    os.add_line_item(&order_id, LineItem {
        sku: "ELEC-001".into(), quantity: qty,
        unit_price, discount_pct: 0.0, fulfilled_qty: 0,
    })?;

    let order_value = os.get(&order_id)?.items_subtotal();
    match ps.apply_promo("TECH15", order_value) {
        Ok(pct) if pct > 0.0 => os.apply_promo(&order_id, "TECH15", pct)?,
        Ok(_) => warn!("TECH15 promo returned 0%, not applied"),
        Err(e) => warn!("promo rejected: {}", e),
    }

    let grand_total = os.get(&order_id)?.grand_total();
    cs.check_credit("CUST-001", grand_total)?;

    inv.reserve_stock("WH-EAST", "ELEC-001", qty)?;
    os.transition(&order_id, OrderStatus::Pending)?;
    os.transition(&order_id, OrderStatus::Processing)?;
    inv.dispatch_stock("WH-EAST", "ELEC-001", qty, &order_id)?;
    os.fulfill_item(&order_id, "ELEC-001", qty)?;
    cs.charge("CUST-001", grand_total)?;

    info!(order_id = %order_id, status = %os.get(&order_id)?.status,
          grand_total = %format!("${:.2}", grand_total), "scenario 1 complete");
    Ok(())
}

/// Beta Retail places a multi-SKU order where one item goes back-ordered.
fn scenario_partial_fulfillment(
    inv: &mut InventoryService,
    cs: &mut CustomerService,
    os: &mut OrderService,
    ps: &mut PricingService,
) -> Result<()> {
    info!("── Scenario 2: Multi-Item Partial Fulfillment ──");

    let customer = cs.get("CUST-002")?.clone();
    let order_id = os.create_order("CUST-002", "WH-WEST");
    let loyalty_disc = customer.loyalty_tier.discount_pct();

    for (sku, qty) in [("ELEC-002", 5u32), ("CLTH-001", 20), ("SPRT-001", 8)] {
        let product = inv.products.get(sku)
            .ok_or_else(|| anyhow::anyhow!("{} not found", sku))?.clone();
        let unit_price = ps.unit_price(&product, &customer, qty);
        os.add_line_item(&order_id, LineItem {
            sku: sku.to_string(), quantity: qty,
            unit_price, discount_pct: loyalty_disc, fulfilled_qty: 0,
        })?;
        inv.reserve_stock("WH-WEST", sku, qty)?;
    }

    os.transition(&order_id, OrderStatus::Pending)?;
    os.transition(&order_id, OrderStatus::Processing)?;

    inv.dispatch_stock("WH-WEST", "ELEC-002", 5, &order_id)?;
    os.fulfill_item(&order_id, "ELEC-002", 5)?;

    inv.dispatch_stock("WH-WEST", "CLTH-001", 20, &order_id)?;
    os.fulfill_item(&order_id, "CLTH-001", 20)?;

    warn!(order_id = %order_id, sku = "SPRT-001", "item back-ordered — awaiting restock");
    info!(order_id = %order_id, status = %os.get(&order_id)?.status, "scenario 2 complete");
    Ok(())
}

/// Transfers books from East to Central, then adjusts for a damaged shipment.
fn scenario_transfer_and_adjustment(inv: &mut InventoryService) -> Result<()> {
    info!("── Scenario 3: Stock Transfer + Inventory Adjustment ──");

    let before = inv.warehouses.get("WH-EAST").map(|w| w.available_for("BOOK-001")).unwrap_or(0);
    info!(warehouse = "WH-EAST", sku = "BOOK-001", available = %before, "stock before transfer");

    inv.transfer_stock("WH-EAST", "WH-CENT", "BOOK-001", 100)?;
    inv.transfer_stock("WH-EAST", "WH-CENT", "TOOL-001", 20)?;

    // 3 books found damaged in transit
    inv.adjust_stock("WH-CENT", "BOOK-001", -3, "Damaged in transit INV-ADJ-001")?;

    let after_east = inv.warehouses.get("WH-EAST").map(|w| w.stock_for("BOOK-001")).unwrap_or(0);
    let after_cent = inv.warehouses.get("WH-CENT").map(|w| w.stock_for("BOOK-001")).unwrap_or(0);
    info!(east_books = %after_east, central_books = %after_cent, "scenario 3 complete");
    Ok(())
}

/// Gamma Startup places an order then cancels it. Verifies double-cancel is rejected.
fn scenario_cancellation(
    inv: &mut InventoryService,
    cs: &mut CustomerService,
    os: &mut OrderService,
    ps: &mut PricingService,
) -> Result<()> {
    info!("── Scenario 4: Order Cancellation ──");

    let customer = cs.get("CUST-003")?.clone();
    let product = inv.products.get("SPRT-001")
        .ok_or_else(|| anyhow::anyhow!("SPRT-001 not found"))?.clone();
    let unit_price = ps.unit_price(&product, &customer, 5);

    let order_id = os.create_order("CUST-003", "WH-WEST");
    os.add_line_item(&order_id, LineItem {
        sku: "SPRT-001".into(), quantity: 5,
        unit_price, discount_pct: 0.0, fulfilled_qty: 0,
    })?;
    inv.reserve_stock("WH-WEST", "SPRT-001", 5)?;
    os.transition(&order_id, OrderStatus::Pending)?;

    os.cancel_order(&order_id, "Customer changed mind")?;
    inv.release_reservation("WH-WEST", "SPRT-001", 5)?;

    match os.cancel_order(&order_id, "Attempt 2") {
        Err(e) => info!("Double-cancel correctly rejected: {}", e),
        Ok(_)  => error!("BUG: double-cancel was accepted"),
    }

    info!(order_id = %order_id, status = %os.get(&order_id)?.status, "scenario 4 complete");
    Ok(())
}

/// New customer tries to order $13k+ of laptops against a $5k credit limit.
fn scenario_credit_limit(
    inv: &mut InventoryService,
    cs: &mut CustomerService,
    os: &mut OrderService,
    ps: &mut PricingService,
) -> Result<()> {
    info!("── Scenario 5: Credit Limit Enforcement ──");

    let customer = cs.get("CUST-003")?.clone();
    let product = inv.products.get("ELEC-001")
        .ok_or_else(|| anyhow::anyhow!("ELEC-001 not found"))?.clone();
    let unit_price = ps.unit_price(&product, &customer, 10);

    let order_id = os.create_order("CUST-003", "WH-EAST");
    os.add_line_item(&order_id, LineItem {
        sku: "ELEC-001".into(), quantity: 10,
        unit_price, discount_pct: 0.0, fulfilled_qty: 0,
    })?;

    let total = os.get(&order_id)?.grand_total();
    info!(order_total = %format!("${:.2}", total), credit_limit = "$5000.00", "attempting charge");

    match cs.check_credit("CUST-003", total) {
        Err(e) => info!("Credit check correctly blocked order: {}", e),
        Ok(_)  => error!("BUG: overlimit order was not blocked"),
    }

    os.cancel_order(&order_id, "Credit limit exceeded")?;
    info!("scenario 5 complete");
    Ok(())
}

/// Delta University orders 200 books, split across East + Central warehouses.
fn scenario_split_fulfillment(
    inv: &mut InventoryService,
    cs: &mut CustomerService,
    os: &mut OrderService,
    ps: &mut PricingService,
) -> Result<()> {
    info!("── Scenario 6: Split Fulfillment Across Warehouses ──");

    let customer = cs.get("CUST-004")?.clone();
    let product = inv.products.get("BOOK-001")
        .ok_or_else(|| anyhow::anyhow!("BOOK-001 not found"))?.clone();
    let qty = 200u32;

    info!("{}", ps.pricing_breakdown(&product, &customer, qty));

    let order_id = os.create_order("CUST-004", "WH-EAST");
    os.add_line_item(&order_id, LineItem {
        sku: "BOOK-001".into(), quantity: qty,
        unit_price: ps.unit_price(&product, &customer, qty),
        discount_pct: customer.loyalty_tier.discount_pct(),
        fulfilled_qty: 0,
    })?;

    let order_value = os.get(&order_id)?.items_subtotal();
    match ps.apply_promo("SAVE10", order_value) {
        Ok(pct) if pct > 0.0 => {
            os.apply_promo(&order_id, "SAVE10", pct)?;
            info!(promo = "SAVE10", discount = %format!("{:.0}%", pct * 100.0), "promo applied");
        }
        Ok(_) => {}
        Err(e) => warn!("promo error: {}", e),
    }

    let east_avail = inv.warehouses.get("WH-EAST").map(|w| w.available_for("BOOK-001")).unwrap_or(0);
    let cent_avail = inv.warehouses.get("WH-CENT").map(|w| w.available_for("BOOK-001")).unwrap_or(0);
    info!(east = %east_avail, central = %cent_avail, needed = %qty, "stock across warehouses");

    let from_east = east_avail.min(qty);
    let from_cent = (qty - from_east).min(cent_avail);

    if from_east > 0 { inv.reserve_stock("WH-EAST", "BOOK-001", from_east)?; }
    if from_cent > 0 { inv.reserve_stock("WH-CENT", "BOOK-001", from_cent)?; }

    os.transition(&order_id, OrderStatus::Pending)?;
    os.transition(&order_id, OrderStatus::Processing)?;

    if from_east > 0 {
        inv.dispatch_stock("WH-EAST", "BOOK-001", from_east, &order_id)?;
        os.fulfill_item(&order_id, "BOOK-001", from_east)?;
    }
    if from_cent > 0 {
        inv.dispatch_stock("WH-CENT", "BOOK-001", from_cent, &order_id)?;
        os.fulfill_item(&order_id, "BOOK-001", from_cent)?;
    }

    let grand_total = os.get(&order_id)?.grand_total();
    cs.charge("CUST-004", grand_total)?;

    info!(order_id = %order_id, status = %os.get(&order_id)?.status,
          grand_total = %format!("${:.2}", grand_total), "scenario 6 complete");
    Ok(())
}

/// Tests promo edge cases: expired, exhausted, and under-minimum-value.
fn scenario_promo_edge_cases(
    inv: &InventoryService,
    cs: &CustomerService,
    os: &mut OrderService,
    ps: &mut PricingService,
) -> Result<()> {
    info!("── Scenario 7: Promo Code Edge Cases ──");

    match ps.apply_promo("EXPIRED20", 1_000.0) {
        Err(e) => info!("Expired promo correctly rejected: {}", e),
        Ok(_)  => error!("BUG: expired promo was accepted"),
    }

    let customer = cs.get("CUST-003")?;
    let product = inv.products.get("FOOD-001")
        .ok_or_else(|| anyhow::anyhow!("FOOD-001 not found"))?;

    let order_id = os.create_order("CUST-003", "WH-EAST");
    os.add_line_item(&order_id, LineItem {
        sku: "FOOD-001".into(), quantity: 12,
        unit_price: ps.unit_price(product, customer, 12),
        discount_pct: 0.0, fulfilled_qty: 0,
    })?;
    let value = os.get(&order_id)?.items_subtotal();

    match ps.apply_promo("SINGLEUSE", value) {
        Ok(pct) if pct > 0.0 => {
            os.apply_promo(&order_id, "SINGLEUSE", pct)?;
            info!(promo = "SINGLEUSE", "first use succeeded");
        }
        other => error!("Unexpected result on first use: {:?}", other),
    }

    match ps.apply_promo("SINGLEUSE", 500.0) {
        Err(e) => info!("Exhausted promo correctly rejected: {}", e),
        Ok(_)  => error!("BUG: exhausted promo was accepted"),
    }

    match ps.apply_promo("DOESNOTEXIST", 100.0) {
        Err(e) => info!("Unknown promo correctly rejected: {}", e),
        Ok(_)  => error!("BUG: unknown promo was accepted"),
    }

    os.cancel_order(&order_id, "Promo test cleanup")?;
    info!("scenario 7 complete");
    Ok(())
}

/// Echo Fitness orders books from the international hub with Canadian HST.
fn scenario_international_order(
    inv: &mut InventoryService,
    cs: &mut CustomerService,
    os: &mut OrderService,
    ps: &mut PricingService,
) -> Result<()> {
    info!("── Scenario 8: International Order (Echo Fitness) ──");

    let customer = cs.get("CUST-005")?.clone();
    let product = inv.products.get("BOOK-001")
        .ok_or_else(|| anyhow::anyhow!("BOOK-001 not found"))?.clone();
    let qty = 50u32;

    let shipping = ps.shipping_cost(product.weight_kg * qty as f64, "international");
    info!(sku = "BOOK-001", qty = %qty, shipping = %format!("${:.2}", shipping), "shipping estimate");

    let order_id = os.create_order("CUST-005", "WH-INTL");
    {
        let order = os.get_mut(&order_id)?;
        order.shipping_cost = shipping;
        order.tax_rate = 0.13; // Canadian HST
    }
    os.add_line_item(&order_id, LineItem {
        sku: "BOOK-001".into(), quantity: qty,
        unit_price: ps.unit_price(&product, &customer, qty),
        discount_pct: customer.loyalty_tier.discount_pct(),
        fulfilled_qty: 0,
    })?;

    let intl_avail = inv.warehouses.get("WH-INTL").map(|w| w.available_for("BOOK-001")).unwrap_or(0);
    if intl_avail < qty {
        warn!(available = %intl_avail, needed = %qty, "insufficient international stock — sourcing from East Coast");
        let shortfall = qty - intl_avail;
        inv.transfer_stock("WH-EAST", "WH-INTL", "BOOK-001", shortfall)?;
    }

    let to_dispatch = inv.warehouses.get("WH-INTL").map(|w| w.available_for("BOOK-001")).unwrap_or(0).min(qty);
    inv.reserve_stock("WH-INTL", "BOOK-001", to_dispatch)?;

    let grand_total = os.get(&order_id)?.grand_total();
    cs.check_credit("CUST-005", grand_total)?;

    os.transition(&order_id, OrderStatus::Pending)?;
    os.transition(&order_id, OrderStatus::Processing)?;
    inv.dispatch_stock("WH-INTL", "BOOK-001", to_dispatch, &order_id)?;
    os.fulfill_item(&order_id, "BOOK-001", qty)?;
    cs.charge("CUST-005", grand_total)?;

    info!(order_id = %order_id, grand_total = %format!("${:.2}", grand_total), "scenario 8 complete");
    Ok(())
}

/// Tests the full refund flow on a fulfilled order.
fn scenario_refund(cs: &mut CustomerService, os: &mut OrderService) -> Result<()> {
    info!("── Scenario 9: Refund Flow ──");

    let fulfilled: Vec<String> = os.orders_by_customer("CUST-001")
        .iter()
        .filter(|o| o.status == OrderStatus::Fulfilled)
        .map(|o| o.id.clone())
        .collect();

    if fulfilled.is_empty() {
        warn!("No fulfilled orders for CUST-001 to refund");
        return Ok(());
    }

    let order_id = fulfilled[0].clone();
    let refund_amt = os.get(&order_id)?.grand_total();

    os.refund_order(&order_id)?;
    cs.refund("CUST-001", refund_amt)?;
    info!(order_id = %order_id, refund_amt = %format!("${:.2}", refund_amt), "refund processed");

    match os.transition(&order_id, OrderStatus::Cancelled) {
        Err(e) => info!("Post-refund transition correctly blocked: {}", e),
        Ok(_)  => error!("BUG: transition out of Refunded state succeeded"),
    }

    info!("scenario 9 complete");
    Ok(())
}

/// Queries overdue orders, orders by status, and network-wide stock levels.
fn scenario_operational_queries(inv: &InventoryService, os: &OrderService, cfg: &AppConfig) {
    info!("── Scenario 10: Operational Queries ──");

    let overdue = os.overdue_orders(cfg.overdue_order_threshold_days);
    if overdue.is_empty() {
        info!("No overdue orders (threshold: {} days)", cfg.overdue_order_threshold_days);
    } else {
        warn!(count = %overdue.len(), "overdue orders found");
        for o in &overdue {
            warn!(order_id = %o.id, customer = %o.customer_id, "overdue");
        }
    }

    let partial = os.orders_by_status(&OrderStatus::PartiallyFulfilled);
    info!(count = %partial.len(), "partially fulfilled orders");

    for sku in &["ELEC-001", "BOOK-001", "SPRT-001", "FOOD-001"] {
        let total = inv.total_network_stock(sku);
        info!(sku = %sku, total_network_stock = %total, "network stock");
    }
}

// ── reports ───────────────────────────────────────────────────────────────────

fn print_reports(inv: &InventoryService, cs: &CustomerService, os: &OrderService) {
    info!("══ Reports ══");

    for wh_id in &["WH-EAST", "WH-WEST", "WH-CENT", "WH-INTL"] {
        match inv.generate_inventory_report(wh_id) {
            Ok(r) => {
                info!(
                    warehouse = %r.warehouse_id,
                    skus = %r.total_skus, units = %r.total_units,
                    utilization = %format!("{:.1}%", r.utilization_pct),
                    low_stock = %r.low_stock_alerts.len(),
                    dead_stock = %r.dead_stock_skus.len(),
                    "inventory report"
                );
                for alert in &r.low_stock_alerts {
                    warn!(sku = %alert.sku, name = %alert.product_name,
                          qty = %alert.current_qty, threshold = %alert.threshold, "LOW STOCK");
                }
            }
            Err(e) => error!("inventory report error: {}", e),
        }
    }

    let sales = os.generate_sales_report("Full Period — Jul 2026", &inv.products);
    info!(
        period = %sales.period_label,
        total_orders = %sales.total_orders,
        fulfilled = %sales.fulfilled_orders,
        cancelled = %sales.cancelled_orders,
        gross = %format!("${:.2}", sales.gross_revenue),
        discounts = %format!("${:.2}", sales.total_discounts),
        net = %format!("${:.2}", sales.net_revenue),
        tax = %format!("${:.2}", sales.total_tax),
        avg_order = %format!("${:.2}", sales.avg_order_value),
        "sales report"
    );
    for (cat, rev) in &sales.revenue_by_category {
        info!(category = %cat, revenue = %format!("${:.2}", rev), "category revenue");
    }
    if !sales.top_products.is_empty() {
        info!("Top products by units sold:");
        for (i, (sku, units)) in sales.top_products.iter().enumerate() {
            if let Some(p) = inv.products.get(sku) {
                info!("  {}. {} ({}) — {} units", i + 1, p.name, sku, units);
            }
        }
    }

    let cr = cs.generate_report();
    info!(total_customers = %cr.total_customers,
          avg_ltv = %format!("${:.2}", cr.avg_lifetime_value), "customer report");
    for (tier, count) in &cr.tier_breakdown {
        info!(tier = %tier, count = %count, "loyalty tier breakdown");
    }
    info!("Top customers by spend:");
    for (id, spend) in &cr.top_customers_by_spend {
        if let Some(c) = cs.customers.get(id) {
            info!("  {} ({}, {}) — ${:.2}", c.name, c.id, c.loyalty_tier, spend);
        }
    }
}

// ── main ──────────────────────────────────────────────────────────────────────

fn main() -> Result<()> {
    let cfg = AppConfig::default();
    let _guard = init_logging(&cfg)?;
    install_panic_hook();

    info!("Inventory Manager v0.1.0 — simulation starting");

    let mut inv = InventoryService::new();
    let mut cs  = CustomerService::new();
    let mut os  = OrderService::new();
    let mut ps  = PricingService::new();

    seed_products(&mut inv)?;
    seed_warehouses(&mut inv)?;
    seed_stock(&mut inv)?;
    seed_customers(&mut cs);
    seed_promos(&mut ps);

    info!(products = %inv.products.len(), warehouses = %inv.warehouses.len(),
          customers = %cs.customers.len(), "seed complete");

    macro_rules! run {
        ($name:expr, $expr:expr) => {
            if let Err(e) = $expr {
                error!(scenario = $name, error = %e, "scenario failed");
            }
        };
    }

    run!("bulk electronics",    scenario_bulk_electronics(&mut inv, &mut cs, &mut os, &mut ps));
    run!("partial fulfillment", scenario_partial_fulfillment(&mut inv, &mut cs, &mut os, &mut ps));
    run!("transfer+adjust",     scenario_transfer_and_adjustment(&mut inv));
    run!("cancellation",        scenario_cancellation(&mut inv, &mut cs, &mut os, &mut ps));
    run!("credit limit",        scenario_credit_limit(&mut inv, &mut cs, &mut os, &mut ps));
    run!("split fulfillment",   scenario_split_fulfillment(&mut inv, &mut cs, &mut os, &mut ps));
    run!("promo edge cases",    scenario_promo_edge_cases(&inv, &cs, &mut os, &mut ps));
    run!("international order", scenario_international_order(&mut inv, &mut cs, &mut os, &mut ps));
    run!("refund",              scenario_refund(&mut cs, &mut os));

    scenario_operational_queries(&inv, &os, &cfg);
    print_reports(&inv, &cs, &os);

    info!("simulation complete");
    Ok(())
}
