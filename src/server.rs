use crate::analytics::{AnalyticsEngine, AnomalyReport, CustomerSegment, DayData, ProductRanking, Summary, TopCustomer};
use crate::csv_parser::parse_csv;
use axum::{
    extract::State,
    response::{Html, Json},
    routing::get,
    Router,
};
use serde_json::json;
use std::sync::Arc;
use tower_http::services::ServeDir;

pub struct AppState {
    pub summary: Summary,
    pub revenue_by_day: Vec<DayData>,
    pub top_products_revenue: Vec<ProductRanking>,
    pub top_products_qty: Vec<ProductRanking>,
    pub customer_segments: Vec<CustomerSegment>,
    pub top_customers: Vec<TopCustomer>,
    pub anomalies: AnomalyReport,
}

pub async fn run_server(
    csv_path: String,
    port: u16,
    days: u32,
    timezone: i32,
) -> Result<(), Box<dyn std::error::Error>> {
    println!("Shoplytic: Rust-speed Shopify analytics");
    println!("Parsing CSV: {}", csv_path);

    let parse_start = std::time::Instant::now();
    let items = parse_csv(&csv_path, timezone)?;
    let parse_time_ms = parse_start.elapsed().as_millis() as u64;

    println!("Parsed {} rows in {} ms", items.len(), parse_time_ms);

    let engine = AnalyticsEngine::new(items, days);
    let (summary, revenue_by_day, top_products_revenue, top_products_qty, customer_segments, top_customers, anomalies) =
        engine.compute_all(parse_time_ms);

    println!("Computed analytics in {} ms", summary.compute_time_ms);
    println!("Total: {} ms ({:.0} rows/sec)", summary.total_time_ms, summary.rows_per_second);

    let state = Arc::new(AppState {
        summary,
        revenue_by_day,
        top_products_revenue,
        top_products_qty,
        customer_segments,
        top_customers,
        anomalies,
    });

    let app = Router::new()
        .route("/", get(index_handler))
        .route("/api/summary", get(summary_handler))
        .route("/api/revenue_by_day", get(revenue_by_day_handler))
        .route("/api/top_products", get(top_products_handler))
        .route("/api/customers", get(customers_handler))
        .route("/api/anomalies", get(anomalies_handler))
        .nest_service("/static", ServeDir::new("static"))
        .with_state(state);

    let addr = format!("127.0.0.1:{}", port);
    println!("Starting server at http://{}", addr);
    println!("Dashboard: http://{}/", addr);

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}

async fn index_handler() -> Html<&'static str> {
    Html(include_str!("../static/index.html"))
}

async fn summary_handler(State(state): State<Arc<AppState>>) -> Json<serde_json::Value> {
    Json(json!({
        "summary": state.summary,
    }))
}

async fn revenue_by_day_handler(State(state): State<Arc<AppState>>) -> Json<serde_json::Value> {
    Json(json!({
        "data": state.revenue_by_day,
    }))
}

async fn top_products_handler(State(state): State<Arc<AppState>>) -> Json<serde_json::Value> {
    Json(json!({
        "by_revenue": state.top_products_revenue,
        "by_quantity": state.top_products_qty,
    }))
}

async fn customers_handler(State(state): State<Arc<AppState>>) -> Json<serde_json::Value> {
    Json(json!({
        "segments": state.customer_segments,
        "top_customers": state.top_customers,
    }))
}

async fn anomalies_handler(State(state): State<Arc<AppState>>) -> Json<serde_json::Value> {
    Json(json!({
        "anomalies": state.anomalies,
    }))
}

pub fn run_bench(
    csv_path: String,
    runs: usize,
    warmup: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    println!("Shoplytic Benchmark Mode");
    println!("CSV: {}", csv_path);
    println!("Runs: {} (warmup: {})", runs, warmup);

    let mut parse_times = Vec::new();
    let mut compute_times = Vec::new();
    let mut total_times = Vec::new();

    for run in 0..(runs + warmup) {
        let start = std::time::Instant::now();
        let items = parse_csv(&csv_path, 0)?;
        let parse_time_ms = start.elapsed().as_millis() as u64;

        let engine = AnalyticsEngine::new(items, 0);
        let compute_start = std::time::Instant::now();
        let (summary, _, _, _, _, _, _) = engine.compute_all(parse_time_ms);
        let compute_time_ms = compute_start.elapsed().as_millis() as u64;

        if run >= warmup {
            parse_times.push(parse_time_ms);
            compute_times.push(compute_time_ms);
            total_times.push(summary.total_time_ms);
            println!("Run {}: parse={}ms, compute={}ms, total={}ms, rows/sec={:.0}",
                run - warmup + 1, parse_time_ms, compute_time_ms, summary.total_time_ms, summary.rows_per_second);
        } else {
            println!("Warmup {}: parse={}ms, compute={}ms", run + 1, parse_time_ms, compute_time_ms);
        }
    }

    if !total_times.is_empty() {
        parse_times.sort();
        compute_times.sort();
        total_times.sort();

        let percentile = |sorted: &[u64], p: f64| -> u64 {
            let idx = ((sorted.len() as f64) * p) as usize;
            sorted[idx.min(sorted.len() - 1)]
        };

        println!("\n=== Benchmark Results ===");
        println!("Parse time (ms):");
        println!("  Min:    {}", parse_times[0]);
        println!("  Median: {}", percentile(&parse_times, 0.5));
        println!("  P95:    {}", percentile(&parse_times, 0.95));
        println!("Compute time (ms):");
        println!("  Min:    {}", compute_times[0]);
        println!("  Median: {}", percentile(&compute_times, 0.5));
        println!("  P95:    {}", percentile(&compute_times, 0.95));
        println!("Total time (ms):");
        println!("  Min:    {}", total_times[0]);
        println!("  Median: {}", percentile(&total_times, 0.5));
        println!("  P95:    {}", percentile(&total_times, 0.95));
    }

    Ok(())
}

pub fn run_sample(output_path: String) -> Result<(), Box<dyn std::error::Error>> {
    use std::fs::File;
    use std::io::Write;

    // Create examples directory if it doesn't exist
    if let Some(parent) = std::path::Path::new(&output_path).parent() {
        std::fs::create_dir_all(parent)?;
    }

    let mut file = File::create(&output_path)?;
    
    // Write CSV header
    writeln!(file, "Name,Created at,Email,Lineitem name,Lineitem quantity,Lineitem price,Lineitem discount,Lineitem tax")?;
    
    // Generate sample data
    let products = vec![
        "Premium T-Shirt", "Classic Jeans", "Leather Jacket", "Running Shoes",
        "Baseball Cap", "Sunglasses", "Watch", "Backpack", "Water Bottle", "Hoodie"
    ];
    
    let base_date = chrono::Utc::now() - chrono::Duration::days(90);
    
    for day in 0..90 {
        let date = base_date + chrono::Duration::days(day);
        let date_str = date.format("%Y-%m-%d %H:%M:%S %z").to_string();
        
        // Generate 5-20 orders per day
        let orders_per_day = 5 + (day % 15);
        for order_num in 0..orders_per_day {
            let order_name = format!("#{}", 1000 + day * 100 + order_num);
            let email = format!("customer{}@example.com", (day * 10 + order_num) % 50);
            
            // 1-3 line items per order
            let line_items = 1 + (order_num % 3);
            for item_num in 0..line_items {
                let idx = (day as usize + order_num as usize + item_num as usize) % products.len();
                let product = products[idx];
                let quantity = 1 + (order_num % 5);
                let price = 10.0 + (day % 100) as f64 * 0.5;
                let discount = if order_num % 5 == 0 { price * 0.1 } else { 0.0 };
                let tax = price * 0.1;
                
                writeln!(file, "{},{},{},{},{},{:.2},{:.2},{:.2}",
                    order_name, date_str, email, product, quantity, price, discount, tax)?;
            }
        }
    }
    
    println!("Generated sample CSV: {}", output_path);
    println!("Contains ~{} rows", 90 * 10 * 2); // Rough estimate
    
    Ok(())
}
